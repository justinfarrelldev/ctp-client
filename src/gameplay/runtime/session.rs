//! Gameplay bootstrap and live SDL presentation loop, separate from input policy.

use std::thread;
use std::time::{Duration, Instant};

use sdl2::EventPump;
use sdl2::event::Event;
use sdl2::keyboard::TextInputUtil;

/// Native text-input scope regressions using only isolated SDL memory state.
#[cfg(test)]
mod tests;
/// Same-window shell-owned SDL_ttf lifetime and actual gameplay glyph regressions.
#[cfg(test)]
mod font_handoff_tests;
use sdl2::render::Canvas;
use sdl2::video::Window;

use super::authority::{RuntimeAuthority, state_from_authority_projection};
use super::cursor::SoftwareCursorGuard;
use super::fonts::{ManagementFonts, RenderFonts};
use super::management_input::editor_input::{NativeClipboard, flush_clipboard};
use super::textures::GameplayTextures;
use super::{
    Camera, FRAME_DELAY, MovementInputState,
    configure_gameplay_canvas, frame, handle_event, load_gameplay_font, render, snapshot,
};
use crate::gameplay::model::GameState;
use crate::gameplay::server::ServerClient;
use crate::gameplay::ui_model::InGameUiModel;
use crate::gameplay::{GameplayError, GameplayOutcome, SinglePlayerLaunchConfig, runtime_error};

/// Restores the shell's text-input state after gameplay, including error exits.
struct TextInputScope {
    /// SDL's safe text-input handle keeps its video subsystem alive.
    input: TextInputUtil,
    /// Whether the calling shell already had text input active.
    was_active: bool,
}

impl TextInputScope {
    /// Enables SDL Unicode/IME events; only a focused local text field consumes them.
    fn new(video: &sdl2::VideoSubsystem) -> Self {
        let input = video.text_input();
        let was_active = input.is_active();
        input.start();
        Self { input, was_active }
    }
}

impl Drop for TextInputScope {
    fn drop(&mut self) {
        if !self.was_active {
            self.input.stop();
        }
    }
}

/// Carry source display choices into the actual state before first paint/input.
fn bootstrap(config:&SinglePlayerLaunchConfig)->Result<(Option<RuntimeAuthority>,GameState),GameplayError> {
    let (authority,mut state)=bootstrap_state(config)?;
    crate::gameplay::ui_model::management::map_filters::initialize(&mut state,&config.graphics);
    Ok((authority,state))
}
/// Creates only server-authoritative state in interactive play; preview/test mode
/// is explicitly selected by a disabled server configuration, never by a failure.
fn bootstrap_state(
    config: &SinglePlayerLaunchConfig,
) -> Result<(Option<RuntimeAuthority>, GameState), GameplayError> {
    if !config.server.required {
        return Ok((
            None,
            GameState::new(64, 48, config.setup.empire_count, config.seed),
        ));
    }
    let client = ServerClient::from_config(&config.server)?;
    let session = client.bootstrap_local_singleplayer(&config.setup)?;
    let authority = RuntimeAuthority {
        io: Some(
            super::network::Network::start_prepared(client.clone(), session.clone(), super::prepared_display::DisplayContext { empire_count:config.setup.empire_count, seed:config.seed })
                .map_err(runtime_error)?,
        ),
        client,
        session,
        empire_count: config.setup.empire_count,
        seed: config.seed,
    };
    let mut state = authority.session.projection.as_ref().map_or_else(
        || {
            GameState::from_server_projection(
                &crate::gameplay::server::ServerProjection::default(),
                config.setup.empire_count,
                config.seed,
            )
        },
        |projection| state_from_authority_projection(&authority, projection),
    );
    state.popups.clear();
    log::info!(
        "Gameplay uses authoritative server game #{}",
        authority.session.game_id
    );
    Ok((Some(authority), state))
}

/// Loads source controls once and measures with the actual native gameplay font.
fn interface(
    config: &SinglePlayerLaunchConfig,
    font: Option<&super::fonts::Font<'_, '_>>,
    audio: Option<&dyn crate::gameplay::audio::options::AudioRuntime>,
) -> Result<InGameUiModel, GameplayError> {
    let mut ui = InGameUiModel::default();
    if config.server.required {
        ui.management = crate::gameplay::ui_model::management::ManagementUi::new(
            crate::gameplay::assets::layout::LayoutBook::load(&config.installation_root)?,
        )?;
    }
    ui.management.display_mode = config.graphics.display_mode;
    ui.management.ui_scale = config.graphics.ui_scale;
    ui.management.show_fps=config.graphics.show_fps;
    ui.management.camera_acceleration=crate::config::ctp2_options::Ctp2Toggle::new(config.graphics.camera_acceleration);
    if let Some(backend) = audio { ui.management.audio = backend.options(); }
    if let Some(font) = font {
        ui.measure_menu_text(|text| font.size_of(text).map_or(0_u32, |size| size.0));
        ui.management.line_height = u32::try_from(font.height()).unwrap_or(16_u32);
    }
    Ok(ui)
}

/// Session-owned source faces and measurements share optional TTF availability;
/// discovery/measurement completes before event input or frame painting begins.
fn load_management_fonts<'ttf>(
    context: Option<&'ttf sdl2::ttf::Sdl2TtfContext>,
    ui: &mut InGameUiModel,
) -> Result<Option<ManagementFonts<'ttf>>, GameplayError> {
    context
        .map(|context| ManagementFonts::load_measured(context, &mut ui.management))
        .transpose()
}

/// Capture is explicit and never consumes a game shortcut or command.
const fn is_capture_event(event: &Event) -> bool {
    matches!(
        *event,
        Event::KeyDown {
            keycode: Some(sdl2::keyboard::Keycode::F12),
            repeat: false,
            ..
        }
    )
}

/// The explicit F12 sink is separate from fileless rendering and tests.
fn save_capture(canvas: &Canvas<Window>) {
    match snapshot::save_interactive_capture(canvas) {
        Ok(path) => log::info!("Saved gameplay frame to {}", path.display()),
        Err(error) => log::warn!("Gameplay screenshot failed: {error}"),
    }
}

/* Original ui/aui_common/aui_textfield.cpp::{CreateWin,DrawThis} and
 * messagebox.ldl::TextField -> CTP2_TEXT_FIELD/CTP2_STANDARD_FONT supply the
 * field face. Source filenames use it for both event-prefix hits and painting,
 * including text typed earlier in the same SDL event batch; no font substitution.
 */
/// Measures the active input with exactly the font used by its renderer.
fn measure_operation(ui: &mut InGameUiModel, fonts: RenderFonts<'_, '_, '_>) {
    if let Some(dialog)=ui.operation.as_mut() {
        crate::gameplay::ui_model::management::confirmation::combat::measure(dialog, |node,text| fonts.control(node).or(fonts.body).and_then(|font|font.size_of(text).ok()).map_or(0_u32,|size|size.0));
        let font=dialog.confirmation.iter().find(|widget|widget.node.name=="TextField").and_then(|widget|fonts.control(&widget.node)).or(fonts.body);
        if let Some(font)=font {dialog.metrics.measure(&dialog.text,|text|font.size_of(text).map_or(0_u32,|size|size.0));}
    }
}

/// Refreshes source editor metrics before each event, including same-batch typing.
fn measure_inputs(ui:&mut InGameUiModel,fonts:RenderFonts<'_, '_, '_>) {
    if let Some(management)=fonts.management {management.measure_query(&mut ui.management);}
    measure_operation(ui,fonts);
}

/* Released ctp2_source/ctp2_code/ctp/civapp.cpp::Process/ProcessProfile
 * service SoundManager::Process -> ProcessRedbook during gameplay too.
 * Keep the menu-owned SDL stream alive and serviced even while a manager,
 * popup or server Pending owns input. Apply this frame's local controls
 * before completion so a repeat/order change affects the ending song.
 */
/// Services the same audio owner throughout the blocking gameplay loop.
fn service_audio(audio: &mut Option<&mut dyn crate::gameplay::audio::options::AudioRuntime>, ui: &mut InGameUiModel) {
    if let Some(view)=ui.battle.as_mut() {ui.sound_requests.extend(view.take_sounds());}
    if let Some(backend) = audio.as_deref_mut() {
        backend.frame(&ui.management.audio, ui.management.audio_track.take());
        backend.effects(&ui.management.audio, &ui.sound_requests);
    }
    ui.sound_requests.clear();
}

/* Released ctp2_source/ctp2_code/ui/interface/graphicsscreen.cpp::
 * graphicsscreen_Initialize/checkPress/exitPress and English graphics.ldl::
 * GraphicsWindow establish the local Graphics lifecycle. Live display-mode
 * changes and preservation across our menu-owned SDL handoff are explicitly
 * user-requested extensions; see management/display_options.rs for the controls.
 * Apply before mapping another native event or drawing, never replace the
 * canvas/server/session, and publish/persist only successful native changes.
 */
/// Services the requested local display choice before the next native event.
fn service_display(canvas: &mut Canvas<Window>, ui: &InGameUiModel, mode: &mut crate::config::ctp2_options::Ctp2DisplayMode, scale:&mut crate::config::ctp2_options::ui_scale::UiScale, camera_acceleration: &mut bool) -> Result<(), GameplayError> {
    if ui.management.display_mode != *mode {
        crate::display::apply(canvas.window_mut(), ui.management.display_mode).map_err(runtime_error)?;
        *mode = ui.management.display_mode;
        crate::display::persist(*mode);
    }
    *scale=ui.management.ui_scale;
    *camera_acceleration=ui.management.camera_acceleration.enabled();
    crate::display::fps::apply(ui.management.show_fps);
    Ok(())
}

/// Initializes actor presentation from the current shell preference snapshot.
fn configured_movement(config: &SinglePlayerLaunchConfig) -> MovementInputState {
    let mut movement = MovementInputState::default();
    movement.actors.speed = config.graphics.unit_speed;
    movement.actors.enabled = config.graphics.unit_animation.enabled();
    movement
}

/// Runs gameplay with borrowed menu fonts or a standalone-owned TTF lifetime.
#[expect(clippy::too_many_arguments, reason = "The same-window owner lends independent canvas, input, audio, preferences and TTF resources")]
pub(super) fn run_sdl_game_on_canvas(
    config: &SinglePlayerLaunchConfig,
    canvas: &mut Canvas<Window>,
    event_pump: &mut EventPump,
    frame_limit: Option<u32>,
    mut audio: Option<&mut dyn crate::gameplay::audio::options::AudioRuntime>,
    display_mode: &mut crate::config::ctp2_options::Ctp2DisplayMode,
    ui_scale: &mut crate::config::ctp2_options::ui_scale::UiScale,
    camera_acceleration: &mut bool,
    shared_ttf: Option<&sdl2::ttf::Sdl2TtfContext>,
) -> Result<GameplayOutcome, GameplayError> {
    configure_gameplay_canvas(canvas)?;
    let mut screen = crate::gameplay::display::Scope::new(super::viewport::logical_size(canvas)?);
    let texture_creator = canvas.texture_creator();
    let _gpu_text_cache=crate::display::text_cache::Scope::new(canvas);
    let mut textures = GameplayTextures::load(
        &config.installation_root,
        &texture_creator,
        config.server.required,
    )?;
    textures.prepare_terrain_pool(canvas.info().flags);
    let mut frame_texture = frame::new_target(&texture_creator,canvas)?;
    /* Released ui/aui_common/aui_textbase.cpp::TextReloadFont/DrawThisText
     * obtains source fonts through the shared g_ui resource owner; installed
     * English ctp_template.ldl::CTP2_STANDARD_FONT and controlpanel.ldl::MainMenu
     * /ControlPanelWindow.ControlPanel.ControlTabPanel establish gameplay faces.
     * Our SDL menu keeps its font cache alive across spnewgamescreen.cpp::
     * spnewgamescreen_startPress's launch/return equivalent. rust-sdl2 0.37
     * rejects a second ttf::init as AlreadyInitialized: discarding that error
     * silently selected the emergency 5x7 bitmap font for the entire live game.
     * Borrow the shell owner instead. Only standalone gameplay initializes and
     * drops TTF here; all game fonts drop before either owner. Real init/load
     * failures are recoverable errors, never apparently successful bitmap UI.
     */
    let owned_ttf=shared_ttf.is_none().then(sdl2::ttf::init).transpose().map_err(|error|runtime_error(format!("Gameplay font initialization failed: {error}")))?;
    let ttf_context=shared_ttf.or(owned_ttf.as_ref()).ok_or_else(||runtime_error("Gameplay font context unavailable".to_owned()))?;
    let font=load_gameplay_font(ttf_context,Some(&config.installation_root)).ok_or_else(||runtime_error("No usable gameplay body font".to_owned()))?;
    let (mut authority, mut state) = bootstrap(config)?;
    let mut ui = interface(config, Some(&font), audio.as_deref())?;
    let management_fonts = load_management_fonts(Some(ttf_context), &mut ui)?;
    let fonts=RenderFonts {body:Some(&font),management:management_fonts.as_ref()};
    render::prepare_initial_ui_art(&mut textures,&ui.management,canvas.info().flags);
    let mut movement = configured_movement(config);
    let mut camera = Camera::centered_on_selected(&state);
    let cursor_guard = SoftwareCursorGuard::new()?;
    let _text_input = TextInputScope::new(canvas.window().subsystem());
    let mut clipboard = NativeClipboard::new(canvas.window().subsystem());
    let clock = Instant::now();
    let mut fps=crate::display::fps::Overlay::new(ui.management.show_fps);
    let mut outcome = None;
    let mut rendered_frames = 0_u32;
    while outcome.is_none() {
        let frame_started = Instant::now();
        let mut capture_requested = false;
        super::responsive::update(&mut screen, canvas, &state, &mut ui, &mut camera, &mut movement)?;
        for window_event in event_pump.poll_iter() {
            /* Released aui_common/aui_ui.cpp::HandleWindowsMessage/AltTabIn
             * handles native activation outside controlpanel/messagebox.ldl
             * consumers. The shared WM-offer adapter runs before transforms or
             * game modals; it changes no camera, input-held state or game facts.
             */
            crate::display::focus::handle(canvas.window(), &window_event);
            super::responsive::update(&mut screen, canvas, &state, &mut ui, &mut camera, &mut movement)?;
            let Some(event) = super::viewport::map_event(canvas, &window_event)? else {
                ui.pointer = None;
                ui.hovered_tile = None;
                movement.cancel_drag();
                continue;
            };
            if is_capture_event(&event) {
                capture_requested = true;
                continue;
            }
            measure_inputs(&mut ui,fonts);
            if let Some(next) = handle_event(
                &event,
                &mut state,
                &mut ui,
                &mut camera,
                &mut movement,
                authority.as_mut(),
            ) {
                outcome = Some(next);
            }
            service_display(canvas, &ui, display_mode, ui_scale, camera_acceleration)?;
            flush_clipboard(&mut ui, &mut clipboard);
            super::operation_input::flush(&mut ui, &mut clipboard);
        }
        super::sync::frame(authority.as_mut(), &mut state, &mut ui, &mut camera, &mut movement);
        service_audio(&mut audio, &mut ui);
        super::management_input::open_pending_build(&mut state, &mut ui);
        super::saved_queues::service(&mut ui);
        super::saved_queues::service_effects(&mut ui);
        movement.actors.begin_frame(u64::try_from(clock.elapsed().as_millis()).unwrap_or(u64::MAX));
        /* Released RadarMap::MouseLGrabInside retains radar-drag ownership;
         * civ3_main.cpp::ui_CheckForScroll supplies arrow/edge camera timing.
         * Shared controller keeps modal/focus cancellation and the user's
         * explicit acceleration choice identical in native and fake-clock input.
         */
        super::camera_input::frame(&state, &mut ui, &mut camera, &mut movement);
        super::responsive::update(&mut screen, canvas, &state, &mut ui, &mut camera, &mut movement)?;
        frame::refresh_target(&texture_creator,&mut frame_texture,canvas)?;
        measure_operation(&mut ui, fonts);
        frame::draw_scaled_frame(
            canvas,
            &mut frame_texture,
            &mut textures,
            &state,
            &ui,
            &camera,
            &movement,
            fonts,
        )?;
        draw_diagnostic_and_capture(canvas,&mut fps,ui.management.show_fps,capture_requested)?;
        cursor_guard.refresh();
        present_frame(canvas, &mut textures, &state, &camera, &mut movement)?;
        fps.presented();
        rendered_frames = rendered_frames.saturating_add(1);
        if frame_limit.is_some_and(|limit| rendered_frames >= limit) {
            outcome = Some(GameplayOutcome::Closed);
        }
        pace_frame(frame_started.elapsed(), thread::sleep);
    }
    *ui_scale=ui.management.ui_scale;
    *camera_acceleration=ui.management.camera_acceleration.enabled();
    Ok(outcome.unwrap_or(GameplayOutcome::Closed))
}

/// Paints diagnostics into user-requested captures without changing presentation timing.
fn draw_diagnostic_and_capture(canvas:&mut Canvas<Window>,fps:&mut crate::display::fps::Overlay,enabled:bool,capture:bool)->Result<(),GameplayError> {
    crate::display::fps::apply(enabled);
    fps.draw(canvas,enabled).map_err(runtime_error)?;
    if capture {save_capture(canvas);}
    Ok(())
}

/// User-requested120+FPS presentation is uncapped; never yield via sleep(0).
fn pace_frame(elapsed: Duration, sleep: impl FnOnce(Duration)) {pace_with_budget(FRAME_DELAY,elapsed,sleep);}

/// Optional elapsed-aware pacing math remains independently verified with fake time.
fn pace_with_budget(budget:Duration,elapsed: Duration, sleep: impl FnOnce(Duration)) {
    /* Released ctp/civapp.cpp::CivApp::Process passes target/used milliseconds
     * through ProcessNet/ProcessUI/ProcessRobot; its background Sleep(50) is not
     * an unconditional foreground post-render delay. The user's120+/500FPS
     * objective removes our former16ms foreground cap; animation/network time
     * stays wall-clock based. If a future explicit budget is supplied, charge
     * work/present before waiting. No LDL/control/scaling or command changes;
     * ActorAnimations::begin_frame remains anchored after network reconciliation.
     */
    let remaining = budget.saturating_sub(elapsed);
    if !remaining.is_zero() {
        sleep(remaining);
    }
}

/// Keeps pointer descriptors bound to the exact sampled scene submitted to SDL.
fn present_frame(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
    movement: &mut MovementInputState,
) -> Result<(), GameplayError> {
    let targets = super::render::actor_hit_targets(textures, state, camera, movement)?;
    movement.record_presented(state, targets);
    canvas.present();
    Ok(())
}
