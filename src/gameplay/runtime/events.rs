//! Ordered SDL input ownership, shared by sound capture and camera cancellation.
use super::{
    Camera, GameState, GameplayOutcome, InGameUiModel, MovementInputState, RuntimeAuthority,
    apply_ui_action, battle_input, camera_input, click_in_non_map_ui, combat, context_input,
    cursor, handle_left_click, handle_left_release, handle_mouse_hover, handle_mouse_motion,
    handle_right_click, management_input, message_input, operation_input, radar,
};
use core::cmp::Ordering;
use sdl2::{event::Event, mouse::MouseButton};

/// Cancellation runs before modal consumers, so swallowed key-up/focus events
/// cannot leave a stale camera key, combat target or radar/unit drag behind.
fn prepare_pointer_event(
    event: &Event,
    state: &GameState,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
) -> bool {
    combat::cancel_targeting(event, state, ui, movement);
    let cancelled=super::transport_input::prepare(event,state,ui);
    radar::cancel_blocked(event, state, ui, movement);
    cursor::track_pointer(event, ui, movement);
    camera_input::prepare(event, state, ui, movement);
    cancelled
}

/// Preserve the original modal/navigation/command ownership order. The camera
/// consumes only unowned arrows after editors/managers, never server controls.
pub(super) fn dispatch_event(
    event: &Event,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    mut authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    if prepare_pointer_event(event, state, ui, movement) {return None;}
    if battle_input::consume(event, ui) {
        return None;
    }
    if operation_input::consume(event, state, ui, authority.as_deref_mut()) {
        return None;
    }
    if message_input::consume(event, state, ui, camera) {
        return None;
    }
    if management_input::consume(event, state, ui, movement, authority.as_deref_mut())
        || radar::options::consume(event,state,ui,movement)
        || radar::consume(event, state, ui, camera, movement)
    {
        return None;
    }
    if super::transport_input::consume(event,state,ui,camera,movement,authority.as_deref_mut()) {return None;}
    if camera_input::consume(event, state, ui, movement) {
        return None;
    }
    match event.clone() {
        Event::Quit { .. } => Some(GameplayOutcome::Closed),
        Event::KeyDown {
            keycode: Some(key),
            repeat: false,
            ..
        } if ui.context.is_some() || ui.map_info.is_some() => {
            context_input::handle_key(key, state, ui, movement, authority);
            None
        }
        Event::KeyDown { repeat: false, .. } if !state.popups.is_empty() => {
            state.dismiss_popup();
            None
        }
        /* SelItemClick.cpp::CancelPathingClick/SelItem.cpp::Deselect retire
         * drawable movement. After modal owners decline Escape, cancel this
         * explicit map/shore intent too; do not retain a hidden unload gesture.
         */
        Event::KeyDown {keycode:Some(sdl2::keyboard::Keycode::ESCAPE),repeat:false,..} => {movement.deactivate();None}
        Event::KeyDown {
            keycode: Some(keycode),
            keymod,
            repeat: false,
            ..
        } => apply_ui_action(
            InGameUiModel::action_for_key(keycode, keymod),
            state,
            ui,
            camera,
            movement,
            authority,
        ),
        Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } => handle_left_click(x, y, state, ui, camera, movement, authority),
        Event::MouseButtonUp {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } => handle_left_release(x, y, state, ui, camera, movement, authority),
        Event::MouseButtonDown {
            mouse_btn: MouseButton::Right,
            x,
            y,
            ..
        } => handle_right_click(x, y, state, ui, camera, movement, authority),
        Event::MouseMotion {
            x, y, mousestate, ..
        } => {
            pointer_motion(x, y, mousestate.left(), state, ui, camera, movement);
            None
        }
        Event::MouseWheel { y, mouse_x, mouse_y, .. } => {
            if ui.context.is_some() || ui.map_info.is_some() {
                return None;
            }
            let pointer=crate::gameplay::display::ui_point(mouse_x,mouse_y);
            ui.pointer=Some(pointer);
            let anchor=(!click_in_non_map_ui(state,pointer.0,pointer.1)).then_some((mouse_x,mouse_y));
            match y.cmp(&0_i32) {
                Ordering::Greater => camera.zoom_around(true,anchor),
                Ordering::Less => camera.zoom_around(false,anchor),
                Ordering::Equal => {}
            }
            cursor::refresh_map_pointer(state,ui,camera,movement);
            None
        }
        _ => None,
    }
}

/// Shared hover/drag dispatch after exclusive dialogs have declined ownership.
fn pointer_motion(
    x: i32,
    y: i32,
    held: bool,
    state: &GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    movement: &mut MovementInputState,
) {
    ui.hovered_tile = if click_in_non_map_ui(state,x, y) {
        None
    } else {
        camera.screen_to_tile(x, y)
    };
    if ui.context.is_some() || ui.map_info.is_some() {
        if let Some(menu) = ui.context.as_mut() {
            menu.keyboard_focus = false;
        }
        movement.cancel_drag();
        return;
    }
    if ui.open_menu.is_some() {
        if let Some(category) = ui.menu_button_at(x, y) {
            ui.open_menu = Some(category);
        }
        movement.cancel_drag();
        return;
    }
    if held {
        handle_mouse_motion(x, y, state, camera, movement);
    } else {
        handle_mouse_hover(x, y, state, camera, movement);
    }
    if let Some(point)=ui.hovered_tile {movement.preview_landing_to(state,ui,point);}
}
