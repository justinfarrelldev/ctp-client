//! Source selected-cell army presentation; never a second membership authority.
use super::{ManagementUi, ManagerKind, ManagerView, data};
use crate::gameplay::{
    model::{GameState, UnitId},
    server::{ServerProjection, ServerUnitProjection},
};
use alloc::collections::{BTreeMap, BTreeSet};

/// Source slot/army capacity; never index past the released twelve switches.
const CAPACITY: usize = 12_usize;
/// Original slot and row drawing, separate from membership/selection validation.
mod widgets;

/* Released ctp2_source/ctp2_code/ui/interface/armymanagerwindow.cpp::
 * ArmyManagerWindow::{Display,NotifySelection,FillArmies,Update,List,Close}
 * anchors the window to the selected army's CELL. FillArmies lists each local
 * multi-unit army plus the selected singleton, not every owned unit globally.
 * Update fills InArmyBox from the selected army and OutOfArmyBox from OTHER
 * singleton armies at that cell; unused AM_UNIT_ICON switches lose both images.
 * Installed ctp2/ctp2_data/english/uidata/layouts/armymanager.ldl::ArmyManager/ArmyManagerItem
 * define unchanged layout; widgets.rs traces runtime icon/count/health styling.
 *
 * Server333ca878 visibility.go::UnitProjection publishes own unit army_id but no
 * named/ordered Army records. Use exact current owner/actor identities and
 * received unit order for PRESENTATION only, never claim canonical member order
 * or invent names/singleton armies. Legacy independent units are shown as Other
 * Units (explicit integration adaptation), not fabricated army rows. Missing,
 * malformed, conflicting, cargo/space/dead/foreign or cross-cell groups cannot
 * supply a partial fake count. No client group/create/join/leave/rename occurs.
 */
/// One wholly admitted own army in received display order, never canonical order.
struct Army<'state> {
    /// Exact received army identity.
    id: &'state str,
    /// Complete current own noncargo members at one known cell.
    members: Vec<&'state ServerUnitProjection>,
}
/// A single bounded presentation computation, shared by all slot decorators.
#[derive(Default)]
struct Composition<'state> {
    /// Same-cell source list, including the selected singleton only.
    armies: Vec<Army<'state>>,
    /// Current admitted selected army, not an implicit neighboring row.
    selected: Option<&'state str>,
    /// Received members of that selected army.
    members: Vec<&'state ServerUnitProjection>,
    /// Other own singletons/legacy independent units at this exact cell.
    others: Vec<&'state ServerUnitProjection>,
}

/// Initial scope comes only from the explicitly selected living owned actor.
pub(super) fn initialize(ui: &mut ManagementUi, state: &GameState) {
    let Some(view) = ui
        .view
        .as_mut()
        .filter(|view| view.kind == ManagerKind::Army)
    else {
        return;
    };
    let Some(source) = selected_source(state) else {
        return;
    };
    view.selections
        .insert("army-anchor".to_owned(), source.id.clone());
    view.selections
        .insert("army-tile".to_owned(), source.tile_id.clone());
    if let Some(id) = army_id(source) {
        view.selections.insert("army".to_owned(), id.to_owned());
    }
}
/// Native list rows use the same complete source composition as the unit grid.
pub(super) fn rows(state: &GameState, view: &ManagerView) -> Vec<(String, String)> {
    composition(state, view)
        .armies
        .into_iter()
        .map(|army| (army.id.to_owned(), army.members.len().to_string()))
        .collect()
}
/// Decorates once after generic traversal, avoiding a full roster scan per slot.
pub(super) fn decorate(
    ui: &ManagementUi,
    state: &GameState,
    view: &ManagerView,
    output: &mut Vec<super::ManagerWidget>,
) {
    if view.kind == ManagerKind::Army {
        widgets::decorate(ui, view, &composition(state, view), output);
    }
}
/// Local switch toggles and list changes do not mutate canonical membership.
pub(super) fn select(view: &mut ManagerView, key: &str, value: &str) -> Option<bool> {
    if view.kind != ManagerKind::Army {
        return None;
    }
    match key {
        "army" => {
            clear_slots(view);
            view.selections.insert(key.to_owned(), value.to_owned());
            view.selections.remove("army-anchor");
        }
        "army-in" | "army-out" => {
            let slot = format!("{key}:{value}");
            if view.selections.remove(&slot).is_none() {
                view.selections.insert(slot, "true".to_owned());
            }
        }
        _ => return None,
    }
    Some(true)
}
/// Selection flags cannot survive removal, changed membership/cell or ownership.
pub(super) fn reconcile(view: &mut ManagerView, state: &GameState) {
    if view.kind != ManagerKind::Army {
        return;
    }
    let before = (
        view.selections.get("army").cloned(),
        view.selections.get("army-tile").cloned(),
    );
    let source = view.selections.get("army-anchor").map_or_else(
        || {
            let current = composition(state, view);
            current.members.first().copied()
        },
        |anchor| unique_owned(state, anchor),
    );
    if let Some(source) = source {
        view.selections
            .insert("army-anchor".to_owned(), source.id.clone());
        view.selections
            .insert("army-tile".to_owned(), source.tile_id.clone());
        if let Some(id) = army_id(source) {
            view.selections.insert("army".to_owned(), id.to_owned());
        } else {
            view.selections.remove("army");
        }
    } else {
        view.selections.remove("army-anchor");
        view.selections.remove("army");
    }
    if before
        != (
            view.selections.get("army").cloned(),
            view.selections.get("army-tile").cloned(),
        )
    {
        clear_slots(view);
    }
    let current = composition(state, view);
    let flags: BTreeSet<_> = current
        .members
        .iter()
        .map(|unit| format!("army-in:{}", unit.id))
        .chain(
            current
                .others
                .iter()
                .map(|unit| format!("army-out:{}", unit.id)),
        )
        .collect();
    view.selections
        .retain(|key, _| !slot_key(key) || flags.contains(key));
}
/// Current army row may select only a real current own actor at this source cell.
pub(super) fn preferred_actor(state: &GameState, view: &ManagerView) -> Option<UnitId> {
    let current = composition(state, view);
    current
        .members
        .iter()
        .find(|unit| Some(UnitId::from_server_id(&unit.id)) == state.selected_unit)
        .or_else(|| current.members.first())
        .map(|unit| UnitId::from_server_id(&unit.id))
}
/// Remove only local member toggles, not unrelated manager/row identities.
fn clear_slots(view: &mut ManagerView) {
    view.selections.retain(|key, _| !slot_key(key));
}
/// Fixed role prefix keeps arbitrary canonical member values out of role parsing.
fn slot_key(key: &str) -> bool {
    key.starts_with("army-in:") || key.starts_with("army-out:")
}
/// Empty/absent Go omitempty army IDs are independent; malformed values aren't IDs.
fn army_id(unit: &ServerUnitProjection) -> Option<&str> {
    unit.facts["army_id"].as_str().filter(|id| !id.is_empty())
}
/// Known empty/missing transport and false/missing status are valid Go omission.
fn eligible(unit: &ServerUnitProjection) -> bool {
    !unit.id.is_empty()
        && !unit.tile_id.is_empty()
        && unit
            .facts
            .get("transport_id")
            .is_none_or(|value| value.as_str() == Some(""))
        && ["in_space", "stale"].iter().all(|key| {
            unit.facts
                .get(key)
                .is_none_or(|value| value.as_bool() == Some(false))
        })
}
/// Duplicate or foreign aliases never borrow the local model's hashed ownership.
fn unique_owned<'state>(
    state: &'state GameState,
    id: &str,
) -> Option<&'state ServerUnitProjection> {
    let owner = state.roster.viewer()?;
    let mut matches = state
        .viewer
        .as_ref()?
        .units
        .iter()
        .filter(|unit| unit.id == id);
    let unit = matches.next()?;
    (matches.next().is_none()
        && unit.owner_id == owner
        && eligible(unit)
        && data::owned_units(state).iter().any(|owned| owned.id == id))
    .then_some(unit)
}
/// The source selected unit is a UI fact, never a first-owned/country heuristic.
fn selected_source(state: &GameState) -> Option<&ServerUnitProjection> {
    let selected = state.selected_unit?;
    let unit = data::owned_units(state)
        .into_iter()
        .find(|unit| UnitId::from_server_id(&unit.id) == selected)?;
    unique_owned(state, &unit.id)
}
/// A duplicate cell or an unknown own membership link cannot establish complete counts.
fn known_scope(viewer: &ServerProjection, owner: &str, tile: &str) -> bool {
    let mut tiles = viewer.tiles.iter().filter(|candidate| candidate.id == tile);
    let Some(cell) = tiles.next() else {
        return false;
    };
    !cell.stale
        && tiles.next().is_none()
        && !viewer.units.iter().any(|unit| {
            unit.owner_id == owner
                && unit.tile_id == tile
                && unit
                    .facts
                    .get("army_id")
                    .is_some_and(|value| !value.is_string())
        })
}

/// Linear/grouped validation preserves received order with bounded twelve-slot output.
fn composition<'state>(state: &'state GameState, view: &ManagerView) -> Composition<'state> {
    let Some(viewer) = state.viewer.as_ref() else {
        return Composition::default();
    };
    let Some(owner) = state.roster.viewer() else {
        return Composition::default();
    };
    let Some(tile) = view.selections.get("army-tile") else {
        return Composition::default();
    };
    if !known_scope(viewer, owner, tile) {
        return Composition::default();
    }
    let actor_ids: BTreeSet<_> = data::owned_units(state)
        .into_iter()
        .map(|unit| unit.id.as_str())
        .collect();
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut groups = BTreeMap::<&str, Vec<&ServerUnitProjection>>::new();
    for unit in &viewer.units {
        let count = counts.entry(&unit.id).or_default();
        *count = count.saturating_add(1_usize);
        if let Some(id) = army_id(unit) {
            groups.entry(id).or_default().push(unit);
        }
    }
    let admitted = |unit: &&ServerUnitProjection| {
        unit.owner_id == owner
            && unit.tile_id == *tile
            && eligible(unit)
            && actor_ids.contains(unit.id.as_str())
            && counts.get(unit.id.as_str()) == Some(&1_usize)
    };
    groups.retain(|_, members| {
        !members.is_empty() && members.len() <= CAPACITY && members.iter().all(admitted)
    });
    let mut result = Composition::default();
    let mut seen = BTreeSet::new();
    for unit in &viewer.units {
        if !admitted(&unit) {
            continue;
        }
        if let Some(id) = army_id(unit) {
            let Some(members) = groups.get(id) else {
                continue;
            };
            let selected = view
                .selections
                .get("army")
                .is_some_and(|choice| choice == id);
            if selected {
                result.selected = Some(id);
            }
            if seen.insert(id) {
                if selected {
                    result.members.clone_from(members);
                }
                if members.len() > 1_usize || selected {
                    result.armies.push(Army {
                        id,
                        members: members.clone(),
                    });
                }
            }
            if !selected && members.len() == 1_usize {
                result.others.push(unit);
            }
        } else if unit
            .facts
            .get("army_id")
            .is_none_or(|value| value.as_str() == Some(""))
        {
            result.others.push(unit);
        }
    }
    result.others.truncate(CAPACITY);
    result
}
