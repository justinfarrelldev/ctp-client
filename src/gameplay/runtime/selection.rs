//! Map selection, source panel handoff and completed movement integration.
use super::{
    Camera, MovementInputState, RuntimeAuthority, movement, submit_authoritative_move_path,
};
use crate::gameplay::model::{CityId, GameState, MapPoint, NetworkStatus, UnitId};
use crate::gameplay::ui_model::{ControlPanelTab, InGameUiModel};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItemClick.cpp::
 * NewRegisterClick/GetClickedThing/SelectArmyStartMoveClick/SelectCityClick/
 * MoveDrop and SelItem.cpp::SetSelectUnit select an army first, then city
 * on stationary repeated clicks. SetSelectUnit calls MainControlPanel::
 * SelectedCity/SelectedUnit (ui/interface/MainControlPanel.cpp) and, with
 * AutoSwitchTabs, ControlPanelWindow::SetTab (controlpanelwindow.cpp).
 * Installed English controlpanel.ldl::{CityInfoTabWindow,UnitInfoTabWindow,
 * ControlPanelWindow.ControlPanel.ControlTabPanel.{CityTab,UnitTab}} supplies
 * panel controls. This restores auto-switch behavior; no new preference UI.
 * Keep existing layout/scaling: this changes identity/behavior, not dimensions.
 * Unit press starts a potential drag; city selection cancels all unit pathing.
 * Empty-city selection deliberately precedes hover-path dispatch per user request.
 */
/// Handles only unblocked map input, retaining source-pose/stale-frame picking.
pub(super) fn map_click(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    movement: &mut MovementInputState,
    x: i32,
    y: i32,
    mut authority: Option<&mut RuntimeAuthority>,
) {
    if let Some(point)=camera.screen_to_tile(x,y) {
        if super::transport_input::land_at(state,ui,movement,point,authority.as_deref_mut()) {return;}
        if super::transport_input::board_at(state,ui,movement,point,authority.as_deref_mut()) {return;}
    }
    if movement::begin_presented_unit_drag(state, movement, camera, x, y) {
        if movement.active_unit().is_some() && !movement.presentation_stale(state) {
            ui.active_tab = ControlPanelTab::Unit;
        }
        return;
    }
    let Some(point) = camera.screen_to_tile(x, y) else {
        return;
    };
    if !state
        .units
        .iter()
        .any(|unit| unit.alive && unit.position == point)
    {
        if let Some(id) = state.city_at(point).map(|city| city.id) {
            if select_city(state, ui, movement, id) {
                return;
            }
        }
    }
    if movement::begin_map_unit_drag(state, movement, point) {
        ui.active_tab = ControlPanelTab::Unit;
        return;
    }
    /* Released ui/aui_ctp2/SelItemClick.cpp::{MoveArmyClick,ActionClick} ->
     * EnterArmyMove -> gs/gameobj/ArmyData.cpp::{MoveIntoForeigner,VerifyAttack}
     * routes foreign-cell movement through combat and the treaty warning.
     * default/gamedata/Orders.txt::ORDER_ATTACK defines AttackPosition/CanAttack.
     * Use the same advertised-target/Yes-No path as a drag, not an ordinary
     * move into an occupied cell. Existing modal geometry/scaling is unchanged.
     */
    if movement.active_unit().is_some() && super::combat::foreign_at(state, point) {
        super::combat::release(state, ui, movement, point, authority);
        return;
    }
    /* Released ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
     * ControlPanelWindow::BeginOrderDelivery keeps ORDER_ATTACK pending
     * for target selection (Orders.txt::AttackPosition), not a plain move order.
     * An empty/unquoted target cannot silently become movement or a war action.
     */
    if movement.attack_targeting() {
        "Choose a visible adjacent enemy army; this is not a movement order".clone_into(&mut ui.status_text);
        return;
    }
    if let Some((unit_id, path)) = movement.finish_preview_order_to(state, point) {
        apply_finalized_move_path(state, movement, authority, unit_id, &path);
    }
}

/* Released ctp2_source/ctp2_code/ui/interface/EndTurnButton.cpp::
 * EndTurnButtonActionCallback -> SelItem.cpp::RegisterManualEndTurn and
 * gfx/spritesys/director.cpp::{AddEndTurn,dh_endTurn} enqueue the turn;
 * SelItem.cpp::{DirectorUnitSelection,NextUnmovedUnit,CanAutoSelect} later
 * select an eligible army, SetSelectUnit -> MainControlPanel::SelectedUnit
 * and ControlPanelWindow::SetTab drive the unit panel. Installed English
 * controlpanel.ldl::ControlPanelWindow.ControlPanel.{TurnButton,ControlTabPanel.
 * UnitTab} and UnitInfoTabWindow provide the unchanged controls/geometry.
 * Server-authoritative difference: wait for a received increasing turn, never
 * a queued pass, then always center the next eligible unit as user requested.
 * Preserve zoom/scaling and camera when none qualifies; never fall back to
 * (0,0), repeat navigation on a same-turn receipt or issue an automatic order.
 */
/// Selects and centers new-turn orders once, after authoritative turn advancement.
pub(super) fn turn_started(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    previous_turn: u32,
) {
    if state.turn <= previous_turn {
        return;
    }
    crate::gameplay::model::selection::select_for_new_turn(state);
    movement.deactivate();
    ui.stack_expanded = false;
    if let Some(unit) = state.selected_unit() {
        camera.center_on(unit.position);
        ui.active_tab = ControlPanelTab::Unit;
        super::cursor::refresh_map_pointer(state, ui, camera, movement);
    }
}

/// Switches both exclusive map selection and the independent exact City panel.
pub(super) fn select_city(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
    id: CityId,
) -> bool {
    if !crate::gameplay::model::selection::select_city(state, id) {
        return false;
    }
    movement.deactivate();
    ui.selected_city = Some(id);
    ui.active_tab = ControlPanelTab::City;
    ui.stack_expanded = false;
    true
}

/// Applies or submits one finalized path; selection changes only on actual motion.
pub(super) fn apply_finalized_move_path(
    state: &mut GameState,
    movement: &mut MovementInputState,
    authority: Option<&mut RuntimeAuthority>,
    unit_id: UnitId,
    path: &[MapPoint],
) {
    if state.network != NetworkStatus::Ready {
        return;
    }
    /* Released ui/aui_ctp2/SelItem.cpp::SelectedItem::SetDrawablePathDest
     * obtains UnitAstar's actual route before order delivery. The corresponding
     * current bound server forecast may reject a known blocked destination,
     * but complete/partial/unknown data NEVER grants command admission: retain
     * the separate current intent/offer and receipt gates below. No LDL/layout
     * change; this is server-authoritative integration, not a local rules port.
     */
    if path.last().is_some_and(|target|movement.route.forecast(state,unit_id,*target).is_some_and(|forecast|forecast.status()==crate::gameplay::server::route_preview::Status::Blocked)) {return;}
    if !state.select_unit(unit_id) {
        movement.retain_selectable(state);
        return;
    }
    let before = state
        .units
        .iter()
        .filter(|unit| unit.id == unit_id)
        .cloned()
        .collect::<Vec<_>>();
    if let Some(active_authority) = authority {
        // Never silently rebase an old rendered movement gesture onto another snapshot.
        if active_authority.session.projection.is_none()||active_authority.session.projection.as_ref()!=state.viewer.as_ref() {return;}
        let quoted_step=path.len()==1_usize&&path.first().is_some_and(|target|super::movement::offers::current_move(state,unit_id,*target));
        submit_authoritative_move_path(active_authority, state, unit_id, path);
        if state.network == NetworkStatus::Pending {
            /* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::
             * ArmyMovedCallback/Deselect and SelItemClick.cpp::MoveDrop retire
             * pathing as movement is delivered. Retail AutoDeselect is conditional;
             * the requested client policy always ends manual targeting after one
             * admitted order, even if movement remains. Server-authoritative
             * distinction: admission ends only the UI gesture; canonical selection,
             * position and army handoff still wait for received displacement.
             * Keep source UnitTab controls/reticles and existing scale unchanged.
             */
            movement.deactivate();
            /* Released gfx/spritesys/director.cpp::Director::AddMove and
             * UnitActor::PositionActor present engine movement, not destination
             * geometry. SelItem::SetDrawablePathDest's actual path is absent from
             * current retained-intent snapshots. Do not remember/animate the
             * fabricated world_line through obstacles merely because tile cost
             * fits. Preserve provisional presentation ONLY for one current exact
             * adjacent execution quote in the SAME complete authority snapshot;
             * receipts still own all positions/outcomes and revalidate races.
             * No new controls/LDL/art/scaling; the existing UnitTab reticle policy
             * above stays one-intent, even when no path can be forecast.
             */
            if quoted_step {movement.actors.remember(unit_id,path);if let (Some(unit),Some(target))=(before.first(),path.first()) {movement.actors.preview(unit,*target);}}
        }
    } else {
        state.order_selected_along_path(path.to_vec());
    }
    movement.actors.confirm(&before, state, path);
    if let Some(unit) = before.first() {
        crate::gameplay::model::selection::select_after_movement(state, unit);
    }
    movement.retain_selectable(state);
    // Camera stays stable while the accepted mover animates, even after handoff.
}
