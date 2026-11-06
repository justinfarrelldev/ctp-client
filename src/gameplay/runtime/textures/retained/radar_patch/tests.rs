//! No original files/network: authored state, in-memory native SDL and original line oracle.
use crate::gameplay::{model::{GameState,MapPoint},runtime::{Camera,test_support::with_canvas,textures::{GameplayTextures,retained::ui},render::radar},ui_model::InGameUiModel};
use sdl2::pixels::{Color,PixelFormatEnum};
#[test]
fn camera_only_damage_updates_radar_not_whole_hud_with_identical_native_pixels() {
    let result=with_canvas((1920_u32,1080_u32),|canvas| {
        let mut screen=crate::gameplay::display::Scope::new((1920_u32,1080_u32));let creator=canvas.texture_creator();let mut state=GameState::new(64_u16,48_u16,1_u8,42_u64);state.popups.clear();
        for percent in [100_u16,175_u16] {
            screen.set_ui_scale(crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).ok_or("scale")?);
            let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut reference=GameplayTextures::with_creator_for_test(&creator);let camera=Camera::centered_on_selected(&state);let mut view=InGameUiModel{pointer:Some((500_i32,250_i32)),hovered_tile:Some(MapPoint::new(0_u16,0_u16)),..InGameUiModel::default()};let mut paints=0_u32;
            canvas.set_draw_color(Color::RGB(7_u8,11_u8,13_u8));canvas.clear();ui(canvas,&mut textures,&state,&view,&camera,None.into(),|target,textures|{paints=paints.saturating_add(1_u32);radar::draw_radar(target,textures,&state,&camera)}).map_err(|error|error.to_string())?;
            for (dx,dy) in [(94_i32,47_i32),(-61_i32,16_i32),(201_i32,-20_i32),(-117_i32,-35_i32),(0_i32,0_i32)] {
                let mut moved=camera;moved.pan_pixels(dx,dy);view.hovered_tile=Some(MapPoint::new(1_u16,0_u16));canvas.set_draw_color(Color::RGB(7_u8,11_u8,13_u8));canvas.clear();ui(canvas,&mut textures,&state,&view,&moved,None.into(),|target,textures|{paints=paints.saturating_add(1_u32);radar::draw_radar(target,textures,&state,&moved)}).map_err(|error|error.to_string())?;
                assert_eq!(paints,1_u32,"camera/unexplored-hover movement must not switch/repaint the full HUD");let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                canvas.set_draw_color(Color::RGB(7_u8,11_u8,13_u8));canvas.clear();crate::gameplay::runtime::ui_layer::draw(canvas,&mut reference,|target,art|radar::draw_radar(target,art,&state,&moved)).map_err(|error|error.to_string())?;let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"complete physical frame/source marker pixels match through original{percent}% UI composition and damage pan{dx},{dy}");
            }
            view.open_menu=Some(crate::gameplay::ui_model::MenuCategory::Options);
            for (dx,expected_paints) in [(1_i32,2_u32),(101_i32,3_u32)] {let mut moved=camera;moved.pan_pixels(dx,0_i32);ui(canvas,&mut textures,&state,&view,&moved,None.into(),|target,textures|{paints=paints.saturating_add(1_u32);radar::draw_radar(target,textures,&state,&moved)}).map_err(|error|error.to_string())?;assert_eq!(paints,expected_paints,"open source menus keep ordinary full UI composition, never overwrite an occluding window");}
        }Ok(())
    });assert!(result.is_ok(),"native radar damage vs full repaint: {result:?}");
}
