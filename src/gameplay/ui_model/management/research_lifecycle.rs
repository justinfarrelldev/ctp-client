//! Source manager entry and received research completion, never advance simulation.
use super::{ManagementUi, ManagerCommand, ManagerKind, ManagerView, data, research};
use crate::gameplay::model::GameState;
use alloc::collections::BTreeMap;

/// Shared manager initialization keeps manual and automatic Research entry identical.
pub(super) fn open(ui: &mut ManagementUi, kind: ManagerKind, state: &GameState, city_id: Option<&str>) {
    ui.focused = (kind == ManagerKind::Library).then(|| "SearchWord".to_owned());
    ui.parents.clear();
    if kind == ManagerKind::Library && ui.library.current.is_none() {
        if let Some(id) = state.viewer.as_ref().and_then(|viewer| viewer.interface.research.as_ref()).map(|research| research.target_id.as_str()) {
            ui.library.navigate(id);
        }
    }
    ui.clipboard_request = None;
    ui.search_dragging = false;
    ui.scroll_drag = None;
    ui.value_drag = None;
    if kind == ManagerKind::Library { ui.editor.reset(&ui.library.query); }
    let mut selections = BTreeMap::new();
    selections.insert("build-category".to_owned(), "Units".to_owned());
    if kind == ManagerKind::Research {
        if let Some(id) = research::initial(state) { selections.insert("advance".to_owned(), id.to_owned()); }
    }
    let selected_city = city_id.map(str::to_owned).or_else(|| data::owned_city_ids(state).into_iter().next());
    ui.view = Some(ManagerView {kind, city_id: selected_city, selections, scroll: BTreeMap::new()});
}

/* Released gs/gameobj/Player.cpp::SetHasAdvance checks that the newly acquired
 * advance equals GetResearching, resets offers, picks the next default/goal and
 * calls BuildResearchDialog. That queues dh_invokeResearchAdvance
 * (gfx/spritesys/director.cpp) -> sci_advancescreen_displayMyWindow(message,0).
 * ui/interface/sci_advancescreen.cpp hides Background.CancelButton and does not
 * register its ESC handler in this mode; manual k_SCI_INCLUDE_CANCEL does both.
 * science.ldl::SciAdvanceScreen/Background and info_str.txt::PICK_NEW_DISCOVERY
 * define its visual/message controls. GoalCallback/StatsCallback leave Research
 * alive beneath Library; greatlibrary_ExitCallback reloads its offers/goals.
 * Client difference: compare complete authorized snapshots, never run SetHasAdvance
 * locally or treat a queued command as completion. Require the previous active
 * unknown target to become known, so unrelated grants/initial loads don't open
 * the screen. Parent state carries the message/choice through Library; repeated
 * snapshots cannot retrigger the membership transition. No global scaling change.
 * An exhausted tech tree has no choice to confirm and must not trap the player.
 */
/// Open/refresh completion mode only on an actual received active-target discovery.
pub(super) fn observe(ui: &mut ManagementUi, before: &GameState, after: &GameState) {
    let Some(previous)=before.viewer.as_ref().and_then(|viewer|viewer.interface.research.as_ref()) else {return;};
    let Some(current)=after.viewer.as_ref().and_then(|viewer|viewer.interface.research.as_ref()) else {return;};
    let id=&previous.target_id;
    if id.is_empty() || previous.advances.contains(id) || !current.advances.contains(id)
        || !current.available.iter().any(|candidate| !current.advances.contains(candidate)) {return;}
    let already_open=ui.view.as_ref().is_some_and(|view|view.kind==ManagerKind::Research)
        || ui.parents.iter().any(|view|view.kind==ManagerKind::Research);
    if !already_open {ui.open_related(ManagerKind::Research,after);}
    let view=ui.view.iter_mut().chain(ui.parents.iter_mut()).find(|view|view.kind==ManagerKind::Research);
    if let Some(view)=view {
        view.selections.insert("research-completed".to_owned(),id.clone());
        if research::selected(view,after).is_none() {
            if let Some(target)=research::initial(after) {view.selections.insert("advance".to_owned(),target.to_owned());}
        }
    }
}

/* Released gs/gameobj/Advances.cpp::SetResearching only assigns the target;
 * Player::SetResearching delegates without clearing progress or m_researchGoal.
 * Current server engine/lifecycle.go::setResearch resets both even for an
 * unchanged target. Source sci_advancescreen_backPress/Background.BackButton
 * may confirm the existing default: do not send a destructive redundant order.
 * A different target still requires the exact normal authoritative command.
 * Server visibility.go::legalActions closes ordinary editing once planning is
 * queued. Such a snapshot must not falsely confirm an unknown queued target;
 * normal command validation keeps the chooser open until editing is authorized.
 */
/// A validated unchanged choice is a view-only confirmation, not an order.
pub(super) fn unchanged(ui: &ManagementUi, command: &ManagerCommand, state: &GameState) -> bool {
    state.network == crate::gameplay::model::NetworkStatus::Ready
        && ui.view.as_ref().is_some_and(|view|view.kind==ManagerKind::Research)
        && command.route=="set-research"
        && state.viewer.as_ref().is_some_and(|viewer|viewer.interface.planning_status!="queued")
        && command.payload["advance_id"].as_str().is_some_and(|id|Some(id)==super::science::current_target(state))
}

/// Completion mode has no Cancel/ESC; successful native confirmation closes directly.
pub(super) fn cancel_allowed(ui: &ManagementUi) -> bool {
    ui.view.as_ref().is_none_or(|view|view.kind!=ManagerKind::Research || !view.selections.contains_key("research-completed"))
}
