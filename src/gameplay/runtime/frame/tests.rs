//! Native output paths and exact retained-scene damage, with no window/files/services.
use crate::{display::demand::Demand,gameplay::{runtime::{demand::{Inspection,Key},test_support::with_canvas,textures::GameplayTextures,MovementInputState,Camera,render},model::{GameState,MapPoint},server::ServerProjection,ui_model::InGameUiModel}};
use serde_json::json;
use sdl2::pixels::PixelFormatEnum;

/// Three separate source-permitted fallback bodies, not fabricated graphics/commands.
pub(super) fn scene()->Result<GameState,String> {
    let tiles:Vec<_>=(0_u16..16_u16).flat_map(|y|(0_u16..32_u16).map(move|x|json!({"id":format!("{x}:{y}"),"x":x,"y":y,"terrain":"TERRAIN_PLAINS"}))).collect();
    let units:Vec<_>=[3_u16,7_u16,11_u16].into_iter().enumerate().map(|(index,x)|json!({"id":format!("u{index}"),"type_id":"NO_ART","owner_id":"human","tile_id":format!("{x}:3"),"health":10_u16,"max_health":10_u16,"movement":100_u16})).collect();
    let viewer:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"human","world":{"width":32_u16,"height":16_u16,"coordinate_system":"cartesian"},"players":[{"id":"human","color_index":0_u8}],"tiles":tiles,"units":units})).map_err(|error|error.to_string())?;
    let mut state=GameState::from_server_projection(&viewer,1_u8,42_u64);state.popups.clear();state.filters.radar=false;state.selected_unit=None;Ok(state)
}

#[test]
fn one_changed_actor_repairs_only_its_old_new_source_region_and_keeps_all_current_hits() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=scene()?;let ui=InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(7_u16,3_u16));let mut input=MovementInputState::default();input.actors.enabled=false;let mut demand=Demand::<Key>::new();let mut target=super::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let first=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        let initial_hits=super::draw_inspected(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None,(&first,&demand)).map_err(|error|error.to_string())?;assert_eq!(initial_hits.len(),3_usize,"all actual own visible fallback bodies are present");first.presented(&mut demand);
        state.units[2_usize].position=MapPoint::new(12_u16,3_u16);state.viewer.as_mut().ok_or("source")?.units[2_usize].tile_id="12:3".to_owned();
        let changed=Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?;
        let request=changed.scene_request(&demand,&mut textures,None.into()).map_err(|error|error.to_string())?;assert!(matches!(request.damage,crate::gameplay::runtime::textures::retained::scene::Damage::Rect(_)),"a known local source body change must have a local repair plan");
        render::actors::paints(true);render::ui_paints(true);let hits=super::draw_inspected(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None,(&changed,&demand)).map_err(|error|error.to_string())?;
        assert_eq!(render::actors::paints(false),1_usize,"one local change must repaint ONE actor, not all three complete source bodies");assert_eq!(render::ui_paints(false),0_usize,"local map damage composites old UI pixels without repainting any original control");assert_eq!(hits.len(),3_usize,"unchanged actually retained pixels remain pickable at the current receipt");let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        let reference_hits=super::draw_presented(canvas,&mut target,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
        assert_eq!(actual,canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,"complete repaired output equals independent original full-frame painter");assert_eq!(hits,reference_hits,"same current source masks/bounds/order/identities, no stale lease or canonical fallback");Ok(())
    });assert!(result.is_ok(),"actual native scene repair and picking: {result:?}");
}

#[test]
fn exact_native_output_avoids_redundant_full_frame_target() {
    for (output,logical,expected) in [((1920_u32,1080_u32),(1920_u32,1080_u32),true),((800_u32,600_u32),(800_u32,600_u32),true),((1600_u32,1200_u32),(800_u32,600_u32),false),((640_u32,480_u32),(800_u32,600_u32),false),((0_u32,0_u32),(0_u32,0_u32),false)] {
        assert_eq!(super::direct_output(output,logical),expected,"native direct path must never downsample or change DPI/minimum-size fallback");
    }
}
