//! Actual native detour/offset/frontier rendering from the server wire model, no services/files.
use super::tests::fixture;
use crate::gameplay::{model::MapPoint,runtime::{movement::begin_or_activate_unit_drag,test_support::with_canvas,textures::GameplayTextures,render,cursor::{CursorKind,cursor_for_frame}},server::route_preview::{ASSUMPTION,VERSION,Scope,Response}};
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use serde_json::json;
use sdl2::{pixels::PixelFormatEnum,rect::Rect,render::Canvas,video::Window};

/// Direct actual server result shape; every offset is supplied, not calculated in the client.
pub(super) fn body()->serde_json::Value {json!({"version":VERSION,"player_id":"account-7","unit_id":"mover","member_ids":["mover"],"revision":7_i64,"content_hash":"pin","turn":2_u32,"origin_tile_id":"t0-1","target_x":4_u16,"target_y":1_u16,"status":"complete","assumption":ASSUMPTION,"legs":[{"tile_id":"t1-0","x":1_u16,"y":0_u16,"owner_turn_offset":0_u32},{"tile_id":"t2-0","x":2_u16,"y":0_u16,"owner_turn_offset":0_u32},{"tile_id":"t3-0","x":3_u16,"y":0_u16,"owner_turn_offset":1_u32},{"tile_id":"t4-1","x":4_u16,"y":1_u16,"owner_turn_offset":1_u32}]})}
/// One actual native sample, never a screenshot file or production-derived expected path.
fn rgb(canvas:&Canvas<Window>,point:(i32,i32))->Result<[u8;3],String> {let bytes=canvas.read_pixels(Some(Rect::new(point.0,point.1,1_u32,1_u32)),PixelFormatEnum::RGBA32)?;bytes[..3_usize].try_into().map_err(|error:core::array::TryFromSliceError|error.to_string())}
#[test]
fn native_route_forecast_paints_actual_detour_legs_and_server_turn_colors_not_the_water_vector() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let (mut state,ui,camera,mut input)=fixture(true);let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        assert!(begin_or_activate_unit_drag(&mut state,&mut input,MapPoint::new(0_u16,1_u16)),"activate");input.preview_path_to(&state,MapPoint::new(4_u16,1_u16));render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        let water=camera.tile_click_center_to_screen(MapPoint::new(2_u16,1_u16));let water_before=rgb(canvas,water)?;let origin=camera.tile_click_center_to_screen(MapPoint::new(0_u16,1_u16));let first_mid=(origin.0.saturating_add(47_i32),origin.1);let future=camera.tile_click_center_to_screen(MapPoint::new(2_u16,0_u16));let future_mid=(future.0.saturating_add(23_i32),future.1.saturating_add(12_i32));
        let scope=Scope::capture(44_i64,71_i64,state.viewer.as_ref().ok_or("viewer")?,"mover",MapPoint::new(4_u16,1_u16)).map_err(|error|error.to_string())?;let forecast=serde_json::from_value::<Response>(body()).map_err(|error|error.to_string())?.validate(scope.clone(),&AtomicBool::new(false)).map_err(|error|error.to_string())?;input.route.begin(scope);assert!(input.route.deliver(Arc::new(forecast)),"bound result");render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        assert_eq!(rgb(canvas,first_mid)?,[0_u8,255_u8,0_u8],"server first known diagonal pair is horizontal on the isometric map and uses current budget green");assert_eq!(rgb(canvas,future_mid)?,[255_u8,255_u8,0_u8],"supplied offset1, not local tile cost/step count, supplies future yellow");assert_eq!(rgb(canvas,water)?,water_before,"no origin-to-destination line through the known water obstacle");let arrival=camera.tile_click_center_to_screen(MapPoint::new(4_u16,1_u16));assert_eq!(rgb(canvas,(future.0.saturating_sub(6_i32),future.1.saturating_sub(6_i32)))?,[0_u8,255_u8,0_u8],"actual supplied turn boundary paints source green turn box off the route stroke");assert_eq!(rgb(canvas,(arrival.0.saturating_sub(6_i32),arrival.1.saturating_sub(6_i32)))?,[255_u8,255_u8,0_u8],"complete arrival paints source future turn box, not just line artwork");
        let mut pointer=ui;pointer.hovered_tile=Some(MapPoint::new(4_u16,1_u16));pointer.pointer=Some(camera.tile_click_center_to_screen(MapPoint::new(4_u16,1_u16)));assert_eq!(cursor_for_frame(&state,&pointer,&input),CursorKind::Move,"complete current forecast is a valid-looking destination, not execution authority");Ok(())
    });assert!(result.is_ok(),"native actual route legs: {result:?}");
}
#[test]
fn partial_unknown_blocked_and_unavailable_route_states_never_extend_a_known_frontier() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        for status in ["partial","unknown","blocked","unavailable"] {
            let (mut state,mut ui,camera,mut input)=fixture(true);if matches!(status,"partial"|"unknown") {state.viewer.as_mut().ok_or("viewer")?.tiles.iter_mut().find(|tile|tile.id=="t4-1").ok_or("target")?.stale=true;}
            assert!(begin_or_activate_unit_drag(&mut state,&mut input,MapPoint::new(0_u16,1_u16)),"activate");input.preview_path_to(&state,MapPoint::new(4_u16,1_u16));render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let frontier=camera.tile_click_center_to_screen(MapPoint::new(3_u16,0_u16));let unquoted=(frontier.0,frontier.1.saturating_add(24_i32));let before=rgb(canvas,unquoted)?;let frontier_corner=(frontier.0.saturating_sub(6_i32),frontier.1.saturating_sub(6_i32));let corner_before=rgb(canvas,frontier_corner)?;
            let scope=Scope::capture(44_i64,71_i64,state.viewer.as_ref().ok_or("viewer")?,"mover",MapPoint::new(4_u16,1_u16)).map_err(|error|error.to_string())?;let mut response=body();response["status"]=json!(status);if status=="partial" {response["legs"].as_array_mut().ok_or("legs")?.pop();}else{response["legs"]=json!([]);}
            let forecast=serde_json::from_value::<Response>(response).map_err(|error|error.to_string())?.validate(scope.clone(),&AtomicBool::new(false)).map_err(|error|error.to_string())?;input.route.begin(scope);assert!(input.route.deliver(Arc::new(forecast)),"bound result");render::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;assert_eq!(rgb(canvas,unquoted)?,before,"{status}: no line to unknown/unavailable/blocked destination and no invented arrival marker");assert_eq!(rgb(canvas,frontier_corner)?,corner_before,"{status}: last known point is not an invented arrival turn box");ui.hovered_tile=Some(MapPoint::new(4_u16,1_u16));ui.pointer=Some(camera.tile_click_center_to_screen(MapPoint::new(4_u16,1_u16)));assert_eq!(cursor_for_frame(&state,&ui,&input),if status=="blocked" {CursorKind::NoMove}else{CursorKind::Hand},"only explicit current blocked result is negative, not absence/partial/unsupported data");
        }Ok(())
    });assert!(result.is_ok(),"native explicit route outcomes: {result:?}");
}
