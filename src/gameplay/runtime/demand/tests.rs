//! Actual source SPR motion/deadlines and exact dependency changes, no live services.
use super::{Inspection,Key};
use crate::{display::demand::Demand,gameplay::{model::{GameState,MapPoint},server::ServerProjection,runtime::{Camera,MovementInputState,test_support::with_canvas,textures::GameplayTextures,frame}}};
use serde_json::json;
use sdl2::pixels::PixelFormatEnum;
use std::path::Path;

/// Only explicit supplied own observations; no commands or client rule execution.
fn state(moved:bool)->Result<GameState,String> {state_type(moved,"UNIT_WARRIOR")}
/// Unknown observed types retain the existing neutral glyph rather than inventing art.
fn state_type(moved:bool,unit_type:&str)->Result<GameState,String> {
    let source:ServerProjection=serde_json::from_value(json!({"revision":if moved {8_i64}else{7_i64},"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","color_index":0_u8}],"world":{"width":8_u16,"height":8_u16,"coordinate_system":"cartesian"},"tiles":[{"id":"from","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"},{"id":"to","x":4_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"warrior","owner_id":"human","type_id":unit_type,"tile_id":if moved {"to"}else{"from"},"health":10_u16,"max_health":10_u16,"movement":100_u16,"max_movement":100_u16}]})).map_err(|error|error.to_string())?;
    let mut state=GameState::from_server_projection(&source,1_u8,42_u64);state.popups.clear();Ok(state)
}

/// Private source metadata/audio/vision bookkeeping must not invalidate complete pixels.
#[test]
fn actual_frame_demand_ignores_unpainted_source_and_controller_changes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=state(false)?;let mut ui=crate::gameplay::ui_model::InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();
        let initial=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;let targets=frame::draw_presented(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;input.record_presented(&state,targets);initial.presented(&mut demand);
        for case in 0_u8..7_u8 {
            match case {
                0_u8=>state.viewer.as_mut().ok_or("viewer")?.units[0_usize].facts["unpainted_bookkeeping"]=json!([9_u8]),
                1_u8=>ui.sound_random=ui.sound_random.wrapping_add(1_u32),
                2_u8=>state.units[0_usize].vision_radius=state.units[0_usize].vision_radius.saturating_add(1_i16),
                3_u8=>state.viewer.as_mut().ok_or("viewer")?.tiles[0_usize].facts["unpainted_observation"]=json!(true),
                4_u8=>state.filters.trade_routes= !state.filters.trade_routes,
                5_u8=>state.viewer.as_mut().ok_or("viewer")?.revision=8_i64,
                _=>state.gold=state.gold.saturating_add(1_i32),
            }
            let current=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
            assert!(!current.needs(&demand),"actual unchanged complete source frame must not redraw for case{case}");
        }
        state.viewer.as_mut().ok_or("viewer")?.units[0_usize].facts["attack"]=json!(7_u8);
        assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"real selected numeric control still changes the native frame");Ok(())
    });assert!(result.is_ok(),"actual whole-frame scoped demand: {result:?}");
}

/// The source painter reads the current retained journey even with no local drag.
#[test]
fn received_retained_destination_changes_the_actual_frame_without_a_local_path() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=state(false)?;let ui=crate::gameplay::ui_model::InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let input=MovementInputState::default();let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let old=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;first.presented(&mut demand);
        state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders.push(serde_json::from_value(json!({"unit_id":"warrior","unit_ids":["warrior"],"player_id":"human","target_x":6_u16,"target_y":3_u16,"command_id":"opaque-current-command"})).map_err(|error|error.to_string())?);
        let current=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;assert_ne!(old,canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,"independent full painter proves the existing current server journey is visibly different");assert!(current.needs(&demand),"owner-private retained source journey is a REAL line/label dependency, not unused command metadata");Ok(())
    });assert!(result.is_ok(),"retained source journey demand: {result:?}");
}

/// Source pointer art is at native pixels, not rounded175% UI input coordinates.
#[test]
fn actual_frame_demand_observes_one_native_pointer_pixel_inside_same_scaled_ui_coordinate() {
    let result=with_canvas((1600_u32,1200_u32),|canvas| {
        let mut scope=crate::gameplay::display::Scope::new((1600_u32,1200_u32));let scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(175_u16).ok_or("source scale")?;scope.set_ui_scale(scale);
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;let state=state(false)?;let mut ui=crate::gameplay::ui_model::InGameUiModel::default();ui.management.ui_scale=scale;ui.pointer=Some(crate::gameplay::display::ui_point(701_i32,500_i32));
        let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();
        let initial=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;initial.presented(&mut demand);
        let previous=ui.pointer;ui.pointer=Some(crate::gameplay::display::ui_point(702_i32,500_i32));assert_eq!(ui.pointer,previous,"fixture exercises a real lost native pixel despite identical logical UI input");
        let inspection=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;assert_ne!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,before,"independent forced original-art draw proves a real one-pixel cursor change, not bookkeeping");
        assert!(inspection.needs(&demand),"exact displayed original cursor moved1 native pixel and must repaint");Ok(())
    });assert!(result.is_ok(),"native pointer pixel demand: {result:?}");
}

/// Offscreen main-map changes remain visible when sampled by the independent radar.
#[test]
fn offscreen_terrain_color_still_demands_the_changed_original_radar_pixels() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);state.popups.clear();for tile in &mut state.tiles {tile.fog=crate::gameplay::model::FogState::Visible;}
        let ui=crate::gameplay::ui_model::InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(30_u16,22_u16));let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;first.presented(&mut demand);
        state.tiles[0_usize].terrain=if state.tiles[0_usize].terrain==crate::gameplay::model::TerrainKind::Desert {crate::gameplay::model::TerrainKind::Forest}else{crate::gameplay::model::TerrainKind::Desert};let changed=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;assert_ne!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,before,"forced source frame proves actual visible radar color damage outside main-map footprints");assert!(changed.needs(&demand),"ordinary HUD inputs exclude chart data, but complete frame demand must still include exact sampled radar colors");Ok(())
    });assert!(result.is_ok(),"root independent chart dependency: {result:?}");
}

/// Source clocks still inspect future entry, but fully excluded actors cannot demand paint.
#[test]
fn wholly_offscreen_source_motion_does_not_repaint_identical_frame_before_camera_entry() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let before_state=state(false)?;let state=state(true)?;let ui=crate::gameplay::ui_model::InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);camera.pan_pixels(10_000_i32,0_i32);let mut input=MovementInputState::default();for unit in &state.units {input.actors.remember(unit.id,&[unit.position]);}input.actors.reconcile(&before_state,&state);input.actors.begin_frame(0_u64);let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;let deadline=first.deadline().ok_or("conservative moving-source/entry inspection deadline")?;assert!(deadline>0_u64,"no busy unchanged clock deadline");frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;first.presented(&mut demand);
        input.actors.begin_frame(deadline);let outside=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;assert_eq!(actual.iter().zip(&before).position(|(a,b)|a!=b),None,"actual entire original-art frame did not change while all source body/shadow/herald extents are outside");
        assert!(!outside.needs(&demand),"unseen source-clock pixels cannot trigger a native draw/present");camera.center_on(MapPoint::new(4_u16,3_u16));assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"entry still samples the current moving source frame, not a stale body pose");Ok(())
    });assert!(result.is_ok(),"offscreen source motion versus actual pixels: {result:?}");
}

/// Identical received pixels may keep source picking only through an explicit current proof.
#[test]
fn equivalent_received_visuals_keep_current_picking_without_rebasing_changed_geometry() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=state(false)?;let ui=crate::gameplay::ui_model::InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;let targets=frame::draw_presented(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let hit=targets.first().ok_or("drawn own source glyph")?;let point=(hit.bounds.x.saturating_add(1_i32),hit.bounds.y.saturating_add(1_i32));let id=hit.id;input.record_presented(&state,targets);first.presented(&mut demand);
        assert_eq!(input.presented_unit_at(&state,point.0,point.1),Some(id),"actual painted glyph, not a canonical-cell fallback");state.viewer.as_mut().ok_or("viewer")?.revision=8_i64;assert!(input.presentation_stale(&state),"unchanged old picking lease remains stale until exact proof, never blind revision rebasing");
        let mut same=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;same.refresh_picking(&demand,&state,&ui,&mut input);
        assert!(!same.needs(&demand),"same complete source image needs no native presentation");assert!(!input.presentation_stale(&state),"proof permits ONLY current fresh picking on actually unchanged body/masks/identity/camera");assert_eq!(input.presented_unit_at(&state,point.0,point.1),Some(id),"fresh input remains usable after the receipt");assert!(same.retained(&mut demand),"only equivalent already presented pixels can adopt current proof metadata");
        state.viewer.as_mut().ok_or("viewer")?.revision=9_i64;state.viewer.as_mut().ok_or("viewer")?.units[0_usize].tile_id="to".to_owned();state.units[0_usize].position=MapPoint::new(4_u16,3_u16);
        let mut changed=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;changed.refresh_picking(&demand,&state,&ui,&mut input);
        assert!(changed.needs(&demand)&&input.presentation_stale(&state),"changed canonical/presented geometry cannot refresh old descriptor ownership");assert_eq!(input.presented_unit_at(&state,point.0,point.1),None,"never retarget old glyph pixels onto unseen received positions");Ok(())
    });assert!(result.is_ok(),"received visual/picking proof boundary: {result:?}");
}

/// Cleaned GPU ground is not a successful complete-frame presentation transaction.
#[test]
fn desired_ground_input_identity_survives_an_unpublished_candidate_frame() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=state(false)?;let ui=crate::gameplay::ui_model::InGameUiModel::default();let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;first.presented(&mut demand);
        state.filters.grid= !state.filters.grid;let candidate=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;assert!(candidate.needs(&demand),"actual desired native ground changed");
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let retry=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        assert!(retry.needs(&demand),"a later HUD/FPS/output failure cannot be hidden by already-cleaned prepared ground textures");drop(candidate);retry.presented(&mut demand);
        assert!(!Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"only complete publication makes desired pixels reusable");Ok(())
    });assert!(result.is_ok(),"desired/presented ground transaction: {result:?}");
}

/// Exact chunk footprints ignore distant ground receipt work until camera entry.
#[test]
fn actual_frame_demand_uses_shared_ground_footprints_for_offscreen_damage_and_entry() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);state.popups.clear();state.filters.radar=false;for tile in &mut state.tiles {tile.fog=crate::gameplay::model::FogState::Visible;}
        let ui=crate::gameplay::ui_model::InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(30_u16,22_u16));let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;first.presented(&mut demand);
        state.tiles[0_usize].terrain=if state.tiles[0_usize].terrain==crate::gameplay::model::TerrainKind::Desert {crate::gameplay::model::TerrainKind::Forest}else{crate::gameplay::model::TerrainKind::Desert};
        assert!(!Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"actual unchanged source frame ignores only proved offscreen ground dependency damage");
        camera.center_on(MapPoint::new(0_u16,0_u16));assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"camera entry exposes the current canonical ground, never old discarded receipts");Ok(())
    });assert!(result.is_ok(),"root shared ground footprint entry: {result:?}");
}

/// Source moving pixels wake at their next actual change, not every service tick.
#[test]
fn actual_moving_sprite_inspection_skips_identical_ticks_then_draws_changed_pixels() {
    for unit_type in ["UNIT_WARRIOR","UNIT_UNSUPPORTED_RENDER_FIXTURE"] {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));
        let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let before=state_type(false,unit_type)?;let after=state_type(true,unit_type)?;
        let ui=crate::gameplay::ui_model::InGameUiModel::default();
        let mut camera=Camera::centered_on_selected(&after);camera.center_on(MapPoint::new(4_u16,3_u16));
        let mut input=MovementInputState::default();
        for unit in &after.units {input.actors.remember(unit.id,&[unit.position]);}
        input.actors.reconcile(&before,&after);input.actors.begin_frame(0_u64);
        let mut demand=Demand::<Key>::new();
        let first=Inspection::capture(&demand,&mut textures,&after,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        let deadline=first.deadline().ok_or("actual moving-source deadline")?;
        assert!(deadline>0_u64&&deadline<100_u64,"source leg has visible pixel updates sooner than an arbitrary100ms timer");
        let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&after,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let original=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        let hits=crate::gameplay::runtime::render::actor_hit_targets(&mut textures,&after,&camera,&input).map_err(|error|error.to_string())?;
        input.record_presented(&after,hits);canvas.present();first.presented(&mut demand);
        for tick in 1_u64..deadline {
            input.actors.begin_frame(tick);
            let unchanged=Inspection::capture(&demand,&mut textures,&after,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
            assert!(!unchanged.needs(&demand),"source clock tick{tick} has identical actual pose/image/alpha");
        }
        input.actors.begin_frame(deadline);
        let changed=Inspection::capture(&demand,&mut textures,&after,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        assert!(changed.needs(&demand),"exact source pixel deadline must wake an actual redraw");
        frame::draw_scaled_frame(canvas,&mut target,&mut textures,&after,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        assert_ne!(actual,original,"deadline advances real original SPR/shadow/herald pixels, not just a counter");
        Ok(())
    });
    assert!(result.is_ok(),"actual moving-pixel demand for {unit_type}: {result:?}");
    }
}

/// Exact data, native output and UI changes cannot hide behind unchanged revisions.
#[test]
fn frame_inspection_tracks_same_revision_model_ui_pointer_and_output_changes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut state=state(false)?;let mut ui=crate::gameplay::ui_model::InGameUiModel::default();
        // This regression tests a visible known balance; an absent own-nation
        // envelope correctly keeps both raw gold values unavailable/nonvisual.
        state.viewer.as_mut().ok_or("viewer")?.diplomacy=Some(serde_json::from_value(json!({})).map_err(|error|error.to_string())?);
        let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;
        let mut demand=Demand::<Key>::new();
        Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.presented(&mut demand);
        input.actors.begin_frame(500_u64);
        assert!(!Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"clock bookkeeping alone is not visual damage");
        state.gold=state.gold.saturating_add(1_i32);state.viewer.as_mut().ok_or("viewer")?.diplomacy.as_mut().ok_or("own balance envelope")?.gold=state.gold;
        assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"same-revision authorized display changes cannot be skipped");
        Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.presented(&mut demand);
        ui.pointer=Some((123_i32,234_i32));
        assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"source software cursor motion is real frame damage");
        Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.presented(&mut demand);
        assert!(Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?.needs(&demand),"DPI-only native output changes repaint at full density");
        Ok(())
    });
    assert!(result.is_ok(),"exact native frame dependency invalidation: {result:?}");
}
