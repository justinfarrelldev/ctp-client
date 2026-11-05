//! SDL runtime for the in-game single-player gameplay screen.

extern crate alloc;

use alloc::string::ToString;
use alloc::vec::Vec;
use core::cmp::Ordering;
use std::time::Duration;

use sdl2::EventPump;
use sdl2::event::Event;
use sdl2::mouse::MouseButton;
use sdl2::render::Canvas;
use sdl2::video::Window;
use serde_json::Value;

use super::model::{GameState, GameplayPopup, MapPoint, PopupKind, UnitId};
use super::ui_model::{InGameAction, InGameUiModel};
use super::{GameplayError, GameplayOutcome, SinglePlayerLaunchConfig, runtime_error};

/// Runtime frame delay.
const FRAME_DELAY: Duration = Duration::from_millis(16);
/// Default SDL window width.
pub(super) const DEFAULT_WINDOW_WIDTH: u32 = 800;
/// Default SDL window height.
pub(super) const DEFAULT_WINDOW_HEIGHT: u32 = 600;
/// Session font discovery, independent of event dispatch.
mod font_loader;
use font_loader::load_gameplay_font;
/// Frame-exact presented actor masks and revision-bound pointer identities.
mod actor_hits;
/// Directional actor presentation with an injectable monotonic clock.
mod animation;
/// Authoritative server state alignment helpers.
mod authority;
#[cfg(test)]
mod bounds_tests;
/// Seam geometry, canonical orders and received actor-motion regressions.
#[cfg(test)]
mod topology_tests;
/// Camera-only radar navigation across public world topologies.
#[cfg(test)]
mod minimap_tests;
/// Explicit source-aligned context selection and map information.
mod context_input;
/// Labeled controls shared by accessible automation and SDL pointer events.
pub mod controls;
/// Original software cursor art and edge-scrolling policy.
mod cursor;
/// Session-owned original per-control font styles and borrowed frame font context.
mod fonts;
/// Native-frame composition and uniform final scaling.
mod frame;
#[cfg(test)]
mod journey_tests;
/// Retained server destinations and safe coordinate exploration.
mod journeys;
/// Original drawing/hit-test geometry.
mod layout;
/// Camera-oriented radar projection and camera-only pointer navigation.
mod radar;
/// Exclusive source-layout manager focus and authoritative interaction dispatch.
mod management_input;
/// Private semantic result selection and observed eye/location navigation.
mod message_input;
/// CTP2-style movement input handling.
mod movement;
/// Exclusive city/unit selection and completed movement handoff.
mod selection;
use selection::apply_finalized_move_path;
/// Nonblocking worker transport and injectable retry/recovery boundary.
mod network;
#[cfg(test)]
mod network_tests;
#[cfg(test)]
mod network_worker_tests;
/// Exclusive source-style operation/target form input.
mod operation_input;
/// Shared pre-war approval for all combat order origins.
mod combat;
/// Gameplay frame rendering.
mod render;
/// Original source information modal without constructing a game world.
pub(crate) mod information;
/// Bootstrap and the live SDL presentation loop.
mod session;
/// Explicit read-only original saved-queue requests with an injected byte boundary.
mod saved_queues;
/// Explicit opt-in framebuffer previews and capture.
pub mod snapshot;
/// UI-thread authoritative replacement and pending/recovery presentation.
mod sync;
#[cfg(test)]
mod sync_tests;
/// Model ownership handoff and frozen publication semantics, with inert outcomes.
#[cfg(test)]
mod sync_ownership_tests;
/// Optional pure display conversion, never protocol delivery or UI authority.
mod prepared_display;
/// Original CTP2 texture loading.
mod textures;
/// Camera and screen/tile coordinate conversion.
mod view;
/// Exact shared drawable/window pointer transform for scaled gameplay.
mod viewport;

#[cfg(test)]
use authority::state_from_authority_projection;
use authority::{RuntimeAuthority, replace_state_from_projection, server_unit_id_for_unit};
use layout::{click_in_non_map_ui, end_turn_button_rect, top_menu_click_action};
use movement::{MovementInputState, begin_or_activate_unit_drag};
use session::run_sdl_game_on_canvas;
use view::Camera;

/// Event-loop options used by production and tests.
struct RuntimeOptions {
    /// Initial SDL events to enqueue.
    initial_events: Vec<Event>,
    /// Maximum rendered frames before returning closed.
    frame_limit: Option<u32>,
}

impl RuntimeOptions {
    /// Interactive loop options.
    const fn interactive() -> Self {
        Self {
            initial_events: Vec::new(),
            frame_limit: None,
        }
    }

    /// Headless smoke options.
    #[cfg(test)]
    fn headless_smoke() -> Self {
        Self {
            initial_events: vec![Event::Quit { timestamp: 0 }],
            frame_limit: Some(3),
        }
    }
}

/// Runs the SDL gameplay event loop.
///
/// # Errors
///
/// Returns [`GameplayError`] if SDL initialization or drawing fails.
pub fn run_sdl_game(config: &SinglePlayerLaunchConfig) -> Result<GameplayOutcome, GameplayError> {
    run_sdl_game_with_options(config, RuntimeOptions::interactive())
}

/// Runs a headless smoke gameplay loop.
///
/// # Errors
///
/// Returns [`GameplayError`] when dummy-driver SDL initialization or rendering fails.
#[cfg(test)]
pub fn run_headless_smoke_for_test(
    config: &SinglePlayerLaunchConfig,
) -> Result<GameplayOutcome, GameplayError> {
    let guard = crate::sdl_test_lock::lock_sdl_for_test().map_err(runtime_error)?;
    let environment = HeadlessSdlEnvironment::apply();
    let result = run_sdl_game_with_options(config, RuntimeOptions::headless_smoke());
    environment.restore();
    drop(guard);
    result
}

/// Honors the same saved resolution as the shell; malformed zero extents use retail minimum.
const fn requested_window_size(config:&SinglePlayerLaunchConfig)->(u32,u32) {
    /* Released ui/interface/graphicsresscreen.cpp::graphicsresscreen_acceptPress
     * saves ScreenResScreen's selected screen dimensions. The client applies
     * them immediately: standalone gameplay must not silently start at 800x600
     * while the shared menu/game window honors the saved Graphics resolution.
     */
    let resolution=config.graphics.resolution;
    if resolution.width==0_u32 || resolution.height==0_u32 {(DEFAULT_WINDOW_WIDTH,DEFAULT_WINDOW_HEIGHT)} else {(resolution.width,resolution.height)}
}

/// Runs the SDL gameplay loop with injectable options.
fn run_sdl_game_with_options(
    config: &SinglePlayerLaunchConfig,
    options: RuntimeOptions,
) -> Result<GameplayOutcome, GameplayError> {
    let sdl = sdl2::init().map_err(runtime_error)?;
    let video = sdl.video().map_err(runtime_error)?;
    let (width,height)=requested_window_size(config);
    let window = video
        .window(
            "Call to Power II - Game",
            width,
            height,
        )
        .allow_highdpi()
        .position_centered()
        .build()
        .map_err(|error| runtime_error(error.to_string()))?;
    let mut window = window;
    crate::display::apply(&mut window, config.graphics.display_mode).map_err(runtime_error)?;
    let mut canvas = window
        .into_canvas()
        .software()
        .build()
        .map_err(|error| runtime_error(error.to_string()))?;
    let event_subsystem = sdl.event().map_err(runtime_error)?;
    for event in options.initial_events {
        event_subsystem.push_event(event).map_err(runtime_error)?;
    }
    let mut event_pump = sdl.event_pump().map_err(runtime_error)?;
    let mut display_mode = config.graphics.display_mode;
    let mut ui_scale=config.graphics.ui_scale;
    run_sdl_game_on_canvas(config, &mut canvas, &mut event_pump, options.frame_limit, None, &mut display_mode, &mut ui_scale)
}

/// Runs gameplay on an existing SDL window/canvas owned by the menu runtime.
///
/// # Errors
///
/// Returns [`GameplayError`] when original assets, server bootstrap, or rendering fail.
pub(crate) fn run_sdl_game_on_existing_window(
    config: &SinglePlayerLaunchConfig,
    canvas: &mut Canvas<Window>,
    event_pump: &mut EventPump,
    audio: Option<&mut dyn crate::gameplay::audio::options::AudioRuntime>,
    display_mode: &mut crate::config::ctp2_options::Ctp2DisplayMode,
    ui_scale: &mut crate::config::ctp2_options::ui_scale::UiScale,
) -> Result<GameplayOutcome, GameplayError> {
    canvas
        .window_mut()
        .set_title("Call to Power II - Game")
        .map_err(|error| runtime_error(error.to_string()))?;
    run_sdl_game_on_canvas(config, canvas, event_pump, None, audio, display_mode, ui_scale)
}

/// Uniformly scales the reference game frame with minimal aspect-ratio borders.
fn configure_gameplay_canvas(canvas: &mut Canvas<Window>) -> Result<(), GameplayError> {
    canvas.set_viewport(None);
    canvas
        .set_logical_size(0_u32, 0_u32)
        .map_err(|error| runtime_error(error.to_string()))?;
    canvas.set_scale(1.0_f32, 1.0_f32).map_err(runtime_error)
}

/// Reconciles pointer ownership/cancellation before any modal event consumer.
fn prepare_pointer_event(event: &Event, state: &GameState, ui: &mut InGameUiModel, movement: &mut MovementInputState) {
    combat::cancel_targeting(event, state, ui, movement);
    radar::cancel_blocked(event, state, ui, movement);
    cursor::track_pointer(event, ui, movement);
}

/// Sound capture wraps the native dispatcher without changing modal ownership.
mod sound_input;
/// Bounded server-authoritative production append intent sequencing.
mod production_input;
/// Full-window gameplay resize/input geometry; main menu remains independent.
mod responsive;
/// UI-only pointer mapping; original map coordinates are retained exactly.
mod ui_scale;
/// Native UI rasterization before the single fractional-scale composite.
mod ui_layer;
/// Source Battle View modal input, independent of canonical combat execution.
mod battle_input;
#[cfg(test)]
mod responsive_tests;
use sound_input::handle_event;

/// Handles one SDL event after capturing presentation sound context.
fn dispatch_event(
    event: &Event,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    mut authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    prepare_pointer_event(event, state, ui, movement);
    if battle_input::consume(event,ui) {return None;}
    if operation_input::consume(event, state, ui, authority.as_deref_mut()) {
        return None;
    }
    if message_input::consume(event, state, ui, camera) {
        return None;
    }
    if management_input::consume(event, state, ui, movement, authority.as_deref_mut())
        || radar::consume(event, state, ui, camera, movement)
    {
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
            ui.hovered_tile = if click_in_non_map_ui(x, y) {
                None
            } else {
                camera.screen_to_tile(x, y)
            };
            if ui.context.is_some() || ui.map_info.is_some() {
                if let Some(menu) = ui.context.as_mut() {
                    menu.keyboard_focus = false;
                }
                movement.cancel_drag();
                return None;
            }
            if ui.open_menu.is_some() {
                if let Some(category) = ui.menu_button_at(x, y) {
                    ui.open_menu = Some(category);
                }
                movement.cancel_drag();
                return None;
            }
            if mousestate.left() {
                handle_mouse_motion(x, y, state, camera, movement);
            } else {
                handle_mouse_hover(x, y, state, camera, movement);
            }
            None
        }
        Event::MouseWheel { y, .. } => {
            if ui.context.is_some() || ui.map_info.is_some() {
                return None;
            }
            match y.cmp(&0_i32) {
                Ordering::Greater => camera.zoom_in(),
                Ordering::Less => camera.zoom_out(),
                Ordering::Equal => {}
            }
            None
        }
        _ => None,
    }
}

/// Handles a left click.
fn handle_left_click(
    x: i32,
    y: i32,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    if !state.popups.is_empty() {
        movement.cancel_drag();
        state.dismiss_popup();
        return None;
    }
    if let Some(context) = ui.context.take() {
        movement.cancel_drag();
        if let Some(intent) = context.intent_at(x, y) {
            context_input::apply_context_intent(intent, state, ui, movement, authority);
        }
        return None;
    }
    if ui.map_info.is_some() {
        if context_input::map_info_close_rect().contains(x, y) {
            ui.map_info = None;
        }
        return None;
    }
    if ui.open_menu.is_some() {
        let (menu_consumed, menu_action) = top_menu_click_action(x, y, ui);
        if menu_consumed {
            if let Some(action) = menu_action {
                return apply_ui_action(action, state, ui, camera, movement, authority);
            }
            return None;
        }
    }
    if click_in_end_turn_button(x, y) {
        return apply_ui_action(
            InGameAction::EndTurn,
            state,
            ui,
            camera,
            movement,
            authority,
        );
    }
    let (menu_consumed, menu_action) = top_menu_click_action(x, y, ui);
    if menu_consumed {
        if let Some(action) = menu_action {
            return apply_ui_action(action, state, ui, camera, movement, authority);
        }
        return None;
    }
    if ui.stack_expanded && ui.active_tab == crate::gameplay::ui_model::ControlPanelTab::Unit {
        if let Some(label) = crate::gameplay::ui_model::stack::entries(state)
            .iter()
            .find(|entry| entry.rect.contains(x, y))
            .map(|entry| entry.label.clone())
        {
            if crate::gameplay::ui_model::stack::activate(state, ui, &label) {
                movement.deactivate();
            }
            return None;
        }
    }
    if let Some(intent) = ui
        .management
        .panel_widgets(state, ui)
        .into_iter()
        .rev()
        .find(|widget| widget.rect.contains(x, y) && widget.intent.is_some())
        .and_then(|widget| widget.intent)
    {
        management_input::apply(intent, state, ui, authority);
        return None;
    }
    if let Some(intent) = controls::intent_at(state, ui.active_tab, x, y) {
        movement.cancel_drag();
        return controls::apply_intent(intent, state, ui, camera, movement, authority);
    }
    if click_in_non_map_ui(x, y) {
        movement.cancel_drag();
        return None;
    }
    selection::map_click(state, ui, camera, movement, x, y, authority);
    None
}

/// Handles map mouse motion while a unit path is being dragged.
fn handle_mouse_motion(
    x: i32,
    y: i32,
    state: &GameState,
    camera: &Camera,
    movement: &mut MovementInputState,
) {
    if click_in_non_map_ui(x, y) {
        movement.cancel_drag();
        return;
    }
    if let Some(point) = camera.screen_to_tile(x, y) {
        movement.extend_drag_to(state, point);
    }
}

/// Handles map mouse motion when no button is pressed, matching CTP2 hover path drawing.
fn handle_mouse_hover(
    x: i32,
    y: i32,
    state: &GameState,
    camera: &Camera,
    movement: &mut MovementInputState,
) {
    if click_in_non_map_ui(x, y) {
        movement.cancel_drag();
        return;
    }
    if let Some(point) = camera.screen_to_tile(x, y) {
        movement.preview_path_to(state, point);
    }
}

/// Handles a left mouse-button release.
fn handle_left_release(
    x: i32,
    y: i32,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    movement: &mut MovementInputState,
    authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    if !state.popups.is_empty()
        || ui.open_menu.is_some()
        || ui.context.is_some()
        || ui.map_info.is_some()
        || click_in_non_map_ui(x, y)
    {
        movement.cancel_drag();
        return None;
    }
    movement.retain_selectable(state);
    if let Some(point) = camera.screen_to_tile(x, y) {
        movement.extend_drag_to(state, point);
        if let Some(id) = movement.finish_city_click(state) {
            selection::select_city(state, ui, movement, id);
            return None;
        }
        if combat::foreign_drop(state, movement, point) {
            combat::release(state, ui, movement, point, authority);
            return None;
        }
    }
    let (unit_id, path) = movement.finish_drag()?;
    apply_finalized_move_path(state, movement, authority, unit_id, &path);
    None
}

/// Handles a right click.
fn handle_right_click(
    x: i32,
    y: i32,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    movement: &mut MovementInputState,
    _authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    if !state.popups.is_empty() {
        movement.cancel_drag();
        state.dismiss_popup();
        return None;
    }
    if ui.open_menu.is_some() {
        movement.cancel_drag();
        ui.open_menu = None;
        return None;
    }
    if click_in_non_map_ui(x, y) {
        return None;
    }
    if ui.context.take().is_some() || ui.map_info.take().is_some() {
        return None;
    }
    movement.cancel_drag();
    if movement.presentation_stale(state) {
        return None;
    }
    if state.selected_unit().is_none()
        && movement::begin_presented_unit_drag(state, movement, camera, x, y)
    {
        movement.cancel_drag();
        ui.active_tab = crate::gameplay::ui_model::ControlPanelTab::Unit;
        ui.context = state.selected_unit.and_then(|id| {
            crate::gameplay::ui_model::context::ContextView::for_unit(state, id, x, y)
        });
        return None;
    }
    if let Some(point) = camera.screen_to_tile(x, y) {
        let rows = crate::gameplay::ui_model::context::context_at(state, point);
        if rows.len() == 1
            && rows.first().is_some_and(|row| {
                matches!(
                    row.intent,
                    crate::gameplay::ui_model::context::ContextIntent::MapInfo(_)
                )
            })
        {
            ui.map_info = Some(point);
        } else {
            ui.context = crate::gameplay::ui_model::context::ContextView::new(state, point, x, y);
        }
    }
    None
}

/// Applies a model/UI action and returns loop outcome if terminal.
fn apply_ui_action(
    action: InGameAction,
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    authority: Option<&mut RuntimeAuthority>,
) -> Option<GameplayOutcome> {
    if !matches!(action, InGameAction::None | InGameAction::MoveBy(..)) { sound_input::click(ui); }
    match action {
        InGameAction::Quit => Some(GameplayOutcome::Quit),
        InGameAction::NewGame => Some(GameplayOutcome::NewGame),
        InGameAction::ZoomIn => {
            camera.zoom_in();
            None
        }
        InGameAction::ZoomOut => {
            camera.zoom_out();
            None
        }
        InGameAction::None => None,
        InGameAction::MoveBy(dx, dy) => {
            if let Some(unit) = state.selected_unit() {
                if let Some(target) = unit.position.offset(dx, dy, state.width, state.height) {
                    apply_finalized_move_path(state, movement, authority, unit.id, &[target]);
                }
            }
            None
        }
        other => {
            let previous_turn = state.turn;
            if let Some(active_authority) = authority {
                let ready = state.network == super::model::NetworkStatus::Ready;
                if apply_authoritative_action(active_authority, state, other) {
                    if other == InGameAction::EndTurn && ready && state.network == super::model::NetworkStatus::Pending {
                        ui.sound_requests.push(super::audio::SoundRequest::Game(super::audio::GameplaySound::EndTurn));
                    }
                    selection::turn_started(state, ui, camera, movement, previous_turn);
                    movement.retain_selectable(state);
                    return None;
                }
            }
            ui.apply_action(state, other);
            movement.retain_selectable(state);
            selection::turn_started(state, ui, camera, movement, previous_turn);
            None
        }
    }
}

/// Applies an action through the server when the action mutates authoritative game state.
fn apply_authoritative_action(
    authority: &mut RuntimeAuthority,
    state: &mut GameState,
    action: InGameAction,
) -> bool {
    match action {
        InGameAction::EndTurn => {
            if let Some(closeout) = authority
                .session
                .projection
                .as_ref()
                .and_then(|viewer| viewer.interface.end_turn())
                .cloned()
            {
                submit_authoritative_command(authority, state, &closeout.route, closeout.payload);
            }
            true
        }
        InGameAction::Settle
        | InGameAction::Fortify
        | InGameAction::Disband
        | InGameAction::Sentinel => {
            let Some(unit) = state.selected_unit() else {
                return true;
            };
            let route = match action {
                InGameAction::Settle => "found-city",
                InGameAction::Fortify => "fortify",
                InGameAction::Sentinel => {
                    if matches!(unit.order, super::model::UnitOrder::Sentinel) {
                        "wake"
                    } else {
                        "sleep"
                    }
                }
                _ => "disband",
            };
            let id = server_unit_id_for_unit(authority, unit.id);
            let legal = authority
                .session
                .projection
                .as_ref()
                .and_then(|viewer| viewer.interface.action(route, &id, None))
                .cloned();
            if let Some(legal) = legal {
                submit_authoritative_command(authority, state, route, legal.payload);
            } else {
                state.popups.push(GameplayPopup {
                    title: "Order unavailable".to_owned(),
                    body: "The server does not authorize this order for the selected unit"
                        .to_owned(),
                    kind: PopupKind::Info,
                });
            }
            true
        }
        InGameAction::MoveBy(dx, dy) => {
            let Some(unit) = state.selected_unit() else {
                return true;
            };
            if let Some(target) = unit.position.offset(dx, dy, state.width, state.height) {
                submit_authoritative_move(authority, state, target);
            }
            true
        }
        _ => false,
    }
}

/// Submits an authoritative move command to a target tile.
fn submit_authoritative_move(
    authority: &mut RuntimeAuthority,
    state: &mut GameState,
    target: MapPoint,
) {
    let Some(unit) = state.selected_unit() else {
        return;
    };
    submit_authoritative_move_path(authority, state, unit.id, &[target]);
}

/// Submits an authoritative move command with the exact path drawn by the user.
fn submit_authoritative_move_path(
    authority: &mut RuntimeAuthority,
    state: &mut GameState,
    unit_id: UnitId,
    path: &[MapPoint],
) {
    if path.is_empty() {
        return;
    }
    if let Some((route, payload)) = journeys::request(state, unit_id, path) {
        submit_authoritative_command(authority, state, route, payload);
    }
}

/// True for actual enqueue/acknowledgement, never proof of gameplay execution.
/// Rebuilds facts only from a received projection; callers can retain failed confirmations.
fn submit_authoritative_command(
    authority: &mut RuntimeAuthority,
    state: &mut GameState,
    command: &str,
    payload: Value,
) -> bool {
    if authority.io.is_some() {
        return sync::submit(authority, state, command, payload);
    }
    match authority
        .client
        .submit_command(&authority.session, command, payload)
    {
        Ok(response) => {
            if let Some(projection) = response.viewer_projection {
                authority.session.apply_projection(projection.clone());
                replace_state_from_projection(authority, state, &projection);
            }
            true
        }
        Err(error) => {
            state.popups.push(GameplayPopup {
                title: "Server Command Failed".to_owned(),
                body: error.to_string(),
                kind: PopupKind::GameStart,
            });
            false
        }
    }
}

/// Returns whether a point hits the end-turn button.
fn click_in_end_turn_button(x: i32, y: i32) -> bool {
    end_turn_button_rect().contains(x, y)
}

/// Scoped dummy SDL drivers for renderer tests.
#[cfg(test)]
mod test_support;
#[cfg(test)]
use test_support::HeadlessSdlEnvironment;

#[cfg(test)]
mod fidelity_tests;
#[cfg(test)]
mod movement_input_tests;
#[cfg(test)]
mod presentation_tests;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod selection_tests;
