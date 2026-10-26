//! Shared attack approval before immutable authoritative enqueue.
use crate::gameplay::{
    model::GameState,
    ui_model::{
        InGameUiModel,
        combat::needs_confirmation,
        management::{ManagerCommand, confirmation::combat as combat_dialog},
    },
};

/* Released ArmyData.cpp::VerifyAttack and script.slc::110bCantAttackHaveTreaty
 * guard all order origins, not only drag movement. Confirmation captures the
 * exact received payload/revision; unknown diplomacy asks rather than assumes war.
 */
/// Returns true when submission must stop for explicit source Yes/No approval.
pub(super) fn confirm(state: &GameState, ui: &mut InGameUiModel, command: &ManagerCommand) -> bool {
    if !needs_confirmation(state, command) {
        return false;
    }
    ui.operation = combat_dialog::dialog(&ui.management, state, command.clone());
    if ui.operation.is_none() {
        "Attack confirmation is unavailable".clone_into(&mut ui.status_text);
    }
    true
}

/* Released ArmyData.cpp::VerifyAttack guards foreign-cell movement;
 * visibility.go::combatActions advertises exact adjacent army pairs. Combat
 * does not require a legal move path into the occupied destination cell.
 */
/// Recognizes a live drag onto a received foreign actor, even if combat is illegal.
pub(super) fn foreign_drop(
    state: &GameState,
    movement: &super::MovementInputState,
    point: crate::gameplay::model::MapPoint,
) -> bool {
    movement.attack_drag_unit().is_some()
        && state.units.iter().any(|unit| {
            unit.alive
                && unit.position == point
                && unit.owner != crate::gameplay::model::PlayerId::Human
        })
}
/// Stops pathing and sends only the exact advertised combat intent through approval.
pub(super) fn release(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut super::MovementInputState,
    point: crate::gameplay::model::MapPoint,
    authority: Option<&mut super::RuntimeAuthority>,
) {
    let command = movement
        .attack_drag_unit()
        .and_then(|unit| crate::gameplay::ui_model::combat::target(state, unit, point));
    movement.cancel_drag();
    if let Some(command) = command {
        super::context_input::apply_context_intent(
            crate::gameplay::ui_model::context::ContextIntent::Command(Box::new(command)),
            state,
            ui,
            movement,
            authority,
        );
    } else {
        "No unique legal attack at this destination".clone_into(&mut ui.status_text);
    }
}
