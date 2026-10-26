//! Completed research opens the source chooser through real receipt reconciliation.
use super::{Harness, Outcome, activate, fixture, key, management_input, sync};
use crate::gameplay::{model::NetworkStatus, server::ServerProjection, ui_model::management::{ManagerIntent, ManagerKind}};
use sdl2::keyboard::Keycode;
use serde_json::json;

/// The server has completed the previous target and selected a new default.
fn completed(harness: &Harness, revision: i64) -> ServerProjection {
    let mut snapshot=harness.authority.session.projection.clone().expect("received projection");
    snapshot.revision=revision;
    let research=snapshot.interface.research.as_mut().expect("research");
    research.advances.push("ADVANCE_BALLISTICS".to_owned());
    research.available.retain(|id|id!="ADVANCE_BALLISTICS");
    research.target_id="ADVANCE_BRONZE_WORKING".to_owned();
    research.progress=0_i64;
    snapshot
}

#[test]
fn research_completion_receipt_opens_once_hides_cancel_and_library_returns_to_exact_choice() {
    let mut harness=fixture();
    let snapshot=completed(&harness,8_i64);
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(snapshot.clone())));
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Research),"completed active advance must automatically open Research");
    assert!(!harness.ui.management.widgets(&harness.state).iter().any(|widget|widget.id=="Background.CancelButton"),"source completion mode has no Cancel");
    let words=harness.ui.management.widgets(&harness.state).into_iter().filter(|widget|widget.id.starts_with("Background.Message/word-")).map(|widget|widget.label).collect::<Vec<_>>().join(" ");
    assert!(words.contains("Ballistics") && words.contains("breakthrough"),"installed completion message has exact completed advance hyperlink: {words}");
    assert!(management_input::consume(&key(Keycode::ESCAPE),&mut harness.state,&mut harness.ui,&mut harness.movement,Some(&mut harness.authority)),"strong modal consumes ESC");
    assert!(harness.ui.management.view.is_some(),"completion ESC cannot abandon research selection");
    activate(&mut harness,"Background.SciAdvanceList/ADVANCE_IRON_WORKING");
    activate(&mut harness,"Background.GoalButton");
    harness.state.city_build_menu=Some(crate::gameplay::model::CityId(99_u32));
    management_input::open_pending_build(&mut harness.state,&mut harness.ui);
    assert!(harness.state.city_build_menu.is_some(),"deferred Build cannot replace Research's Library child");
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Library),"Goal enters Library");
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Snapshot(Box::new(snapshot)));
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Library),"duplicate completion does not steal Library");
    management_input::apply(ManagerIntent::Close,&mut harness.state,&mut harness.ui,Some(&mut harness.authority));
    let view=harness.ui.management.view.as_ref().expect("chooser restored");
    assert_eq!(view.kind,ManagerKind::Research,"Library close returns to Research");
    assert_eq!(view.selections.get("advance").map(String::as_str),Some("ADVANCE_IRON_WORKING"),"explicit selection survives");
    activate(&mut harness,"Background.BackButton");
    let command=harness.jobs.as_ref().expect("inert channel").try_recv().expect("exact choice enqueued");
    assert_eq!(command.body["advance_id"],"ADVANCE_IRON_WORKING","not automatic default");
    assert_eq!(command.body["expected_revision"],8_i64,"current received revision");
    assert_eq!(harness.state.network,NetworkStatus::Pending,"submission isn't execution");
    assert!(harness.ui.management.view.is_none(),"successful confirmation closes mandatory chooser");
    assert_eq!(harness.state.viewer.as_ref().expect("viewer").interface.research.as_ref().expect("research").target_id,"ADVANCE_BRONZE_WORKING","no fabricated local change");
    let mut executed=completed(&harness,9_i64);
    executed.interface.research.as_mut().expect("research").target_id="ADVANCE_IRON_WORKING".to_owned();
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(executed)));
    assert!(harness.ui.management.view.is_none(),"choice receipt doesn't reopen completed advance");
    assert_eq!(harness.state.viewer.as_ref().expect("viewer").interface.research.as_ref().expect("research").target_id,"ADVANCE_IRON_WORKING","received execution respected");
}

#[test]
fn research_goal_library_native_choice_waits_for_received_goal_then_marks_ancestry_on_return() {
    let mut harness=fixture();
    let mut initial=harness.authority.session.projection.clone().expect("projection");
    initial.interface.rules.as_mut().expect("rules")["advances"].as_array_mut().expect("advances").push(json!({"id":"ADVANCE_SPACE_FLIGHT","prerequisites":["ADVANCE_IRON_WORKING"]}));
    initial.interface.legal_actions.push(serde_json::from_value(json!({"route":"set-research-goal","entity_id":"human","target_id":"ADVANCE_SPACE_FLIGHT","fields":["advance_id"],"payload":{"advance_id":"ADVANCE_SPACE_FLIGHT"}})).expect("actual advertised goal action"));
    initial.revision=8_i64;
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Snapshot(Box::new(initial)));
    super::open(&mut harness);
    activate(&mut harness,"Background.GoalButton");
    management_input::apply(ManagerIntent::Article("ADVANCE_SPACE_FLIGHT".to_owned()),&mut harness.state,&mut harness.ui,Some(&mut harness.authority));
    activate(&mut harness,"SetGoalButton");
    let form=harness.ui.operation.as_mut().expect("explicit advertised goal choice");
    form.focused=form.choices.iter().position(|choice|choice.command.payload["advance_id"]=="ADVANCE_SPACE_FLIGHT").expect("exact article goal");
    assert!(crate::gameplay::runtime::operation_input::consume(&key(Keycode::RETURN),&mut harness.state,&mut harness.ui,Some(&mut harness.authority)),"native goal confirmation");
    let command=harness.jobs.as_ref().expect("channel").try_recv().expect("goal command");
    assert_eq!(command.path,"/game/44/set-research-goal","goal route, not set-research");
    assert_eq!(command.body["advance_id"],"ADVANCE_SPACE_FLIGHT","exact selected future advance");
    assert_eq!(command.body["expected_revision"],8_i64,"captured viewer revision");
    assert_eq!(harness.state.viewer.as_ref().expect("viewer").interface.research.as_ref().expect("research").goal_id,"ADVANCE_RELIGION","pending command is not an executed goal");
    let mut received=harness.authority.session.projection.clone().expect("snapshot");
    received.revision=9_i64;
    let research=received.interface.research.as_mut().expect("research");
    research.goal_id="ADVANCE_SPACE_FLIGHT".to_owned();
    research.target_id="ADVANCE_IRON_WORKING".to_owned();
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(received)));
    management_input::apply(ManagerIntent::Close,&mut harness.state,&mut harness.ui,Some(&mut harness.authority));
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Research),"Library returns to Research after goal receipt");
    let fields=harness.ui.management.widgets(&harness.state);
    assert!(fields.iter().find(|widget|widget.id=="Background.SciAdvanceList/ADVANCE_IRON_WORKING").expect("goal ancestor").label.ends_with('*'),"received goal marks prerequisite");
    assert!(!fields.iter().find(|widget|widget.id=="Background.SciAdvanceList/ADVANCE_BRONZE_WORKING").expect("unrelated offer").label.ends_with('*'),"no unrelated marker");
}

#[test]
fn research_confirming_unchanged_current_target_closes_without_resetting_server_progress_or_goal() {
    let mut harness=fixture();
    super::open(&mut harness);
    let before=harness.state.clone();
    activate(&mut harness,"Background.BackButton");
    assert!(harness.jobs.as_ref().expect("channel").try_recv().is_err(),"no redundant set-research: current server resets progress/clears goal even for unchanged target");
    assert_eq!(harness.state,before,"no-op confirmation preserves canonical progress/goal");
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Science),"source OK returns to parent");
}

#[test]
fn research_confirming_current_after_queued_turn_cannot_claim_a_choice_or_close() {
    let mut harness=fixture();
    harness.state.viewer.as_mut().expect("viewer").interface.planning_status="queued".to_owned();
    super::open(&mut harness);
    activate(&mut harness,"Background.BackButton");
    assert!(harness.jobs.as_ref().expect("channel").try_recv().is_err(),"server visibility planning_status queued closes ordinary research editing");
    assert_eq!(harness.ui.management.view.as_ref().map(|view|view.kind),Some(ManagerKind::Research),"do not falsely confirm an unknown queued target as the visible current target");
}

#[test]
fn research_completion_ignores_unrelated_discovery_missing_projection_and_stale_snapshot() {
    for mode in 0_u8..5_u8 {
        let mut harness=fixture();
        let mut snapshot=completed(&harness,8_i64);
        match mode {
            0_u8=>snapshot.interface.research.as_mut().expect("research").advances=vec!["ADVANCE_AGRICULTURE".to_owned(),"ADVANCE_RELIGION".to_owned()],
            1_u8=>snapshot.interface.research=None,
            2_u8=>snapshot.revision=6_i64,
            3_u8=>snapshot.interface.research.as_mut().expect("research").available.clear(),
            _=>harness.state.viewer=None,
        }
        sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Snapshot(Box::new(snapshot)));
        assert!(harness.ui.management.view.is_none(),"not a received active-target completion, mode {mode}");
        assert!(harness.jobs.as_ref().expect("channel").try_recv().is_err(),"opening never sends a command");
    }
}
