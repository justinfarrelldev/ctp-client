//! Held arrow keys and mouse-edge timing share camera-only presentation input.
use super::{
    Camera, MovementInputState,
    cursor::{self, EdgeScroll},
};
use crate::gameplay::{model::GameState, ui_model::InGameUiModel};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
};

/* Released ctp2_source/ctp2_code/ui/aui_directx/aui_directkeyboard.cpp::
 * aui_DirectKeyboard::GetInput calls CivApp::{BeginKeyboardScrolling,
 * StopKeyboardScrolling} (ctp/civapp.cpp), and ctp/civ3_main.cpp::ui_CheckForScroll
 * checks focused controls/top-window ownership BEFORE immediate arrow ScrollMap.
 * Mouse edges retain original delay/corner rules; g_smoothScroll=false selects
 * full-speed tile steps. The user's explicit ramp toggle is a new persisted
 * Graphics option, reusing graphics.ldl::GRAPHICS_CHECKBOX through
 * ui_model/management/display_options.rs; no original LDL arrow control exists.
 * This SDL adapter tracks held identity, not OS-repeat frequency; diagonal keys
 * combine and opposite keys cancel. Modern focus/modal/key-up cancellation is
 * intentionally stronger than CivApp::StopKeyboardScrolling's single-key slot:
 * no sticky key or suspended catch-up may pan the returned game unexpectedly.
 * Edits/managers/context/messages own keys first. Only camera pixels/hover change,
 * never selected units, movement orders, canonical map data or server revisions.
 */
/// Window-owned navigation state; cloning input never creates shared mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CameraControl {
    /// Held Left/Right/Up/Down identities, independent of repeats.
    held: u8,
    /// Whether focus permits any edge or keyboard camera navigation.
    focused: bool,
    /// Source-clocked edge/arrow timing and optional acceleration.
    scroll: EdgeScroll,
}
impl Default for CameraControl {
    fn default() -> Self {
        Self {
            held: 0_u8,
            focused: true,
            scroll: EdgeScroll::default(),
        }
    }
}
impl CameraControl {
    /// Native owner focus also cancels optional route reads; it grants no game authority.
    pub(super) const fn is_focused(&self)->bool {self.focused}
    /// Next already-owned navigation deadline, independent of actual rendering.
    pub(super) fn next_tick(&self,now:u64)->Option<u64> {self.scroll.next_tick(now)}
    /// Clear both identities and timing so regain/close cannot resume stale work.
    fn stop(&mut self) {
        self.held = 0_u8;
        self.scroll = EdgeScroll::default();
    }
    /// Some(0,0) still owns input when opposite arrows cancel each other.
    fn direction(&self) -> Option<(i32, i32)> {
        (self.held != 0_u8).then(|| {
            (
                i32::from(self.held & 2_u8 != 0_u8)
                    .saturating_sub(i32::from(self.held & 1_u8 != 0_u8)),
                i32::from(self.held & 8_u8 != 0_u8)
                    .saturating_sub(i32::from(self.held & 4_u8 != 0_u8)),
            )
        })
    }
}
/// Stable SDL arrow identity, not a world-direction or server command mapping.
const fn bit(key: Keycode) -> Option<u8> {
    match key {
        Keycode::Left => Some(1_u8),
        Keycode::Right => Some(2_u8),
        Keycode::Up => Some(4_u8),
        Keycode::Down => Some(8_u8),
        _ => None,
    }
}
/// Preserve shortcut modifiers; Caps/Num/Shift are not shortcut ownership.
fn modified(modifiers: Mod) -> bool {
    modifiers.intersects(
        Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD | Mod::LGUIMOD | Mod::RGUIMOD,
    )
}
/// Release/cancel BEFORE any modal consumer can swallow native key-up/focus.
pub(super) fn prepare(
    event: &Event,
    state: &GameState,
    ui: &mut InGameUiModel,
    input: &mut MovementInputState,
) {
    if cursor::pointer_blocked(state, ui) {
        input.camera_control.stop();
    }
    match *event {
        Event::KeyUp {
            keycode: Some(code),
            ..
        } => {
            if let Some(mask) = bit(code).filter(|mask| input.camera_control.held & mask != 0_u8) {
                input.camera_control.held &= !mask;
                if input.camera_control.held==0_u8 {
                    input.camera_control.scroll.release(input.actors.now_ms);
                } else {
                    input.camera_control.scroll=EdgeScroll::default();
                }
            }
        }
        Event::KeyDown { keymod, .. } if modified(keymod) => input.camera_control.stop(),
        Event::Quit { .. }
        | Event::Window {
            win_event: WindowEvent::FocusLost | WindowEvent::Hidden | WindowEvent::Minimized,
            ..
        } => {
            input.camera_control.focused = false;
            input.camera_control.stop();
            ui.pointer = None;
            ui.hovered_tile = None;
            ui.keyboard_status = false;
            input.cancel_drag();
        }
        Event::Window {
            win_event: WindowEvent::FocusGained,
            ..
        } => {
            input.camera_control.focused = true;
            input.camera_control.stop();
        }
        _ => {}
    }
}
/// Only unowned, focused arrows become held camera input; no command submission.
pub(super) fn consume(
    event: &Event,
    state: &GameState,
    ui: &InGameUiModel,
    input: &mut MovementInputState,
) -> bool {
    let Event::KeyDown {
        keycode: Some(code),
        keymod,
        repeat,
        ..
    } = *event
    else {
        return false;
    };
    let Some(mask) = bit(code) else {
        return false;
    };
    if !input.camera_control.focused || cursor::pointer_blocked(state, ui) || modified(keymod) {
        return false;
    }
    if !repeat {
        input.camera_control.held |= mask;
        input.cancel_drag();
    }
    true
}
/// One frame-clocked camera update, including receipt-created modal ownership.
pub(super) fn frame(
    state: &GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    input: &mut MovementInputState,
) {
    let before = *camera;
    let blocked =
        !input.camera_control.focused || cursor::pointer_blocked(state, ui) || input.radar_drag;
    if blocked {
        input.camera_control.stop();
    }
    let direction = input.camera_control.direction();
    input.camera_control.scroll.update(
        camera,
        ui.pointer,
        direction,
        blocked,
        ui.management.camera_acceleration.enabled(),
        input.actors.now_ms,
    );
    camera.constrain(state);
    if *camera != before {
        cursor::refresh_map_pointer(state, ui, camera, input);
    }
}

/// Bounded fake-clock edge, multi-key and nonfocused ownership regressions.
#[cfg(test)]
mod edge_tests;

#[cfg(test)]
mod tests {
    use crate::gameplay::{
        model::{GameState, MapPoint},
        runtime::{Camera, MovementInputState, handle_event},
        ui_model::{InGameUiModel, management::ManagerKind},
    };
    use sdl2::{
        event::{Event, WindowEvent},
        keyboard::{Keycode, Mod},
    };

    /// Real SDL key identity through the normal dispatcher, without coordinates.
    pub(super) fn key(down: bool, code: Keycode, repeat: bool) -> Event {
        if down {
            Event::KeyDown {
                timestamp: 0_u32,
                window_id: 0_u32,
                keycode: Some(code),
                scancode: None,
                keymod: Mod::NOMOD,
                repeat,
            }
        } else {
            Event::KeyUp {
                timestamp: 0_u32,
                window_id: 0_u32,
                keycode: Some(code),
                scancode: None,
                keymod: Mod::NOMOD,
                repeat,
            }
        }
    }
    /// Deterministic clock replaces wall time; no SDL/native audio/server access.
    pub(super) fn tick(
        state: &GameState,
        ui: &mut InGameUiModel,
        camera: &mut Camera,
        input: &mut MovementInputState,
        now: u64,
    ) {
        input.actors.begin_frame(now);
        super::frame(state, ui, camera, input);
    }
    /// Center well inside finite bounds, with no welcome modal or runtime I/O.
    pub(super) fn fixture() -> (GameState, InGameUiModel, Camera, MovementInputState) {
        let mut state = GameState::new(96_u16, 80_u16, 1_u8, 1_u64);
        state.popups.clear();
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(48_u16, 40_u16));
        (
            state,
            InGameUiModel::default(),
            camera,
            MovementInputState::default(),
        )
    }

    /// Arrows are immediate and full speed by default, not frame-repeat driven.
    #[test]
    fn default_arrows_pan_at_constant_full_speed_and_release_without_game_commands() {
        for (code, dx, dy) in [
            (Keycode::Left, -1_i32, 0_i32),
            (Keycode::Right, 1_i32, 0_i32),
            (Keycode::Up, 0_i32, -1_i32),
            (Keycode::Down, 0_i32, 1_i32),
        ] {
            let (mut state, mut ui, mut camera, mut input) = fixture();
            let original = state.clone();
            let mut expected = camera;
            handle_event(
                &key(true, code, false),
                &mut state,
                &mut ui,
                &mut camera,
                &mut input,
                None,
            );
            for now in [0_u64, 16_u64, 32_u64, 48_u64] {
                let x = i32::try_from(camera.tile_width())
                    .expect("tile width")
                    .saturating_mul(dx);
                let y = i32::try_from(camera.tile_height().div_euclid(3_u32))
                    .expect("ground row")
                    .saturating_mul(dy);
                expected.pan_pixels(x, y);
                expected.constrain(&state);
                tick(&state, &mut ui, &mut camera, &mut input, now);
                assert_eq!(
                    camera, expected,
                    "{code:?} uses full speed at every tick from initial press"
                );
            }
            handle_event(
                &key(false, code, false),
                &mut state,
                &mut ui,
                &mut camera,
                &mut input,
                None,
            );
            tick(&state, &mut ui, &mut camera, &mut input, 1000_u64);
            assert_eq!(camera, expected, "release stops held camera motion");
            assert_eq!(
                state, original,
                "camera arrows cannot move units/change received state"
            );
        }
    }

    /// Release/repress in the same event batch must start a fresh clock, not
    /// inherit stale elapsed time and execute four catch-up steps at once.
    #[test]
    fn rapid_arrow_repress_drops_previous_hold_time_before_next_frame() {
        let (mut state, mut ui, mut camera, mut input) = fixture();
        handle_event(
            &key(true, Keycode::Right, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 0_u64);
        let mut expected = camera;
        expected.pan_pixels(
            i32::try_from(camera.tile_width()).expect("tile width"),
            0_i32,
        );
        expected.constrain(&state);
        handle_event(
            &key(false, Keycode::Right, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        handle_event(
            &key(true, Keycode::Right, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 500_u64);
        assert_eq!(
            camera, expected,
            "fresh repress is one immediate step, never stale catch-up"
        );
    }

    /// Modal/focus boundaries clear ownership before event consumers intercept
    /// key-up; a stale OS repeat must not restart motion after returning focus.
    #[test]
    fn arrow_camera_cancels_on_focus_and_manager_ownership_without_sticky_repeat() {
        let (mut state, mut ui, mut camera, mut input) = fixture();
        handle_event(
            &key(true, Keycode::Down, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 0_u64);
        let before = camera;
        for window_event in [WindowEvent::FocusLost, WindowEvent::FocusGained] {
            handle_event(
                &Event::Window {
                    timestamp: 0_u32,
                    window_id: 0_u32,
                    win_event: window_event,
                },
                &mut state,
                &mut ui,
                &mut camera,
                &mut input,
                None,
            );
        }
        handle_event(
            &key(true, Keycode::Down, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 500_u64);
        assert_eq!(
            camera, before,
            "focus return/repeats cannot revive a cancelled held arrow"
        );
        handle_event(
            &key(true, Keycode::Down, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 501_u64);
        assert_ne!(camera, before, "fresh focused press resumes normally");
        ui.management.open(ManagerKind::Graphics, &state, None);
        let blocked = camera;
        tick(&state, &mut ui, &mut camera, &mut input, 600_u64);
        ui.management.view = None;
        tick(&state, &mut ui, &mut camera, &mut input, 900_u64);
        assert_eq!(
            camera, blocked,
            "manager entry clears keys even without an intervening key-up"
        );
    }

    /// Arrow navigation belongs to the original focused Library editor, never
    /// the map behind it; exercise the complete native dispatcher ordering.
    #[test]
    fn focused_library_editor_owns_arrows_and_does_not_pan_or_order_units() {
        let (mut state, mut ui, mut camera, mut input) = fixture();
        let original = state.clone();
        let before = camera;
        ui.management.open(ManagerKind::Library, &state, None);
        "Aqueduct".clone_into(&mut ui.management.library.query);
        assert!(
            ui.management
                .apply_local(crate::gameplay::ui_model::management::ManagerIntent::Focus(
                    "SearchWord".to_owned()
                )),
            "focus source search editor"
        );
        handle_event(
            &key(true, Keycode::Left, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 500_u64);
        assert_eq!(
            ui.management
                .editor
                .caret_offset(&ui.management.library.query),
            7_usize,
            "Left moves the text caret, not the map"
        );
        assert_eq!(camera, before, "modal editor retains arrow ownership");
        assert_eq!(
            state, original,
            "no underlying unit orders or authoritative changes"
        );
    }
}
