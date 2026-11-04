//! AUI source descriptions share native/semantic IDs, without mutating receipts.
use super::{InGameUiModel, management::ManagerWidget};
use crate::gameplay::model::{GameState, NetworkStatus};
use alloc::borrow::Cow;

/// Valid public actor for the original-color turn indicator, never an inferred AI.
pub(in crate::gameplay) fn turn_actor(state: &GameState) -> Option<&str> {
    let viewer = state.viewer.as_ref()?;
    let context = viewer.interface.turn_context.as_ref()?;
    let actor = context.active_player_id.as_deref()?;
    (viewer.interface.supports("turn_context")
        && context.version == "committed-turn-context-v1"
        && context.revision == viewer.revision && context.turn == viewer.turn
        && context.status == "acting" && matches!(context.mode.as_str(), "sequential" | "long_turn")
        && state.roster.slot(actor).is_some()).then_some(actor)
}

/// Same visible descriptor metadata for semantic ID inspection and native hover.
pub(super) fn source_id(ui: &InGameUiModel, id: &str, state: &GameState) -> Option<String> {
    ui.management
        .widgets(state)
        .iter()
        .find(|widget| widget.id == id)
        .and_then(|widget| caption(ui, widget))
}
/// Original MouseMoveOver/MouseMoveAway ownership is ephemeral. Keyboard focus
/// uses the same metadata; neither overwrites queued/recovery/result messages.
pub(super) fn footer<'ui>(ui: &'ui InGameUiModel, state: &GameState) -> Cow<'ui, str> {
    // Explicit integration difference: source status tips do not acknowledge
    // HTTP commands. Keep the safe rejection visible even during native hover.
    if let Some(rejection)=ui.command_rejection.as_ref(){return Cow::Owned(rejection.label());}
    /* Released ui/interface/StatusBar.cpp::{SetText,Update} and
     * ui/aui_common/aui_control.cpp::{MouseMoveOver,MouseMoveAway} display the
     * current source tip or empty text, not scheduler diagnostics. The installed
     * controlpanel.ldl StatusBar/upst01.rim has no acting-player sentence.
     * Keep explicit command notices separate; Unexplored belongs to map hover.
     */
    let fallback = Cow::Borrowed(ui.status_text.as_str());
    if state.network != NetworkStatus::Ready
        || !state.popups.is_empty()
        || ui.operation.is_some()
        || ui.messages.selected.is_some()
        || ui.open_menu.is_some()
        || ui.context.is_some()
    {
        return fallback;
    }
    if !ui.keyboard_status && ui.pointer.is_none() {
        return fallback;
    }
    let widgets = ui.management.widgets(state);
    let owner = if ui.keyboard_status {
        ui.management
            .focused
            .as_ref()
            .and_then(|id| widgets.iter().find(|widget| widget.id == *id))
    } else {
        ui.pointer.and_then(|(x, y)| {
            widgets.iter().rev().find(|widget| {
                widget.rect.contains(x, y)
                    && (widget.intent.is_some()
                        || widget.unavailable.is_some()
                        || widget.node.field("statustext").is_some())
            })
        })
    };
    owner
        .and_then(|widget| caption(ui, widget))
        .or_else(|| map_caption(ui, state))
        .map_or(fallback, Cow::Owned)
}
/* Released ui/aui_ctp2/background.cpp::MouseMoveInside forwards
 * InfoBar::SetTextFromMap to StatusBar::SetText. InfoBar.cpp::SetTextFromMap
 * establishes owner - terrain, five spaces, city OR improvements/river and
 * positive ( F: P: C:) yields, then visible units. english/gamedata/ldl_str.txt
 * INFOBAR_* supplies exact punctuation; controlpanel.ldl::StatusBar and
 * upst01.rim own the unchanged 468x17 footer. Reference
 * images/ctp2_references/right-click-terrain-with-no-unit-on.png shows
 * Roman - Mountain ( P:15 C:10). Use ONLY received observations, not local
 * terrain rules/hidden cells; unavailable yields are explicitly unknown.
 * The source clears its buffer before its same-cell early return: do not
 * preserve that original bug (no coordinate-only memo here).
 */
/// Tile description is ephemeral and never consumes an operational receipt.
fn map_caption(ui: &InGameUiModel, state: &GameState) -> Option<String> {
    if ui.keyboard_status || ui.management.view.is_some() { return None; }
    let point = ui.hovered_tile?;
    let book = &ui.management.book;
    let Some(tile) = state.viewer.as_ref().and_then(|viewer| viewer.tiles.iter().rev().find(|tile| tile.x == point.x && tile.y == point.y)) else {
        return Some(book.label("INFOBAR_UNEXPLORED").to_owned());
    };
    let nation = |owner: &str| -> Option<String> {
        let players = state.viewer.as_ref()?.interface.players.as_ref()?.as_array()?;
        let id = players.iter().find(|player| player["id"].as_str() == Some(owner))?["civilization_id"].as_str()?;
        let key = format!("civilization/{id}/singular");
        let label = book.label(&key);
        (label != key).then(|| label.to_owned())
    };
    let mut text = String::new();
    if let Some(owner) = tile.owner_id.as_deref().and_then(nation) { text.push_str(&owner); text.push_str(" - "); }
    let terrain = if tile.terrain.starts_with("TERRAIN_") { tile.terrain.clone() } else { format!("TERRAIN_{}", tile.terrain.to_uppercase()) };
    text.push_str(book.label(&terrain));
    text.push_str("     ");
    if let Some(city) = state.viewer.as_ref()?.cities.iter().find(|city| city.tile_id == tile.id) {
        text.push_str(book.label("INFOBAR_CITY"));
        text.push_str(city.facts["name"].as_str().unwrap_or("—"));
        if let Some(owner) = nation(&city.owner_id) { text.push('('); text.push_str(&owner); text.push(')'); }
        text.push_str("     ");
    } else {
        if tile.river == Some(true) { text.push_str(book.label("INFOBAR_RIVER")); }
        text.push('(');
        for (key, value) in [("INFOBAR_FOOD_LABEL", tile.yields.as_ref().map(|yields| yields.food)), ("INFOBAR_PROD_LABEL", tile.yields.as_ref().map(|yields| yields.production)), ("INFOBAR_GOLD_LABEL", tile.yields.as_ref().map(|yields| yields.gold))] {
            if value.is_none_or(|value| value > 0_i64) {
                text.push_str(book.label(key));
                text.push_str(&value.map_or_else(|| "—".to_owned(), |value| value.to_string()));
            }
        }
        text.push(')');
    }
    if !tile.stale {
        let units: Vec<_> = state.viewer.as_ref()?.units.iter().filter(|unit| unit.tile_id == tile.id).collect();
        if !units.is_empty() && (state.viewer.as_ref()?.cities.iter().all(|city| city.tile_id != tile.id) || state.roster.viewer() == Some(units[0_usize].owner_id.as_str())) {
            text.push_str(book.label("INFOBAR_UNITS"));
            if let Some(owner) = nation(&units[0_usize].owner_id) { text.push('('); text.push_str(&owner); text.push_str(") "); }
            for (index, unit) in units.iter().enumerate() {
                if index > 0_usize { text.push_str(", "); }
                text.push_str(book.label(&unit.type_id));
            }
        }
    }
    Some(text)
}

/// Disabled reasons take precedence; missing raw localization keys never leak
/// into the native footer. Decorative children do not steal control ownership.
fn caption(ui: &InGameUiModel, widget: &ManagerWidget) -> Option<String> {
    if let Some(reason) = widget.unavailable.as_ref() {
        return Some(reason.clone());
    }
    let key = widget
        .node
        .field("statustext")
        .filter(|key| !key.trim().is_empty())?;
    let localized = ui.management.book.label(key);
    if localized == key && key.starts_with("STATUSBAR_") {
        None
    } else {
        Some(localized.to_owned())
    }
}
