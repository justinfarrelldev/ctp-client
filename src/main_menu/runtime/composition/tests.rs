//! Real menu-frame cache counters, semantic events and pixels; all SDL stays dummy.
use super::super::{frame::draw_current_menu,load_menu_textures,shell_runtime::ShellRuntimeState};
use crate::{gameplay::runtime::test_support::with_canvas,main_menu::MainMenuModel};
use std::path::PathBuf;
#[test]
fn identical_menu_frames_paint_art_and_text_only_once() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let model=MainMenuModel::ctp2_landing(PathBuf::from("fileless-menu-cache"));
        let textures=load_menu_textures(&creator,&model);let state=ShellRuntimeState::new();
        for _frame in 0_u8..3_u8 {draw_current_menu(canvas,&creator,&textures,&model,&state,-1_i32,-1_i32,None,None).map_err(|error|error.to_string())?;}
        assert_eq!(textures.composition.borrow().paint_count(),1_u32,"warm frames must not rebuild targets/art/text");Ok(())
    });
    assert!(result.is_ok(),"native retained menu: {result:?}");
}

#[test]
fn menu_hover_font_generation_and_exact_options_invalidate_only_visual_changes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let model=MainMenuModel::ctp2_landing(PathBuf::from("fileless-menu-cache"));let textures=load_menu_textures(&creator,&model);let mut state=ShellRuntimeState::new();
        let mut fonts=super::super::text::MenuFontCache::new(None,&model.installation_root);
        let rect=super::super::frame::button_render_geometry(model.buttons[0_usize].rect,model.buttons[0_usize].style.id,true,-1_i32,-1_i32).interaction_rect();
        let point=(rect.x.saturating_add(i32::try_from(rect.width.div_euclid(2_u32)).map_err(|error|error.to_string())?),rect.y.saturating_add(i32::try_from(rect.height.div_euclid(2_u32)).map_err(|error|error.to_string())?));
        for mouse in [(-1_i32,-1_i32),point,(point.0.saturating_add(1_i32),point.1)] {
            draw_current_menu(canvas,&creator,&textures,&model,&state,mouse.0,mouse.1,fonts.font_for_point_size(13_u16),None).map_err(|error|error.to_string())?;
        }
        assert_eq!(textures.composition.borrow().paint_count(),2_u32,"within-button motion is not a new hover image");
        draw_current_menu(canvas,&creator,&textures,&model,&state,point.0,point.1,fonts.font_for_point_size(14_u16),None).map_err(|error|error.to_string())?;
        let mut replacement=super::super::text::MenuFontCache::new(None,&model.installation_root);
        draw_current_menu(canvas,&creator,&textures,&model,&state,point.0,point.1,replacement.font_for_point_size(14_u16),None).map_err(|error|error.to_string())?;
        assert_eq!(textures.composition.borrow().paint_count(),4_u32,"size and owner recreation invalidate without font-pointer ABA");
        state.open_single_player();
        draw_current_menu(canvas,&creator,&textures,&model,&state,point.0,point.1,replacement.font_for_point_size(14_u16),None).map_err(|error|error.to_string())?;
        assert_eq!(textures.composition.borrow().paint_count(),5_u32,"screen navigation repaints");Ok(())
    });
    assert!(result.is_ok(),"menu paint dependencies: {result:?}");
}

#[test]
fn failed_menu_composition_never_publishes_partial_pixels_as_a_warm_frame() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let model=MainMenuModel::ctp2_landing(PathBuf::from("fileless-menu-cache"));let state=ShellRuntimeState::new();let mut cache=super::Cache::default();
        let key=super::Key::capture(canvas,&model,&state,(-1_i32,-1_i32),None.into());
        let failed=cache.draw(canvas,&creator,key.clone(),|_,_|Err(super::super::runtime_error("injected menu paint failure".to_owned())));
        assert!(failed.is_err(),"do not turn a failed renderer paint into success");
        cache.draw(canvas,&creator,key,|target,_|{target.set_draw_color(sdl2::pixels::Color::RGB(1_u8,2_u8,3_u8));Ok(())}).map_err(|error|error.to_string())?;
        assert_eq!(cache.paint_count(),1_u32,"same inputs must repaint after a failed attempt");Ok(())
    });
    assert!(result.is_ok(),"menu error publication: {result:?}");
}

/// Resolve exact accessible action geometry for the real native shell dispatcher.
fn activate(state:&mut ShellRuntimeState,screen:crate::main_menu::shell::ShellScreenId,action:crate::main_menu::shell::ShellAction) {
    let source=crate::main_menu::shell::screen_for_test_defaults(screen);let control=source.controls().iter().find(|control|control.action()==Some(action)).expect("accessible source action");let rect=control.rect();let parent=source.rect();
    let response=state.click_shell(parent.x.saturating_add(rect.x).saturating_add(3_i32),parent.y.saturating_add(rect.y).saturating_add(3_i32));
    assert!(response.action.is_none(),"nonterminal source navigation/focus must not launch or quit");
}

#[test]
fn cached_menu_frames_equal_cold_paint_after_hover_typing_navigation_and_resize() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let model=MainMenuModel::ctp2_landing(PathBuf::from("fileless-menu-cache"));let cached=load_menu_textures(&creator,&model);let cold=load_menu_textures(&creator,&model);let mut state=ShellRuntimeState::new();
        for step in 0_u8..7_u8 {
            if step==2_u8 {state.open_single_player();activate(&mut state,crate::main_menu::shell::ShellScreenId::SinglePlayerHub,crate::main_menu::shell::ShellAction::Navigate(crate::main_menu::shell::ShellScreenId::NewGame));}
            if step==3_u8 {activate(&mut state,crate::main_menu::shell::ShellScreenId::NewGame,crate::main_menu::shell::ShellAction::FocusLeaderName);state.handle_text_input("Native retained leader");}
            if step==4_u8 {canvas.window_mut().set_size(1024_u32,768_u32).map_err(|error|error.to_string())?;}
            let point=if step==1_u8 {(720_i32,570_i32)}else{(-1_i32,-1_i32)};
            draw_current_menu(canvas,&creator,&cached,&model,&state,point.0,point.1,None,None).map_err(|error|error.to_string())?;
            let actual=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
            *cold.composition.borrow_mut()=super::Cache::default();
            draw_current_menu(canvas,&creator,&cold,&model,&state,point.0,point.1,None,None).map_err(|error|error.to_string())?;
            let expected=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
            assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"cold/cached complete menu pixels step{step}");
        }
        assert!(state.leader_name_for_test().contains("Native retained leader"),"typing really reached the focused source field");Ok(())
    });
    assert!(result.is_ok(),"menu pixel/input/resize contract: {result:?}");
}

