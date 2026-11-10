//! Original lower-panel transport targeting; no synthetic cargo movement/orders.
use super::{Camera, GameState, InGameUiModel, MovementInputState, RuntimeAuthority};
use crate::gameplay::ui_model::{ControlPanelTab, transport};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
    mouse::MouseButton,
};

/* Released UnitControlPanel.cpp::{TransportImageCallback,GetSelectedCargo,
 * GiveOrder}, controlpanelwindow.cpp::{BeginOrderDelivery,ClearTargetingMode,
 * OrderDeliveryUpdate} and Orders.txt::ORDER_UNLOAD own this pending cell mode.
 * ctp2_data/default/gamedata/userkeymap.txt::"u UNLOAD_TRANS" invokes the same
 * selected transport/cargo order as controlpanel.ldl::UnitOrderButtonGrid.Order10
 * (upsi03). Preserve ordinary modal/editor ownership and camera arrows; explicit
 * Escape/right-click, changing selection, changed receipt or focus loss retires the
 * capture, not an approved command. Focus cancellation is a client safety fix.
 * A received single-cargo disembark payload is captured and revalidated, never
 * synthesized from cargo positions or silently sent for every passenger.
 */
/* Released ArmyData.cpp::FinishMove/MoveIntoTransport and
 * controlpanelwindow.cpp::OrderDeliveryClick connect ordinary move-to-carrier
 * and ORDER_BOARD_TRANSPORT (controlpanel.ldl Order9). Both use the exact
 * versioned offer via transport/boarding.rs, never a water move or group split.
 * Multiple distinct carrier manifests retain an explicit choice; selection of
 * a carrier body must not steal an already-active passenger's destination.
 */
/// Dispatch one exact boarding offer at a map destination, or open its choices.
pub(super) fn board_at(state:&mut GameState,ui:&mut InGameUiModel,movement:&mut MovementInputState,point:crate::gameplay::model::MapPoint,authority:Option<&mut RuntimeAuthority>)->bool {
    if movement.presentation_stale(state)||movement.attack_targeting()||state.network!=crate::gameplay::model::NetworkStatus::Ready {return false;}
    let Some(unit)=movement.active_unit() else {return false;};
    if state.units.iter().any(|source|source.id==unit&&source.position==point) {return false;}
    let actions=transport::boarding::actions(state,unit,Some(point)).into_iter().cloned().collect::<Vec<_>>();
    if actions.is_empty() {return false;}
    if actions.len()==1_usize {
        if let Some(action)=actions.into_iter().next() {super::context_input::apply_context_intent(crate::gameplay::ui_model::context::ContextIntent::Submit(action),state,ui,movement,authority);}
        if state.network==crate::gameplay::model::NetworkStatus::Pending {movement.deactivate();}
    } else {
        movement.cancel_drag();
        ui.operation=crate::gameplay::ui_model::operations::OperationDialog::actions(state,"Choose Target",actions.into_iter());
    }
    true
}

/* ArmyData::ExecuteUnloadOrder/FinishUnloadOrder and MOVE_THEN_UNLOAD
 * provenance is beside transport/targeting.rs::plan_at. An adjacent explicit
 * landing gesture uses the SAME selected/all plan and treaty question as U;
 * do not send a carrier move onto land when no complete unload offer exists.
 */
/// Consume only an active loaded carrier's current landing gesture.
pub(super) fn land_at(state:&mut GameState,ui:&mut InGameUiModel,movement:&mut MovementInputState,point:crate::gameplay::model::MapPoint,authority:Option<&mut RuntimeAuthority>)->bool {
    if movement.active_unit()!=state.selected_unit||movement.active_unit().is_none()||movement.presentation_stale(state)||movement.attack_targeting() {return false;}
    let plan=transport::landing_plan(state,ui,point);
    if plan.is_none()&&!transport::landing_cell(state,point) {return false;}
    movement.cancel_drag();
    if let Some(plan)=plan {
        super::transport_delivery::deliver(plan,state,ui,authority);
        if state.network==crate::gameplay::model::NetworkStatus::Pending||ui.operation.is_some() {movement.deactivate();}
    } else {"No current unload offer for every selected passenger at this shore".clone_into(&mut ui.status_text);}
    true
}

/// Shared accessible/native toolbar and original U key, without a target wizard.
pub(super) fn begin(state: &GameState, ui: &mut InGameUiModel, movement: &mut MovementInputState) {
    if transport::begin_unload(state, ui) {
        super::sound_input::click(ui);
        movement.deactivate();
        ui.active_tab = ControlPanelTab::Unit;
    }
}
/// Cancel before modal consumers can swallow an event, while preserving their keys.
pub(super) fn prepare(event: &Event, state: &GameState, ui: &mut InGameUiModel) -> bool {
    let was_target = ui.management.transport.targeting();
    let was_transfer=ui.management.transport_transfers.is_active();
    transport::reconcile(state, ui);
    let blocked = super::cursor::pointer_blocked(state, ui);
    let explicit = matches!(
        *event,
        Event::KeyDown {
            keycode: Some(Keycode::ESCAPE),
            ..
        } | Event::MouseButtonDown {
            mouse_btn: MouseButton::Right,
            ..
        }
    );
    let lost = matches!(
        *event,
        Event::Window {
            win_event: WindowEvent::FocusLost
                | WindowEvent::Leave
                | WindowEvent::Hidden
                | WindowEvent::Minimized,
            ..
        }
    );
    let changed = match *event {
        Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } => super::click_in_non_map_ui(state,x, y),
        Event::KeyDown {
            keycode: Some(key),
            keymod,
            repeat: false,
            ..
        } => {
            !matches!(
                key,
                Keycode::UP | Keycode::DOWN | Keycode::LEFT | Keycode::RIGHT
            ) || keymod.intersects(
                Mod::LCTRLMOD
                    | Mod::RCTRLMOD
                    | Mod::LALTMOD
                    | Mod::RALTMOD
                    | Mod::LGUIMOD
                    | Mod::RGUIMOD
                    | Mod::LSHIFTMOD
                    | Mod::RSHIFTMOD,
            )
        }
        _ => false,
    };
    if explicit||lost {ui.management.transport_transfers.cancel();}
    if blocked || explicit || lost || changed {
        ui.management.transport.cancel_target();
    }
    /* Preserve GetSelectedCargo switches until actual selection changes; a map
     * shore click is now an explicit selected/all unload gesture. Shared native
     * dispatch reconciles the source carrier AFTER pointer selection instead of
     * erasing cargo choices before the gesture can capture them.
     */
    (was_target||was_transfer) && explicit && !blocked
}
/// Only the owned map cell delivery is consumed; other input retains its owner.
pub(super) fn consume(
    event: &Event,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    movement: &mut MovementInputState,
    authority: Option<&mut RuntimeAuthority>,
) -> bool {
    if super::cursor::pointer_blocked(state, ui) {
        return false;
    }
    if panel_input(event, state, ui, movement) {
        return true;
    }
    if let Event::KeyDown {
        keycode: Some(Keycode::U),
        keymod,
        repeat,
        ..
    } = *event
    {
        if !keymod.intersects(
            Mod::LCTRLMOD
                | Mod::RCTRLMOD
                | Mod::LALTMOD
                | Mod::RALTMOD
                | Mod::LGUIMOD
                | Mod::RGUIMOD
                | Mod::LSHIFTMOD
                | Mod::RSHIFTMOD,
        ) && transport::carrier(state).is_some()
        {
            if !repeat {
                begin(state, ui, movement);
            }
            return true;
        }
    }
    if !ui.management.transport.targeting() {
        return false;
    }
    if let Event::MouseButtonDown {
        mouse_btn: MouseButton::Left,
        x,
        y,
        ..
    } = *event
    {
        if !super::click_in_non_map_ui(state,x, y) {
            movement.deactivate();
            if let Some(plan) = camera.screen_to_tile(x,y).and_then(|point|transport::choose_plan(state,ui,point)) {
                super::transport_delivery::deliver(plan,state,ui,authority);
            }
            return true;
        }
    }
    false
}
/* Source UnitControlPanel::TransportImageCallback and its cargo ctp2_Switch
 * callbacks remain the controls, not an alternate ordering UI. Tab/Space adds
 * accessible keyboard traversal of those same slots; arrows remain camera keys.
 * Mouse and semantic activation use the identical current descriptor/actor ID.
 */
/// Own only actual source carrier/cargo activation, not unrelated world keys.
fn panel_input(
    event: &Event,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
) -> bool {
    if !matches!(
        *event,
        Event::KeyDown {
            keycode: Some(Keycode::SPACE | Keycode::RETURN | Keycode::TAB),
            repeat: false,
            ..
        } | Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            ..
        }
    ) {
        return false;
    }
    let widgets = transport::widgets(state, ui);
    if let Event::KeyDown {
        keycode: Some(Keycode::TAB),
        keymod,
        repeat: false,
        ..
    } = *event
    {
        if !transport::visible(state, ui) {
            return false;
        }
        let ids: Vec<_> = widgets
            .iter()
            .filter(|widget| widget.intent.is_some())
            .map(|widget| widget.id.clone())
            .collect();
        if ids.is_empty() {
            return true;
        }
        let index = ids
            .iter()
            .position(|id| ui.management.focused.as_ref() == Some(id));
        let next = if keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) {
            index
                .unwrap_or(0_usize)
                .checked_sub(1_usize)
                .unwrap_or_else(|| ids.len().saturating_sub(1_usize))
        } else {
            index.map_or(0_usize, |index| {
                index
                    .saturating_add(1_usize)
                    .checked_rem(ids.len())
                    .unwrap_or(0_usize)
            })
        };
        ui.management.focused = ids.get(next).cloned();
        return true;
    }
    let widget = widgets.into_iter().find(|widget| {
        widget.intent.is_some()
            && match *event {
                Event::KeyDown {
                    keycode: Some(Keycode::SPACE | Keycode::RETURN),
                    repeat: false,
                    ..
                } => ui.management.focused.as_ref() == Some(&widget.id),
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } => widget.rect.contains(x, y),
                _ => false,
            }
    });
    if let Some(widget) = widget {
        ui.management.focused = Some(widget.id);
        movement.deactivate();
        if let Some(intent) = widget.intent {
            super::management_input::apply(intent, state, ui, None);
        }
        return true;
    }
    false
}
