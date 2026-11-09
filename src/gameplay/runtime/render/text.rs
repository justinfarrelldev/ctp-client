//! Text drawing helpers for gameplay rendering.

use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use crate::gameplay::runtime::fonts::Font;
use sdl2::surface::SurfaceRef;
use sdl2::video::Window;

use crate::gameplay::{GameplayError, runtime_error};

/// Bounded owned native pixels within typed immutable frame-font lifetimes only.
pub(super) mod raster_memo;
/// World-caption text zoom is separate from fixed overlay UI scaling.
pub(super) mod map_zoom;

/// Width of one fallback glyph in pixels.
const GLYPH_WIDTH: i32 = 5;
/// Space between fallback glyphs in pixels.
const GLYPH_SPACING: i32 = 1;
/// Fallback glyph scale.
const GLYPH_SCALE: u32 = 1;

/// Draws the release's grey title text with its pale offset shadow.
pub(super) fn draw_shadowed_text(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    text: &str,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), GameplayError> {
    draw_text(
        canvas,
        font,
        text,
        x.saturating_add(1),
        y.saturating_add(1),
        Color::RGB(255, 245, 245),
    )?;
    draw_text(canvas, font, text, x, y, color)
}

/// Draws text with `SDL_ttf` when available, otherwise with a built-in bitmap fallback.
pub(super) fn draw_text(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    text: &str,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), GameplayError> {
    if text.is_empty() {
        return Ok(());
    }
    if let Some(font) = font {
        let clip = native_text_clip(canvas);
        let measured = measure_text_bounds(clip, x, y, || font.size_of(text).ok());
        let scale = canvas.scale();
        let (raster_font, density) = font.raster(scale.0.max(scale.1));
        return draw_unless_clipped(clip, measured, || {
            raster_memo::with_surface(raster_font, text, color, None,
                || raster_font.render(text).blended(color).map_err(|error| runtime_error(error.to_string())),
                |surface| copy_text_surface(canvas, surface, x, y, density))
        });
    }
    draw_bitmap_text(canvas, text, x, y, color)
}

/// Explicit clipping is comparable in native pixel coordinates only at unit scale.
fn native_text_clip(canvas: &Canvas<Window>) -> Option<Rect> {
    let (scale_x, scale_y) = canvas.scale();
    (scale_x.to_bits() == 1.0_f32.to_bits() && scale_y.to_bits() == 1.0_f32.to_bits()).then(|| canvas.clip_rect()).flatten()
}

/// Measures only when explicit clipping can potentially eliminate native work.
fn measure_text_bounds(clip: Option<Rect>, x: i32, y: i32, measure: impl FnOnce() -> Option<(u32, u32)>) -> Option<Rect> {
    // A positive native surface anchored inside the clip necessarily intersects.
    // Leave its ordinary raster/error path alone instead of measuring it twice.
    clip.filter(|clip| !clip.contains_point((x, y))).and_then(|_| measure()).and_then(|size| positive_text_bounds(x, y, size))
}

/// Unknown/error/zero-size metrics retain the ordinary raster path and its errors.
fn positive_text_bounds(x: i32, y: i32, (width, height): (u32, u32)) -> Option<Rect> {
    (width > 0 && height > 0).then(|| Rect::new(x, y, width, height))
}

/// Injectable work seam: no raster or texture is needed for provably clipped ink.
fn draw_unless_clipped(
    clip: Option<Rect>,
    bounds: Option<Rect>,
    draw: impl FnOnce() -> Result<(), GameplayError>,
) -> Result<(), GameplayError> {
    /* Released ui/aui_common/aui_bitmapfont.cpp::aui_BitmapFont::DrawString
     * returns before glyph work when bound and clip do not intersect. SDL_ttf
     * uses current font metrics for unwrapped ink; wrapped ink uses its actual
     * surface, never an estimated line count. Keep fonts/colors/LDL/scaling and
     * bitmap fallback unchanged. Unknown metrics/non-unit scales take the full
     * path; no stale global font-pointer cache can suppress current text.
     */
    if clip.zip(bounds).is_some_and(|(clip, bounds)| !clip.has_intersection(bounds)) {
        return Ok(());
    }
    draw()
}

/// Uses exact native surface dimensions for wrapped text, never guessed line heights.
#[expect(clippy::float_arithmetic, reason = "Divide SDL transform by vector raster density without changing logical text geometry")]
fn copy_text_surface(canvas: &mut Canvas<Window>, surface: &SurfaceRef, x: i32, y: i32, density: u32) -> Result<(), GameplayError> {
    let clip = native_text_clip(canvas);
    let bounds = positive_text_bounds(x, y, (surface.width().div_ceil(density), surface.height().div_ceil(density)));
    draw_unless_clipped(clip, bounds, || {
        let scale = canvas.scale();
        let old_clip = canvas.clip_rect();
        let factor = i32::try_from(density).map_err(|error| runtime_error(error.to_string()))?;
        let divisor = f32::from(u16::try_from(density).map_err(|error| runtime_error(error.to_string()))?);
        let linear=density>1_u32 && (scale.0.to_bits()!=divisor.to_bits() || scale.1.to_bits()!=divisor.to_bits());
        canvas.set_scale(scale.0 / divisor, scale.1 / divisor).map_err(runtime_error)?;
        canvas.set_clip_rect(old_clip.map(|rect| Rect::new(rect.x().saturating_mul(factor), rect.y().saturating_mul(factor), rect.width().saturating_mul(density), rect.height().saturating_mul(density))));
        let copied = crate::display::text_cache::copy(canvas,surface,Rect::new(x.saturating_mul(factor), y.saturating_mul(factor), surface.width(), surface.height()),linear).map_err(runtime_error);
        let restored = canvas.set_scale(scale.0, scale.1).map_err(runtime_error);
        canvas.set_clip_rect(old_clip);
        copied.and(restored)
    })
}

/// Actual GPU upload retention across independent gameplay raster scopes.
#[cfg(test)]
mod gpu_cache_tests;
#[cfg(test)]
mod clipping_tests;
/// Native output-density glyph regression, with in-memory SDL readback only.
#[cfg(test)]
mod resolution_tests;
/// Fractional final-composite glyph coverage with independent native pixel oracles.
#[cfg(test)]
mod fractional_tests;

/// Honors source word-wrapping at the control width, preserving paragraph breaks.
/// The native font supplies real glyph/kerning metrics; asset-free bitmap tests
/// use the same six-pixel fallback advance as the ordinary text renderer.
pub(super) fn draw_wrapped_text(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    text: &str,
    bounds: Rect,
    color: Color,
) -> Result<(), GameplayError> {
    if text.is_empty() || bounds.width() == 0_u32 {
        return Ok(());
    }
    if let Some(font) = font {
        let scale = canvas.scale();
        let (raster_font, density) = font.raster(scale.0.max(scale.1));
        let wrap = bounds.width().saturating_mul(density);
        return raster_memo::with_surface(raster_font, text, color, Some(wrap),
            || raster_font.render(text).blended_wrapped(color, wrap).map_err(|error| runtime_error(error.to_string())),
            |surface| copy_text_surface(canvas, surface, bounds.x(), bounds.y(), density));
    }
    let mut y = bounds.y();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            let width = u32::try_from(candidate.chars().count())
                .unwrap_or(u32::MAX)
                .saturating_mul(6_u32);
            if !line.is_empty() && width > bounds.width() {
                draw_text(canvas, None, &line, bounds.x(), y, color)?;
                y = y.saturating_add(8_i32);
                word.clone_into(&mut line);
            } else {
                line = candidate;
            }
        }
        draw_text(canvas, None, &line, bounds.x(), y, color)?;
        y = y.saturating_add(8_i32);
    }
    Ok(())
}

/// Centers a label in an LDL control using actual font metrics.
pub(super) fn draw_centered_text(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    text: &str,
    rect: Rect,
    color: Color,
    shadow: bool,
) -> Result<(), GameplayError> {
    let (width, height) = font
        .and_then(|font| font.size_of(text).ok())
        .unwrap_or_else(|| {
            (
                u32::try_from(text.len()).map_or(0_u32, |v| v.saturating_mul(6_u32)),
                7_u32,
            )
        });
    let x = rect.x().saturating_add(
        i32::try_from(rect.width().saturating_sub(width).div_euclid(2_u32)).map_or(0_i32, |v| v),
    );
    let y = rect.y().saturating_add(
        i32::try_from(rect.height().saturating_sub(height).div_euclid(2_u32)).map_or(0_i32, |v| v),
    );
    if shadow {
        draw_shadowed_text(canvas, font, text, x, y, color)
    } else {
        draw_text(canvas, font, text, x, y, color)
    }
}

/// Draws text with a tiny built-in ASCII bitmap font.
fn draw_bitmap_text(
    canvas: &mut Canvas<Window>,
    text: &str,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), GameplayError> {
    draw_bitmap_scaled(canvas,text,x,y,color,GLYPH_SCALE)
}

/// Same emergency glyph scanlines enlarged as world-caption pixels only.
fn draw_bitmap_scaled(canvas:&mut Canvas<Window>,text:&str,x:i32,y:i32,color:Color,glyph_scale:u32)->Result<(),GameplayError> {
    canvas.set_draw_color(color);
    let scale = i32::try_from(glyph_scale).map_or(1_i32, |value| value.max(1_i32));
    let mut cursor_x = x;
    for character in text.chars() {
        if character == ' ' {
            cursor_x = cursor_x.saturating_add((GLYPH_WIDTH + GLYPH_SPACING).saturating_mul(scale));
            continue;
        }
        let glyph = glyph_rows(character);
        for (row_index, row_bits) in glyph.iter().enumerate() {
            let row_y = y.saturating_add(
                i32::try_from(row_index).map_or(0_i32, |value| value.saturating_mul(scale)),
            );
            for column in 0_u8..5_u8 {
                let mask = 1_u8 << u32::from(4_u8.saturating_sub(column));
                if row_bits & mask == 0 {
                    continue;
                }
                let column_x = cursor_x.saturating_add(i32::from(column).saturating_mul(scale));
                canvas
                    .fill_rect(Rect::new(column_x, row_y, glyph_scale, glyph_scale))
                    .map_err(runtime_error)?;
            }
        }
        cursor_x = cursor_x.saturating_add((GLYPH_WIDTH + GLYPH_SPACING).saturating_mul(scale));
    }
    Ok(())
}

/* Released ctp2_source/ctp2_code/ui/interface/EditQueue.cpp::EditQueue wires
 * ItemsBox.AddButton to AddItem; installed english/uidata/layouts/editqueue.ldl
 * EditQueue.ItemsBox.AddButton uses str_ldl_EditQueueAppend from
 * english/gamedata/ldl_str.txt ("Add >"). aui_common/aui_bitmapfont.cpp's
 * DrawString renders caption characters, not replacement question marks.
 * These client-owned emergency 5x7 glyphs preserve the caption and existing
 * fallback advance/scale, not proprietary font artwork or retail typography.
 * Cover all printable ASCII across managers, including parentheses and arrows;
 * unknown Unicode gets an explicit missing-glyph box, never a false question.
 * Literal question marks in actual source text remain legitimate punctuation.
 */
/// Returns fallback glyph rows as five-bit scanlines.
#[expect(
    clippy::too_many_lines,
    reason = "A compact built-in ASCII bitmap avoids invisible gameplay text when SDL_ttf is unavailable."
)]
const fn glyph_rows(character: char) -> [u8; 7] {
    match character.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '-' | '–' | '—' => [0, 0, 0, 0b11111, 0, 0, 0],
        '+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        '.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        ':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        '/' => [
            0b00001, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b10000,
        ],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        ' ' => [0; 7],
        '>' | '→' | '»' => [16, 8, 4, 2, 4, 8, 16],
        '<' | '←' | '«' => [1, 2, 4, 8, 4, 2, 1],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '{' => [3, 4, 4, 8, 4, 4, 3],
        '}' => [24, 4, 4, 2, 4, 4, 24],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        ',' => [0, 0, 0, 0, 6, 4, 8],
        ';' => [0, 6, 6, 0, 6, 4, 8],
        '\'' | '’' | '‘' => [4, 4, 8, 0, 0, 0, 0],
        '"' | '“' | '”' => [10, 10, 20, 0, 0, 0, 0],
        '\\' => [16, 16, 8, 4, 2, 1, 1],
        '|' => [4; 7],
        '%' => [25, 25, 2, 4, 8, 19, 19],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '*' => [0, 21, 14, 31, 14, 21, 0],
        '#' => [10, 31, 10, 10, 10, 31, 10],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        '^' | '↑' => [4, 10, 17, 0, 0, 0, 0],
        '`' => [8, 4, 2, 0, 0, 0, 0],
        '~' => [0, 0, 8, 21, 2, 0, 0],
        '…' => [0, 0, 0, 0, 0, 0, 21],
        '↓' => [0, 0, 0, 0, 17, 10, 4],
        '?' => [0b11111, 0b10001, 0b00010, 0b00100, 0b00100, 0, 0b00100],
        _ => [31, 17, 17, 17, 17, 17, 31],
    }
}

#[cfg(test)]
mod tests {
    use super::glyph_rows;

    #[test]
    fn fallback_punctuation_never_substitutes_question_marks() {
        for character in ' '..='~' {
            if character != '?' {
                assert_ne!(glyph_rows(character), glyph_rows('?'), "ASCII {character:?} needs its own glyph");
            }
        }
        assert_ne!(glyph_rows('界'), glyph_rows('?'), "unsupported Unicode must not masquerade as a question mark");
        assert_eq!(glyph_rows('>'), [16, 8, 4, 2, 4, 8, 16], "retail Add > must retain its right-facing chevron");
    }

    #[test]
    fn fallback_glyphs_cover_dropdown_labels() {
        for character in "Empire Cities Units Diplomacy Stats Options Save Load Quit".chars() {
            if character == ' ' {
                continue;
            }
            assert!(
                glyph_rows(character).iter().any(|row| *row != 0),
                "fallback glyph should contain visible pixels for {character}"
            );
        }
    }
}
