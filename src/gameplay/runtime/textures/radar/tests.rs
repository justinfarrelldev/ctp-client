//! Fileless retained terrain work and actual SDL pixel regressions.
use super::TerrainCache;
use crate::gameplay::{
    model::{FogState, MapPoint, TerrainKind},
    runtime::{layout, minimap_tests::world, radar::Projection, test_support::with_canvas},
};
use sdl2::pixels::PixelFormatEnum;

/// New typed HUD dependencies cannot turn unchanged frames into full map-color scans.
#[test]
fn actual_radar_current_checks_skip_unchanged_owned_cells_after_exact_validation() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut cache=TerrainCache::default();let mut state=world(true,false);let projection=Projection::new(&state).ok_or("projection")?;
        cache.prepare(&creator,&state,projection).map_err(|error|error.to_string())?;let _previous=super::color_lookups(true);
        assert!(cache.current(&state,projection),"actual prepared colors");
        assert_eq!(super::color_lookups(false),0_usize,"a shared immutable array with the same dimensions/domain proves unchanged colors without a scan");
        state.tiles[0_usize].river= !state.tiles[0_usize].river;
        assert!(cache.current(&state,projection),"new nonvisual values still validate actual sampled colors");
        assert!(super::color_lookups(true)>0_usize,"different actual arrays must not use revision/address guesses");
        assert!(cache.current(&state,projection),"validated current facts now warm");
        assert_eq!(super::color_lookups(false),0_usize,"successful exact proof adopts current immutable ownership even when no upload was needed");
        state.width=state.width.saturating_sub(1_u16);let _current=cache.current(&state,projection);
        assert!(super::color_lookups(false)>0_usize,"same immutable array alone cannot conceal a changed canonical lookup row stride/bound");Ok(())
    });assert!(result.is_ok(),"radar exact ownership witness: {result:?}");
}

#[test]
fn automatic_renderer_retains_headless_fallback_and_gameplay_targets() {
    let result = with_canvas((32_u32, 32_u32), |existing| {
        let window = existing
            .window()
            .subsystem()
            .window("Automatic renderer", 32_u32, 32_u32)
            .hidden()
            .build()
            .map_err(|error| error.to_string())?;
        let mut canvas = crate::display::canvas(window)?;
        let creator = canvas.texture_creator();
        let mut target = creator
            .create_texture_target(PixelFormatEnum::RGBA32, 32_u32, 32_u32)
            .map_err(|error| error.to_string())?;
        canvas
            .with_texture_canvas(&mut target, |inner| {
                inner.set_draw_color(sdl2::pixels::Color::RGB(21_u8, 43_u8, 65_u8));
                inner.clear();
            })
            .map_err(|error| error.to_string())?;
        canvas.copy(&target, None, None)?;
        let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        assert_eq!(
            &pixels[0_usize..3_usize],
            &[21_u8, 43_u8, 65_u8],
            "automatic fallback retains exact target copies"
        );
        Ok(())
    });
    assert!(
        result.is_ok(),
        "SDL default renderer supports production targets: {result:?}"
    );
}

/// A received color change updates source pixels, not native texture ownership.
#[test]
fn received_radar_colour_changes_keep_the_existing_native_resource() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = TerrainCache::default();
        let mut state = world(true, false);
        for tile in &mut state.tiles {
            tile.fog = FogState::Visible;
        }
        let projection = Projection::new(&state).ok_or("projection")?;
        cache
            .prepare(&creator, &state, projection)
            .map_err(|error| error.to_string())?;
        let original = cache.texture().ok_or("first native image")?.raw();
        let rect = layout::radar_map_rect();
        canvas.copy(cache.texture().ok_or("first chart")?, None, rect)?;
        let before = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
        state.tiles[0_usize].fog = FogState::Hidden;
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "same-revision received color change uploads actual pixels"
        );
        assert_eq!(
            cache.texture().ok_or("updated native chart")?.raw(),
            original,
            "received radar colors must not recreate/delete the native image"
        );
        canvas.copy(cache.texture().ok_or("updated chart")?, None, rect)?;
        let after = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
        assert_ne!(
            before, after,
            "stable owner must contain NEW received pixels"
        );
        assert!(
            !cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "now warm: no resampling/upload"
        );
        Ok(())
    });
    assert!(result.is_ok(), "stable native radar ownership: {result:?}");
}

#[test]
fn retained_radar_reuses_terrain_but_not_same_revision_changes() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = TerrainCache::default();
        let mut state = world(true, false);
        for tile in &mut state.tiles {
            tile.fog = FogState::Visible;
        }
        let projection = Projection::new(&state).ok_or("projection")?;
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "first frame samples terrain"
        );
        assert!(
            !cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "unchanged frame must not resample pixels or upload"
        );
        state.selected_unit = None;
        state.units.clear();
        state.cities.clear();
        assert!(
            !cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "moving markers and selection cannot invalidate terrain"
        );
        state.tiles[0_usize].fog = FogState::Hidden;
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "same revision fog changes invalidate"
        );
        state.tiles[0_usize].terrain = TerrainKind::Water;
        assert!(
            !cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "hidden terrain cannot affect pixels"
        );
        state.tiles[0_usize].fog = FogState::Explored;
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "remembered terrain is displayed"
        );
        state.tiles[0_usize].terrain = TerrainKind::Desert;
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "terrain edits without revision changes invalidate"
        );
        state.tiles.pop();
        assert!(
            cache
                .prepare(&creator, &state, projection)
                .map_err(|error| error.to_string())?,
            "missing cells become black"
        );
        state
            .viewer
            .as_mut()
            .ok_or("viewer")?
            .interface
            .world
            .as_mut()
            .ok_or("world")?
            .min_x = 1_i64;
        let moved = Projection::new(&state).ok_or("moved projection")?;
        assert!(
            cache
                .prepare(&creator, &state, moved)
                .map_err(|error| error.to_string())?,
            "public chart origin invalidates independently of revision"
        );
        assert!(
            !cache
                .samples
                .iter()
                .any(|&(point, _)| point == MapPoint::new(50_u16, 50_u16)),
            "sample only this chart"
        );
        Ok(())
    });
    assert!(result.is_ok(), "retained radar dependencies: {result:?}");
}

#[test]
fn retained_radar_pixels_equal_independent_inverse_cell_oracle() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = TerrainCache::default();
        let mut state = world(false, false);
        for (index, tile) in state.tiles.iter_mut().enumerate() {
            tile.terrain = if index % 3_usize == 0_usize {
                TerrainKind::Water
            } else {
                TerrainKind::Desert
            };
            tile.fog = if index % 5_usize == 0_usize {
                FogState::Hidden
            } else {
                FogState::Explored
            };
        }
        let projection = Projection::new(&state).ok_or("projection")?;
        cache
            .prepare(&creator, &state, projection)
            .map_err(|error| error.to_string())?;
        let rect = layout::radar_map_rect();
        canvas.copy(cache.texture.as_ref().ok_or("texture")?, None, rect)?;
        let pixels = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
        for y in 0_u32..rect.height() {
            for x in 0_u32..rect.width() {
                let point = crate::gameplay::runtime::minimap_tests::reference_cell(
                    rect,
                    rect.x() + i32::try_from(x).map_err(|error| error.to_string())?,
                    rect.y() + i32::try_from(y).map_err(|error| error.to_string())?,
                    MapPoint::new(0_u16, 0_u16),
                    40_u16,
                    30_u16,
                );
                let expected = point
                    .and_then(|point| state.tile(point))
                    .filter(|tile| tile.fog != FogState::Hidden)
                    .map_or((0_u8, 0_u8, 0_u8), |tile| tile.terrain.fallback_color());
                let offset = usize::try_from((y * rect.width() + x) * 4_u32)
                    .map_err(|error| error.to_string())?;
                assert_eq!(
                    &pixels[offset..offset + 3_usize],
                    &<[u8; 3]>::from(expected),
                    "exact original terrain pixel"
                );
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "retained radar pixels: {result:?}");
}
