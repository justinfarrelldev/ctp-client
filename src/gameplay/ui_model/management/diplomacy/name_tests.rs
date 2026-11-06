//! Contact names are public display metadata, never command identities/intelligence.
use super::super::{ManagementUi, ManagerIntent, ManagerKind};
use crate::gameplay::{assets::layout::LayoutBook, model::GameState, server::ServerProjection};
use serde_json::{Value, json};
use std::path::Path;

/// Exact current server public identity schema with an unrelated roster member.
fn fixture() -> (ManagementUi, GameState) {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":6_i64,"turn":2_u32,"viewer_player_id":"self",
        "players":[{"id":"self","civilization_id":"JAPANESE"},{"id":"account-682","civilization_id":"GREEK","leader_name":"Élise"},{"id":"account-687","civilization_id":"ROMAN"},{"id":"uncontacted","civilization_id":"AMERICANS"}],
        "diplomacy":{"relations":[{"target_player_id":"account-682","treaty":"hotwar"},{"target_player_id":"account-687","treaty":"peace"}]},
        "legal_actions":[{"route":"propose-agreement","entity_id":"self","target_id":"account-682","payload":{"proposal_id":"proposal-opaque","target_player_id":"account-682","kind":"union"}}]
    })).expect("public player_identity.go and exact legal action");
    let state = GameState::from_server_projection(&projection, 3_u8, 1_u64);
    let mut ui = ManagementUi::new(LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only original localization")).expect("source controls");
    ui.open(ManagerKind::Diplomacy, &state, None);
    (ui, state)
}

#[test]
fn diplomacy_countries_use_original_country_names_without_replacing_opaque_targets() {
    let (ui, state) = fixture();
    let widgets = ui.widgets(&state);
    for (id, name) in [("account-682", "Greece"), ("account-687", "Rome")] {
        let row = widgets.iter().find(|widget| widget.id == format!("DiplomacyTabs.Intelligence.TabPanel.List/{id}/cell/Nation")).expect("contact Nation column");
        assert_eq!(row.label, name, "original GetCountryName, not owner ID, plural, or leader name");
        assert_eq!(ui.activate_id(&format!("DiplomacyTabs.Intelligence.TabPanel.List/{id}"), &state), Some(ManagerIntent::Select("contact".to_owned(), id.to_owned())), "display text does not replace the enclosing source row's target identity");
    }
    assert!(widgets.iter().all(|widget| !widget.id.contains("uncontacted")), "public roster is not diplomatic contact");
}

#[test]
fn selected_contact_names_flow_to_details_options_and_review_without_altering_commands() {
    let (mut ui, state) = fixture();
    ui.apply_local(ManagerIntent::Select("contact".to_owned(), "account-682".to_owned()));
    assert!(ui.open_contact_details(&state, "account-682"), "actual selected contact");
    let fields = ui.widgets(&state);
    assert_eq!(fields.iter().find(|widget| widget.id == "IntelReportLabel").expect("heading").label, "Intelligence Report on Greek", "original singular name, not country/plural");
    assert_eq!(fields.iter().find(|widget| widget.id == "LeaderNameLabel").expect("leader").label, "Leader Name: Élise", "only received public leader metadata");
    ui.apply_local(ManagerIntent::Select("tab:TabGroup".to_owned(), "Tab3".to_owned()));
    assert_eq!(ui.widgets(&state).iter().find(|widget| widget.id == "TabGroup.Tab3.TabPanel.KnownToGovLabel").expect("country heading").label, "Advances known only to Greece", "heading does not invent foreign advance knowledge");
    ui.apply_local(ManagerIntent::Close);
    let form = ui.activate_id("DiplomacyTabs.Intelligence.TabPanel.MessageButton", &state).and_then(|intent| match intent {ManagerIntent::Dialog(form) => Some(form), _ => None}).expect("same selected contact after return");
    assert_eq!(form.choices.len(), 1_usize, "only that contact's actual authorized option");
    let choice = &form.choices[0_usize];
    assert_eq!(choice.label, "Propose union to Greece", "named source target in adapter options");
    assert_eq!(choice.command.payload, json!({"proposal_id":"proposal-opaque","target_player_id":"account-682","kind":"union"}), "never send display names as command fields");
    assert!(ui.open_diplomatic_review(&state, choice.command.clone()), "review captured exact command");
    assert_eq!(ui.widgets(&state).iter().find(|widget| widget.id == "Details.Recipient").expect("recipient").label, "To Greece", "same selected country");
    assert_eq!(ui.activate_id("CreateButtons.SendButton", &state).and_then(ManagerIntent::into_command), Some(choice.command.clone()), "name rendering cannot alter authorization or payload");
}

#[test]
fn incoming_agreement_names_leave_proposal_identity_and_acceptance_boolean_untouched() {
    let (mut ui, mut state) = fixture();
    let viewer = state.viewer.as_mut().expect("viewer");
    viewer.diplomacy.as_mut().expect("diplomacy").facts["proposals"] = json!([{"id":"incoming-opaque","from_player_id":"account-682","to_player_id":"self","kind":"trade"}]);
    viewer.interface.legal_actions.push(serde_json::from_value(json!({"route":"respond-agreement","entity_id":"incoming-opaque","target_id":"account-682","fields":["proposal_id","accept"],"payload":{"proposal_id":"incoming-opaque","accept":true}})).expect("exact received reply action"));
    ui.apply_local(ManagerIntent::Select("contact".to_owned(), "account-682".to_owned()));
    let form = ui.activate_id("DiplomacyTabs.Intelligence.TabPanel.MessageButton", &state).and_then(|intent| match intent { ManagerIntent::Dialog(form) => Some(form), _ => None }).expect("current exact contact options");
    for (accept, label) in [(true, "Accept proposal from Greece"), (false, "Reject proposal from Greece")] {
        let choice = form.choices.iter().find(|choice| choice.command.route == "respond-agreement" && choice.command.payload["accept"].as_bool() == Some(accept)).expect("explicit reply");
        assert_eq!(choice.label, label, "public display country, not opaque account");
        assert_eq!(choice.command.payload, json!({"proposal_id":"incoming-opaque","accept":accept}), "same exact proposal/typed bool");
        assert!(ui.open_diplomatic_review(&state, choice.command.clone()), "current captured reply");
        assert_eq!(ui.widgets(&state).iter().find(|widget| widget.id == "Details.Recipient").expect("sender").label, "From Greece", "sender uses that exact contact's public country");
        ui.apply_local(ManagerIntent::Close);
    }
}

#[test]
fn unknown_null_duplicate_and_missing_civilizations_never_borrow_another_players_name() {
    let (ui, mut state) = fixture();
    for players in [Value::Null, json!([]), json!([{"id":"account-682","civilization_id":null}]), json!([{"id":"account-682","civilization_id":"UNINSTALLED"}]), json!([{"id":"other","civilization_id":"GREEK"}]), json!([{"id":"account-682","civilization_id":"GREEK"},{"id":"account-682","civilization_id":"ROMAN"}])] {
        state.viewer.as_mut().expect("viewer").interface.players = Some(players);
        let fields = ui.widgets(&state);
        let nation = fields.iter().find(|widget| widget.id == "DiplomacyTabs.Intelligence.TabPanel.List/account-682/cell/Nation").expect("still a current contact");
        assert_eq!(nation.label, "ID account-682", "unknown metadata remains a labelled ID, never another country's name");
    }
}
