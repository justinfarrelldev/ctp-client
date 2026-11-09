//! Complete source sprites/shadows/labels/cursor/terrain/path repairs, no file writes.
use super::{draw_inspected,draw_presented,new_target};
use crate::{display::demand::Demand,gameplay::{display,model::{GameState,MapPoint,FogState},runtime::{Camera,MovementInputState,demand::{Inspection,Key},textures::GameplayTextures,test_support::with_canvas},ui_model::InGameUiModel}};
use sdl2::pixels::{Color,PixelFormatEnum};
use serde_json::json;
use std::path::Path;
/// Original source unit/city art and typed own observations, never a live server.
fn source_scene()->Result<GameState,String> {
    let base=super::tests::scene()?;let mut viewer=base.viewer.ok_or("source fixture")?;
    for unit in &mut viewer.units {unit.type_id="UNIT_WARRIOR".to_owned();}
    viewer.cities.push(serde_json::from_value(json!({"id":"own-city","owner_id":"human","tile_id":"4:5","population":2_u32,"name":"Original","queue":[{"id":"UNIT_WARRIOR"}]})).map_err(|error|error.to_string())?);
    let mut state=GameState::from_server_projection(&viewer,1_u8,42_u64);state.popups.clear();state.selected_unit=None;state.selected_city=None;state.filters.radar=false;Ok(state)
}
/// Every complete image/terminal state and current descriptor matches independent full paint.
#[test]
fn retained_scene_repairs_original_source_layers_across_ui_scales_and_global_fallbacks() {
    let result=with_canvas((1600_u32,1200_u32),|canvas| {
        let _scope=display::Scope::new((1600_u32,1200_u32));let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&root,&creator,true).map_err(|error|error.to_string())?;let ttf=sdl2::ttf::init().map_err(|error|error.to_string())?;let font=crate::gameplay::runtime::load_gameplay_font(&ttf,Some(&root)).ok_or("original source map font")?;let mut target=new_target(&creator,canvas).map_err(|error|error.to_string())?;
        for (percent,wrapped) in [(100_u16,false),(175_u16,false),(200_u16,false),(100_u16,true),(175_u16,true),(200_u16,true)] {
            let mut state=source_scene()?;if wrapped {let world=state.viewer.as_mut().and_then(|viewer|viewer.interface.world.as_mut()).ok_or("public world")?;world.wrap_x=true;world.wrap_y=true;}let mut ui=InGameUiModel::default();ui.management.ui_scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).ok_or("source UI scale")?;let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(7_u16,3_u16));let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();
            let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;draw_inspected(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,Some(&font),(&first,&demand)).map_err(|error|error.to_string())?;first.presented(&mut demand);
            for case in 0_u8..26_u8 {
                match case {
                    0_u8|18_u8=>{canvas.set_draw_color(Color::MAGENTA);canvas.clear();demand.invalidate();},
                    1_u8=>state.viewer.as_mut().ok_or("viewer")?.units[2_usize].facts["health"]=json!(3_u8),
                    2_u8=>{state.units[2_usize].position=MapPoint::new(12_u16,3_u16);state.viewer.as_mut().ok_or("viewer")?.units[2_usize].tile_id="12:3".to_owned();},
                    3_u8=>ui.hovered_tile=Some(MapPoint::new(7_u16,3_u16)),
                    4_u8=>ui.hovered_tile=Some(MapPoint::new(8_u16,3_u16)),
                    5_u8|6_u8=>{let _ui_scope=display::UiScope::new(ui.management.ui_scale);ui.pointer=Some(display::ui_point(400_i32.saturating_add(i32::from(case.saturating_sub(5_u8))),500_i32));},
                    7_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].facts["name"]=json!("Changed source city"),
                    8_u8=>state.viewer.as_mut().ok_or("viewer")?.cities[0_usize].population=5_u32,
                    9_u8=>state.tiles[3_usize.saturating_mul(32_usize).saturating_add(7_usize)].good_id=Some("TERRAIN_DESERT_GOOD_ONE".to_owned()),
                    10_u8=>state.tiles[3_usize.saturating_mul(32_usize).saturating_add(7_usize)].good_id=None,
                    11_u8=>state.tiles[3_usize.saturating_mul(32_usize).saturating_add(6_usize)].fog=FogState::Explored,
                    12_u8=>state.selected_unit=Some(state.units[0_usize].id),
                    13_u8=>state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders.push(serde_json::from_value(json!({"unit_id":"u0","target_x":8_u16,"target_y":5_u16,"command_id":"original-opaque"})).map_err(|error|error.to_string())?),
                    14_u8=>state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders[0_usize].target_y=4_u16,
                    15_u8=>state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders[0_usize].command_id="metadata-only-current-command".to_owned(),
                    16_u8=>state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders.clear(),
                    17_u8=>camera.pan_pixels(32_i32,0_i32),
                    19_u8=>state.filters.grid= !state.filters.grid,
                    21_u8=>{state.units[2_usize].position=MapPoint::new(7_u16,3_u16);state.viewer.as_mut().ok_or("viewer")?.units[2_usize].tile_id="7:3".to_owned();},
                    22_u8=>state.units[1_usize].alive=false,
                    23_u8=>{state.viewer.as_mut().ok_or("viewer")?.units[2_usize].facts["fortified"]=json!(true);},
                    24_u8=>{input.actors.enabled=true;input.actors.begin_frame(202_u64);},
                    25_u8=>{state.selected_unit=None;state.selected_city=state.cities.first().map(|city|city.id);},
                    _=>ui.sound_random=ui.sound_random.wrapping_add(1_u32),
                }
                let inspected=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(1600_u32,1200_u32)).map_err(|error|error.to_string())?;
                let hits=draw_inspected(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,Some(&font),(&inspected,&demand)).map_err(|error|error.to_string())?;
                let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;let terminal=(canvas.draw_color(),canvas.blend_mode(),canvas.scale(),canvas.viewport(),canvas.clip_rect(),canvas.logical_size());
                let reference=draw_presented(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,Some(&font)).map_err(|error|error.to_string())?;let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                assert_eq!(actual.iter().zip(&expected).position(|(actual,expected)|actual!=expected),None,"complete original-art scene scale{percent} wrapped{wrapped} case{case}");assert_eq!(hits,reference,"actual current source descriptors scale{percent} wrapped{wrapped} case{case}");assert_eq!(terminal,(canvas.draw_color(),canvas.blend_mode(),canvas.scale(),canvas.viewport(),canvas.clip_rect(),canvas.logical_size()),"terminal renderer state scale{percent} wrapped{wrapped} case{case}");inspected.presented(&mut demand);
            }
        }Ok(())
    });assert!(result.is_ok(),"native retained source scene/regional repair: {result:?}");
}
