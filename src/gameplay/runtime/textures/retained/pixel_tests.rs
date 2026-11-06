//! Complete frame bytes, not only successful-cache work counters; no files/assets/services.
use crate::gameplay::{display,model::{GameState,FogState,TerrainKind,MapPoint},runtime::{Camera,MovementInputState,render,test_support::with_canvas,textures::{GameplayTextures,texture_from_pixels},cursor::CursorKind},ui_model::InGameUiModel};
use crate::config::ctp2_options::ui_scale::UiScale;
use sdl2::pixels::PixelFormatEnum;

#[test]
fn cached_native_frames_equal_cold_frames_with_cursor_model_camera_and_scale_changes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();
        let mut cached=GameplayTextures::with_creator_for_test(&creator);let mut cold=GameplayTextures::with_creator_for_test(&creator);
        for textures in [&mut cached,&mut cold] {
            let cursor=texture_from_pixels(&creator,3_u32,3_u32,&[255_u8;36_usize],12_usize).map_err(|error|error.to_string())?;
            textures.cursors.insert(CursorKind::Hand,cursor);
        }
        let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);state.popups.clear();
        let mut camera=Camera::centered_on_selected(&state);let mut view=InGameUiModel::default();let mut input=MovementInputState::default();let mut previous=None;
        for percent in [100_u16,175_u16] {
            view.management.ui_scale=UiScale::from_percent(percent).ok_or("source scale")?;
            for step in 0_u8..7_u8 {
                if step==2_u8 {view.pointer=Some((50_i32,70_i32));}
                if step==3_u8 {view.pointer=Some((54_i32,74_i32));}
                if step==4_u8 {state.tiles[0_usize].fog=FogState::Visible;state.tiles[0_usize].terrain=TerrainKind::Desert;}
                if step==5_u8 {camera.pan_pixels(17_i32,23_i32);}
                if step==6_u8 {view.hovered_tile=Some(MapPoint::new(2_u16,3_u16));}
                input.actors.begin_frame(u64::from(step).saturating_mul(100_u64));
                render::draw_frame(canvas,&mut cached,&state,&view,&camera,&input,None).map_err(|error|error.to_string())?;
                let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                cold.retained=super::Layers::default();
                render::draw_frame(canvas,&mut cold,&state,&view,&camera,&input,None).map_err(|error|error.to_string())?;
                let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                let mismatch=actual.iter().zip(&expected).position(|(left,right)|left!=right);
                assert_eq!(mismatch,None,"cached frame must equal independently cold painting at source scale{percent}, step{step}");
                if step==3_u8 {assert!(previous.as_ref().is_some_and(|pixels|pixels!=&actual),"cursor must move despite warm UI/ground");}
                previous=Some(actual);
            }
        }
        Ok(())
    });
    assert!(result.is_ok(),"full retained native frames: {result:?}");
}
