//! Actual versioned tile quotes; no engine, hidden roster, IO or local admission.
use super::{can_target,target,needs_confirmation};
use crate::gameplay::{model::{GameState,MapPoint,UnitId},server::ServerProjection};
use serde_json::json;

/// Accurate visibility.combatActions shape for an army or admitted independent.
fn fixture(independent:bool)->GameState {
    let actor=if independent {json!({"attacker_unit_id":"our-unit"})}else{json!({"attacker_army_id":"our-army"})};
    let mut payload=json!({"combat_version":"ctp2-cell-combat-v1","admission_version":"ctp2-legacy-cell-admission-v1","target_tile_id":"b"});
    payload.as_object_mut().expect("payload").extend(actor.as_object().expect("actor").clone());
    let mut units=vec![json!({"id":"our-unit","owner_id":"human","tile_id":"a","army_id":if independent {""}else{"our-army"},"type_id":"UNIT_WARRIOR","movement":100_i16})];
    for index in 0_u8..4_u8 {units.push(json!({"id":format!("visible-{index}"),"owner_id":"other","tile_id":"b","army_id":format!("separate-{index}"),"type_id":"UNIT_ARCHER"}));}
    let viewer:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":2_u32,"viewer_player_id":"human","tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":2_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],"units":units,"diplomacy":{"relations":[{"target_player_id":"other","regard":"neutral"}]},"legal_actions":[{"command":"combat","route":"combat","entity_id":if independent {"our-unit"}else{"our-army"},"target_id":"b","payload":payload}]})).expect("versioned projection");
    GameState::from_server_projection(&viewer,2_u8,7_u64)
}
/// Explicit spent movement explains absent attacks, never every missing quote.
#[test]
fn exhausted_movement_reason_requires_known_budget_and_never_overrides_valid_combat_quote() {
    let id=UnitId::from_server_id("our-unit");let point=MapPoint::new(2_u16,1_u16);
    for mode in 0_u8..7_u8 {
        let mut state=fixture(false);let viewer=state.viewer.as_mut().expect("viewer");
        viewer.units[0_usize].movement=0_i16;viewer.units[0_usize].facts["first_move"]=json!(false);
        if !matches!(mode,1_u8|6_u8) {viewer.interface.legal_actions.clear();}
        match mode {1|2=>viewer.units[0_usize].movement=100_i16,3=>viewer.units[0_usize].facts["first_move"]=json!(null),4=>viewer.units[0_usize].facts["stale"]=json!(true),5=>viewer.tiles[1_usize].stale=true,_=>{}}
        let reason=super::unavailable_reason(&state,id,point);
        assert_eq!(reason.contains("movement remaining"),mode==0_u8,"precise spent-budget diagnostic mode{mode}");
        assert_eq!(target(&state,id,point).is_some(),matches!(mode,1_u8|6_u8),"only the exact received valid quote authorizes an attack");
    }
}

#[test]
fn cell_combat_uses_exact_tile_quote_for_all_armies_and_independent_actor() {
    for independent in [false,true] {
        for visible in [2_usize,5_usize] {
            let mut state=fixture(independent);state.viewer.as_mut().expect("viewer").units.truncate(visible);
            let before=state.clone();assert!(can_target(&state,UnitId::from_server_id("our-unit")),"explicit independent quote needs no army wizard");
            let command=target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).expect("one whole-cell quote");
            assert_eq!(command.payload,state.viewer.as_ref().expect("viewer").interface.legal_actions[0_usize].payload,"complete payload forwarded without inventing defenders/admission");
            assert!(command.payload.get("defender_army_id").is_none(),"no roster or chosen defender");assert!(needs_confirmation(&state,&command),"peace still requires approval");assert_eq!(state,before,"no HP repair, formation, movement, war or battle locally");
        }
    }
}
#[test]
fn cell_combat_settler_target_needs_no_defender_army_and_never_dies_locally() {
    let mut state=fixture(false);let viewer=state.viewer.as_mut().expect("viewer");viewer.units.truncate(2_usize);viewer.units[1_usize].type_id="UNIT_SETTLER".to_owned();viewer.units[1_usize].facts=json!({});
    let before=state.clone();assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_some(),"explicit server tile quote permits civilian targeting without military/army membership filters");assert_eq!(state,before,"client cannot delete the Settler or invent an overrun result");
    state.viewer.as_mut().expect("viewer").interface.legal_actions.clear();assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_none(),"original instant-loss rule is not permission to bypass server admission");
}
#[test]
fn cell_combat_native_quote_omits_admission_and_duplicate_members_coalesce() {
    let mut state=fixture(false);let viewer=state.viewer.as_mut().expect("viewer");viewer.interface.legal_actions[0_usize].payload.as_object_mut().expect("payload").remove("admission_version");let quote=viewer.interface.legal_actions[0_usize].clone();viewer.interface.legal_actions.push(quote);
    let command=target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).expect("one exact native quote");assert!(command.payload.get("admission_version").is_none(),"never invent compatibility admission for a native pin");
    state.viewer.as_mut().expect("viewer").interface.legal_actions[1_usize].payload["admission_version"]=json!("ctp2-legacy-cell-admission-v1");
    assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_none(),"conflicting quotes never become defender choices");
}
#[test]
fn cell_combat_unknown_version_cannot_downgrade_to_a_safe_looking_pair() {
    let mut state=fixture(false);let viewer=state.viewer.as_mut().expect("viewer");for defender in viewer.units.iter_mut().skip(1_usize) {defender.facts["army_id"]=json!("legacy-defender");}
    viewer.interface.legal_actions[0_usize].payload["combat_version"]=json!("future");viewer.interface.legal_actions.push(serde_json::from_value(json!({"route":"combat","entity_id":"our-army","target_id":"legacy-defender","payload":{"attacker_army_id":"our-army","defender_army_id":"legacy-defender"}})).expect("old pair"));
    assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_none(),"unknown cell contract must not silently select an old army duel");
}
#[test]
fn cell_combat_ownership_visibility_transport_and_diplomatic_guards_remain_current() {
    for mode in 0_u8..5_u8 {
        let mut state=fixture(true);let viewer=state.viewer.as_mut().expect("viewer");match mode {0_u8=>viewer.tiles[1_usize].stale=true,1_u8=>viewer.units[0_usize].owner_id="other".to_owned(),2_u8=>viewer.units[0_usize].facts["transport_id"]=json!("cargo-parent"),3_u8=>viewer.units[0_usize].facts["in_space"]=json!(true),_=>viewer.interface.viewer_player_id=None}
        assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_none(),"missing current owned visible physical subject in mode{mode}");
    }
    let mut state=fixture(true);let command=target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).expect("quote");state.viewer.as_mut().expect("viewer").diplomacy.as_mut().expect("diplomacy").facts["relations"][0_usize]["regard"]=json!("hotwar");assert!(!needs_confirmation(&state,&command),"known same-owner hotwar can bypass question");state.viewer.as_mut().expect("viewer").diplomacy=None;assert!(needs_confirmation(&state,&command),"unknown diplomacy still asks");
}
#[test]
fn cell_combat_malformed_and_unknown_quotes_fail_closed() {
    for case in 0_u8..9_u8 {
        let mut state=fixture(false);let action=&mut state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize];
        match case {
            0_u8=>action.payload["combat_version"]=json!("future"),1_u8=>action.payload["target_tile_id"]=json!("different"),2_u8=>action.target_id="different".to_owned(),3_u8=>action.payload["attacker_unit_id"]=json!("our-unit"),4_u8=>action.payload["attacker_army_id"]=json!("other-army"),5_u8=>action.payload["admission_version"]=json!("future"),6_u8=>{action.payload.as_object_mut().expect("payload").remove("combat_version");},7_u8=>action.command="move".to_owned(),_=>action.payload["actor_player_id"]=json!("human"),
        }
        let command=crate::gameplay::ui_model::management::ManagerCommand {revision:7_i64,route:"combat".to_owned(),payload:action.payload.clone()};
        assert!(!command.valid_for(&state),"generic command origins cannot bypass metadata validation in case{case}");
        assert!(target(&state,UnitId::from_server_id("our-unit"),MapPoint::new(2_u16,1_u16)).is_none(),"malformed versioned quote case{case} cannot downgrade to an army duel");
    }
}
