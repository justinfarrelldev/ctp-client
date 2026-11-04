//! Shared attack approval before immutable authoritative enqueue.
use crate::gameplay::{
    model::GameState,
    ui_model::{
        InGameUiModel,
        combat::needs_confirmation,
        management::{ManagerCommand, confirmation::combat as combat_dialog},
    },
};

/* Released ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
 * BeginOrderDelivery/ClearTargetingMode own pending order cancellation;
 * default/gamedata/Orders.txt::ORDER_ATTACK requires target selection.
 * Preserve the mode across its toolbar release, but cancel explicit Escape,
 * right-click, modal/phase blocking and focus loss. Focus-loss cancellation is
 * a client safety adaptation; it never approves or invents a server command.
 */
/// Cancels pending Attack input before another native event consumer owns it.
pub(super) fn cancel_targeting(event: &sdl2::event::Event, state: &GameState, ui: &InGameUiModel, movement: &mut super::MovementInputState) {
    if movement.attack_targeting() && (super::cursor::pointer_blocked(state, ui) || matches!(*event,
        sdl2::event::Event::KeyDown { keycode: Some(sdl2::keyboard::Keycode::ESCAPE), .. }
        | sdl2::event::Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Right, .. }
        | sdl2::event::Event::Window { win_event: sdl2::event::WindowEvent::FocusLost | sdl2::event::WindowEvent::Leave | sdl2::event::WindowEvent::Hidden, .. }
    )) { movement.cancel_attack_targeting(); }
}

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
 * visibility.go::combatActions now advertises exact versioned adjacent cells;
 * old pair advertisements remain compatibility-only. Combat
 * does not require a legal move path into the occupied destination cell.
 */
/// Recognizes only currently visible foreign occupants, never remembered actors.
pub(super) fn foreign_at(state: &GameState, point: crate::gameplay::model::MapPoint) -> bool {
    state.tile(point).is_some_and(|tile| tile.fog == crate::gameplay::model::FogState::Visible)
        && state.units.iter().any(|unit| {
            unit.alive && unit.position == point
                && unit.owner != crate::gameplay::model::PlayerId::Human
        })
}

/// Recognizes a live drag onto a received foreign actor, even if combat is illegal.
pub(super) fn foreign_drop(
    state: &GameState,
    movement: &super::MovementInputState,
    point: crate::gameplay::model::MapPoint,
) -> bool {
    movement.attack_drag_unit().is_some() && foreign_at(state, point)
}
/* Released ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
 * BeginOrderDelivery/ClearTargetingMode and UnitControlPanel.cpp::GiveOrder
 * use pending map-cell input, not an enemy-army chooser. Retain the existing
 * controlpanel.ldl::UnitOrderButtonGrid.Order1 and CivMouse artwork/scaling.
 * This does not create armies or approve peace-breaking; VerifyAttack's source
 * SLIC/MessageBoxDialog warning remains after destination selection.
 */
/// Shared exact-actor pending Attack for toolbar and context, without a popup.
pub(super) fn begin_targeting(state: &mut GameState, ui: &mut InGameUiModel, movement: &mut super::MovementInputState, unit: crate::gameplay::model::UnitId) {
    if crate::gameplay::ui_model::combat::can_target(state, unit) && state.select_unit(unit) {
        if let Some(position) = state.selected_unit().map(|selected| selected.position) {
            super::begin_or_activate_unit_drag(state, movement, position);
            movement.cancel_drag();
            movement.target_attack();
            "Choose an enemy map cell".clone_into(&mut ui.status_text);
        }
    }
}

/// Stops pathing for a cell attack; never asks the player to choose a defender.
pub(super) fn release(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut super::MovementInputState,
    point: crate::gameplay::model::MapPoint,
    authority: Option<&mut super::RuntimeAuthority>,
) {
    /* Released ui/aui_ctp2/SelItemClick.cpp::{MoveArmyClick,MoveDrop,ActionClick}
     * -> SelectedItem::EnterArmyMove -> gs/gameobj/ArmyData.cpp::
     * MoveIntoForeigner/VerifyAttack treats an occupied-cell click and drag as
     * the same attack intent. default/gamedata/Orders.txt::ORDER_ATTACK supplies
     * AttackPosition/CanAttack; script.slc::110bCantAttackHaveTreaty and
     * english/uidata/layouts/messagebox.ldl::ModalWindow establish existing
     * Yes/No approval. Server-authoritative adaptation: only a received exact
     * adjacent cell quote (or safe old pair) can execute, never a movement order into the enemy.
     * Cancel the gesture before approval so release cannot also issue movement.
     * Preserve existing modal/art geometry and scaling.
     */
    movement.retain_selectable(state);
    let unit = (!movement.presentation_stale(state) && foreign_at(state, point)).then(|| movement.active_unit()).flatten();
    let command = unit.and_then(|unit| crate::gameplay::ui_model::combat::target(state, unit, point));
    movement.cancel_attack_targeting();
    if let Some(command) = command {
        super::context_input::apply_context_intent(
            crate::gameplay::ui_model::context::ContextIntent::Command(Box::new(command)),
            state,
            ui,
            movement,
            authority,
        );
    } else {
        let reason = unit.map_or("No current server attack for this cell", |unit| crate::gameplay::ui_model::combat::unavailable_reason(state, unit, point));
        reason.clone_into(&mut ui.status_text);
    }
}
