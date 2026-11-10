//! Presentation sounds at input/received-data boundaries, never guessed gameplay.
#[cfg(test)]
mod tests;
/// Authoritative production start/completion voices, including omitted empty queues.
#[cfg(test)]
mod production_tests;
/// Explicit own transport membership transitions, never passenger footsteps.
mod transport;
/// Original production voices use only current own queues and completion notices.
mod production;
use super::{Camera, MovementInputState, RuntimeAuthority};
use crate::gameplay::{GameplayOutcome, audio::{self, GameplaySound, SoundRequest, UnitSound}, model::{GameState, PlayerId}, ui_model::InGameUiModel};
use sdl2::event::Event;
use alloc::collections::{BTreeMap, BTreeSet};
/// Independent presentation entropy; reproducible for exact input/receipt tests.
const fn sample(ui: &mut InGameUiModel) -> u32 {
    ui.sound_random = ui.sound_random.wrapping_mul(1_664_525_u32).wrapping_add(1_013_904_223_u32);
    ui.sound_random
}

/// Exact selected original type, never inferred from the render fallback `UnitKind`.
fn selected(state: &GameState, ui: &mut InGameUiModel) {
    let Some(unit) = state.selected_unit().filter(|unit| unit.owner == PlayerId::Human) else { return; };
    let Some(source) = state.viewer.as_ref().and_then(|viewer| viewer.units.iter().find(|source| crate::gameplay::model::UnitId::from_server_id(&source.id) == unit.id)) else { return; };
    if source.type_id.is_empty() { return; }
    if let Some(request) = audio::selection(&source.type_id, source.movement > 0_i16, sample(ui)) { ui.sound_requests.push(request); }
}

/* Released ui/aui_ctp2/SelItem.cpp::PlaySelectedSound and UnitControlPanel.cpp
 * selection callbacks use the same UnitRecord voice for map/panel selection.
 * controlpanel.ldl UnitButton/stack icons retain their existing geometry/art.
 * Observe actual accepted selection/activation, not arbitrary map mouse-down,
 * disabled buttons, hover, wheel, or duplicate mouse-up. Receipt selection is
 * handled separately below; no new command or world mutation is introduced.
 */
/// Wraps native dispatch so early-returning modal owners cannot skip sound capture.
pub(super) fn handle_event(event: &Event, state: &mut GameState, ui: &mut InGameUiModel, camera: &mut Camera, movement: &mut MovementInputState, authority: Option<&mut RuntimeAuthority>) -> Option<GameplayOutcome> {
    let _scale=crate::gameplay::display::UiScope::new(ui.management.ui_scale);
    let event=super::ui_scale::event(event);
    let before = (state.selected_unit, movement.active_unit());
    let selection_before=movement.selection_pulse;
    let outcome = super::dispatch_event(&event, state, ui, camera, movement, authority);
    /* GiveOrder/BeginOrderDelivery -> SelItem::Deselect provenance is shared
     * with runtime.rs/context_input.rs. Modal managers/choosers return early,
     * so finish the same admitted-order targeting retirement at this native
     * outer boundary too. Retiring targeting is NOT a new unit-selection voice.
     */
    if state.network==crate::gameplay::model::NetworkStatus::Pending {movement.deactivate();}
    crate::gameplay::ui_model::transport::reconcile(state,ui);
    let after = (state.selected_unit, movement.active_unit());
    /* Released SelItem.cpp::SelectedItem::PlaySelectedSound chooses the
     * installed Units.txt::UNIT_SETTLER SoundSelect2 -> sounds.txt::
     * SOUND_SELECT2_SETTLER/GUV282.WAV (How about here?) on eligible selection,
     * not from idle, hovering, settling, failed orders or every receipt/frame.
     * The release defines the sampler but contains no caller; this modern
     * accepted-input boundary wires it without preserving that dead callback.
     * Include repeated accepted selection of the SAME active unit; comparing
     * IDs alone incorrectly made the alternate line effectively disappear.
     * Preserve the source1/3 gate, 1/2 alternatives/CantMove and VOICE slider;
     * pulse ownership suppresses duplicate press/release without coordinates.
     */
    if after.0.is_some()&&((movement.selection_pulse!=selection_before&&after.1.is_some())||(before!=after&&(before.0!=after.0||after.1.is_some()))) {selected(state,ui);}
    outcome
}

/* Released sound/soundevent.cpp::SoundCreateCityEvent (GEV_CreateCity POST)
 * plays GAMESOUNDS_SETTLE_CITY only for the visible owner. spritesys/
 * directorevent.cpp::DirectorMoveUnitsEvent -> Director::AddMove uses GetMoveSoundID;
 * SelItem.cpp::MoveArmy supplies the separate acknowledgement voice. Original
 * Units.txt/sounds.txt own all per-type assignments, not the unit art fallback.
 * Server integration difference: movement/settlement here follow actual
 * received changes, never queued intents. Snapshot disappearance is NOT death
 * (fog, embarkation/disband/capture may remove units); without an explicit
 * combat outcome it must not fabricate attack/death/victory audio. Identical
 * receipts/queued planning and new unexplored geography cannot replay effects.
 */
/// Emits one-shot confirmed changes from the already-owned prior display.
pub(super) fn received(before: &GameState, after: &GameState, ui: &mut InGameUiModel) {
    let (Some(old), Some(new)) = (before.viewer.as_ref(), after.viewer.as_ref()) else { return; };
    if old == new { return; }
    transport::received(before,after,ui);
    production::received(old,new,ui);
    let cities: BTreeSet<_> = before.cities.iter().map(|city| city.id).collect();
    let units: BTreeMap<_, _> = old.units.iter().map(|unit| (unit.id.as_str(), unit)).collect();
    for city in &after.cities {
        if city.owner == PlayerId::Human && !cities.contains(&city.id) { ui.sound_requests.push(SoundRequest::Game(GameplaySound::Settle)); }
    }
    for unit in new.units.iter().filter(|unit| !unit.type_id.is_empty()) {
        if units.get(unit.id.as_str()).is_some_and(|previous| previous.type_id == unit.type_id && previous.tile_id != unit.tile_id && transport::on_map(previous)&&transport::on_map(unit)) {
            ui.sound_requests.push(SoundRequest::Unit(unit.type_id.clone(), UnitSound::Move));
            if after.roster.viewer() == Some(unit.owner_id.as_str()) && sample(ui) % 3_u32 == 0_u32 { ui.sound_requests.push(SoundRequest::Unit(unit.type_id.clone(), UnitSound::Acknowledge)); }
        }
    }
    if before.selected_unit != after.selected_unit { selected(after, ui); }
}

/// Standard original AUI execute click, shared by native and semantic controls.
pub(super) fn click(ui: &mut InGameUiModel) { ui.sound_requests.push(SoundRequest::Game(GameplaySound::UiClick)); }
