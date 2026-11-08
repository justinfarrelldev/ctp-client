//! Reproduce camera/Build-related invalidation without disk, service or timer assertions.
use super::draw;
use sdl2::pixels::{Color,PixelFormatEnum};
use crate::gameplay::{model::{GameState,NetworkStatus,TerrainKind},runtime::{Camera,test_support::with_canvas,textures::GameplayTextures}};
/// Terrain retention owns exact ground inputs, not unrelated command/rule/unit
/// records. These deliberate synthetic markers never contain real private data.
#[test]
fn retained_terrain_snapshot_excludes_nonvisual_projection_payloads() {
 let result=with_canvas((800_u32,600_u32),|canvas| {
  let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);for tile in &mut state.tiles {tile.fog=crate::gameplay::model::FogState::Visible;}
  state.viewer=Some(serde_json::from_value(serde_json::json!({"revision":7_i64,"turn":1_u32,"tiles":[{"id":"required-ground-tile","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS","owner_id":"required-ground-owner"}],"cities":[{"id":"required-ground-city","tile_id":"required-ground-tile","name":"nonvisual-city-caption-marker","queue":[{"id":"nonvisual-production-marker"}]}],"units":[{"id":"nonvisual-unit-marker"}],"rules":{"terrain_improvements":[{"id":"required-ground-rule"}],"units":[{"id":"nonvisual-rules-marker"}]},"legal_actions":[{"route":"move","payload":{"marker":"nonvisual-command-marker"}}]})).map_err(|error|error.to_string())?);
  let camera=Camera::centered_on_selected(&state);draw(canvas,&mut textures,&state,&camera,|_,_,_|Ok(())).map_err(|error|error.to_string())?;
  let snapshot=format!("{:?}",textures.retained.landscape.state.as_ref().ok_or("actual terrain input owner")?);
  for marker in ["nonvisual-city-caption-marker","nonvisual-production-marker","nonvisual-unit-marker","nonvisual-rules-marker","nonvisual-command-marker"] {assert!(!snapshot.contains(marker),"ground cache must not own unrelated projection payload {marker}");}
  for marker in ["required-ground-owner","required-ground-city","required-ground-rule"] {assert!(snapshot.contains(marker),"actual source ground dependency {marker} stays owned");}Ok(())
 });assert!(result.is_ok(),"minimal exact terrain input ownership: {result:?}");
}
/// A local exploration/terrain receipt must not rebuild every warm chunk.
#[test]
fn one_changed_cell_retains_unrelated_and_offscreen_world_chunks() {
    let result = with_canvas((1920_u32, 1080_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((1920_u32, 1080_u32));
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::with_creator_for_test(&creator);
        let mut state = GameState::new(64_u16, 48_u16, 1_u8, 42_u64);
        for tile in &mut state.tiles { tile.fog = crate::gameplay::model::FogState::Visible; }
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(crate::gameplay::model::MapPoint::new(30_u16, 22_u16));
        let mut paints = 0_usize;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        let initial = paints;
        assert!(initial > 16_usize, "full native viewport spans many chunks");
        state.tiles[0_usize].terrain = TerrainKind::Desert;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        assert_eq!(paints, initial, "offscreen damage does not rebuild the visible world");
        let center = 22_usize.saturating_mul(64_usize).saturating_add(30_usize);
        state.tiles[center].fog = crate::gameplay::model::FogState::Explored;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        let local = paints.saturating_sub(initial);
        assert_eq!(local, 4_usize, "this cell's original cropped quads/neighborhood cross exactly two columns/two rows, not unrelated halo-only chunks ({initial} total)");
        assert_eq!(textures.retained.landscape.creations, initial, "dirty chunks reuse their owned native targets instead of destroying/reallocating them on receipts");
        let warm = paints;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        assert_eq!(paints, warm, "changed snapshot becomes the new exact comparison root");
        Ok(())
    });
    assert!(result.is_ok(), "local source damage retention: {result:?}");
}

/// Dirty retained targets never become apparently warm after an interrupted paint.
#[test]
fn dirty_chunk_failure_retries_before_copying_and_then_becomes_warm() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::with_creator_for_test(&creator);
        let mut state = GameState::new(24_u16, 18_u16, 1_u8, 42_u64);
        for tile in &mut state.tiles { tile.fog = crate::gameplay::model::FogState::Visible; }
        let camera = Camera::centered_on_selected(&state);
        draw(canvas, &mut textures, &state, &camera, |_, _, _| Ok(())).map_err(|error| error.to_string())?;
        let point = state.selected_unit().ok_or("selected unit")?.position;
        let index = usize::from(point.y).saturating_mul(usize::from(state.width)).saturating_add(usize::from(point.x));
        state.tiles[index].fog = crate::gameplay::model::FogState::Explored;
        let failed = draw(canvas, &mut textures, &state, &camera, |_, _, _| Err(crate::gameplay::runtime_error("injected cold draw failure".to_owned())));
        assert!(failed.is_err(), "real failed terrain repaint propagates");
        let mut paints = 0_usize;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        assert!(paints > 0_usize, "same unchanged root must retry every still-dirty chunk, not copy obsolete pixels");
        let warm = paints;
        draw(canvas, &mut textures, &state, &camera, |_, _, _| { paints = paints.saturating_add(1_usize); Ok(()) }).map_err(|error| error.to_string())?;
        assert_eq!(paints, warm, "only completed repaint publishes clean retained pixels");
        Ok(())
    });
    assert!(result.is_ok(), "dirty target failure recovery: {result:?}");
}

#[test]
fn world_chunks_equal_original_depth_order_pixels_through_pan_zoom_and_revisit() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut cached=GameplayTextures::with_creator_for_test(&creator);let mut original=GameplayTextures::with_creator_for_test(&creator);
        let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);state.popups.clear();let initial=Camera::centered_on_selected(&state);let input=crate::gameplay::runtime::MovementInputState::default();
        for zoom in 1_u8..=3_u8 {
            let mut base=initial;for _step in 1_u8..zoom {base.zoom_in();}
            for (dx,dy) in [(0_i32,0_i32),(3_i32,5_i32),(257_i32,129_i32),(-513_i32,-259_i32),(0_i32,0_i32)] {
                let mut camera=base;camera.pan_pixels(dx,dy);canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.clear();
                crate::gameplay::runtime::render::terrain::draw_map_retained(canvas,&mut cached,&state,&camera,&input).map_err(|error|error.to_string())?;
                let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.clear();
                crate::gameplay::runtime::render::terrain::draw_map(canvas,&mut original,&state,&camera,&input).map_err(|error|error.to_string())?;
                let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"world chunk seams/depth/order/pixels at zoom{zoom}, pan{dx},{dy}");
            }
        }
        Ok(())
    });
    assert!(result.is_ok(),"spatial terrain reference pixels: {result:?}");
}

#[test]
fn revisiting_a_panned_world_region_does_not_repaint_it() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let state=GameState::new(24_u16,18_u16,1_u8,42_u64);let original=Camera::centered_on_selected(&state);let mut moved=original;moved.pan_pixels(33_i32,17_i32);let mut paints=0_u32;
        for camera in [original,moved] {draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;}
        let before=paints;
        draw(canvas,&mut textures,&state,&original,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,before,"camera translation/revisit must reuse world pixels, not rebuild the whole viewport");Ok(())
    });
    assert!(result.is_ok(),"interactive pan retention: {result:?}");
}
#[test]
fn fully_unknown_chunks_need_no_raster_or_texture_and_respect_reveal_authority() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);let camera=Camera::centered_on_selected(&state);for tile in &mut state.tiles {tile.fog=crate::gameplay::model::FogState::Hidden;}
        let mut paints=0_u32;
        draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,0_u32,"opaque black unknown ground cannot require an image/GPU target");assert!(textures.retained.landscape.chunks.values().all(Option::is_none),"all-fog chunks retain only bounded metadata");
        state.filters.fog_of_war=false;
        draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert!(paints>0_u32,"local reveal must not reuse black terrain");let before=paints;state.authoritative=true;
        draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(paints,before,"authoritative hidden knowledge remains black even with local fog preference off");
        for step in 0_i32..90_i32 {let mut moved=camera;moved.pan_pixels(step.saturating_mul(256_i32),0_i32);draw(canvas,&mut textures,&state,&moved,|_,_,_|Ok(())).map_err(|error|error.to_string())?;}
        assert!(textures.retained.landscape.chunks.len()<=super::MAX_CHUNKS,"black metadata obeys the same LRU cap");assert_eq!(textures.retained.landscape.order.len(),textures.retained.landscape.chunks.len(),"cold batches retain complete LRU membership");Ok(())
    });assert!(result.is_ok(),"unknown-region retention and memory: {result:?}");
}
#[test]
fn pending_build_receipts_do_not_dirty_unchanged_terrain() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);let camera=Camera::centered_on_selected(&state);let mut paints=0_u32;
        state.viewer=Some(serde_json::from_value(serde_json::json!({"revision":7_i64,"turn":1_u32,"contract":{"version":2_u32,"features":{"production_options":true}},"rules":{"content_hash":"pin","units":[{"id":"UNIT_WARRIOR"}]},"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],"cities":[{"id":"c","owner_id":"account-7","tile_id":"a","name":"Rome","queue":[],"production_options":{"revision":7_i64,"city_id":"c","content_hash":"pin","status":"complete","operation":"append","items":[{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}]}}]})).map_err(|error|error.to_string())?);
        draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;let initial=paints;
        for sequence in 0_i32..20_i32 {state.network=if sequence.rem_euclid(2_i32)==0_i32 {NetworkStatus::Pending}else{NetworkStatus::Ready};state.gold=sequence;
            if let Some(viewer)=state.viewer.as_mut() {viewer.revision=i64::from(sequence).saturating_add(8_i64);if let Some(city)=viewer.cities.first_mut() {city.facts["queue"]=serde_json::json!([{ "entry_id":sequence.to_string(),"item":{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}}]);city.facts["production_options"]=serde_json::json!({"revision":viewer.revision,"city_id":"c","content_hash":"pin","status":"complete","operation":"append","items":[{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}]});}}
            draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        }
        assert_eq!(paints,initial,"queued Add/acknowledgement/economy metadata is not terrain damage");
        let point=state.selected_unit().ok_or("visible selected unit")?.position;
        let index=usize::from(point.y).saturating_mul(usize::from(state.width)).saturating_add(usize::from(point.x));
        state.tiles[index].terrain=if state.tiles[index].terrain==TerrainKind::Desert {TerrainKind::Plains}else{TerrainKind::Desert};
        draw(canvas,&mut textures,&state,&camera,|_,_,_|{paints=paints.saturating_add(1_u32);Ok(())}).map_err(|error|error.to_string())?;
        assert!(paints>initial,"real visible same-revision terrain changes must repaint; unrelated offscreen cells now correctly stay warm");Ok(())
    });
    assert!(result.is_ok(),"nonterrain receipts: {result:?}");
}
