//! Actual scene/picking work and source overhang bounds, never live services.
use super::stacks;
use crate::gameplay::{model::{GameState,MapPoint},runtime::{Camera,MovementInputState,test_support::with_canvas,textures::GameplayTextures},server::ServerProjection};
use serde_json::json;
use sdl2::rect::Rect;
use std::path::PathBuf;

/// Sparse permitted own actor in a small periodic world, with no invented facts.
fn wrapped()->GameState {
    let projection:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","color_index":0_u8}],"world":{"width":20_u16,"height":12_u16,"coordinate_system":"cartesian","wrap_x":true,"wrap_y":true},"tiles":[{"id":"origin","x":0_u16,"y":0_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"own","owner_id":"human","type_id":"UNIT_UNSUPPORTED_RENDER_FIXTURE","tile_id":"origin"}]})).expect("explicit viewer fixture");
    let mut state=GameState::from_server_projection(&projection,1_u8,42_u64);state.popups.clear();state
}

/// Periodic domains translate the same already-grouped poses, not full model scans.
#[test]
fn wrapped_scene_prepares_primary_units_and_membership_only_once() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let state=wrapped();
    let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(0_u16,0_u16));
    assert!(camera.copies().len()>1_usize,"fixture really exercises periodic domains");
    let mut textures=GameplayTextures::without_assets_for_test();stacks::work(true);
    let scene=stacks::prepare_scene(&mut textures,&state,&camera,&MovementInputState::default()).expect("current source scene");
    assert!(!scene.is_empty(),"actual on-screen own glyph remains drawable");
    assert_eq!(stacks::work(false),(1_u32,1_u32),"one source/membership/pose preparation across all wrapped domains");
}

/// Publishing own hit descriptors must not instantiate distant wrapped glyphs.
#[test]
fn offscreen_wrapped_actor_instances_do_not_produce_native_hit_work() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let state=wrapped();
    let camera=Camera::centered_on_selected(&state);let mut textures=GameplayTextures::without_assets_for_test();
    let targets=super::super::actor_hit_targets(&mut textures,&state,&camera,&MovementInputState::default()).expect("source fallback picking");
    let screen=Rect::new(0_i32,0_i32,800_u32,600_u32);
    assert!(!targets.is_empty(),"on-screen source fallback actor is not culled");
    assert!(targets.iter().all(|target|Rect::new(target.bounds.x,target.bounds.y,target.bounds.width,target.bounds.height).has_intersection(screen)),"provably distant wrapped boxes must not be realized or published");
}

/// Returned descriptors are exactly the opaque source samples just painted.
#[test]
fn painted_frame_returns_identical_source_masks_and_picking_order_without_resampling() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let mut state=wrapped();state.viewer.as_mut().ok_or("explicit viewer")?.units[0_usize].type_id="UNIT_WARRIOR".to_owned();
        let camera=Camera::centered_on_selected(&state);let input=MovementInputState::default();let ui=crate::gameplay::ui_model::InGameUiModel::default();let mut frame=crate::gameplay::runtime::frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let actual=crate::gameplay::runtime::frame::draw_presented(canvas,&mut frame,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let expected=super::super::actor_hit_targets(&mut textures,&state,&camera,&input).map_err(|error|error.to_string())?;
        assert_eq!(actual,expected,"same source mask/alpha/facing/canonical ID/current pixel bounds and global depth order");
        assert!(actual.iter().all(|target|target.mask.is_some()),"exercise real original SPR masks, not neutral fallback boxes");
        Ok(())
    });
    assert!(result.is_ok(),"actual shared paint/pick descriptors: {result:?}");
}

/// Real production frame/picking publication must consume one prepared scene each.
#[test]
fn actual_gameplay_draw_and_picking_share_one_scene_per_presented_frame() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let config=crate::gameplay::SinglePlayerLaunchConfig {installation_root:PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2"),setup:crate::gameplay::setup::GameSetup::default(),seed:42_u64,server:crate::gameplay::server::ServerConfig::disabled_for_test(),graphics:crate::config::ctp2_options::Ctp2GraphicsOptions::default()};
        let mut events=canvas.window().subsystem().sdl().event_pump()?;stacks::work(true);
        let outcome=crate::gameplay::runtime::session::run_sdl_game_on_canvas(&config,canvas,&mut events,Some(2_u32),None,&mut crate::config::ctp2_options::Ctp2DisplayMode::Windowed,&mut crate::config::ctp2_options::ui_scale::UiScale::default(),&mut false,None).map_err(|error|error.to_string())?;
        assert_eq!(outcome,crate::gameplay::GameplayOutcome::Closed,"bounded deterministic native frame diagnostic");
        assert_eq!(stacks::work(false).0,2_u32,"two actual draw/present transactions, not separate draw and picking scene rebuilds");
        Ok(())
    });
    assert!(result.is_ok(),"shared actual native frame preparation: {result:?}");
}
