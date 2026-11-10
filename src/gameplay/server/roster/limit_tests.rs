//! Public projection counts include the explicitly managed barbarian, not only lobby members.
use super::PlayerRoster;
use crate::gameplay::server::{ServerProjection,interface::ServerInterface};
use serde_json::{Value,json};

/// Sixteen actual participant slots and one explicit hostile identity, no geography/private data.
fn interface()->ServerInterface {
    let mut players:Vec<Value>=(0_u8..16_u8).map(|index|json!({"id":format!("participant-{index}"),"nation_id":format!("nation-{index}"),"color_index":index})).collect();players.push(json!({"id":"managed-hostile","nation_id":"hostile-nation","is_barbarian":true}));
    serde_json::from_value::<ServerProjection>(json!({"revision":1_i64,"turn":1_u32,"viewer_player_id":"participant-0","players":players})).expect("actual public identity schema").interface
}
#[test]
fn current_roster_preserves_sixteen_participant_colors_plus_explicit_barbarian() {
    let mut interface=interface();
    for reverse in [false,true] {
        if reverse {interface.players.as_mut().expect("public identities").as_array_mut().expect("rows").reverse();}
        let roster=PlayerRoster::from_projection(&interface).expect("explicit schema");assert!(roster.uses_server_slots(),"no setup-order fallback");
        for index in 0_u8..16_u8 {assert_eq!(roster.slot(&format!("participant-{index}")),Some(index.saturating_add(1_u8)),"participant{index} retains its persisted native1..16 slot irrespective of row order/barbarian");}
        assert_eq!(roster.slot("managed-hostile"),Some(0_u8),"explicit hostile identity uses separate original player0");assert_eq!(roster.viewer(),Some("participant-0"),"authenticated opaque viewer stays exact");assert_eq!(crate::gameplay::model::PlayerId::observed_color_slot("managed-hostile",&roster),Some(0_u8),"actor/territory/radar mapping shares exact public identity");
    }
}
#[test]
fn expanded_projection_bound_does_not_admit_seventeenth_participant_or_ambiguous_hostiles() {
    for mode in 0_u8..5_u8 {
        let mut interface=interface();let players=interface.players.as_mut().expect("identities").as_array_mut().expect("rows");
        match mode {
            0_u8=>players[16_usize]=json!({"id":"barbarian-looking","nation_id":"BARBARIANS","color_index":null}),
            1_u8=>players.push(json!({"id":"extra","nation_id":"extra","is_barbarian":true})),
            2_u8=>players[15_usize]=json!({"id":"other-hostile","nation_id":"other-nation","is_barbarian":true}),
            3_u8=>players[16_usize]["color_index"]=json!(1_u8),
            _=>players[16_usize]["is_barbarian"]=json!("true"),
        }
        let roster=PlayerRoster::from_projection(&interface).expect("explicit schema remains authoritative unknown");assert_eq!(roster.slot("participant-0"),None,"mode{mode}: bounded unique exact roles, no guessed colors or validation weakening");assert_eq!(roster.slot("managed-hostile"),None,"invalid role set cannot grant a hostile slot");assert!(roster.uses_server_slots(),"malformed current metadata never falls back to guessed setup colors");
    }
}
