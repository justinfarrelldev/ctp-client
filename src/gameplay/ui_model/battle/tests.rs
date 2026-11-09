//! Source geometry and strict presentation boundaries, no server/game-state writes.
use super::{Action,Frame,Layout,Participant,Side};
use crate::gameplay::assets::layout::LayoutBook;
use std::path::Path;
/// Explicitly synthetic authorized-frame fixture, never a projected hidden roster.
fn actor(side:Side)->Participant {Participant {token:if side==Side::Attacker {"attacker"}else{"defender"}.to_owned(),side,column:0_u8,row:3_u8,sprite:3_u16,unit_type:"UNIT_WARRIOR".to_owned(),event:1_u64,action:Action::Attack,elapsed_ms:0_u64,health:Some(1000_u16)}}
/// Source terrain1/plains and visible Roman/barbarian identities for layout tests.
fn frame()->Frame {Frame {attackers:"Romans".to_owned(),defenders:"Barbarians".to_owned(),attacker_color:1_u8,defender_color:0_u8,terrain:1_u8,split:false,city:None,bonuses:[None;4_usize],actors:vec![actor(Side::Attacker),actor(Side::Defender)]}}
#[test]
fn battle_view_source_projection_and_layout_match_released_constants() {
    assert_eq!(actor(Side::Attacker).position(),(279_i32,177_i32),"front/center attacker anchor");assert_eq!(actor(Side::Defender).position(),(337_i32,143_i32),"front/center defender anchor");
    let book=LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only layouts");
    let layout=Layout::new(&book,|_name|Some((22_u32,20_u32))).expect("original BattleViewWindow dependencies loaded");
    let bounds=layout.bounds((800_u32,600_u32));assert_eq!((bounds.x,bounds.y,bounds.width,bounds.height),(24_i32,29_i32,752_u32,542_u32),"native C3Window bounds");
    let (_,area)=layout.node("BattleViewArea",(800_u32,600_u32)).expect("surface");assert_eq!((area.x,area.y,area.width,area.height),(41_i32,174_i32,718_u32,380_u32),"source surface not screenshot guesses");
    let (_,exit)=layout.node("ExitButton",(800_u32,600_u32)).expect("close control");assert_eq!((exit.x,exit.y),(728_i32,47_i32),"source exit placement");
}
#[test]
fn battle_view_controls_share_semantic_native_close_and_never_authorize_retreat() {
    let book=LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("layouts");let layout=Layout::new(&book,|_name|Some((22_u32,20_u32))).expect("source");let mut view=super::View::new(layout,frame()).expect("supplied frame");
    let widgets=view.widgets(&book,(800_u32,600_u32));let exit=widgets.iter().find(|widget|widget.id=="BattleViewWindow.ExitButton").expect("close");let point=(exit.rect.x,exit.rect.y);let retreat=widgets.iter().find(|widget|widget.id=="BattleViewWindow.RetreatButton").expect("retreat retained");assert!(retreat.intent.is_none()&&retreat.unavailable.is_some(),"no retroactive server retreat authority");
    assert!(!view.activate("BattleViewWindow.RetreatButton"),"cannot submit a made-up operation");assert!(view.press(point,(800_u32,600_u32)),"source native close bounds");view.cancel_press();assert!(!view.release(point,(800_u32,600_u32)),"focus loss cancels native capture");
    let sounds=view.take_sounds();assert_eq!(sounds.len(),2_usize,"one explicit attack effect per supplied actor/event");let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let catalog=crate::gameplay::audio::UnitSoundCatalog::load(&root).expect("read-only original cue assignments");let manifest=crate::gameplay::audio::SoundManifest::load_from_installation(&root).expect("read-only sound table");for request in sounds {assert!(!request.voice(),"battle attack uses existing effect-volume channel");assert_eq!(catalog.entry(&manifest,&request),Some("ACLUBME1.WAV"),"actual Warrior attack assignment, not Settler fallback");}assert!(view.take_sounds().is_empty(),"drawing/replaying a frame cannot spam sounds");assert!(view.activate("BattleViewWindow.ExitButton")&&view.closed(),"semantic dismissal only");assert!(view.take_sounds().is_empty(),"no post-close sound");
}
#[test]
fn battle_view_death_sound_requires_explicit_event_and_zero_health_is_not_death() {
    let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let book=LayoutBook::load(&root).expect("layouts");let layout=Layout::new(&book,|_name|Some((22_u32,20_u32))).expect("source");let mut sample=frame();sample.actors[0_usize].action=Action::Death;sample.actors[0_usize].health=Some(0_u16);sample.actors[1_usize].action=Action::Idle;sample.actors[1_usize].health=Some(0_u16);let unchanged=sample.clone();let mut view=super::View::new(layout,sample).expect("explicit source death");let sounds=view.take_sounds();assert_eq!(sounds,vec![crate::gameplay::audio::SoundRequest::Unit("UNIT_WARRIOR".to_owned(),crate::gameplay::audio::UnitSound::Death)],"only explicit death can request its cue");let catalog=crate::gameplay::audio::UnitSoundCatalog::load(&root).expect("original per-unit assignments");let manifest=crate::gameplay::audio::SoundManifest::load_from_installation(&root).expect("original sound table");assert_eq!(catalog.entry(&manifest,&sounds[0_usize]),Some("GUV239.WAV"),"Warrior death uses its exact assigned source effect");assert!(!sounds[0_usize].voice(),"source death is SFX, not selection voice volume");assert!(view.take_sounds().is_empty(),"one sound, not every frame");assert_eq!(view.frame(),&unchanged,"zero HP, sound and animation never synthesize another death/removal");
}
#[test]
fn battle_view_clock_is_monotonic_injected_and_can_freeze_reference_captures() {
    let book=LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("layouts");let layout=Layout::new(&book,|_name|Some((22_u32,20_u32))).expect("source");let mut view=super::View::new(layout,frame()).expect("view");let start=std::time::Instant::now();view.started=Some(start);
    let later=start.checked_add(std::time::Duration::from_millis(500_u64)).expect("bounded clock");assert_eq!(view.elapsed_at(later),500_u64,"elapsed time, not number of rendered frames");assert_eq!(view.elapsed_at(start),0_u64,"clock cannot wrap backwards");assert_eq!(view.frozen().elapsed_at(later),0_u64,"reference frame uses only explicit actor elapsed values");
}
#[test]
fn battle_view_clock_sample_is_immutable_and_freezes_one_complete_draw() {
    let book=LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only original layouts");
    let layout=Layout::new(&book,|_name|Some((22_u32,20_u32))).expect("source battle layout");
    let view=super::View::new(layout,frame()).expect("explicit fixture frame");
    assert!(view.animating(),"live supplied view has a running source clock");
    let sampled=view.sampled_at(500_u64);
    assert!(!sampled.animating(),"one complete native draw must not resample Instant inside its HUD cache");
    assert_eq!(sampled.elapsed_ms(),0_u64,"sampled participants already own the one captured elapsed offset");
    assert!(sampled.frame().actors.iter().all(|actor|actor.elapsed_ms==500_u64),"every explicit actor shares the exact same captured clock");
    assert!(view.frame().actors.iter().all(|actor|actor.elapsed_ms==0_u64),"sampling never changes the live supplied events or world state");
}

#[test]
fn battle_view_rejects_ambiguous_or_unbounded_participant_data() {
    for mode in 0_u8..5_u8 {let mut sample=frame();match mode {0_u8=>sample.actors[0_usize].column=4_u8,1_u8=>sample.actors[0_usize].row=7_u8,2_u8=>sample.actors[0_usize].health=Some(1001_u16),3_u8=>sample.actors[1_usize].token="attacker".to_owned(),_=>sample.terrain=26_u8}assert!(sample.validate().is_err(),"malformed presentation input rejected case{mode}");}
    assert!(frame().validate().is_ok(),"valid supplied appearances/slots accepted without running combat");
}
