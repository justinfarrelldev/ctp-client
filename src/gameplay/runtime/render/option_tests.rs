//! In-memory SDL option-art regressions at independently specified source pixels.

use super::management::draw_management;
use crate::gameplay::assets::{PICTURE_ARCHIVE, layout::LayoutBook, rim::load_rim_rgba_entry};
use crate::gameplay::model::GameState;
use crate::gameplay::runtime::{test_support::with_canvas, textures::GameplayTextures};
use crate::gameplay::server::ServerProjection;
use crate::gameplay::ui_model::{
    InGameUiModel,
    management::{ManagementUi, ManagerKind},
};
use sdl2::pixels::{Color, PixelFormatEnum};
use std::path::Path;

/// Compare every opaque pixel in the original24px switch icon at independently
/// specified coordinates. Return mismatch instead of poisoning the SDL mutex.
fn original_switch_pixels(after:&[u8],root:&Path,origin:(usize,usize),selected:bool,label:&str)->Result<(),String> {
    let entry=if selected {"upbt11u1.rim"}else{"upbt11u0.rim"};
    let art=load_rim_rgba_entry(root,PICTURE_ARCHIVE,entry,Some((248_u8,0_u8,248_u8))).map_err(|error|error.to_string())?;
    let mut compared=0_usize;
    for y in 0_usize..usize::try_from(art.height).map_err(|error|error.to_string())? {
        for x in 0_usize..24_usize.min(usize::try_from(art.width).map_err(|error|error.to_string())?) {
            let source=y.saturating_mul(art.pitch).saturating_add(x.saturating_mul(4_usize));
            if art.data.get(source.saturating_add(3_usize))==Some(&255_u8) {
                compared=compared.saturating_add(1_usize);
                let destination=origin.1.saturating_add(y).saturating_mul(800_usize).saturating_add(origin.0.saturating_add(x)).saturating_mul(4_usize);
                if after.get(destination..destination.saturating_add(3_usize))!=art.data.get(source..source.saturating_add(3_usize)) {return Err(format!("{label} actual source switch pixel{x},{y}"));}
            }
        }
    }
    if compared==0_usize {return Err("source switch fixture has no opaque pixels".to_owned());}
    Ok(())
}

#[test]
fn in_game_music_source_popups_preserve_geometry_art_and_every_outside_pixel() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
        let mut ui = InGameUiModel { management: ManagementUi::new(LayoutBook::load(&root).map_err(|error| error.to_string())?).map_err(|error| error.to_string())?, ..InGameUiModel::default() };
        for (kind, left, top, width, height) in [(ManagerKind::Music, 270_usize, 170_usize, 260_usize, 260_usize), (ManagerKind::MusicTrack, 282_usize, 203_usize, 235_usize, 194_usize)] {
            ui.management.open(kind, &state, None);
            canvas.set_draw_color(Color::RGB(12_u8, 23_u8, 34_u8)); canvas.clear();
            let before = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            draw_management(canvas, &mut textures, &state, &ui, None).map_err(|error| error.to_string())?;
            let after = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            for y in 0_usize..600_usize { for x in 0_usize..800_usize {
                let index = y.saturating_mul(800_usize).saturating_add(x).saturating_mul(4_usize);
                if !(left..left.saturating_add(width)).contains(&x) || !(top..top.saturating_add(height)).contains(&y) {
                    assert_eq!(&after[index..index.saturating_add(4_usize)], &before[index..index.saturating_add(4_usize)], "{kind:?} spills outside source popup at {x},{y}");
                }
            }}
            let corner = load_rim_rgba_entry(&root, PICTURE_ARCHIVE, "uptg03a.rim", None).map_err(|error| error.to_string())?;
            let dest = top.saturating_add(2_usize).saturating_mul(800_usize).saturating_add(left.saturating_add(2_usize)).saturating_mul(4_usize);
            let source = 2_usize.saturating_mul(corner.pitch).saturating_add(8_usize);
            assert_eq!(&after[dest..dest.saturating_add(3_usize)], &corner.data[source..source.saturating_add(3_usize)], "actual original gold corner art");
        }
        Ok(())
    });
    assert!(result.is_ok(), "original music popup art/clip: {result:?}");
}

#[test]
fn display_mode_native_checks_use_original_art_and_stay_inside_extended_popup() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
        let mut ui = InGameUiModel { management: ManagementUi::new(LayoutBook::load(&root).map_err(|error| error.to_string())?).map_err(|error| error.to_string())?, ..InGameUiModel::default() };
        ui.management.open(ManagerKind::Graphics, &state, None);
        for accelerated in [false,true] {
            if ui.management.camera_acceleration.enabled()!=accelerated {
                let toggle=ui.management.activate("Accelerated Camera",&state).ok_or("camera toggle")?;
                assert!(ui.management.apply_local(toggle),"local camera choice");
            }
            for name in ["Fullscreen", "Borderless", "Windowed"] {
                let intent=ui.management.activate(name,&state).ok_or("missing semantic mode")?;
                assert!(ui.management.apply_local(intent),"local selection");
                canvas.set_draw_color(Color::RGB(12_u8,23_u8,34_u8));canvas.clear();
                let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                draw_management(canvas,&mut textures,&state,&ui,None).map_err(|error|error.to_string())?;
                let after=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                // Independent extension placement:680x550 centered at60,25.
                // Existing source rows + scale60/FPS30/camera30; mode row445,
                // camera395. Original graphics.ldl::GRAPHICS_CHECKBOX pixels,
                // never coordinates/selection manufactured from descriptors.
                for (choice,left) in [("Fullscreen",90_usize),("Borderless",300_usize),("Windowed",510_usize)] {
                    original_switch_pixels(&after,&root,(left,470_usize),name==choice,choice)?;
                }
                original_switch_pixels(&after,&root,(90_usize,420_usize),accelerated,"Accelerated Camera")?;
                for y in 0_usize..600_usize {for x in 0_usize..800_usize {
                    if !(60_usize..740_usize).contains(&x)||!(25_usize..575_usize).contains(&y) {
                        let index=y.saturating_mul(800_usize).saturating_add(x).saturating_mul(4_usize);
                        assert_eq!(&after[index..index.saturating_add(4_usize)],&before[index..index.saturating_add(4_usize)],"popup spills at{x},{y}");
                    }
                }}
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "native display-mode art/isolation: {result:?}");
}

#[test]
fn native_option_thumbs_and_tick_pairs_match_source_and_do_not_erase_popup_corners() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let mut textures =
            GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
        let mut ui = InGameUiModel {
            management: ManagementUi::new(
                LayoutBook::load(&root).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?,
            ..InGameUiModel::default()
        };
        for (kind, positions) in [
            (
                ManagerKind::Sound,
                vec![
                    (396_usize, 230_usize),
                    (396_usize, 290_usize),
                    (396_usize, 350_usize),
                ],
            ),
            (
                ManagerKind::Graphics,
                // UI scale adds60px above source rows; FPS/camera add30px each
                // below them. The550px root centers at25, shifting retained
                // source rows15px up from the preceding520px variant.
                vec![(412_usize, 130_usize), (541_usize, 170_usize)],
            ),
        ] {
            ui.management.open(kind, &state, None);
            canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
            canvas.clear();
            draw_management(canvas, &mut textures, &state, &ui, None)
                .map_err(|error| error.to_string())?;
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            let thumb = load_rim_rgba_entry(
                &root,
                PICTURE_ARCHIVE,
                "upba2513.rim",
                Some((248_u8, 0_u8, 248_u8)),
            )
            .map_err(|error| error.to_string())?;
            for (left, top) in positions {
                for y in 0_usize..40_usize {
                    for x in 0_usize..9_usize {
                        let source = y
                            .saturating_mul(thumb.pitch)
                            .saturating_add(x.saturating_mul(4_usize));
                        let dest = top
                            .saturating_add(y)
                            .saturating_mul(800_usize)
                            .saturating_add(left.saturating_add(x))
                            .saturating_mul(4_usize);
                        if thumb.data[source.saturating_add(3_usize)] == 255_u8
                            && pixels[dest..dest.saturating_add(3_usize)]
                                != thumb.data[source..source.saturating_add(3_usize)]
                        {
                            return Err(format!("{kind:?}: source thumb at {left},{top}+{x},{y}"));
                        }
                    }
                }
            }
            if kind == ManagerKind::Sound {
                let corner = load_rim_rgba_entry(&root, PICTURE_ARCHIVE, "uptg03a.rim", None)
                    .map_err(|error| error.to_string())?;
                let dest = 172_usize
                    .saturating_mul(800_usize)
                    .saturating_add(227_usize)
                    .saturating_mul(4_usize);
                let source = 2_usize.saturating_mul(corner.pitch).saturating_add(8_usize);
                if pixels[dest..dest.saturating_add(3_usize)]
                    != corner.data[source..source.saturating_add(3_usize)]
                {
                    return Err("obsolete Background erased Sound's gold corner".to_owned());
                }
                // Source tick at x = 4, y = 6; its raised/lowered halves must
                // differ from untouched pattern above and below the groove.
                let pixel = |x: usize, y: usize| {
                    let start = y
                        .saturating_mul(800_usize)
                        .saturating_add(x)
                        .saturating_mul(4_usize);
                    &pixels[start..start.saturating_add(3_usize)]
                };
                if pixel(324_usize, 236_usize) == pixel(325_usize, 238_usize)
                    || pixel(324_usize, 258_usize) == pixel(325_usize, 260_usize)
                {
                    return Err("C3Slider is missing its paired beveled ticks".to_owned());
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "source option artwork: {result:?}");
}
