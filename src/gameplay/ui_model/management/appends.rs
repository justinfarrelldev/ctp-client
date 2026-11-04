//! Explicit unsent append intents, not optimistic queue entries or prepared retries.
use super::{ManagementUi, ManagerCommand, ManagerIntent, ManagerView, data};
use crate::gameplay::{model::{GameState, NetworkStatus}, server::ServerProjection};
use alloc::collections::VecDeque;

/// Session identity contains no credentials; unsent intent cannot cross a handoff.
pub(in crate::gameplay) type SessionKey = (i64, i64, i64);
/// One bounded input batch is pinned to the original game/session/turn/rules.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scope {
    /// Exact authenticated game/session/account IDs.
    session: SessionKey,
    /// No deferred click may cross an end-turn boundary.
    turn: u32,
    /// A content reload must not reinterpret a captured choice.
    pin: Option<String>,
}
/// Unsent clicks remain separate from the canonical received queue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PendingAppends {
    /// Captured exact city/content choices, not yet assigned network identities.
    pending: VecDeque<ManagerCommand>,
    /// An accepted immutable command waits for its own ordered acknowledgement.
    flight: Option<ManagerCommand>,
    /// Binding for the whole input batch, discarded on failure/recovery/handoff.
    scope: Option<Scope>,
}
/// Rules identity is a comparison token, never exposed as an executable option.
fn pin(viewer: &ServerProjection) -> Option<&str> { viewer.interface.rules.as_ref()?["content_hash"].as_str() }

/// Finds exactly one current received append payload; never synthesize cost/effects.
fn command(state: &GameState, city_id: &str, id: &str) -> Option<ManagerCommand> {
    let viewer = state.viewer.as_ref()?;
    let city = viewer.cities.iter().find(|city| city.id == city_id && !city.stale)?;
    if !state.cities.iter().any(|current| current.id == crate::gameplay::model::CityId::from_server_id(city_id) && current.owner == crate::gameplay::model::PlayerId::Human) { return None; }
    if !crate::gameplay::server::production::permits(viewer, city, id) { return None; }
    let mut actions = viewer.interface.legal_actions.iter().filter(|action| action.route == "queue-production" && action.entity_id == city_id && action.target_id == id && action.payload["city_id"].as_str() == Some(city_id) && action.payload["item"]["id"].as_str() == Some(id) && action.http_supported());
    let action = actions.next()?;
    if actions.next().is_some() || !crate::gameplay::server::commands::valid(viewer, "queue-production", &action.payload) { return None; }
    if viewer.interface.supports("production_options") && !crate::gameplay::server::production::items(viewer, city)?.iter().find(|item| item["id"].as_str() == Some(id)).is_some_and(|item| ["id", "kind", "cost"].iter().all(|field| item[*field] == action.payload["item"][*field])) { return None; }
    Some(ManagerCommand { revision:viewer.revision, route:action.route.clone(), payload:action.payload.clone() })
}

/* Released ui/interface/EditQueue.cpp::{UpdateButtons,AddItem,Add,
 * InsertInQueue} keeps Add enabled while its visible choice remains selected;
 * repeated units are appended, not a network busy state. Installed
 * english/uidata/layouts/editqueue.ldl::BuildEditorWindow.ItemsBox.AddButton
 * retains its original bounds/art/font. Server integration difference:
 * pending clicks are bounded explicit CITY/CONTENT intents, not queue facts.
 * Read-only server docs/server-contract-repairs.md and visibility.go derive
 * queue-production actions from the same complete append query. Use those
 * exact append payloads, never replay stale edit-production replacements.
 * A fresh envelope is prepared ONLY after the preceding own receipt, with
 * current eligibility/session/turn/pin rechecked; a rejected request is never
 * silently rebased or retried. Other destructive queue controls keep Pending.
 */
/// Add alone stays usable during this append batch; unrelated Pending stays blocked.
pub(super) fn binding(ui: &ManagementUi, state: &GameState, view: &ManagerView) -> Option<(Option<ManagerIntent>, Option<String>)> {
    let city = data::city(state, view)?;
    let id = view.selections.get("buildable")?;
    let append = command(state, &city.id, id)?;
    let allowed = state.network == NetworkStatus::Ready || (state.network == NetworkStatus::Pending && ui.production_appends.flight.is_some() && ui.production_appends.scope.as_ref().is_some_and(|scope| scope.turn == state.turn && scope.pin.as_deref() == state.viewer.as_ref().and_then(pin)));
    if !allowed || !ui.production_appends.capacity(state, &city.id) { return Some((None, Some("Waiting for current authority or production queue capacity".to_owned()))); }
    Some((Some(ManagerIntent::Append(append)), None))
}
impl PendingAppends {
    /// Bounds both the whole FIFO and the selected city's known queue plus clicks.
    fn capacity(&self, state: &GameState, city: &str) -> bool {
        let known = state.viewer.as_ref().and_then(|viewer| viewer.cities.iter().find(|source| source.id == city)).and_then(|source| source.facts["queue"].as_array()).map_or(0_usize, Vec::len);
        let captured = self.pending.iter().chain(self.flight.iter()).filter(|choice| choice.payload["city_id"].as_str() == Some(city)).count();
        self.pending.len().saturating_add(usize::from(self.flight.is_some())) < 256_usize && known.saturating_add(captured) < 256_usize
    }
    /// Captures an explicitly activated current descriptor without preparing a retry.
    pub(in crate::gameplay) fn capture(&mut self, state: &GameState, session: SessionKey, choice: ManagerCommand) -> bool {
        let (Some(city), Some(id), Some(viewer)) = (choice.payload["city_id"].as_str(), choice.payload["item"]["id"].as_str(), state.viewer.as_ref()) else { return false; };
        if !self.capacity(state, city) || command(state, city, id).as_ref() != Some(&choice) { return false; }
        let scope = Scope {session, turn:state.turn, pin:pin(viewer).map(str::to_owned)};
        if self.scope.as_ref().is_some_and(|current| *current != scope) || (state.network != NetworkStatus::Ready && !(state.network == NetworkStatus::Pending && self.flight.is_some())) { return false; }
        self.scope = Some(scope);
        self.pending.push_back(choice);
        true
    }
    /// Drops unsent intentions only; cannot roll back an accepted server command.
    pub(in crate::gameplay) fn cancel(&mut self) { *self = Self::default(); }
    /// Produces at most one freshly authorized append after an own acknowledgement.
    pub(in crate::gameplay) fn prepare(&mut self, state: &GameState, session: SessionKey) -> Result<Option<ManagerCommand>, &'static str> {
        let Some(scope) = self.scope.as_ref() else { return Ok(None); };
        if scope.session != session || scope.turn != state.turn || scope.pin.as_deref() != state.viewer.as_ref().and_then(pin) || matches!(state.network, NetworkStatus::Resynchronizing) {
            self.cancel(); return Err("Unsent production additions canceled after a session, turn, rules or connection change");
        }
        if state.network != NetworkStatus::Ready { return Ok(None); }
        self.flight = None;
        let Some(choice) = self.pending.pop_front() else { self.cancel(); return Ok(None); };
        let next = choice.payload["city_id"].as_str().zip(choice.payload["item"]["id"].as_str()).and_then(|(city,id)| command(state,city,id));
        let Some(next) = next.filter(|next| next.valid_for(state)) else { self.cancel(); return Err("Unsent production additions canceled: the exact city/item is no longer buildable"); };
        self.flight = Some(next.clone());
        Ok(Some(next))
    }
}
