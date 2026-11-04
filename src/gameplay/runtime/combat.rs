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
 * visibility.go::combatActions advertises exact adjacent army pairs. Combat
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
/// Stops pathing for an exact battle approval or explicit preparation/defender choice.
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
     * adjacent army quote can execute, never a movement order into the enemy.
     * Cancel the gesture before approval so release cannot also issue movement.
     * Preserve existing modal/art geometry and scaling.
     */
    movement.retain_selectable(state);
    let unit = (!movement.presentation_stale(state) && foreign_at(state, point)).then(|| movement.active_unit()).flatten();
    let actions = unit.map_or_else(Vec::new, |unit| crate::gameplay::ui_model::combat::actions(state, unit, point));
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
    } else if !actions.is_empty() {
        /* Released gs/gameobj/Player.cpp::InsertUnitReference normally creates a
         * singleton; ArmyData.cpp::MoveIntoForeigner/VerifyAttack resolves the
         * cell. Legacy server unitActions instead supplies explicit army-create,
         * and combatActions quotes individual defenders. Existing OperationDialog
         * choices/Cancel/Enter and MessageBoxDialog.cpp::Query approval retain
         * their current geometry/art/scaling (messagebox.ldl::ModalWindow for the
         * later war warning). These numbered army choices and preparation are a
         * server-contract adaptation, NOT retail whole-cell combat. Ordinals bind
         * exact received bodies, never guessed strength/order/hidden units. A
         * formation receipt cannot automatically approve combat: retry the target
         * against fresh quotes; the original Yes/No still guards breaking peace.
         */
        let preparing = actions.first().is_some_and(|action| action.route == "army-create");
        let destination = state.cities.iter().find(|city| city.position == point).map_or("target", |city| city.name.as_str());
        let title = if preparing { format!("Form army for {destination}") } else { format!("Choose defender in {destination}") };
        ui.operation = crate::gameplay::ui_model::operations::OperationDialog::actions(state, &title, actions.into_iter());
        if let Some(dialog) = ui.operation.as_mut() {
            for (index, choice) in dialog.choices.iter_mut().enumerate() {
                choice.label = if preparing { "Form selected unit's army".to_owned() } else { format!("Attack defender army {}", index.saturating_add(1_usize)) };
            }
        }
        if preparing { "Form army, wait for confirmation, then attack the target again".clone_into(&mut ui.status_text); }
    } else {
        "Attack unavailable: no current server battle or army-formation action".clone_into(&mut ui.status_text);
    }
}
