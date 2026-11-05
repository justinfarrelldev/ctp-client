//! Fileless native text work/clip boundaries; no installed fonts or live windows.
use super::{copy_text_surface, draw_unless_clipped, measure_text_bounds, native_text_clip, positive_text_bounds};
use crate::gameplay::runtime::test_support::with_canvas;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::surface::Surface;

/// Only proven fully clipped ink can skip native raster/texture creation.
#[test]
fn native_text_work_is_skipped_only_for_known_fully_clipped_bounds() {
    let clip = Rect::new(10, 10, 20, 20);
    for (bounds, draws) in [
        (Some(Rect::new(0, 10, 10, 4)), 0_usize),
        (Some(Rect::new(30, 10, 10, 4)), 0),
        (Some(Rect::new(10, 0, 4, 10)), 0),
        (Some(Rect::new(10, 30, 4, 10)), 0),
        (Some(Rect::new(-10, -10, 4, 4)), 0),
        (Some(Rect::new(9, 10, 2, 4)), 1),
        (Some(Rect::new(29, 10, 2, 4)), 1),
        (Some(Rect::new(10, 9, 4, 2)), 1),
        (Some(Rect::new(10, 29, 4, 2)), 1),
        (Some(clip), 1),
        (None, 1),
    ] {
        let mut work = 0_usize;
        draw_unless_clipped(Some(clip), bounds, || { work = work.saturating_add(1); Ok(()) }).expect("injected native work");
        assert_eq!(work, draws, "bounds {bounds:?}: skip only complete proven clipping");
    }
    let mut work = 0_usize;
    draw_unless_clipped(None, Some(Rect::new(-100, -100, 5, 5)), || { work = work.saturating_add(1); Ok(()) }).expect("no clip retains work");
    assert_eq!(work, 1, "without an explicit comparable clip there is no omission proof");
    let error = draw_unless_clipped(Some(clip), None, || Err(crate::gameplay::runtime_error("native work failed".to_owned())));
    assert!(error.is_err(), "unknown metrics preserve ordinary raster errors rather than swallowing them");
}

/// Visible anchors already prove potential overlap, so do not double-measure labels.
#[test]
fn native_text_visible_anchors_do_not_add_a_second_font_measurement() {
    let clip = Rect::new(10, 10, 20, 20);
    let cases: [(Option<Rect>, i32, i32, usize); 5] = [(Some(clip), 10, 10, 0), (Some(clip), 29, 29, 0), (Some(clip), 9, 10, 1), (Some(clip), 30, 10, 1), (None, 0, 0, 0)];
    for (active_clip, x, y, expected_work) in cases {
        let mut work = 0_usize;
        let measured = measure_text_bounds(active_clip, x, y, || { work = work.saturating_add(1); Some((8, 8)) });
        assert_eq!(work, expected_work, "metrics only when anchor {x}/{y} could be clipped");
        assert_eq!(measured.is_some(), expected_work == 1, "unknown/obviously overlapping bounds retain ordinary rendering");
    }
}

/// SDL Rect coerces zero extents to one pixel; that must not hide raster errors.
#[test]
fn native_text_unknown_or_zero_metrics_keep_the_ordinary_path() {
    assert!(positive_text_bounds(0, 0, (0, 10)).is_none(), "zero width is unknown, not a clipped pixel");
    assert!(positive_text_bounds(0, 0, (10, 0)).is_none(), "zero height retains original handling");
    assert_eq!(positive_text_bounds(-10, 11, (12, 13)), Some(Rect::new(-10, 11, 12, 13)), "exact native metrics retain origin and extent");
}

/// Exact surface copies retain every visible pixel, including clip-edge overlap.
#[test]
fn clipped_native_surface_matches_original_copy_pixels_and_preserves_clip() {
    let result = with_canvas((48, 48), |canvas| {
        let mut surface = Surface::new(8, 8, PixelFormatEnum::RGBA32)?;
        surface.fill_rect(None, Color::RGBA(31, 157, 211, 173))?;
        let origins: [(i32, i32); 8] = [(0, 10), (30, 10), (9, 10), (29, 10), (10, 9), (10, 29), (12, 12), (-10, -10)];
        for (scale_x, scale_y) in [(1.0_f32, 1.0_f32), (0.5_f32, 0.5_f32), (2.0_f32, 1.0_f32)] {
            canvas.set_scale(scale_x, scale_y)?;
            for origin in origins {
                let clip = Rect::new(10, 10, 20, 20);
                canvas.set_clip_rect(None);
                canvas.set_draw_color(Color::RGB(0, 0, 0));
                canvas.clear();
                canvas.set_clip_rect(clip);
                copy_text_surface(canvas, &surface, origin.0, origin.1, 1_u32).map_err(|error| error.to_string())?;
                assert_eq!(canvas.clip_rect(), Some(clip), "optimization never changes caller clip");
                let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                canvas.set_clip_rect(None);
                canvas.clear();
                canvas.set_clip_rect(clip);
                let creator = canvas.texture_creator();
                let texture = creator.create_texture_from_surface(&surface).map_err(|error| error.to_string())?;
                canvas.copy(&texture, None, Rect::new(origin.0, origin.1, surface.width(), surface.height()))?;
                let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                assert_eq!(actual, expected, "exact native-surface output at {origin:?} and scale {scale_x}/{scale_y}");
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "memory native-text clip/scale pixels: {result:?}");
}

/// Scale and absent-clip uncertainty cannot silently suppress current native ink.
#[test]
fn native_text_clip_proof_requires_explicit_clip_and_unit_scale() {
    let result = with_canvas((48, 48), |canvas| {
        assert_eq!(native_text_clip(canvas), None, "no clip means normal work");
        let clip = Rect::new(10, 10, 20, 20);
        canvas.set_clip_rect(clip);
        assert_eq!(native_text_clip(canvas), Some(clip), "unit-scale native bounds are comparable");
        canvas.set_scale(0.5_f32, 1.0_f32)?;
        assert_eq!(native_text_clip(canvas), None, "fractional scaling retains ordinary work");
        canvas.set_scale(1.0_f32, 2.0_f32)?;
        assert_eq!(native_text_clip(canvas), None, "nonuniform scaling retains ordinary work");
        Ok(())
    });
    assert!(result.is_ok(), "memory native-text clip proof: {result:?}");
}

