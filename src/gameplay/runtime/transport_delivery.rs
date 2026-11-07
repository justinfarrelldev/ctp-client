//! Serialize one explicit selected/all cargo delivery through authoritative receipts.
use super::{GameState, InGameUiModel, RuntimeAuthority};
use crate::gameplay::{
    model::NetworkStatus,
    ui_model::transport::transfers::{Plan, SessionKey},
};

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::GetSelectedCargo -> controlpanelwindow.cpp::
 * OrderDeliveryClick -> ArmyData.cpp::ExecuteUnloadOrder/FinishUnloadOrder is
 * one selected/all-cargo intention at one map cell. Existing TransportSelect
 * switches/ORDER_UNLOAD source controls remain; only the network adapter differs.
 * Current server exposes single-unit disembark, not an atomic group endpoint.
 * Capture the WHOLE explicit intention and source VerifyAttack consent once,
 * then prepare fresh exact UNSENT offers after own receipts. Neither stream nor
 * queued intent changes membership; no already-sent/rejected command is rebased.
 */
/// Bind the exact session BEFORE any approval; no target/cargo fallback selection.
pub(super) fn deliver(
    mut plan: Plan,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    authority: Option<&mut RuntimeAuthority>,
) {
    let Some(authority) = authority else {
        "No authoritative session for cargo delivery".clone_into(&mut ui.status_text);
        return;
    };
    if !plan.bind(key(authority)) {
        return;
    }
    let Some(command) = plan
        .first()
        .filter(|command| {
            command.valid_for(state) && authority.session.revision() == command.revision
        })
        .cloned()
    else {
        "Cargo delivery is no longer current".clone_into(&mut ui.status_text);
        return;
    };
    if super::combat::confirm(state, ui, &command) {
        if let Some(question) = ui.operation.as_mut() {
            question.transfer_plan = Some(plan);
        }
        return;
    }
    enqueue(plan, state, ui, Some(authority));
}
/// Explicit source Yes approves this whole captured intention, not another actor.
pub(super) fn enqueue(
    plan: Plan,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    authority: Option<&mut RuntimeAuthority>,
) -> bool {
    let Some(authority) = authority else {
        return false;
    };
    if !ui
        .management
        .transport_transfers
        .capture(state, key(authority), plan)
    {
        "Cargo delivery changed or another transfer is pending".clone_into(&mut ui.status_text);
        return false;
    }
    service(Some(authority), state, ui);
    state.network == NetworkStatus::Pending
}
/// At most one new envelope per own ACK, never a synchronous UI/network loop.
pub(super) fn service(
    authority: Option<&mut RuntimeAuthority>,
    state: &mut GameState,
    ui: &mut InGameUiModel,
) {
    let Some(authority) = authority else {
        ui.management.transport_transfers.cancel();
        return;
    };
    match ui
        .management
        .transport_transfers
        .prepare(state, key(authority))
    {
        Ok(Some(command)) => {
            if authority.session.revision() != command.revision
                || !super::submit_authoritative_command(
                    authority,
                    state,
                    &command.route,
                    command.payload,
                )
            {
                ui.management.transport_transfers.cancel();
            }
        }
        Ok(None) => {}
        Err(reason) => {
            if ui.command_rejection.is_none() {
                reason.clone_into(&mut ui.status_text);
            }
        }
    }
}
/// Stable game/session/account scope, never a bearer token or logged credential.
const fn key(authority: &RuntimeAuthority) -> SessionKey {
    (
        authority.session.game_id,
        authority.session.session_id,
        authority.session.account_id,
    )
}
