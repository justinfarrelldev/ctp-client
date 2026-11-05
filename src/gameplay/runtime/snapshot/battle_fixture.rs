//! Explicit diagnostic Battle View inputs, never a server projection or replay.
extern crate alloc;
use alloc::format;
use crate::gameplay::{GameplayError,ui_model::battle::{Action,Frame,Participant,Side,View},assets::layout::LayoutBook};
use super::super::{render::battle,textures::GameplayTextures};

/// Synthetic Romans/barbarians one-on-one with original source anchors and art.
pub(in crate::gameplay::runtime) fn view(textures:&mut GameplayTextures<'_>,book:&LayoutBook,elapsed:u64,finished:bool)->Result<View,GameplayError> {
    let attacker=Participant {token:"preview-attacker".to_owned(),side:Side::Attacker,column:0_u8,row:3_u8,sprite:3_u16,unit_type:"UNIT_WARRIOR".to_owned(),event:1_u64,action:Action::Attack,elapsed_ms:elapsed,health:Some(1000_u16)};
    let defender=Participant {token:"preview-defender".to_owned(),side:Side::Defender,column:0_u8,row:3_u8,sprite:3_u16,unit_type:"UNIT_WARRIOR".to_owned(),event:2_u64,action:if finished {Action::Idle}else{Action::Attack},elapsed_ms:elapsed,health:Some(if finished {25_u16}else{1000_u16})};
    let actors=if finished {vec![defender]}else{vec![attacker,defender]};
    let frame=Frame {attackers:"Romans".to_owned(),defenders:"Barbarians".to_owned(),attacker_color:1_u8,defender_color:0_u8,terrain:1_u8,split:false,city:None,bonuses:[Some(0_i32);4_usize],actors};
    View::new(battle::layout(textures,book)?,frame).map(View::frozen)
}

/* battleevent.cpp::ProcessDeath and battleviewactor.cpp::MakeFakeDeath define
 * this explicitly supplied dying actor. The defender's25/1000 HP is an explicit
 * synthetic input, not a calculated battle result or a live casualty inference.
 */
/// Diagnostic explicit Warrior death and barely surviving idle defender.
pub(in crate::gameplay::runtime) fn death(textures:&mut GameplayTextures<'_>,book:&LayoutBook,elapsed:u64)->Result<View,GameplayError> {
    let source=view(textures,book,0_u64,false)?;let mut frame=source.frame().clone();for actor in &mut frame.actors {match actor.side {Side::Attacker=>{actor.action=Action::Death;actor.elapsed_ms=elapsed;actor.health=Some(0_u16);},Side::Defender=>{actor.action=Action::Idle;actor.health=Some(25_u16);}}}View::new(source.layout().clone(),frame).map(View::frozen)
}

/* CTP2Combat.h defines FRONT/RANGED/AIR/NONCOMBAT depths0/1/2/3; battleview.h
 * bounds presentation to12/side. Explicit seven front/three ranged/one air/one
 * civilian records exercise every role without running formation/combat logic.
 * Installed Units.txt and newsprite.txt map Warrior3,Archer13,Fighter35,Settler2.
 * This is intentionally synthetic mixed-era art coverage, not a legal server
 * roster, a prediction of Balance/Sort or an inference from casualty aggregates.
 */
/// Diagnostic twelve-per-side mixed-role source field with explicit HP/slots.
pub(in crate::gameplay::runtime) fn formation(textures:&mut GameplayTextures<'_>,book:&LayoutBook,elapsed:u64)->Result<View,GameplayError> {
    let mut actors=Vec::new();
    for side in [Side::Attacker,Side::Defender] {for index in 0_u8..12_u8 {let (column,row,sprite,unit_type)=match index {0_u8..=6_u8=>(0_u8,index,3_u16,"UNIT_WARRIOR"),7_u8..=9_u8=>(1_u8,index.saturating_sub(5_u8),13_u16,"UNIT_ARCHER"),10_u8=>(2_u8,3_u8,35_u16,"UNIT_FIGHTER"),_ =>(3_u8,3_u8,2_u16,"UNIT_SETTLER")};actors.push(Participant {token:format!("preview-{side:?}-{index}"),side,column,row,sprite,unit_type:unit_type.to_owned(),event:1_u64,action:if column<2_u8 {Action::Attack}else{Action::Idle},elapsed_ms:elapsed,health:Some(750_u16)});}}
    let frame=Frame {attackers:"Romans".to_owned(),defenders:"Barbarians".to_owned(),attacker_color:1_u8,defender_color:0_u8,terrain:1_u8,split:false,city:None,bonuses:[Some(0_i32);4_usize],actors};View::new(battle::layout(textures,book)?,frame).map(View::frozen)
}
