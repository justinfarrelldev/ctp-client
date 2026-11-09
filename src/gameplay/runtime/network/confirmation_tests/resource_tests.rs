//! Current own resource balances through inert production/turn receipt dispatch.
use super::{Harness, Outcome, fixture, management_input, state_from_authority_projection, sync};
use crate::gameplay::{model::NetworkStatus, runtime::MovementInputState};
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// A semantic source purchase captures one exact command; only later server
/// receipts debit treasury, finish production or credit turn income/materials.
#[test]
fn resource_balances_follow_spending_and_turn_receipts_without_speculative_mutation() {
    /* Released ctp2_source/ctp2_code/ui/interface/DomesticControlPanel.cpp::UpdateGoldPW reads current
     * Player::GetGold/GetMaterialsStored, not optimistic button deltas; installed
     * controlpanel.ldl::MainMenu.{GoldStatic,PWStatic} are static displays.
     * EditQueue.cpp::{ListCallback,RushBuyCallback,RushBuy} and editqueue.ldl::
     * {QueueGroup.QueueList,RushBuyButton} establish explicit head selection.
     * Current server docs/owner-production-cadence.md and forecasts.go separate
     * payment -> owner-end stock funding -> next-owner-begin construction.
     * These supplied price30/cost46/stock25 facts are mocked authority, not a
     * claim about every difficulty/economy pin. No unit is created by enqueue,
     * payment or owner-end funding; later balances/production are received only.
     */
    let mut harness = fixture();
    let mut initial = harness
        .authority
        .session
        .projection
        .clone()
        .expect("viewer");
    initial.interface.viewer_player_id=Some(json!("account-7"));
    initial.diplomacy.as_mut().expect("own nation").public_works = 23_i32;
    initial.cities[1_usize].facts["queue"][0_usize]["cost"] = json!(46_i64);
    initial.interface.legal_actions.push(
        serde_json::from_value(json!({
            "route":"rush-buy","entity_id":"c2","target_id":"UNIT_HOPLITE",
            "payload":{"city_id":"c2"}
        }))
        .expect("exact offered city purchase"),
    );
    harness.state = state_from_authority_projection(&harness.authority, &initial);
    harness.authority.session.projection = Some(initial);
    let select = harness
        .ui
        .management
        .activate_id("QueueGroup.QueueList/c2:head", &harness.state)
        .expect("original queue-head row");
    assert!(
        harness.ui.management.apply_local(select),
        "explicit selected head"
    );
    let before = harness.state.viewer.clone();
    let purchase = harness
        .ui
        .management
        .activate_id("RushBuyButton", &harness.state)
        .expect("current affordable exact quote");
    management_input::apply(
        purchase,
        &mut harness.state,
        &mut harness.ui,
        Some(&mut harness.authority),
    );
    assert_eq!(
        harness.state.network,
        NetworkStatus::Pending,
        "enqueue isn't spending"
    );
    assert_eq!(
        (harness.state.gold, harness.state.public_works),
        (100_i32, 23_i32),
        "no optimistic resource mutation"
    );
    assert_eq!(
        harness.state.viewer, before,
        "no queue funding or spawned defender on enqueue"
    );
    let command = harness
        .jobs
        .as_ref()
        .expect("inert jobs")
        .try_recv()
        .expect("one exact purchase");
    assert_eq!(command.path, "/game/44/rush-buy", "registered route");
    let key = command.body["idempotency_key"]
        .as_str()
        .expect("captured key");
    assert!(!key.is_empty(), "one immutable retry key");
    assert_eq!(
        command.body,
        json!({"city_id":"c2","expected_revision":7_i64,"session_id":71_i64,"idempotency_key":key,"command_id":format!("ctp-client-{key}")}),
        "complete exact envelope; no foreign or speculative economic fields"
    );
    advance_mock_owner_cadence(&mut harness);
    assert_eq!(
        (
            harness.state.turn,
            harness.state.gold,
            harness.state.public_works
        ),
        (2_u32, 75_i32, 31_i32),
        "committed turn credits replace prior balances"
    );
    assert_eq!(
        harness.state.units.len(),
        1_usize,
        "only received completed unit appears"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("jobs").try_recv(),
        Err(TryRecvError::Empty),
        "receipt doesn't replay spending"
    );
}

/// Audit each supplied cadence phase without running any local turn mechanics.
fn advance_mock_owner_cadence(harness:&mut Harness) {
    publish_paid_receipt(harness);
    assert_eq!((harness.state.gold,harness.state.public_works),(70_i32,23_i32),"received debit, unchanged materials");
    assert!(harness.state.units.is_empty(),"payment alone isn't unit completion");
    assert_eq!(harness.state.viewer.as_ref().expect("paid").cities[1_usize].facts["stored_production"],25_i64,"payment is not owner-end funding");
    assert_eq!(crate::gameplay::ui_model::observed::production(&harness.state.viewer.as_ref().expect("paid").cities[1_usize],8_i64),"Awaiting owner begin","zero rate still reports the paid phase");
    publish_owner_end(harness);
    assert!(harness.state.units.is_empty(),"owner-end funding cannot create a defender before owner begin");
    assert_eq!(harness.state.viewer.as_ref().expect("funded").cities[1_usize].facts["stored_production"],46_i64,"only received owner-end stock funds the head");
    assert!(!harness.ui.sound_requests.contains(&crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::ProductionComplete)),"no completion voice before actual owner begin");
    publish_completed_turn(harness);
    assert!(harness.ui.sound_requests.contains(&crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::ProductionComplete)),"actual owner-begin completion notice plays once");
}

/// Current payment receipt debits currency but neither funds stock nor creates units.
fn publish_paid_receipt(harness: &mut Harness) {
    let mut funded = harness
        .authority
        .session
        .projection
        .clone()
        .expect("receipt source");
    funded.revision = 8_i64;
    funded.diplomacy.as_mut().expect("nation").gold = 70_i32;
    funded.cities[1_usize].production_forecast=Some(serde_json::from_value(json!({"revision":8_i64,"status":"awaiting-owner-begin","rate":0_i64,"turns":1_u32,"assumption":"next-owner-begin"})).expect("paid phase"));
    let quote = funded.cities[1_usize]
        .rush_buy_quote
        .as_mut()
        .expect("funded quote");
    quote.revision = 8_i64;
    quote.status = "paid".to_owned();
    quote.cost = None;
    funded
        .interface
        .legal_actions
        .retain(|action| action.route != "rush-buy");
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut MovementInputState::default(),
        Outcome::Receipt(Box::new(funded)),
    );
}

/// Received owner-end funding still leaves the paid defender unconstructed.
fn publish_owner_end(harness:&mut Harness) {
    let mut funded=harness.authority.session.projection.clone().expect("paid state");funded.revision=9_i64;
    funded.cities[1_usize].facts["stored_production"]=json!(46_i64);
    let quote=funded.cities[1_usize].rush_buy_quote.as_mut().expect("quote");quote.revision=9_i64;quote.status="completed".to_owned();quote.cost=Some(0_i64);
    funded.cities[1_usize].production_forecast.as_mut().expect("phase").revision=9_i64;
    sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut MovementInputState::default(),Outcome::Snapshot(Box::new(funded)));
}

/// Supplied legitimate owner begin credits resources and completes production.
fn publish_completed_turn(harness: &mut Harness) {
    let mut turn = harness
        .authority
        .session
        .projection
        .clone()
        .expect("current receipt");
    turn.revision = 10_i64;
    turn.turn = 2_u32;
    let nation = turn.diplomacy.as_mut().expect("own nation");
    nation.gold = 75_i32;
    nation.public_works = 31_i32;
    turn.cities[1_usize].facts["queue"] =
        json!([{"entry_id":"c2:future","id":"UNIT_WARRIOR","kind":"unit","cost":20_i64}]);
    turn.cities[1_usize].facts["stored_production"] = json!(15_i64);
    turn.cities[1_usize].rush_buy_quote = None;
    turn.cities[1_usize].production_forecast=Some(serde_json::from_value(json!({"revision":10_i64,"status":"estimated","rate":15_i64,"turns":1_u32,"assumption":"constant-current-economy"})).expect("new received head"));
    turn.interface.notifications.push(serde_json::from_value(json!({"id":"production:owner-begin","player_id":"account-7","kind":"production.completed","turn":2_u32,"city_id":"c2","tile_id":"b","content_id":"UNIT_HOPLITE","unit_id":"received-hoplite"})).expect("actual completion notice"));
    turn.units.push(serde_json::from_value(json!({"id":"received-hoplite","owner_id":"account-7","tile_id":"b","type_id":"UNIT_HOPLITE","health":10_i16,"max_health":10_i16})).expect("received unit, not locally spawned"));
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut MovementInputState::default(),
        Outcome::Receipt(Box::new(turn)),
    );
}
