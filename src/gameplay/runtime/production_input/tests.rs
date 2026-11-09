//! Native semantic Add with inert network channels; no server, device or writes.
use crate::gameplay::{model::{GameState, NetworkStatus}, runtime::{Camera, MovementInputState, RuntimeAuthority, authority::state_from_authority_projection, management_input, network::{Network, Outcome, workers::Delivery}, sync}, server::{ServerClient, ServerConfig, ServerGameplaySession, ServerProjection, envelope::PreparedCommand}, ui_model::{InGameUiModel, management::{ManagementUi, ManagerKind}}, assets::layout::LayoutBook};
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use serde_json::json;
use std::{path::Path, sync::mpsc::{self, Receiver, SyncSender}};

/// Complete received append authority and an unstarted worker.
struct Harness {
    /// Current exact server binding.
    authority: RuntimeAuthority,
    /// Display facts, changed only by injected receipts.
    state: GameState,
    /// Real original descriptors and local explicit clicks.
    ui: InGameUiModel,
    /// Captured immutable requests.
    jobs: Receiver<PreparedCommand>,
    /// Ordered injected outcomes.
    results: SyncSender<Outcome>,
}
/// The server advertises append actions from the complete city query.
fn fixture() -> Harness {
    let viewer: ServerProjection = serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"account-7","contract":{"version":2_u32,"features":{"production_options":true}},"rules":{"content_hash":"pin","units":[{"id":"UNIT_WARRIOR"}]},"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],"cities":[{"id":"c","owner_id":"account-7","tile_id":"a","name":"Rome","queue":[],"production_options":{"revision":7_i64,"city_id":"c","content_hash":"pin","status":"complete","operation":"append","items":[{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}]}}],"legal_actions":[{"route":"edit-production","entity_id":"c","payload":{"city_id":"c","entries":[]}},{"route":"queue-production","entity_id":"c","target_id":"UNIT_WARRIOR","payload":{"city_id":"c","item":{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}}}]})).expect("actual complete production contract");
    let (jobs_tx, jobs) = mpsc::sync_channel(1_usize);
    let (results, results_rx) = mpsc::sync_channel(32_usize);
    let authority = RuntimeAuthority { io:Some(Network {jobs:jobs_tx, results:results_rx, delivery:Arc::new(Delivery::new(7_i64, results.clone())), stop:Arc::new(AtomicBool::new(false))}),client:ServerClient::from_config(&ServerConfig {base_url:"http://127.0.0.1:1".to_owned(),required:true}).expect("unused endpoint"),session:ServerGameplaySession {roster:crate::gameplay::server::roster::PlayerRoster::default(),game_id:44_i64,session_id:71_i64,account_id:7_i64,projection:Some(viewer)},empire_count:1_u8,seed:1_u64 };
    let mut state = state_from_authority_projection(&authority, authority.session.projection.as_ref().expect("viewer"));
    state.popups.clear();
    let mut ui = InGameUiModel { management:ManagementUi::new(LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only original layouts")).expect("cached descriptors"),..InGameUiModel::default() };
    ui.management.open(ManagerKind::Build, &state, Some("c"));
    ui.management.view.as_mut().expect("Build").selections.insert("buildable".to_owned(),"UNIT_WARRIOR".to_owned());
    Harness {authority,state,ui,jobs,results}
}
/// Uses the same exact semantic Add descriptor as pointer/keyboard/double-click.
fn add(harness: &mut Harness) {
    let intent = harness.ui.management.activate_id("ItemsBox.AddButton", &harness.state).expect("Add remains enabled while prior append is in flight");
    management_input::apply(intent, &mut harness.state, &mut harness.ui, Some(&mut harness.authority));
}
/// The normal production frame, with only injected complete outcomes.
fn frame(harness: &mut Harness) {
    sync::frame(Some(&mut harness.authority), &mut harness.state, &mut harness.ui, &mut Camera::for_test_identity(), &mut MovementInputState::default());
}

/// Complete receipt with all revision-bound append eligibility refreshed.
fn receipt(harness: &Harness) -> ServerProjection {
    let mut received = harness.authority.session.projection.clone().expect("current");
    received.revision = received.revision.saturating_add(1_i64);
    received.cities[0_usize].facts["production_options"]["revision"] = json!(received.revision);
    received
}

#[test]
fn rapid_build_add_cancels_unsent_choices_after_failure_without_replaying_on_recovery() {
    let mut harness = fixture();
    add(&mut harness); add(&mut harness); add(&mut harness);
    let _first = harness.jobs.try_recv().expect("accepted first request");
    harness.results.send(Outcome::Failure("mock uncertain transport failure".to_owned())).expect("inject failure");
    frame(&mut harness);
    assert_eq!(harness.state.network, NetworkStatus::Resynchronizing, "no optimistic acknowledgement");
    assert!(harness.jobs.try_recv().is_err(), "no retry or new dispatch after uncertain failure");
    harness.results.send(Outcome::Snapshot(Box::new(receipt(&harness)))).expect("recover");
    frame(&mut harness);
    assert_eq!(harness.state.network, NetworkStatus::Ready, "complete recovery is usable");
    assert!(harness.jobs.try_recv().is_err(), "recovery never resurrects discarded unsent choices");
}

#[test]
fn rapid_build_add_revalidates_turn_pin_session_city_and_item_before_each_unsent_dispatch() {
    for change in 0_u8..7_u8 {
        let mut harness = fixture();
        add(&mut harness); add(&mut harness);
        let _first = harness.jobs.try_recv().expect("first request");
        let mut received = receipt(&harness);
        match change {
            0_u8 => received.turn = received.turn.saturating_add(1_u32),
            1_u8 => received.interface.rules.as_mut().expect("rules")["content_hash"] = json!("other-pin"),
            2_u8 => harness.authority.session.session_id = 99_i64,
            3_u8 => received.cities.clear(),
            4_u8 => received.interface.legal_actions.retain(|action| action.route != "queue-production"),
            5_u8 => received.cities[0_usize].owner_id = "foreign".to_owned(),
            _ => received.cities[0_usize].facts["production_options"]["items"] = json!([]),
        }
        harness.results.send(Outcome::Receipt(Box::new(received))).expect("own receipt");
        frame(&mut harness);
        assert!(harness.jobs.try_recv().is_err(), "change {change} cannot reinterpret an old unsent intent");
        frame(&mut harness);
        assert!(harness.jobs.try_recv().is_err(), "cancellation is durable, not an automatic later retry");
    }
}

#[test]
fn rapid_build_add_stream_cannot_acknowledge_and_queued_receipt_never_overwrites_a_queue() {
    let mut harness = fixture();
    add(&mut harness); add(&mut harness);
    let _first = harness.jobs.try_recv().expect("first request");
    let mut received = receipt(&harness);
    received.interface.planning_status = "queued".to_owned();
    harness.results.send(Outcome::Snapshot(Box::new(received.clone()))).expect("background facts");
    frame(&mut harness);
    assert_eq!(harness.state.network, NetworkStatus::Pending, "stream never releases own command delivery");
    assert!(harness.jobs.try_recv().is_err(), "not a pipeline acknowledgement");
    harness.results.send(Outcome::Receipt(Box::new(received))).expect("actual own receipt");
    frame(&mut harness);
    let second = harness.jobs.try_recv().expect("next explicit append after own queued acknowledgement");
    assert_eq!(second.path, "/game/44/queue-production", "queued planning is safe with true append, never a stale replacement");
    assert_eq!(harness.state.viewer.as_ref().expect("viewer").cities[0_usize].facts["queue"], json!([]), "queued receipts do not locally execute production");
}

#[test]
fn rapid_build_add_closing_or_reselecting_cannot_retarget_explicit_already_clicked_content() {
    let mut harness = fixture();
    add(&mut harness); add(&mut harness);
    let _first = harness.jobs.try_recv().expect("first append");
    harness.ui.management.view.as_mut().expect("Build").selections.insert("buildable".to_owned(), "UNIT_ARCHER".to_owned());
    harness.ui.management.apply_local(crate::gameplay::ui_model::management::ManagerIntent::Close);
    harness.results.send(Outcome::Receipt(Box::new(receipt(&harness)))).expect("first acknowledgement");
    frame(&mut harness);
    let next = harness.jobs.try_recv().expect("already clicked append remains explicit after closing Build");
    assert_eq!(next.body["city_id"], "c", "never picks a new city");
    assert_eq!(next.body["item"]["id"], "UNIT_WARRIOR", "never picks new current selection");
}

#[test]
fn rapid_build_add_unrelated_pending_stale_descriptor_and_capacity_stay_guarded() {
    let mut unrelated = fixture();
    unrelated.state.network = NetworkStatus::Pending;
    assert!(unrelated.ui.management.activate_id("ItemsBox.AddButton", &unrelated.state).is_none(), "unrelated command cannot grant append pipeline access");
    let mut stale = fixture();
    let captured = stale.ui.management.activate_id("ItemsBox.AddButton", &stale.state).expect("capture descriptor");
    stale.state.viewer.as_mut().expect("viewer").revision = 8_i64;
    management_input::apply(captured, &mut stale.state, &mut stale.ui, Some(&mut stale.authority));
    assert!(stale.jobs.try_recv().is_err(), "stale semantic descriptor is not a new user intent");
    let mut full = fixture();
    full.state.viewer.as_mut().expect("viewer").cities[0_usize].facts["queue"] = json!((0_u16..255_u16).map(|index| json!({"entry_id":format!("c:{index}"),"id":"UNIT_WARRIOR"})).collect::<Vec<_>>());
    full.authority.session.projection = full.state.viewer.clone();
    add(&mut full);
    assert!(full.ui.management.activate_id("ItemsBox.AddButton", &full.state).is_none(), "received plus pending count cannot exceed bounded client/server capacity256");
}

#[test]
fn rapid_build_add_known_rejection_discards_backlog_and_keeps_safe_rejection_visible() {
    let mut harness = fixture();
    add(&mut harness); add(&mut harness);
    let _first = harness.jobs.try_recv().expect("accepted request");
    let rejection = crate::gameplay::server::rejection::Rejection::decode(422_u16, r#"{"code":"production_prerequisite","message":"The proposed production queue is not currently buildable.","correlation_id":"append-reference"}"#);
    harness.results.send(Outcome::Rejected(rejection)).expect("injected rejection");
    frame(&mut harness);
    assert!(harness.ui.status_text.contains("append-reference"), "batch cancellation cannot hide safe typed rejection");
    harness.results.send(Outcome::Snapshot(Box::new(receipt(&harness)))).expect("fresh authority");
    frame(&mut harness);
    assert!(harness.jobs.try_recv().is_err(), "rejected or unsent requests are never automatically rebased/retried");
    assert!(harness.ui.status_text.contains("append-reference"), "replication does not turn rejection into success");
}

#[test]
fn rapid_build_add_inconsistent_append_metadata_keeps_safe_atomic_fallback_not_a_pipeline() {
    let mut harness = fixture();
    harness.state.viewer.as_mut().expect("viewer").cities[0_usize].facts["production_options"]["items"][0_usize]["cost"] = json!(99_i64);
    harness.authority.session.projection = harness.state.viewer.clone();
    add(&mut harness);
    let command = harness.jobs.try_recv().expect("safe current ID-only atomic append fallback");
    assert_eq!(command.path, "/game/44/edit-production", "conflicting full item metadata cannot grant true append authority");
    assert_eq!(command.body["entries"], json!([{"item_id":"UNIT_WARRIOR"}]), "never synthesize a cost");
    assert!(harness.ui.management.activate_id("ItemsBox.AddButton", &harness.state).is_none(), "no parallel full replacements while unsupported append is in flight");
}

#[test]
fn rapid_build_add_keeps_fourteen_warrior_clicks_enabled_and_serializes_exact_appends() {
    let mut harness = fixture();
    let before = harness.state.viewer.clone();
    for click in 0_u8..14_u8 {
        if click % 2_u8 == 0_u8 { add(&mut harness); }
        else {
            harness.ui.management.focused = Some("ItemsBox.AddButton".to_owned());
            let event = sdl2::event::Event::KeyDown {timestamp:0_u32,window_id:0_u32,keycode:Some(sdl2::keyboard::Keycode::RETURN),scancode:None,keymod:sdl2::keyboard::Mod::NOMOD,repeat:false};
            assert!(management_input::consume(&event, &mut harness.state, &mut harness.ui, &mut MovementInputState::default(), Some(&mut harness.authority)), "native keyboard Add uses same enabled descriptor");
        }
    }
    assert_eq!(harness.state.viewer, before, "fourteen clicks never fabricate canonical queue entries");
    let mut identities = alloc::collections::BTreeSet::new();
    for index in 0_u8..14_u8 {
        let command = harness.jobs.try_recv().expect("one immutable append at a time");
        assert!(identities.insert(command.body["command_id"].as_str().expect("immutable command identity").to_owned()), "each click gets its own command identity");
        assert_eq!(command.path, "/game/44/queue-production", "true append cannot overwrite earlier received entries");
        assert_eq!(command.body["expected_revision"], harness.authority.session.revision(), "fresh envelope uses current receipt revision");
        let mut payload = command.body.clone();
        for key in ["session_id", "expected_revision", "idempotency_key", "command_id"] { payload.as_object_mut().expect("envelope").remove(key); }
        assert_eq!(payload, json!({"city_id":"c","item":{"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}}), "exact current advertised append, no local entry IDs");
        assert!(harness.jobs.try_recv().is_err(), "never flood worker with stale parallel revisions");
        let mut received = harness.authority.session.projection.clone().expect("current");
        received.revision = received.revision.saturating_add(1_i64);
        received.cities[0_usize].facts["production_options"]["revision"] = json!(received.revision);
        received.cities[0_usize].facts["queue"].as_array_mut().expect("queue").push(json!({"entry_id":format!("c:{index}"),"id":"UNIT_WARRIOR","kind":"unit","cost":80_i64}));
        harness.results.send(Outcome::Receipt(Box::new(received))).expect("inject receipt");
        frame(&mut harness);
    }
    assert_eq!(harness.state.viewer.as_ref().expect("viewer").cities[0_usize].facts["queue"].as_array().expect("queue").len(), 14_usize, "all fourteen received entries retained");
    assert_eq!(harness.state.network, NetworkStatus::Ready, "last acknowledgement drains the intent FIFO");
    assert_eq!(harness.ui.sound_requests.iter().filter(|request| **request == crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::ProductionStarted)).count(), 1_usize, "original empty-to-nonempty production voice plays once, not fourteen times or on queued intents");
    assert!(harness.jobs.try_recv().is_err(), "no fifteenth request");
}
