//! Root visual dependencies against full forced original-art frames, never services/files.
use super::{Inspection,Key};
use crate::{display::demand::Demand,gameplay::{display,model::{GameState,MapPoint},runtime::{Camera,MovementInputState,frame,test_support::with_canvas,textures::GameplayTextures},server::ServerProjection,ui_model::InGameUiModel}};
use serde_json::json;
use sdl2::pixels::PixelFormatEnum;
use std::path::Path;

/// Explicit received values, including a real current city caption/head queue.
fn fixture()->Result<GameState,String> {
    let source:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","color_index":0_u8}],"world":{"width":8_u16,"height":8_u16,"coordinate_system":"cartesian"},"tiles":[{"id":"from","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"},{"id":"to","x":4_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"warrior","owner_id":"human","type_id":"UNIT_WARRIOR","tile_id":"from","health":10_u16,"max_health":10_u16,"movement":100_u16,"max_movement":100_u16}],"cities":[{"id":"own-city","owner_id":"human","tile_id":"to","population":1_u32,"name":"Original","queue":[{"id":"UNIT_WARRIOR"}]}]})).map_err(|error|error.to_string())?;
    let mut state=GameState::from_server_projection(&source,1_u8,42_u64);state.popups.clear();Ok(state)
}
/// Ordinary draw-irrelevant source facts never suppress an actual city/good/HP/text change.
#[test]
fn root_demand_matches_complete_forced_source_pixels_for_city_resource_and_metadata_changes() {
    let result=with_canvas((1600_u32,1200_u32),|canvas| {
        let _scope=display::Scope::new((1600_u32,1200_u32));let creator=canvas.texture_creator();let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let mut textures=GameplayTextures::load(&root,&creator,true).map_err(|error|error.to_string())?;let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        for percent in [100_u16,175_u16,200_u16] {
            for case in 0_u8..12_u8 {
                let mut state=fixture()?;let mut ui=InGameUiModel::default();ui.management.ui_scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).ok_or("source scale")?;let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(4_u16,3_u16));let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();
                let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;let targets=frame::draw_presented(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;input.record_presented(&state,targets);let before=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;first.presented(&mut demand);
                match case {
                    0_u8=>state.viewer.as_mut().ok_or("viewer")?.units[0_usize].facts["unknown_bookkeeping"]=json!(9_u8),
                    1_u8=>state.viewer.as_mut().ok_or("viewer")?.revision=8_i64,
                    2_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].facts["name"]=json!("Changed"),
                    3_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].population=4_u32,
                    4_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].facts["queue"]=json!([{ "id":"UNIT_ARCHER"}]),
                    5_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].facts["queue"].as_array_mut().ok_or("head queue")?.push(json!({"id":"UNIT_ARCHER"})),
                    6_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].facts["unknown_report"]=json!({"opaque":true}),
                    7_u8=>state.tiles[3_usize.saturating_mul(usize::from(state.width)).saturating_add(3_usize)].good_id=Some("TERRAIN_DESERT_GOOD_ONE".to_owned()),
                    8_u8=>ui.sound_random=ui.sound_random.wrapping_add(1_u32),
                    9_u8=>state.units[0_usize].movement_points=99_i16,
                    10_u8=>state.viewer.as_mut().ok_or("viewer")?.units[0_usize].facts["health"]=json!(3_u8),
                    _=>state.viewer.as_mut().ok_or("viewer")?.tiles[0_usize].facts["unknown_observation"]=json!(9_u8),
                }
                let mut inspected=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;inspected.refresh_picking(&demand,&state,&ui,&mut input);let needed=inspected.needs(&demand);
                frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;let after=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;let pixels_changed=after!=before;
                let relevant=matches!(case,2_u8|3_u8|4_u8|7_u8|10_u8);
                assert_eq!(pixels_changed,relevant,"actual whole original source image scale{percent} case{case}");assert_eq!(needed,relevant,"root demand may skip ONLY proved unchanged actual source pixels scale{percent} case{case}");
            }
        }Ok(())
    });assert!(result.is_ok(),"root complete source composition dependency proof: {result:?}");
}
