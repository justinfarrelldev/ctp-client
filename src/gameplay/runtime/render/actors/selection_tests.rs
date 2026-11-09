//! Original reticle mask/position and fog-safe exclusive city rendering, in memory.
use super::{draw_city_selection, draw_selection};
use crate::gameplay::{
    model::{CityId, GameState, PlayerId},
    runtime::{Camera, test_support::with_canvas, textures::GameplayTextures},
    server::ServerProjection,
};
use sdl2::{
    image::LoadSurface,
    pixels::{Color, PixelFormatEnum},
    surface::Surface,
};
use serde_json::json;
use std::path::Path;

/// Independent retail mask positions, not the production geometry helper.
fn assert_masks(root: &Path, actual: &[u8], color: Color) -> Result<(), String> {
    // DrawSelectionBrackets center(47,156), inflate25; source corners are20x20.
    let mut count = 0_usize;
    for (index, left, top) in [
        (8_u16, 22_usize, 131_usize),
        (9_u16, 52_usize, 131_usize),
        (10_u16, 52_usize, 161_usize),
        (11_u16, 22_usize, 161_usize),
    ] {
        let image = Surface::from_file(
            root.join("ctp2_data/default/graphics/pictures")
                .join(format!("UPC{index:03}.TGA")),
        )?
        .convert_format(PixelFormatEnum::RGBA32)?;
        let bytes = image
            .without_lock()
            .ok_or_else(|| "source TGA requires locking".to_owned())?;
        let pitch = usize::try_from(image.pitch()).map_err(|error| error.to_string())?;
        for (source_index, pixel) in bytes.chunks_exact(4_usize).enumerate() {
            let x = source_index
                .saturating_mul(4_usize)
                .rem_euclid(pitch)
                .div_euclid(4_usize);
            let y = source_index.saturating_mul(4_usize).div_euclid(pitch);
            if pixel[0_usize] == 0_u8 && pixel[1_usize] >= 248_u8 && pixel[2_usize] >= 248_u8 {
                let offset = top
                    .saturating_add(y)
                    .saturating_mul(800_usize)
                    .saturating_add(left)
                    .saturating_add(x)
                    .saturating_mul(4_usize);
                if actual[offset..offset.saturating_add(3_usize)] != [color.r, color.g, color.b] {
                    return Err(format!(
                        "source bracket{index} mask miscolored/misplaced at {x},{y}"
                    ));
                }
                count = count.saturating_add(1_usize);
            }
        }
    }
    if count != 436_usize {
        return Err("all four original cyan masks must be used".to_owned());
    }
    for (index, pixel) in actual.chunks_exact(4_usize).enumerate() {
        let x = index.rem_euclid(800_usize);
        let y = index.div_euclid(800_usize);
        if (!(22_usize..72_usize).contains(&x) || !(131_usize..181_usize).contains(&y))
            && pixel[..3_usize] != [17_u8, 19_u8, 23_u8]
        {
            return Err("reticle painted outside source bounds".to_owned());
        }
    }
    Ok(())
}

/// The complete source reticle scales with world zoom, not only its center anchor.
#[test]
fn map_selection_masks_scale_uniformly_at_all_existing_zoom_levels() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let mut camera=Camera::for_test_identity();let position=(100_i32,100_i32);let color=Color::RGB(0_u8,255_u8,0_u8);
        canvas.set_draw_color(Color::RGB(17_u8,19_u8,23_u8));canvas.clear();draw_selection(canvas,&mut textures,&camera,position,color).map_err(|error|error.to_string())?;
        let reference=canvas.read_pixels(Some(sdl2::rect::Rect::new(122_i32,111_i32,50_u32,50_u32)),PixelFormatEnum::RGBA32)?;
        for zoom in [2_u32,3_u32] {
            camera.zoom_in();canvas.set_draw_color(Color::RGB(17_u8,19_u8,23_u8));canvas.clear();
            draw_selection(canvas,&mut textures,&camera,position,color).map_err(|error|error.to_string())?;
            let scale=i32::try_from(zoom).map_err(|error|error.to_string())?;
            let actual=canvas.read_pixels(Some(sdl2::rect::Rect::new(100_i32.saturating_add(22_i32.saturating_mul(scale)),100_i32.saturating_add(11_i32.saturating_mul(scale)),50_u32.saturating_mul(zoom),50_u32.saturating_mul(zoom))),PixelFormatEnum::RGBA32)?;
            let factor=usize::try_from(zoom).map_err(|error|error.to_string())?;
            for (index,pixel) in actual.chunks_exact(4_usize).enumerate() {
                let source=index.div_euclid(50_usize.saturating_mul(factor)).div_euclid(factor).saturating_mul(50_usize).saturating_add(index.rem_euclid(50_usize.saturating_mul(factor)).div_euclid(factor)).saturating_mul(4_usize);
                if pixel!=&reference[source..source.saturating_add(4_usize)] {return Err(format!("selection not source-scaled at zoom{zoom} pixel{index}"));}
            }
        }Ok(())
    });assert!(result.is_ok(),"world-scaled selection: {result:?}");
}

#[test]
fn city_selection_source_red_masks_share_green_yellow_geometry_and_never_paint_stale_foreign_city()
{
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let mut textures =
            GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let viewer:ServerProjection=serde_json::from_value(json!({"revision":1_i64,"turn":1_u32,"tiles":[{"id":"a","x":2_u16,"y":2_u16,"terrain":"TERRAIN_PLAINS"}],"cities":[{"id":"rome","owner_id":"human","tile_id":"a"}]})).map_err(|error|error.to_string())?;
        let mut state = GameState::from_server_projection(&viewer, 1_u8, 1_u64);
        let id = CityId::from_server_id("rome");
        if !crate::gameplay::model::selection::select_city(&mut state, id) {
            return Err("fresh owned city must select".to_owned());
        }
        let camera = Camera::for_test_identity();
        for color in [
            Color::RGB(255_u8, 0_u8, 0_u8),
            Color::RGB(0_u8, 255_u8, 0_u8),
            Color::RGB(255_u8, 255_u8, 0_u8),
        ] {
            canvas.set_draw_color(Color::RGB(17_u8, 19_u8, 23_u8));
            canvas.clear();
            if color == Color::RGB(255_u8, 0_u8, 0_u8) {
                draw_city_selection(canvas, &mut textures, &state, &camera)
                    .map_err(|error| error.to_string())?;
            } else {
                draw_selection(canvas, &mut textures, &camera, (0_i32, 120_i32), color)
                    .map_err(|error| error.to_string())?;
            }
            assert_masks(
                &root,
                &canvas.read_pixels(None, PixelFormatEnum::RGBA32)?,
                color,
            )?;
        }
        for invalid in 0_u8..3_u8 {
            match invalid {
                0_u8 => state.selected_city = None,
                1_u8 => {
                    state.selected_city = Some(id);
                    state.cities[0_usize].owner = PlayerId::Server("foreign".to_owned());
                }
                _ => {
                    state.cities[0_usize].owner = PlayerId::Human;
                    state
                        .tiles
                        .iter_mut()
                        .for_each(|tile| tile.fog = crate::gameplay::model::FogState::Explored);
                }
            }
            canvas.set_draw_color(Color::RGB(17_u8, 19_u8, 23_u8));
            canvas.clear();
            let before = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            draw_city_selection(canvas, &mut textures, &state, &camera)
                .map_err(|error| error.to_string())?;
            if before != canvas.read_pixels(None, PixelFormatEnum::RGBA32)? {
                return Err("no stale/foreign/deselected city reticle".to_owned());
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "original city/unit reticle rendering: {result:?}"
    );
}
