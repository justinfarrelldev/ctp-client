//! Independent installed-source transport slot/tick oracles, no captures on disk.
use super::loaded_fixture;
use crate::gameplay::{
    runtime::{Camera, render, test_support::with_canvas, textures::GameplayTextures},
    ui_model::transport::{self, Action},
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::Canvas,
    video::Window,
};
use std::path::Path;

/// Source32x24 switches shade the background+Icon AFTER compositing. Missing
/// pattern is not permission to omit their original two-pixel OFF/ON bevel.
#[test]
fn cargo_slots_match_original_background_icon_switch_and_health_at_native_densities() {
    let mut harness = loaded_fixture();
    assert!(
        transport::apply(&harness.state, &mut harness.ui, Action::Inspect),
        "source inspection"
    );
    for density in [1_u32, 2_u32] {
        let result = with_canvas((800_u32 * density, 600_u32 * density), |canvas| {
            let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
            canvas.set_scale(
                f32::from(u16::try_from(density).map_err(|error| error.to_string())?),
                f32::from(u16::try_from(density).map_err(|error| error.to_string())?),
            )?;
            let creator = canvas.texture_creator();
            let mut textures = GameplayTextures::load(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
                &creator,
                true,
            )
            .map_err(|error| error.to_string())?;
            for selected in [false, true] {
                if selected
                    && !transport::apply(
                        &harness.state,
                        &mut harness.ui,
                        Action::Toggle("cargo".to_owned()),
                    )
                {
                    return Err("source cargo toggle unavailable".to_owned());
                }
                render::draw_frame(
                    canvas,
                    &mut textures,
                    &harness.state,
                    &harness.ui,
                    &Camera::centered_on_selected(&harness.state),
                    &harness.movement,
                    None,
                )
                .map_err(|error| error.to_string())?;
                // Capture BOTH real slots before the independent oracle paints
                // over the canvas; otherwise the second "actual" is our reference.
                let mut captured = Vec::new();
                for (x, occupied) in [(467_i32, true), (502_i32, false)] {
                    let bounds = physical(x, 494_i32, 32_u32, 24_u32, density)?;
                    captured.push((
                        x,
                        occupied,
                        canvas.read_pixels(Some(bounds), PixelFormatEnum::RGBA32)?,
                    ));
                }
                for (x, occupied, actual) in captured {
                    let expected =
                        expected_slot(canvas, &mut textures, x, occupied, selected, density)?;
                    if actual != expected {
                        let first = actual
                            .chunks_exact(4_usize)
                            .zip(expected.chunks_exact(4_usize))
                            .enumerate()
                            .find(|entry| entry.1.0 != entry.1.1);
                        return Err(format!(
                            "source32x24 backdrop/Icon/after-image565 bevel/28x1 HP mismatch x{x},selected{selected},density{density}, first{first:?}"
                        ));
                    }
                }
            }
            Ok(())
        });
        assert!(
            result.is_ok(),
            "native source cargo slot pixels: {result:?}"
        );
        // Restore local choice for the next independent renderer/density.
        if harness
            .ui
            .management
            .panel_widgets(&harness.state, &harness.ui)
            .iter()
            .any(|widget| {
                widget.id == "UnitSelectionDisplay.TransportSelect.Cargo0" && widget.selected
            })
        {
            assert!(
                transport::apply(
                    &harness.state,
                    &mut harness.ui,
                    Action::Toggle("cargo".to_owned())
                ),
                "reset local toggle"
            );
        }
    }
}

/// Source `k_MAX_CP_CARGO=5` divides width-4 even for capacity2; exact four rows,
/// occupied green/empty black, not a different unit herald or hidden count.
#[test]
fn original_single_portrait_has_received_green_and_empty_black_capacity_ticks() {
    let harness = loaded_fixture();
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
            &creator,
            true,
        )
        .map_err(|error| error.to_string())?;
        render::draw_frame(
            canvas,
            &mut textures,
            &harness.state,
            &harness.ui,
            &Camera::centered_on_selected(&harness.state),
            &harness.movement,
            None,
        )
        .map_err(|error| error.to_string())?;
        for (x, color) in [
            (408_i32, [0_u8, 255_u8, 0_u8]),
            (426_i32, [0_u8, 0_u8, 0_u8]),
        ] {
            let pixels = canvas.read_pixels(
                Some(Rect::new(x, 560_i32, 16_u32, 4_u32)),
                PixelFormatEnum::RGBA32,
            )?;
            if !pixels
                .chunks_exact(4_usize)
                .all(|pixel| pixel[..3_usize] == color)
            {
                return Err("source five-way spacing/received capacity ticks differ".to_owned());
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "source cargo tick pixels: {result:?}");
}
/// Independent full source surface, not the renderer's descriptors/cache recipe.
fn expected_slot(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    x: i32,
    occupied: bool,
    selected: bool,
    density: u32,
) -> Result<Vec<u8>, String> {
    canvas.set_draw_color(Color::BLACK);
    canvas.clear();
    let background = textures
        .dynamic_ui("upfg53.rim")
        .map_err(|error| error.to_string())?
        .ok_or("original cargo background")?;
    // AUI copies the intrinsic image, never stretches to the117px body.
    let size = background.query();
    if size.width < 146_u32 || size.height < 57_u32 {
        return Err("original cargo backdrop does not cover source slots".to_owned());
    }
    canvas.copy(
        background,
        None,
        Rect::new(388_i32, 461_i32, size.width, size.height),
    )?;
    if occupied {
        let icon = textures
            .dynamic_ui("upup003a.rim")
            .map_err(|error| error.to_string())?
            .ok_or("original Warrior IconRecord.Icon")?;
        if (icon.query().width, icon.query().height) != (32_u32, 24_u32) {
            return Err("source medium icon dimensions changed".to_owned());
        }
        canvas.copy(icon, None, Rect::new(x, 494_i32, 32_u32, 24_u32))?;
    }
    let bounds = physical(x, 494_i32, 32_u32, 24_u32, density)?;
    let mut expected = canvas.read_pixels(Some(bounds), PixelFormatEnum::RGBA32)?;
    source_bevel(&mut expected, density, occupied && selected)?;
    for column in 2_u32..30_u32 {
        paint(
            &mut expected,
            density,
            column,
            22_u32,
            if occupied {
                [0_u8, 255_u8, 0_u8, 255_u8]
            } else {
                [0_u8, 0_u8, 0_u8, 255_u8]
            },
        )?;
    }
    Ok(expected)
}
/// Known fixed32px source rows; bounded fixture math retains checked slice access.
fn pixel_index(x: u32, y: u32, density: u32) -> Result<usize, String> {
    usize::try_from(
        y.saturating_mul(32_u32)
            .saturating_mul(density)
            .saturating_add(x)
            .saturating_mul(4_u32),
    )
    .map_err(|error| error.to_string())
}
/// Physical capture rectangle derives only from released LDL 32x24 source controls.
fn physical(x: i32, y: i32, width: u32, height: u32, density: u32) -> Result<Rect, String> {
    let scale = i32::try_from(density).map_err(|error| error.to_string())?;
    Ok(Rect::new(
        x.saturating_mul(scale),
        y.saturating_mul(scale),
        width.saturating_mul(density),
        height.saturating_mul(density),
    ))
}
/// Independent `primitives_BevelRect16` edge traversal; source565 half white/black.
fn source_bevel(pixels: &mut [u8], density: u32, pressed: bool) -> Result<(), String> {
    for inset in 0_u32..2_u32 {
        let right = 31_u32.saturating_sub(inset);
        let bottom = 23_u32.saturating_sub(inset);
        for offset in 0_u32..31_u32.saturating_sub(2_u32.saturating_mul(inset)) {
            shade(
                pixels,
                density,
                inset.saturating_add(offset),
                inset,
                !pressed,
            )?;
            shade(
                pixels,
                density,
                right.saturating_sub(offset),
                bottom,
                pressed,
            )?;
        }
        for offset in 0_u32..23_u32.saturating_sub(2_u32.saturating_mul(inset)) {
            shade(
                pixels,
                density,
                inset,
                inset.saturating_add(1_u32).saturating_add(offset),
                !pressed,
            )?;
            shade(
                pixels,
                density,
                right,
                inset.saturating_add(offset),
                pressed,
            )?;
        }
    }
    Ok(())
}
/// Shade every repeated native pixel independently; no production bevel helper.
fn shade(pixels: &mut [u8], density: u32, x: u32, y: u32, light: bool) -> Result<(), String> {
    let offset = pixel_index(
        x.saturating_mul(density),
        y.saturating_mul(density),
        density,
    )?;
    let source = pixels
        .get(offset..offset.saturating_add(4_usize))
        .ok_or("oracle source pixel")?;
    let mut color = [
        source[0_usize],
        source[1_usize],
        source[2_usize],
        source[3_usize],
    ];
    for (channel, bits, maximum) in [
        (0_usize, 3_u8, 31_u8),
        (1_usize, 2_u8, 63_u8),
        (2_usize, 3_u8, 31_u8),
    ] {
        let quantized = (color[channel] >> bits)
            .saturating_add(if light { maximum } else { 0_u8 })
            .div_euclid(2_u8);
        color[channel] =
            (quantized << bits) | (quantized >> 8_u8.saturating_sub(2_u8.saturating_mul(bits)));
    }
    paint(pixels, density, x, y, color)
}
/// Expand one known source pixel to exact native density, never approximate clips.
fn paint(
    pixels: &mut [u8],
    density: u32,
    x: u32,
    y: u32,
    color: [u8; 4_usize],
) -> Result<(), String> {
    for dy in 0_u32..density {
        for dx in 0_u32..density {
            let offset = pixel_index(
                x.saturating_mul(density).saturating_add(dx),
                y.saturating_mul(density).saturating_add(dy),
                density,
            )?;
            pixels
                .get_mut(offset..offset.saturating_add(4_usize))
                .ok_or("oracle output pixel")?
                .copy_from_slice(&color);
        }
    }
    Ok(())
}
