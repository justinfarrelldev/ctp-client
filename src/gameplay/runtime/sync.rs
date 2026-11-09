//! UI-thread publication. Workers may prepare owned display data, never UI/SDL state.
use super::network::Outcome;
use super::{MovementInputState, RuntimeAuthority};
use super::authority::replace_with_material;
use super::prepared_display::Material;
use crate::gameplay::model::{GameState, NetworkStatus};
use crate::gameplay::server::envelope::PreparedCommand;
use crate::gameplay::ui_model::InGameUiModel;
use serde_json::Value;

/// True only when an immutable job was enqueued, not when gameplay executed.
/// Authoritative facts remain untouched, and failed/blocked sends return false.
pub(super) fn submit(
    authority: &RuntimeAuthority,
    state: &mut GameState,
    route: &str,
    payload: Value,
) -> bool {
    if state.network != NetworkStatus::Ready {
        return false;
    }
    let result = PreparedCommand::new(&authority.session, route, payload)
        .map_err(|error| error.to_string())
        .and_then(|command| {
            authority
                .io
                .as_ref()
                .ok_or_else(|| "no network worker".to_owned())?
                .submit(command)
        });
    match result {
        Ok(()) => {
            state.network = NetworkStatus::Pending;
            true
        }
        Err(error) => {
            state.popups.push(crate::gameplay::model::GameplayPopup {
                title: "Order not submitted".to_owned(),
                body: error,
                kind: crate::gameplay::model::PopupKind::Info,
            });
            false
        }
    }
}

/// Updates network results and semantic notices without ever applying local rewards.
pub(super) fn frame(
    mut authority: Option<&mut RuntimeAuthority>,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut super::Camera,
    movement: &mut MovementInputState,
) -> bool {
    let previous_turn = state.turn;
    let received = poll(authority.as_deref_mut(), state, ui, movement);
    super::production_input::service(authority.as_deref_mut(), state, ui);
    super::transport_delivery::service(authority,state,ui);
    super::selection::turn_started(state, ui, camera, movement, previous_turn);
    super::message_input::refresh(state, ui, movement);
    received
}

/// Applies at most one complete outcome each frame, retaining explicit recovery.
fn poll(
    authority: Option<&mut RuntimeAuthority>,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
) -> bool {
    let Some(authority) = authority else {
        return false;
    };
    authority.io.as_ref().and_then(super::network::Network::poll).is_some_and(|outcome| {
        apply(authority,state,ui,movement,outcome);
        true
    })
}

/// Pure UI-thread boundary, shared by production polling and injected outcomes.
pub(super) fn apply(
    authority: &mut RuntimeAuthority,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
    outcome: Outcome,
) {
    let started=std::time::Instant::now();
    let is_receipt=matches!(outcome,Outcome::Receipt(_)|Outcome::PreparedReceipt(_));
    match outcome {
        Outcome::Snapshot(snapshot) => apply_data(authority, state, ui, movement, *snapshot, false, None),
        Outcome::Receipt(snapshot) => apply_data(authority, state, ui, movement, *snapshot, true, None),
        Outcome::PreparedSnapshot(packet) => {
            let (snapshot, material) = packet.into_parts();
            apply_data(authority, state, ui, movement, *snapshot, false, material);
        }
        Outcome::PreparedReceipt(packet) => {
            let (snapshot, material) = packet.into_parts();
            apply_data(authority, state, ui, movement, *snapshot, true, material);
        }
        /* Original EditQueue.cpp::Add/InsertInQueue calls CityData directly;
         * editqueue.ldl has no HTTP-failure widget. This persistent HUD status is
         * an explicit server-authoritative integration difference, not retail UI.
         * docs/server-contract-repairs.md keeps rejection separate from refresh:
         * neither can authorize local execution or silently rebase an old order.
         */
        Outcome::Rejected(rejection) => {
            ui.management.transport_transfers.cancel();
            ui.status_text=rejection.label();ui.command_rejection=Some(rejection);
            state.network=NetworkStatus::Resynchronizing;
            movement.cancel_drag();movement.actors.rollback();
        }
        Outcome::Recovering(error) | Outcome::Failure(error) => {
            ui.management.transport_transfers.cancel();
            state.network = NetworkStatus::Resynchronizing;
            ui.status_text = format!("Resynchronizing: {error}");
            movement.cancel_drag();
            movement.actors.rollback();
        }
    }
    if is_receipt {if let Err(reason)=ui.management.transport_transfers.received(state) {reason.clone_into(&mut ui.status_text);}}
    log::debug!("Gameplay UI reconciliation client_reconcile_ms={} revision={}",started.elapsed().as_millis(),authority.session.revision());
}

/// Same publication/acknowledgement policy for raw or optional-prepared complete data.
fn apply_data(authority: &mut RuntimeAuthority, state: &mut GameState, ui: &mut InGameUiModel, movement: &mut MovementInputState, snapshot: crate::gameplay::server::ServerProjection, receipt: bool, material: Option<Material>) {
    if receipt {
        if snapshot.revision >= authority.session.revision() && !receipt_already_displayed(authority, state, &snapshot) {
            let before = replace_for_reconciliation(authority, state, &snapshot, material);
            authority.session.apply_projection(snapshot);
            movement.actors.reconcile(&before, state);
            super::sound_input::received(&before, state, ui);
            ui.management.reconcile(state);
            ui.management.observe_research_completion(&before, state);
        }
        state.network = NetworkStatus::Ready;
        ui.command_rejection = None;
        ui.context = None;
        ui.status_text = if state.viewer.as_ref().is_some_and(|viewer| viewer.interface.planning_status == "queued") { "Order queued. End Turn to close planning.".to_owned() } else { String::new() };
    } else {
        if snapshot.revision < authority.session.revision() { return; }
        let pending = state.network == NetworkStatus::Pending;
        if snapshot.revision == authority.session.revision() && state.network != NetworkStatus::Resynchronizing { return; }
        let recovering = state.network == NetworkStatus::Resynchronizing;
        let before = replace_for_reconciliation(authority, state, &snapshot, material);
        authority.session.apply_projection(snapshot);
        movement.actors.reconcile(&before, state);
        if !recovering { super::sound_input::received(&before, state, ui); }
        ui.management.reconcile(state);
        ui.management.observe_research_completion(&before, state);
        if pending { state.network = NetworkStatus::Pending; }
        ui.context = None;
        if let Some(rejection) = ui.command_rejection.as_ref() { ui.status_text = rejection.label(); }
        else if recovering { "State resynchronized.".clone_into(&mut ui.status_text); }
        else if ui.status_text != "State resynchronized." { ui.status_text.clear(); }
    }
    crate::gameplay::ui_model::transport::reconcile(state,ui);
    movement.retain_selectable(state);
}

/// Owns the old display without cloning except when monotonic admission refused replacement.
fn replace_for_reconciliation(
    authority: &RuntimeAuthority,
    state: &mut GameState,
    snapshot: &crate::gameplay::server::ServerProjection,
    material: Option<Material>,
) -> GameState {
    // A display ahead of its session still needs the former SAME-state observer
    // callbacks (including provisional/request rollback), not a silent no-op.
    replace_with_material(authority, state, snapshot, material).unwrap_or_else(|| state.clone())
}

/// An exact own acknowledgement is delivery, not a second world transition.
fn receipt_already_displayed(
    authority: &RuntimeAuthority,
    state: &GameState,
    snapshot: &crate::gameplay::server::ServerProjection,
) -> bool {
    /* Released ui/interface/EndTurnButton.cpp::EndTurnButtonActionCallback queues
     * one director action; ui/aui_ctp2/SelItem.cpp::NextUnmovedUnit owns actual
     * selection transitions. HTTP acknowledgements have no retail UI control or
     * LDL counterpart: this server integration must not repeat those transitions
     * when streamed facts already reached the display. No visual rules change.
     * Compare both complete admitted projections, including private interface
     * metadata, rather than treating a revision as proof of identical content.
     * Explicit recovery always reconstructs even identical authority, repairing
     * any local discrepancy. Own-receipt acknowledgement remains outside this
     * predicate; a background snapshot still cannot release Pending.
     */
    state.network != NetworkStatus::Resynchronizing
        && authority.session.projection.as_ref() == Some(snapshot)
        && state.viewer.as_ref() == Some(snapshot)
}
