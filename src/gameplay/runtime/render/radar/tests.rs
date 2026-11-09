//! In-memory radar pixels, independent expected positions and clipping checks.

use super::draw_minimap;
use crate::gameplay::model::{FogState, GameState, TerrainKind};
use crate::gameplay::runtime::test_support::with_canvas;
use crate::gameplay::runtime::{Camera, layout, minimap_tests::world};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;

#[test]
fn retained_radar_composite_matches_uncached_with_live_markers_and_clipping() {
    let result=with_canvas((1600_u32,1200_u32),|canvas| {
        let creator=canvas.texture_creator();
        let mut textures=crate::gameplay::runtime::textures::GameplayTextures::with_creator_for_test(&creator);
        let mut state=world(true,true);
        for tile in &mut state.tiles {tile.fog=FogState::Visible;tile.terrain=TerrainKind::Plains;}
        state.units=GameState::new(40_u16,30_u16,2_u8,1_u64).units;
        state.selected_unit=state.units.first().map(|unit|unit.id);
        let mut camera=Camera::centered_on_selected(&state);
        let rect=layout::radar_map_rect();
        let clip=Rect::new(rect.x()+3_i32,rect.y()+7_i32,100_u32,110_u32);
        for scale in [1.0_f32,2.0_f32] {
        canvas.set_scale(scale,scale)?;
        for step in 0_u16..5_u16 {
            if let Some(unit)=state.units.first_mut() {unit.position=crate::gameplay::model::MapPoint::new(step*7_u16,step*5_u16);}
            camera.center_on(crate::gameplay::model::MapPoint::new(step*8_u16,step*6_u16));
            if step==2_u16 {state.tiles[0_usize].terrain=TerrainKind::Desert;}
            if step==3_u16 {state.tiles[0_usize].fog=FogState::Hidden;}
            for clipping in [None,Some(clip)] {
                canvas.set_clip_rect(None);canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();canvas.set_clip_rect(clipping);
                super::draw_chart(canvas,Some(&mut textures),&state,&camera,rect).map_err(|error|error.to_string())?;
                assert_eq!(canvas.clip_rect(),clipping,"cached draw restores caller clip");
                canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
                let cached=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                canvas.set_scale(scale,scale)?;
                canvas.set_clip_rect(None);canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();canvas.set_clip_rect(clipping);
                draw_minimap(canvas,&state,&camera,rect).map_err(|error|error.to_string())?;
                canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
                let original=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                canvas.set_scale(scale,scale)?;
                assert_eq!(cached,original,"terrain reuse must preserve every composite pixel including moved marker/view and caller clip");
            }
        }
        }
        canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
        Ok(())
    });
    assert!(result.is_ok(),"cached versus original raster: {result:?}");
}

#[test]
fn minimap_retail_indicator_has_white_rectangular_sides_not_a_diamond() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let state = world(false, false);
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(crate::gameplay::model::MapPoint::new(20_u16, 15_u16));
        let projection = crate::gameplay::runtime::radar::Projection::new(&state).ok_or("chart")?;
        let bounds = projection.viewport(&camera).ok_or("map-view bounds")?;
        draw_minimap(canvas, &state, &camera, layout::radar_map_rect())
            .map_err(|error| error.to_string())?;
        let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        for (x, y) in [
            (bounds.x(), bounds.y()),
            (bounds.right() - 1_i32, bounds.y()),
            (bounds.x(), bounds.bottom() - 1_i32),
            (bounds.right() - 1_i32, bounds.bottom() - 1_i32),
        ] {
            let offset =
                usize::try_from((y * 800_i32 + x) * 4_i32).map_err(|error| error.to_string())?;
            if pixels.get(offset..offset + 3_usize) != Some([255_u8; 3_usize].as_slice()) {
                return Err(format!("retail view rectangle corner missing at {x},{y}"));
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "released RenderViewRect shape/color: {result:?}"
    );
}

#[test]
fn minimap_full_control_projects_source_corners_and_has_no_artificial_voids() {
    let state = world(true, false);
    let projection =
        crate::gameplay::runtime::radar::Projection::new(&state).expect("public Earth map");
    for (pixel, point) in [
        ((14_i32, 416_i32), (0_u16, 0_u16)),
        ((183_i32, 416_i32), (39_u16, 0_u16)),
        ((77_i32, 585_i32), (0_u16, 29_u16)),
        ((72_i32, 585_i32), (39_u16, 29_u16)),
    ] {
        assert_eq!(
            projection.tile_at(pixel.0, pixel.1),
            Some(crate::gameplay::model::MapPoint::new(point.0, point.1)),
            "all canonical corners remain navigable in the original staggered chart"
        );
    }
    for pixel in [(12_i32,414_i32),(185_i32,414_i32),(12_i32,587_i32),(185_i32,587_i32)] {
        assert!(projection.tile_at(pixel.0,pixel.1).is_some(),"every interior pixel belongs to the rectangular world, not a fabricated diamond void");
    }
}

#[test]
fn minimap_small_earth_footprints_match_actual_rendered_tiles_across_seams_and_zoom() {
    use crate::gameplay::{model::MapPoint, runtime::radar::Projection, server::ServerProjection};
    for (minimum_x, minimum_y) in [(0_u16, 0_u16), (5_u16, 7_u16)] {
        let viewer:ServerProjection=serde_json::from_value(serde_json::json!({"revision":1_i64,"turn":1_u32,"world":{"min_x":minimum_x,"min_y":minimum_y,"width":26_u16,"height":52_u16,"wrap_x":true,"wrap_y":false}})).expect("actual retail small-Earth public dimensions");
        let state = GameState::from_server_projection(&viewer, 1_u8, 1_u64);
        let projection = Projection::new(&state).expect("small Earth chart");
        for center in [
            MapPoint::new(minimum_x, minimum_y),
            MapPoint::new(minimum_x + 13_u16, minimum_y + 26_u16),
            MapPoint::new(minimum_x + 25_u16, minimum_y + 51_u16),
        ] {
            let mut camera = Camera::centered_on_selected(&state);
            for zoom in 1_i32..=3_i32 {
                camera.center_on(center);
                let views = projection.viewports(&camera);
                let copies = camera.copies();
                let margin = 32_i32 * zoom;
                let mut inside = 0_u16;
                let mut outside = 0_u16;
                for y in minimum_y..minimum_y + 52_u16 {
                    for x in minimum_x..minimum_x + 26_u16 {
                        let point = MapPoint::new(x, y);
                        let positions = copies
                            .iter()
                            .map(|copy| copy.tile_click_center_to_screen(point))
                            .collect::<Vec<_>>();
                        let visible = positions.iter().any(|&(screen_x, screen_y)| {
                            screen_x >= margin
                                && screen_x < 800_i32 - margin
                                && screen_y >= 24_i32 + margin
                                && screen_y < 600_i32 - margin
                        });
                        // Retail shows enclosing map-view bounds, deliberately not
                        // an exact per-pixel visibility polygon. Only cells beyond
                        // every navigation extent must be excluded.
                        // RenderViewRect splits the ONE primary chart envelope,
                        // not every periodic map-copy AABB. Test translated chart
                        // sample centers independently of instances()/its edges.
                        let marker=projection.pixel(point);let plot=layout::radar_map_rect();
                        let absent=projection.viewport(&camera).is_none_or(|bounds|[-1_i32,0_i32,1_i32].into_iter().all(|period|!bounds.contains_point((marker.0.saturating_add(period.saturating_mul(i32::try_from(plot.width()).unwrap_or(174_i32))),marker.1))));
                        if visible || absent {
                            assert_eq!(
                                views
                                    .iter()
                                    .any(|view| view.contains_point(projection.pixel(point))),
                                visible,
                                "retail bounds enclose rendered cells and reject cells beyond all wrapped extents"
                            );
                            inside += u16::from(visible);
                            outside += u16::from(absent);
                        }
                    }
                }
                assert!(
                    inside > 0_u16 && outside > 0_u16,
                    "oracle exercises both rendered and offscreen cells"
                );
                camera.zoom_in();
            }
        }
    }
}

#[test]
fn minimap_full_area_and_fully_visible_periodic_world_have_no_internal_outline_fragments() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let mut state = world(true, true);
        let bounds = state
            .viewer
            .as_mut()
            .ok_or("viewer")?
            .interface
            .world
            .as_mut()
            .ok_or("bounds")?;
        bounds.width = 1_i64;
        bounds.height = 1_i64;
        state.width = 1_u16;
        state.height = 1_u16;
        state.tiles.truncate(1_usize);
        state.tiles[0_usize].fog = FogState::Visible;
        state.tiles[0_usize].terrain = TerrainKind::Plains;
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(crate::gameplay::model::MapPoint::new(0_u16, 0_u16));
        let rect = layout::radar_map_rect();
        draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
        let pixels = canvas.read_pixels(rect, PixelFormatEnum::RGBA32)?;
        let ground = super::super::tile_color(TerrainKind::Plains);
        for y in 0_usize..174_usize {
            for x in 0_usize..174_usize {
                let border = x == 0_usize || y == 0_usize || x == 173_usize || y == 173_usize;
                let expected = if border {
                    [255_u8; 3_usize]
                } else if crate::gameplay::runtime::minimap_tests::reference_cell(rect,rect.x()+i32::try_from(x).map_err(|error|error.to_string())?,rect.y()+i32::try_from(y).map_err(|error|error.to_string())?,crate::gameplay::model::MapPoint::new(0_u16,0_u16),1_u16,1_u16).is_some() {
                    [ground.r, ground.g, ground.b]
                } else {[0_u8;3_usize]};
                let offset = (y * 174_usize + x) * 4_usize;
                if pixels[offset..offset + 3_usize] != expected {
                    return Err(format!("full-area world/union outline mismatch at {x},{y}"));
                }
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "canonical terrain/voids and one closed world-bounds outline: {result:?}"
    );
}

#[test]
fn minimap_raster_is_full_area_fog_safe_and_confined_for_all_world_types() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
            let mut state = world(wrap_x, wrap_y);
            // Independent released2W staggered samples, not Projection outputs.
            // (133,503)->(20,15), (144,474)->(25,10), (159,527)->(24,19).
            for (x, y, terrain, fog) in [
                (20_u16, 15_u16, TerrainKind::Plains, FogState::Visible),
                (25_u16, 10_u16, TerrainKind::Water, FogState::Explored),
                (24_u16, 19_u16, TerrainKind::Forest, FogState::Hidden),
            ] {
                let index = usize::from(y) * usize::from(state.width) + usize::from(x);
                let tile = state.tiles.get_mut(index).ok_or("fixture tile")?;
                tile.terrain = terrain;
                tile.fog = fog;
            }
            let mut camera = Camera::centered_on_selected(&state);
            camera.center_on(crate::gameplay::model::MapPoint::new(20_u16, 15_u16));
            canvas.set_draw_color(Color::RGB(7_u8, 11_u8, 13_u8));
            canvas.clear();
            let clip = Rect::new(5_i32, 400_i32, 190_u32, 190_u32);
            canvas.set_clip_rect(clip);
            let rect = layout::radar_map_rect();
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            if canvas.clip_rect() != Some(clip) {
                return Err("radar changed caller clip".to_owned());
            }
            canvas.set_clip_rect(None);
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            for (x, y, terrain) in [
                (133_i32, 503_i32, Some(TerrainKind::Plains)),
                (144_i32, 474_i32, Some(TerrainKind::Water)),
                (159_i32, 527_i32, None),
            ] {
                let expected =
                    terrain.map_or(Color::RGB(0_u8, 0_u8, 0_u8), super::super::tile_color);
                let offset = usize::try_from((y * 800_i32 + x) * 4_i32)
                    .map_err(|error| error.to_string())?;
                if pixels.get(offset..offset + 3_usize)
                    != Some([expected.r, expected.g, expected.b].as_slice())
                {
                    return Err(format!(
                        "wrong radar color at {x},{y} for wrap {wrap_x}/{wrap_y}"
                    ));
                }
            }
            for y in 0_i32..600_i32 {
                for x in 0_i32..800_i32 {
                    if !rect.contains_point((x, y)) {
                        let offset = usize::try_from((y * 800_i32 + x) * 4_i32)
                            .map_err(|error| error.to_string())?;
                        if pixels.get(offset..offset + 3_usize)
                            != Some([7_u8, 11_u8, 13_u8].as_slice())
                        {
                            return Err("radar/viewport painted outside its control".to_owned());
                        }
                    }
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "camera-oriented raster: {result:?}");
}

#[test]
fn minimap_raster_covers_large_world_without_grid_gaps_and_clears_old_pixels() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        for (width, height) in [(1_u16, 1_u16), (240_u16, 480_u16)] {
            let mut state = GameState::new(width, height, 1_u8, 1_u64);
            state.units.clear();
            for tile in &mut state.tiles {
                tile.fog = FogState::Visible;
                tile.terrain = TerrainKind::Plains;
            }
            let mut camera = Camera::centered_on_selected(&state);
            camera.pan_pixels(100_000_i32, 100_000_i32);
            let rect = layout::radar_map_rect();
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            let plains = super::super::tile_color(TerrainKind::Plains);
            for y in 495_i32..505_i32 {
                let pixels = canvas
                    .read_pixels(Rect::new(95_i32, y, 10_u32, 1_u32), PixelFormatEnum::RGBA32)?;
                if !pixels
                    .chunks_exact(4_usize)
                    .all(|pixel| pixel[..3_usize] == [plains.r, plains.g, plains.b])
                {
                    return Err("radar has gaps within known terrain".to_owned());
                }
            }
            for tile in &mut state.tiles {
                tile.fog = FogState::Hidden;
            }
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            let pixels = canvas.read_pixels(rect, PixelFormatEnum::RGBA32)?;
            if !pixels
                .chunks_exact(4_usize)
                .all(|pixel| pixel[..3_usize] == [0_u8; 3_usize])
            {
                return Err("hidden terrain retains stale radar pixels".to_owned());
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "bounded/gapless radar: {result:?}");
}
