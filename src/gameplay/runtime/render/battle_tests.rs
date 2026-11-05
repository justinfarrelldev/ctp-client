//! Original Battle View art/SPR pixels and native accessible lifecycle; no writes.
use crate::gameplay::{assets::{layout::LayoutBook,PICTURE_ARCHIVE,rim::load_rim_rgba_entry},display,model::GameState,runtime::{Camera,MovementInputState,snapshot::battle_fixture,test_support::with_canvas,textures::GameplayTextures},ui_model::InGameUiModel};
use sdl2::{event::{Event,WindowEvent},keyboard::{Keycode,Mod},pixels::{Color,PixelFormatEnum},mouse::MouseButton};
use std::path::Path;

#[test]
fn battle_view_native_skin_scenery_and_original_attack_frames_are_deterministic() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=display::Scope::new((800_u32,600_u32));let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let book=LayoutBook::load(&root).map_err(|error|error.to_string())?;let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&root,&creator,true).map_err(|error|error.to_string())?;
        let mut frames=Vec::new();for elapsed in [0_u64,300_u64,300_u64] {let view=battle_fixture::view(&mut textures,&book,elapsed,false).map_err(|error|error.to_string())?;canvas.set_draw_color(Color::RGB(12_u8,23_u8,34_u8));canvas.clear();super::battle::draw(canvas,&mut textures,&book,&view,None.into()).map_err(|error|error.to_string())?;frames.push(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?);}
        if frames[1_usize]!=frames[2_usize] {return Err("same explicit clock must produce byte-identical Battle View".to_owned());}
        let corner=load_rim_rgba_entry(&root,PICTURE_ARCHIVE,"uptg03a.rim",Some((248_u8,0_u8,248_u8))).map_err(|error|error.to_string())?;
        for y in 0_usize..14_usize {for x in 0_usize..14_usize {let source=y.saturating_mul(corner.pitch).saturating_add(x.saturating_mul(4_usize));let dest=y.saturating_add(29_usize).saturating_mul(800_usize).saturating_add(x.saturating_add(24_usize)).saturating_mul(4_usize);if corner.data[source.saturating_add(3_usize)]==255_u8&&frames[0_usize][dest..dest.saturating_add(3_usize)]!=corner.data[source..source.saturating_add(3_usize)] {return Err("original native gold corner changed".to_owned());}}}
        let background=load_rim_rgba_entry(&root,PICTURE_ARCHIVE,"upbg002.rim",None).map_err(|error|error.to_string())?;let source=10_usize.saturating_mul(background.pitch).saturating_add(40_usize);let dest=184_usize.saturating_mul(800_usize).saturating_add(51_usize).saturating_mul(4_usize);if frames[0_usize][dest..dest.saturating_add(3_usize)]!=background.data[source..source.saturating_add(3_usize)] {return Err("original plains scenery pixel changed".to_owned());}
        let changed=(280_usize..450_usize).any(|y|(300_usize..480_usize).any(|x| {let index=y.saturating_mul(800_usize).saturating_add(x).saturating_mul(4_usize);frames[0_usize][index..index.saturating_add(3_usize)]!=frames[1_usize][index..index.saturating_add(3_usize)]}));if !changed {return Err("native SPR attack animation did not advance with supplied clock".to_owned());}
        if frames[0_usize][..3_usize]!=[12_u8,23_u8,34_u8] {return Err("battle window altered outside pixels".to_owned());}Ok(())
    });assert!(result.is_ok(),"source battle art/action readback: {result:?}");
}
#[test]
fn battle_view_native_modal_close_cancels_capture_and_blocks_gameplay_without_changing_state() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=display::Scope::new((800_u32,600_u32));let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let book=LayoutBook::load(&root).map_err(|error|error.to_string())?;let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&root,&creator,true).map_err(|error|error.to_string())?;
        let mut ui=InGameUiModel {battle:Some(battle_fixture::view(&mut textures,&book,0_u64,false).map_err(|error|error.to_string())?),..InGameUiModel::default()};let mut state=GameState::new(16_u16,12_u16,1_u8,1_u64);state.popups.clear();let before=state.clone();let mut camera=Camera::centered_on_selected(&state);let mut input=MovementInputState::default();
        let (_,exit)=ui.battle.as_ref().ok_or("view")?.layout().node("ExitButton",display::size()).ok_or("exit")?;
        let button=|down:bool|if down {Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x:exit.x,y:exit.y}}else{Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x:exit.x,y:exit.y}};
        for event in [button(true),Event::Window {timestamp:0_u32,window_id:0_u32,win_event:WindowEvent::FocusLost},button(false)] {assert!(crate::gameplay::runtime::handle_event(&event,&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"battle owns event");}assert!(!ui.battle.as_ref().ok_or("view")?.closed(),"focus loss canceled native press");
        for code in [Keycode::RETURN,Keycode::TAB,Keycode::RETURN] {let event=Event::KeyDown {timestamp:0_u32,window_id:0_u32,keycode:Some(code),scancode:None,keymod:Mod::NOMOD,repeat:false};assert!(crate::gameplay::runtime::handle_event(&event,&mut state,&mut ui,&mut camera,&mut input,None).is_none(),"native accessible input");}
        assert!(ui.battle.as_ref().ok_or("view")?.closed(),"focused Enter dismisses source window");assert_eq!(state,before,"cannot end turn, retreat, fight or change canonical HP");Ok(())
    });assert!(result.is_ok(),"native battle modal lifecycle: {result:?}");
}
