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
        let camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();input.actors.enabled=false;
        let mut demand=Demand::<Key>::new();
        Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.presented(&mut demand);
        input.actors.begin_frame(500_u64);
        assert!(!Inspection::capture(&demand,&mut textures,&state,&ui,&camera,&input,(800_u32,600_u32)).map_err(|error|error.to_string())?.needs(&demand),"clock bookkeeping alone is not visual damage");
        state.gold=state.gold.saturating_add(1_i32);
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
