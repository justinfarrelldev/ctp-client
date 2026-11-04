//! Frozen former clone-and-replace publication, independent of owned handoff.
use super::{GameState, InGameUiModel, MovementInputState, NetworkStatus, RuntimeAuthority, ServerProjection};
use crate::gameplay::model::PlayerId;
use alloc::collections::BTreeSet;

/// Former model replacement body, including monotonic, selection and new-city policy.
fn replace(authority: &RuntimeAuthority, state: &mut GameState, projection: &ServerProjection) {
    if state.viewer.as_ref().is_some_and(|current| current.revision > projection.revision) { return; }
    let filters = state.filters;
    let selected = state.selected_unit;
    let mut next = super::state_from_authority_projection(authority, projection);
    next.selected_unit = selected.filter(|id| next.units.iter().any(|unit| unit.id == *id && unit.alive && unit.owner == PlayerId::Human));
    next.selected_city = state.selected_city.filter(|id| crate::gameplay::model::selection::selectable_city(&next, *id).is_some());
    if next.turn == state.turn {
        if let Some(before) = state.selected_unit() { crate::gameplay::model::selection::select_after_movement(&mut next, before); }
    }
    let previous_cities: BTreeSet<_> = state.cities.iter().map(|city| city.id).collect();
    next.city_build_menu = next.cities.iter().find(|city| city.owner == PlayerId::Human && !previous_cities.contains(&city.id)).map(|city| city.id);
    next.filters = filters;
    next.popups.clear();
    *state = next;
}

/// Former complete Snapshot/Receipt data paths; other outcome variants are untouched.
pub(super) fn apply_data(authority: &mut RuntimeAuthority, state: &mut GameState, ui: &mut InGameUiModel, movement: &mut MovementInputState, snapshot: ServerProjection, receipt: bool) {
    if receipt {
        let already_displayed = state.network != NetworkStatus::Resynchronizing && authority.session.projection.as_ref() == Some(&snapshot) && state.viewer.as_ref() == Some(&snapshot);
        if snapshot.revision >= authority.session.revision() && !already_displayed {
            let before = state.clone();
            replace(authority, state, &snapshot);
            authority.session.apply_projection(snapshot);
            movement.actors.reconcile(&before, state);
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
        let before = state.clone();
        replace(authority, state, &snapshot);
        authority.session.apply_projection(snapshot);
        movement.actors.reconcile(&before, state);
        ui.management.reconcile(state);
        ui.management.observe_research_completion(&before, state);
        if pending { state.network = NetworkStatus::Pending; }
        ui.context = None;
        if let Some(rejection) = ui.command_rejection.as_ref() { ui.status_text = rejection.label(); }
        else if recovering { "State resynchronized.".clone_into(&mut ui.status_text); }
        else if ui.status_text != "State resynchronized." { ui.status_text.clear(); }
    }
    movement.retain_selectable(state);
}
