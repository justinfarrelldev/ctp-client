//! Own the SDL menu/window across gameplay handoffs; launch failures are recoverable.
use super::{MainMenuModel,MainMenuAction,MainMenuError,RuntimeLoopOptions,SinglePlayerLaunchConfig,FRAME_DELAY,canvas_output_size,sound_before_menu_event,play_menu_sound,handle_menu_event,update_text_input_focus,apply_shell_runtime_effects,advance_audio_after_frame,output_point_to_menu_point,scaled_font_point_size_for_output_size,BUTTON_FONT_POINT_SIZE,draw_current_menu,load_menu_textures,runtime_error};
use super::{audio::SdlMenuMusicBackend,shell_runtime::ShellRuntimeState,text::MenuFontCache};
use crate::gameplay::{GameplayError,GameplayOutcome};
use sdl2::{EventPump,event::{Event,WindowEvent},render::Canvas,video::Window};
use crate::gameplay::runtime::information::Information;
use std::thread;
use crate::display::demand::{Demand,LoopControl,NativeLoop};
use crate::gameplay::audio::options::AudioRuntime;

/// Exact retained-menu inputs plus the immutable independently drawn information body.
#[derive(PartialEq,Eq)]
struct FrameKey {
    /// Existing full source screen/font/hover/physical-output dependency key.
    base:Option<super::composition::Key>,
    /// Modal creation/dismissal cannot be hidden by a warm base-menu target.
    information:Option<String>,
}

/// Production and injected launches share the same actual menu loop/window owner.
pub(super) fn run(model:&MainMenuModel,options:RuntimeLoopOptions,audio_backend:Option<&mut SdlMenuMusicBackend>,gameplay_config:Option<&SinglePlayerLaunchConfig>,launch:impl FnMut(&SinglePlayerLaunchConfig,&mut Canvas<Window>,&mut EventPump,Option<&mut dyn AudioRuntime>,&mut crate::gameplay::runtime::preferences::WindowPreferences,Option<&sdl2::ttf::Sdl2TtfContext>)->Result<GameplayOutcome,GameplayError>)->Result<MainMenuAction,MainMenuError> {
    run_controlled(model,options,audio_backend,gameplay_config,launch,&mut NativeLoop::default())
}

/// Actual same-window menu pipeline with an inert clock/wait adapter in tests.
fn run_controlled(model:&MainMenuModel,options:RuntimeLoopOptions,mut audio_backend:Option<&mut SdlMenuMusicBackend>,gameplay_config:Option<&SinglePlayerLaunchConfig>,mut launch:impl FnMut(&SinglePlayerLaunchConfig,&mut Canvas<Window>,&mut EventPump,Option<&mut dyn AudioRuntime>,&mut crate::gameplay::runtime::preferences::WindowPreferences,Option<&sdl2::ttf::Sdl2TtfContext>)->Result<GameplayOutcome,GameplayError>,control:&mut impl LoopControl)->Result<MainMenuAction,MainMenuError> {
    let sdl = sdl2::init().map_err(runtime_error)?;
    let video = sdl.video().map_err(runtime_error)?;
    let text_input = video.text_input();
    text_input.start();
    let window = video.window("Call to Power II",options.initial_window_size.0,options.initial_window_size.1).position_centered().resizable().build().map_err(|error| runtime_error(error.to_string()))?;
    let mut window = window;
    if let Some(mode) = options.initial_display_mode { crate::display::apply(&mut window, mode).map_err(runtime_error)?; }
    let mut canvas=crate::display::canvas(window).map_err(runtime_error)?;
    let texture_creator=canvas.texture_creator();
    let _gpu_text_cache=crate::display::text_cache::Scope::new(&canvas);
    let mut textures=load_menu_textures(&texture_creator,model);
    let ttf_context=sdl2::ttf::init().ok();
    let mut font_cache=MenuFontCache::new(ttf_context.as_ref(),&model.installation_root);
    let event_subsystem=sdl.event().map_err(runtime_error)?;
    for event in options.initial_events {event_subsystem.push_event(event).map_err(runtime_error)?;}
    let mut event_pump=sdl.event_pump().map_err(runtime_error)?;
    let mut shell_state=ShellRuntimeState::new();
    crate::display::fps::set_enabled(shell_state.show_fps());
    let mut selected_action=None;
    let mut suppressed_keydown_text:Option<String>=None;
    let mut rendered_frames=0_u32;
    let mut information:Option<Information<'_, '_>>=None;
    let mut demand=Demand::new();
    let mut waiting_event=None;
    control.start(canvas.window().id());
    while selected_action.is_none() {
        let service_started=control.now_ms();
        let event_output_size=canvas_output_size(&canvas);
        for event in waiting_event.take().into_iter().chain(event_pump.poll_iter()) {
            if selected_action==Some(MainMenuAction::Quit) {break;}
            // Preserve current-window ownership before information/focus consumers.
            if matches!(event,Event::Window {window_id,..} if window_id!=canvas.window().id()) {continue;}
            let was_visible=demand.visible();
            demand.event(&event,canvas.window().id());
            if was_visible&&!demand.visible() {textures.fps.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?.reset();}
            if matches!(event,Event::RenderTargetsReset {..}|Event::RenderDeviceReset {..}) {
                crate::display::text_cache::invalidate().map_err(runtime_error)?;
                textures=load_menu_textures(&texture_creator,model);
                information=information.as_ref().map(|current|Information::new(&model.installation_root,&texture_creator,ttf_context.as_ref(),current.message().to_owned())).transpose().map_err(|error|runtime_error(error.to_string()))?;
                continue;
            }
            /* Released ctp2_source/ctp2_code/ui/aui_common/aui_ui.cpp::aui_UI::
             * HandleWindowsMessage/AltTabIn services activation independently of
             * messagebox.ldl::MessageBoxDialog input. Match the actual SDL owner
             * first, so another window cannot dismiss this modal or cancel focus. Accept only the explicit SDL WM offer,
             * before an information dialog can consume the window event.
             */
            crate::display::focus::handle(canvas.window(), &event);
            if information_event(&event,&mut information,&mut selected_action,event_output_size) {continue;}
            dispatch_menu_event(&event,model,&mut shell_state,&mut selected_action,event_output_size,&mut suppressed_keydown_text,audio_backend.as_deref_mut());
            update_text_input_focus(&text_input,&shell_state,event_output_size);
        }
        if selected_action==Some(MainMenuAction::Quit) {break;}
        /* Released ctp2_source/ctp2_code/ui/interface/spnewgamescreen.cpp::
         * spnewgamescreen_startPress launches the selected setup;
         * MessageBoxDialog.cpp::Information preserves its owner under modal OK.
         * ctp2/ctp2_data/english/uidata/layouts/{spnewgame,messagebox}.ldl
         * StartButton/MessageBoxDialog establish controls; server startup failures
         * are an explicit client integration difference, not a retail endpoint.
         * Do not propagate a recoverable rejection through GtkUI into Exit, drop
         * the existing menu/window, replay launch or erase/alter a server game.
         */
        if selected_action==Some(MainMenuAction::LaunchSinglePlayer) {
            if let Some(config)=gameplay_config {
                log::info!("Launching single-player gameplay in the existing SDL menu window");
                apply_shell_runtime_effects(&mut canvas,model,audio_backend.as_deref_mut(),&shell_state.take_effects())?;
                let mut preferences=crate::gameplay::runtime::preferences::WindowPreferences::from_graphics(&shell_state.gameplay_graphics());
                /* Released ui/aui_common/aui_ui.h::LoadBitmapFont and
                 * aui_textbase.cpp::TextReloadFont share the UI resource owner.
                 * Keep our MenuFontCache and SDL_ttf owner alive across launch,
                 * failure, New Game and return; gameplay borrows it instead of
                 * reinitializing SDL_ttf and silently choosing bitmap glyphs.
                 * No shell typography, layout, art or scaling changes here.
                 */
                let resource_epoch=crate::display::text_cache::reset_epoch();
                match shell_state.launch_config(config).and_then(|configured|launch(&configured,&mut canvas,&mut event_pump,audio_backend.as_deref_mut().map(|backend| -> &mut dyn AudioRuntime {backend}), &mut preferences,ttf_context.as_ref())) {
                    Ok(GameplayOutcome::Quit|GameplayOutcome::Closed)=>selected_action=Some(MainMenuAction::Quit),
                    Ok(GameplayOutcome::NewGame)=>selected_action=None,
                    Err(error)=>{
                        let message=safe_message(&error);log::warn!("Single-player launch failed: {message}");
                        information=Some(Information::new(&model.installation_root,&texture_creator,ttf_context.as_ref(),message).map_err(|render_error|runtime_error(render_error.to_string()))?);selected_action=None;
                    }
                }
                demand.invalidate();
                let current_epoch=crate::display::text_cache::reset_epoch();
                if current_epoch!=resource_epoch||current_epoch==u64::MAX {
                    crate::display::text_cache::invalidate().map_err(runtime_error)?;
                    textures=load_menu_textures(&texture_creator,model);
                }
                restore_preferences(&mut shell_state,preferences);
                textures.fps.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?.reset();
                if let Some(backend)=audio_backend.as_deref() {shell_state.update_audio(&backend.options());}
                canvas.window_mut().set_title("Call to Power II").map_err(|error|runtime_error(error.to_string()))?;
            }
        }
        apply_shell_runtime_effects(&mut canvas,model,audio_backend.as_deref_mut(),&shell_state.take_effects())?;
        advance_audio_after_frame(audio_backend.as_deref_mut(),&model.installation_root);
        crate::display::fps::set_enabled(shell_state.show_fps());
        let mouse_state=event_pump.mouse_state();let draw_output_size=canvas_output_size(&canvas);
        let (mouse_x,mouse_y)=output_point_to_menu_point(draw_output_size.0,draw_output_size.1,mouse_state.x(),mouse_state.y()).map_or((-1_i32,-1_i32),|point|point);
        let font_point_size=scaled_font_point_size_for_output_size(draw_output_size.0,draw_output_size.1,BUTTON_FONT_POINT_SIZE);
        let frame_font=font_cache.font_for_point_size(font_point_size);
        /* Released ctp2_source/ctp2_code/ui/aui_common/aui_ui.cpp::aui_UI::
         * Idle/Draw/DrawOne consumes dirty windows separately from input;
         * spnewgamescreen.cpp::spnewgamescreen_startPress and original
         * spnewgame.ldl/graphics.ldl controls retain their existing callbacks.
         * Reuse our exact full-source composition/font/hover key, plus the
         * immutable MessageBoxDialog::Information body, to skip ONLY redundant
         * complete menu draws/presents. Audio and all input remain serviced.
         * Native exposure/visibility/resize/reset and gameplay return invalidate
         * output explicitly; do not assume SDL's post-Present backbuffer survives.
         * The one-shot FPS: IDLE policy is a client diagnostic, not retail text.
         * No art/font/LDL geometry/scaling is changed or fitted to screenshots.
         */
        let key=FrameKey {base:super::composition::Key::capture(&canvas,model,&shell_state,(mouse_x,mouse_y),frame_font),information:information.as_ref().map(|information|information.message().to_owned())};
        let diagnostic=options.frame_limit.is_some();
        let changed=key.base.is_none()||demand.needs(&key);
        let idle=demand.visible()&&textures.fps.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?.service_idle();
        if (demand.visible()&&(changed||idle))||diagnostic {
            if changed||diagnostic {textures.fps.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?.resume();}
            draw_current_menu(&mut canvas,&texture_creator,&textures,model,&shell_state,mouse_x,mouse_y,frame_font,information.as_mut())?;
            control.presented();
            demand.presented(key);
            rendered_frames=rendered_frames.saturating_add(1_u32);
        }
        if options.frame_limit.is_some_and(|limit|rendered_frames>=limit){break;}
        wait_between_frames(thread::sleep);
        if selected_action.is_none()&&!diagnostic {
            let music=audio_backend.as_deref().is_some_and(|backend|backend.options().music.music_enabled);
            let idle_delay=textures.fps.try_borrow().map_err(|error|runtime_error(error.to_string()))?.idle_delay();
            waiting_event=crate::display::demand::wait(control,&mut event_pump,service_started,None,idle_delay,demand.visible(),music);
        }
    }
    let action=selected_action.ok_or_else(||runtime_error("menu loop ended without an action".to_owned()))?;
    Ok(action)
}
/* Source ctp2_source/ctp2_code/ui/interface/spnewgamescreen.cpp::
 * spnewgamescreen_startPress and MessageBoxDialog.cpp::Information callbacks
 * remain unchanged; {spnewgame,messagebox}.ldl establish their controls. A
 * terminal native Quit must stop this owner's event batch BEFORE a later queued
 * Start or service can execute. That is a modern adapter bug fix, not a retail
 * styling or command change. Pre-action/returned interface sounds keep order.
 */
/// Original pre-action and returned sounds bracket the same semantic input dispatch.
fn dispatch_menu_event(event:&Event,model:&MainMenuModel,shell:&mut ShellRuntimeState,action:&mut Option<MainMenuAction>,extent:(u32,u32),suppressed:&mut Option<String>,mut audio:Option<&mut SdlMenuMusicBackend>) {
    if let Some((backend,sound))=audio.as_deref_mut().zip(sound_before_menu_event(event,model,shell,extent)) {play_menu_sound(backend,sound);}
    if let Some((backend,sound))=audio.zip(handle_menu_event(event,model,shell,action,extent,suppressed)) {play_menu_sound(backend,sound);}
}

/// Copy only accepted local choices back to the source shell, never game/server state.
fn restore_preferences(shell:&mut ShellRuntimeState,preferences:crate::gameplay::runtime::preferences::WindowPreferences) {
    shell.update_display_mode(preferences.display_mode);
    shell.update_ui_scale(preferences.ui_scale);
    shell.update_camera_acceleration(preferences.camera_acceleration);
    shell.update_show_fps(crate::display::fps::enabled());
}

/* Released ctp2_source/ctp2_code/ui/interface/MessageBoxDialog.cpp::
 * Information and english/uidata/layouts/messagebox.ldl::MessageBoxDialog own
 * their modal acknowledgement. Preserve the existing coordinate conversion,
 * press/release, keyboard and quit lifecycle; never forward the same event to
 * the covered Start/other source controls. Foreign window events were filtered
 * by the native owner before entering this shared consumer.
 */
/// Current modal consumes all input, even events that do not dismiss it.
fn information_event(event:&Event,information:&mut Option<Information<'_,'_>>,action:&mut Option<MainMenuAction>,extent:(u32,u32))->bool {
    let Some(dialog)=information.as_mut() else{return false;};
    if matches!(*event,Event::Quit {..}|Event::Window {win_event:WindowEvent::Close,..}) {*action=Some(MainMenuAction::Quit);} else {
        let logical=match *event {Event::MouseButtonDown {x,y,..}|Event::MouseButtonUp {x,y,..}=>output_point_to_menu_point(extent.0,extent.1,x,y),_=>None};
        if dialog.dismiss(event,logical) {*information=None;}
    }
    true
}

/// The production menu pacing seam permits fileless observation of requested waits.
fn wait_between_frames(sleep:impl FnOnce(core::time::Duration)) {
    /* Client performance correction, not a retail layout/LDL change: the former
     * unconditional16ms wait followed event/render/present work, turning11ms of
     * work into27ms frames. User requests uncapped menu presentation, not a new
     * target-FPS guess. Do not call sleep(0): it can still yield on Windows.
     * Gameplay retains its independent elapsed-work-aware pacing policy.
     */
    if !FRAME_DELAY.is_zero() {sleep(FRAME_DELAY);}
}

/// Setup exposes only safe bounded diagnostics; unrelated resource/transport text stays private.
#[expect(clippy::pattern_type_mismatch,reason="Borrow safe diagnostics from non-Copy error variants without cloning captured strings")]
fn safe_message(error:&GameplayError)->String {
    match error {
        GameplayError::Setup {..}=>format!("Unable to start game.\n{error}"),
        GameplayError::Rejected {rejection}=>format!("Unable to start game (HTTP {}). {}",rejection.status,rejection.message),
        GameplayError::Runtime {..}|GameplayError::Asset {..}=>"Unable to start game. Check that the server and game installation are available, then try again.".to_owned(),
    }
}

/// Native failure-path regression uses only injected launch operations and SDL memory.
#[cfg(test)]
mod tests;
/// Actual menu demand/visibility waits use fake clocks and source-native events.
#[cfg(test)]
mod demand_tests;
/// Native semantic inputs through the exact isolated setup gateway.
#[cfg(test)]
mod setup_tests;
