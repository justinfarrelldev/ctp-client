//! Serializes explicit Build Add clicks without optimistic production execution.
use super::RuntimeAuthority;
use crate::gameplay::{model::GameState, ui_model::{InGameUiModel, management::ManagerCommand}};

/// Captures one real Add activation and starts work only when the worker is ready.
pub(super) fn enqueue(command: ManagerCommand, state: &mut GameState, ui: &mut InGameUiModel, authority: Option<&mut RuntimeAuthority>) {
    let Some(authority) = authority.filter(|active| active.session.revision() == command.revision) else {
        "No matching authoritative session; production addition not captured".clone_into(&mut ui.status_text); return;
    };
    let key = (authority.session.game_id, authority.session.session_id, authority.session.account_id);
    if !ui.management.production_appends.capture(state, key, command) {
        "Production addition is outdated or its input queue is full".clone_into(&mut ui.status_text); return;
    }
    service(Some(authority), state, ui);
}

/* Released EditQueue.cpp::Add/InsertInQueue calls CityData immediately;
 * editqueue.ldl ItemsBox.AddButton is never a network spinner. This client
 * serializes high-level explicit append choices through the read-only server's
 * queue-production contract (engine/queue.go and visibility.go), not stale
 * edit-production arrays. Only an OWN receipt returns Pending to Ready;
 * streamed snapshots cannot advance the FIFO. Every unsent choice gets fresh
 * current authorization and a new immutable envelope; failures discard unsent
 * choices rather than retrying/rebasing an already rejected request. Closing
 * Build or changing its selected item does not retarget previously clicked IDs.
 */
/// Services at most one new append after publication, without blocking the UI.
pub(super) fn service(authority: Option<&mut RuntimeAuthority>, state: &mut GameState, ui: &mut InGameUiModel) {
    let Some(authority) = authority else { ui.management.production_appends.cancel(); return; };
    let key = (authority.session.game_id, authority.session.session_id, authority.session.account_id);
    match ui.management.production_appends.prepare(state, key) {
        Ok(Some(command)) => {
            if authority.session.revision() != command.revision || !super::submit_authoritative_command(authority, state, &command.route, command.payload) { ui.management.production_appends.cancel(); }
        }
        Ok(None) => {},
        Err(reason) => { if ui.command_rejection.is_none() { reason.clone_into(&mut ui.status_text); } }
    }
}
