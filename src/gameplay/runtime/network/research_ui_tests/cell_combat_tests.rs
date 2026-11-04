//! Versioned cell actions through native orders/approval and inert receipts.
use super::{Harness,Outcome,city_attack_tests::{activate,click_city,fixture},combat_tests::respond,key};
use crate::gameplay::{model::{MapPoint,NetworkStatus},runtime::{Camera,handle_left_release,movement::begin_or_activate_unit_drag,operation_input,sync},ui_model::stack::health_bar};
use sdl2::keyboard::Keycode;
use serde_json::json;

/// Read-only server visibility.combatActions example: no defender IDs in body.
fn cell_fixture(independent:bool,hidden:bool)->Harness {
    let mut harness=fixture(!independent);let viewer=harness.state.viewer.as_mut().expect("viewer");
    if hidden {viewer.units.truncate(2_usize);}
    viewer.interface.action_intents.clear(); // A combat quote needs no move-path permission.
    let mut payload=json!({"combat_version":"ctp2-cell-combat-v1","admission_version":"ctp2-legacy-cell-admission-v1","target_tile_id":"b"});
    payload[if independent {"attacker_unit_id"}else{"attacker_army_id"}]=json!(if independent {"warrior"}else{"japan"});
    viewer.interface.legal_actions=serde_json::from_value(json!([{"command":"combat","route":"combat","entity_id":if independent {"warrior"}else{"japan"},"target_id":"b","fields":["combat_version",if independent {"attacker_unit_id"}else{"attacker_army_id"},"target_tile_id","admission_version"],"payload":payload}])).expect("current server quote");
    harness.authority.session.projection=harness.state.viewer.clone();harness
}
/// Native toolbar/context/ordinary click/drag all choose a cell, never a roster.
fn attack(harness:&mut Harness,origin:u8) {
    if origin<2_u8 {let mut camera=activate(harness,origin==1_u8);click_city(harness,&mut camera);}
    else {
        assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(4_u16,4_u16)),"own mover");
        let mut camera=Camera::centered_on_selected(&harness.state);
        if origin==2_u8 {harness.movement.cancel_drag();click_city(harness,&mut camera);}
        else {let (x,y)=camera.tile_click_center_to_screen(MapPoint::new(5_u16,4_u16));harness.ui.pointer=Some((x,y));harness.ui.hovered_tile=Some(MapPoint::new(5_u16,4_u16));assert_eq!(crate::gameplay::runtime::cursor::cursor_for_frame(&harness.state,&harness.ui,&harness.movement),crate::gameplay::runtime::cursor::CursorKind::Assault,"multi-army/independent cell quote owns assault feedback");assert!(handle_left_release(x,y,&mut harness.state,&mut harness.ui,&camera,&mut harness.movement,Some(&mut harness.authority)).is_none(),"drag stays in game");}
    }
}
#[test]
fn cell_combat_all_native_origins_forward_one_exact_cell_body_without_local_execution() {
    for independent in [false,true] {for hidden in [false,true] {for origin in 0_u8..4_u8 {
        let mut harness=cell_fixture(independent,hidden);let before=harness.state.clone();let expected=harness.state.viewer.as_ref().expect("viewer").interface.legal_actions[0_usize].payload.clone();attack(&mut harness,origin);
        assert!(harness.ui.operation.as_ref().is_some_and(|dialog|dialog.confirmation.iter().any(|widget|widget.label.contains("Americans"))),"original public civilization/treaty question, not a defender chooser");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"no war/admission before Yes");respond(&mut harness,true);
        let command=harness.jobs.as_ref().expect("jobs").try_recv().expect("one cell request");assert_eq!(command.path,"/game/44/combat","exact combat route");let mut body=command.body.clone();let fields=body.as_object_mut().expect("envelope");
        assert_eq!(fields.remove("session_id"),Some(json!(71_i64)),"authenticated session");assert_eq!(fields.remove("expected_revision"),Some(json!(7_i64)),"captured quote revision");
        for field in ["command_id","idempotency_key"] {assert!(fields.remove(field).is_some_and(|value|value.as_str().is_some_and(|text|!text.is_empty())),"immutable transport identity");}
        assert_eq!(body,expected,"all and only the advertised fields, no defender or synthesized actor/admission");assert_eq!(harness.state.units,before.units,"no local formation/battle/HP repair");assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"never loop over visible/hidden armies");
    }}}
}
#[test]
fn cell_combat_approval_guards_never_rebase_or_submit_without_authority() {
    for mode in 0_u8..6_u8 {
        let mut harness=cell_fixture(true,true);attack(&mut harness,0_u8);
        match mode {0_u8=>respond(&mut harness,false),1_u8=>harness.state.viewer.as_mut().expect("viewer").revision=8_i64,2_u8=>harness.state.network=NetworkStatus::Pending,4_u8=>{assert!(operation_input::consume(&key(Keycode::ESCAPE),&mut harness.state,&mut harness.ui,Some(&mut harness.authority)),"Escape cancels");},5_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions.clear(),_=>{}}
        if matches!(mode,1_u8..=3_u8|5_u8) {for code in [Keycode::TAB,Keycode::TAB,Keycode::RETURN] {let authority=(mode!=3_u8).then_some(&mut harness.authority);assert!(operation_input::consume(&key(code),&mut harness.state,&mut harness.ui,authority),"modal owns input");}}
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"cancel/stale/Pending/no-session cannot submit");
    }
}
#[test]
fn cell_combat_only_received_projection_may_clear_cell_capture_city_and_change_exact_health() {
    let mut harness=cell_fixture(true,true);attack(&mut harness,0_u8);respond(&mut harness,true);let _request=harness.jobs.as_ref().expect("jobs").try_recv().expect("approved request");
    let mut receipt=harness.authority.session.projection.clone().expect("viewer");receipt.revision=8_i64;receipt.units.truncate(1_usize);receipt.units[0_usize].tile_id="b".to_owned();receipt.units[0_usize].facts=json!({"army_id":"legacy-cell-army:d2Fycmlvcg","health":4_u16,"max_health":10_u16,"exact_health":{"version":"ctp2-legacy-cell-exact-health-v1","current":3.25_f64}});receipt.cities[0_usize].owner_id="account-7".to_owned();receipt.interface.legal_actions.clear();
    // cell_combat_admission.go::legacyCellArmyID uses raw URL base64("warrior").
    // This literal is received fixture data, NEVER generated by client gameplay.
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(receipt)));
    assert_eq!(harness.state.units.len(),1_usize,"received clearance, not a casualty-count inference");assert_eq!(harness.state.units[0_usize].position,MapPoint::new(5_u16,4_u16),"received entry only");assert_eq!(harness.state.viewer.as_ref().expect("viewer").cities[0_usize].owner_id,"account-7","received capture only");
    assert_eq!(health_bar(harness.state.viewer.as_ref().expect("viewer").units.first(),96_u32).map(|bar|bar.0),Some(31_u32),"fractional current HP, not ceiling mirror4");assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"no next-defender attack or local admission command");
}
#[test]
fn cell_combat_queued_receipt_and_failure_do_not_invent_battle_results() {
    for queued in [false,true] {
        let mut harness=cell_fixture(false,true);let before=harness.state.units.clone();attack(&mut harness,0_u8);respond(&mut harness,true);let _request=harness.jobs.as_ref().expect("jobs").try_recv().expect("request");
        let outcome=if queued {Outcome::Receipt(Box::new(harness.authority.session.projection.clone().expect("unchanged queued projection")))}else{Outcome::Failure("mock unavailable cell battle".to_owned())};
        sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,outcome);assert_eq!(harness.state.units,before,"queued/rejected actions cannot clear cell, repair HP, capture or kill hidden defenders");assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"never automatically resubmit or fight the next army");
    }
}
