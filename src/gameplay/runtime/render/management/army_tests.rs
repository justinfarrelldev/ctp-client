//! Independent released-source army slot pixel oracle, no files/services.
use crate::gameplay::{
    runtime::{test_support::with_canvas, textures::GameplayTextures},
    ui_model::{InGameUiModel, management::army_tests::fixture},
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use std::path::Path;

/// Slot position/centering/bevel comes directly from armymanager.ldl and
/// `ctp2_Switch::DrawThis`, not descriptors that could repeat the same geometry bug.
#[test]
fn native_army_icons_empty_switches_and_health_match_source_pixels() {
    let (management, state) = fixture();
    for density in [1_u32, 2_u32] {
        let result = with_canvas(
            (
                800_u32.saturating_mul(density),
                600_u32.saturating_mul(density),
            ),
            |canvas| {
                let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
                let factor = f32::from(u16::try_from(density).map_err(|error| error.to_string())?);
                canvas.set_scale(factor, factor)?;
                let creator = canvas.texture_creator();
                let mut textures = GameplayTextures::load(
                    &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
                    &creator,
                    true,
                )
                .map_err(|error| error.to_string())?;
                let mut ui = InGameUiModel {
                    management: management.clone(),
                    ..InGameUiModel::default()
                };
                for selected in [false, true] {
                    if selected {
                        select_slots(&mut ui, &state)?;
                    }
                    canvas.set_draw_color(Color::BLACK);
                    canvas.clear();
                    super::draw_management(canvas, &mut textures, &state, &ui, None)
                        .map_err(|error| error.to_string())?;
                    army_row_icon(canvas, &mut textures, density)?;
                    for (x, filled, color) in [
                        (333_i32, 8_u32, Color::RED),
                        (371_i32, 16_u32, Color::YELLOW),
                        (559_i32, 24_u32, Color::GREEN),
                        (409_i32, 0_u32, Color::BLACK),
                    ] {
                        let physical = Rect::new(
                            x.saturating_mul(
                                i32::try_from(density).map_err(|error| error.to_string())?,
                            ),
                            119_i32.saturating_mul(
                                i32::try_from(density).map_err(|error| error.to_string())?,
                            ),
                            36_u32.saturating_mul(density),
                            28_u32.saturating_mul(density),
                        );
                        let actual = canvas.read_pixels(Some(physical), PixelFormatEnum::RGBA32)?;
                        let occupied = filled > 0_u32;
                        let pattern = textures
                            .beveled_pattern(
                                "uptg20e.tga",
                                (36_u32, 28_u32),
                                (2_u32, occupied && selected),
                            )
                            .map_err(|error| error.to_string())?
                            .ok_or("original beveled parchment")?;
                        canvas.copy(pattern, None, Rect::new(x, 119_i32, 36_u32, 28_u32))?;
                        if occupied {
                            let icon = textures
                                .dynamic_ui("upup003a.rim")
                                .map_err(|error| error.to_string())?
                                .ok_or("original Warrior IconRecord.Icon")?;
                            if (icon.query().width, icon.query().height) != (32_u32, 24_u32) {
                                return Err("source Warrior icon dimensions changed".to_owned());
                            }
                            canvas.copy(
                                icon,
                                None,
                                Rect::new(x.saturating_add(2_i32), 121_i32, 32_u32, 24_u32),
                            )?;
                            canvas.set_draw_color(color);
                            canvas.fill_rect(Rect::new(
                                x.saturating_add(2_i32),
                                144_i32,
                                filled,
                                2_u32,
                            ))?;
                        }
                        let expected =
                            canvas.read_pixels(Some(physical), PixelFormatEnum::RGBA32)?;
                        if actual != expected {
                            return Err(format!(
                                "source slot x{x} selected{selected} density{density} differs from independently centered Icon/bevel/health"
                            ));
                        }
                    }
                }
                Ok(())
            },
        );
        assert!(
            result.is_ok(),
            "original army source pixel oracle: {result:?}"
        );
    }
}

/// Select original switches through their actual semantic controls, not coordinates.
fn select_slots(
    ui: &mut InGameUiModel,
    state: &crate::gameplay::model::GameState,
) -> Result<(), String> {
    for id in ["InArmyBox.Unit0", "InArmyBox.Unit1", "OutOfArmyBox.Unit0"] {
        let intent = ui
            .management
            .activate_id(id, state)
            .ok_or("source switch")?;
        if !ui.management.apply_local(intent) {
            return Err("source toggle failed".to_owned());
        }
    }
    Ok(())
}

/// Source `ArmyManagerItem.box.icon` sits at list(23,50)+box(12,0)+icon(10,2)
/// relative to root(211,67). Compare every actual opaque paper-icon pixel.
fn army_row_icon(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    textures: &mut GameplayTextures<'_>,
    density: u32,
) -> Result<(), String> {
    let scale = i32::try_from(density).map_err(|error| error.to_string())?;
    let physical = Rect::new(
        256_i32.saturating_mul(scale),
        119_i32.saturating_mul(scale),
        16_u32.saturating_mul(density),
        16_u32.saturating_mul(density),
    );
    let actual = canvas.read_pixels(Some(physical), PixelFormatEnum::RGBA32)?;
    canvas.set_draw_color(Color::RGB(255_u8, 0_u8, 255_u8));
    canvas.fill_rect(Rect::new(256_i32, 119_i32, 16_u32, 16_u32))?;
    let icon = textures
        .dynamic_ui("upic21.rim")
        .map_err(|error| error.to_string())?
        .ok_or("original runtime army icon")?;
    let previous = canvas.clip_rect();
    canvas.set_clip_rect(Rect::new(256_i32, 119_i32, 16_u32, 16_u32));
    let copied = canvas.copy(
        icon,
        None,
        Rect::new(256_i32, 119_i32, icon.query().width, icon.query().height),
    );
    canvas.set_clip_rect(previous);
    copied?;
    let expected = canvas.read_pixels(Some(physical), PixelFormatEnum::RGBA32)?;
    let mut ink = 0_usize;
    for (observed_pixel, source_pixel) in actual
        .chunks_exact(4_usize)
        .zip(expected.chunks_exact(4_usize))
    {
        if source_pixel[..3_usize] != [255_u8, 0_u8, 255_u8] {
            ink = ink.saturating_add(1_usize);
            if observed_pixel != source_pixel {
                return Err("original upic21 army-list icon is absent/displaced".to_owned());
            }
        }
    }
    if ink == 0_usize {
        return Err("army icon reference has no opaque pixels".to_owned());
    }
    Ok(())
}
