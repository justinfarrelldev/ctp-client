//! Explicit diagnostic Battle View inputs, never a server projection or replay.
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
