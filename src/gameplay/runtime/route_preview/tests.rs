//! Fileless forecast fixtures; no workers/services/files are created or altered.
use crate::gameplay::{model::{GameState,MapPoint,UnitId},runtime::{Camera,MovementInputState,movement::begin_or_activate_unit_drag,test_support::with_canvas,textures::GameplayTextures,render},server::ServerProjection,ui_model::InGameUiModel};
use serde_json::json;
use sdl2::pixels::PixelFormatEnum;

/// Public known detour with a water barrier; source server remains the only planner.
pub(super) fn fixture(advertised:bool)->(GameState,InGameUiModel,Camera,MovementInputState) {
    let tiles:Vec<_>=(0_u16..5_u16).flat_map(|x|(0_u16..3_u16).map(move|y|json!({"id":format!("t{x}-{y}"),"x":x,"y":y,"terrain":if(x,y)==(2_u16,1_u16){"TERRAIN_WATER_DEEP"}else{"TERRAIN_PLAINS"},"stale":false,"planning":{"cost":100_i64,"domains":[if(x,y)==(2_u16,1_u16){"sea"}else{"land"}],"accessible":true}}))).collect();
    let viewer:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":2_u32,"viewer_player_id":"account-7","players":[{"id":"account-7","nation_id":"ROMAN","color_index":0_u8}],"contract":{"version":2_u32,"features":{"retained_movement_orders":true,"unit_route_preview":advertised}},"world":{"min_x":0_u16,"min_y":0_u16,"width":5_u16,"height":3_u16,"wrap_x":false,"wrap_y":false},"rules":{"content_hash":"pin","movement":{"retail_movement_version":1_u8}},"tiles":tiles,"units":[{"id":"mover","owner_id":"account-7","type_id":"UNIT_WARRIOR","tile_id":"t0-1","movement":200_i16,"max_movement":300_i16,"first_move":true,"domain":"land"}],"action_intents":[{"route":"set-movement-order","command":"set-movement-order","entity_id":"mover","payload":{"unit_id":"mover"},"fields":["unit_id","target_x","target_y"]}],"legal_actions":[]})).expect("literal public route input contract");
    let mut state=GameState::from_server_projection(&viewer,1_u8,1_u64);state.popups.clear();assert!(state.select_unit(UnitId::from_server_id("mover")),"own subject");let camera=Camera::centered_on_selected(&state);(state,InGameUiModel::default(),camera,MovementInputState::default())
}
#[test]
fn advertised_route_preview_never_computes_a_straight_world_line_as_a_route() {
    let (mut state,_ui,_camera,mut input)=fixture(true);assert!(begin_or_activate_unit_drag(&mut state,&mut input,MapPoint::new(0_u16,1_u16)),"activate source mover");input.preview_path_to(&state,MapPoint::new(4_u16,1_u16));
    assert_eq!(input.planned_path(),&[MapPoint::new(4_u16,1_u16)],"retain only the user's coordinate intent while awaiting read-only forecast, never a local straight path through water");
}
#[test]
fn advertised_pending_route_has_no_fake_straight_yellow_leg_in_native_pixels() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let (mut state,ui,camera,mut input)=fixture(true);let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        assert!(begin_or_activate_unit_drag(&mut state,&mut input,MapPoint::new(0_u16,1_u16)),"activate");input.preview_path_to(&state,MapPoint::new(4_u16,1_u16));render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let pending=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        let yellow=|bytes:&[u8]|bytes.chunks_exact(4_usize).filter(|pixel|pixel[..3_usize]==[255_u8,255_u8,0_u8]).count();assert_eq!(yellow(&pending),yellow(&before),"advertised read pending/unavailable cannot display an invented origin-to-destination route");Ok(())
    });assert!(result.is_ok(),"native pending route forecast: {result:?}");
}
