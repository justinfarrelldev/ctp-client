//! Native resource scopes must preserve the calling shell's SDL input state.

use super::TextInputScope;
use crate::gameplay::runtime::test_support::with_canvas;
use crate::{config::ctp2_options::{Ctp2GraphicsOptions,Ctp2Toggle},gameplay::{SinglePlayerLaunchConfig,server::ServerConfig}};
use std::path::PathBuf;

#[test]
fn gameplay_presentation_is_not_capped_below_requested_120_fps() {
    for elapsed in [core::time::Duration::ZERO,core::time::Duration::from_millis(5),core::time::Duration::from_millis(16)] {
        let mut requested=None;super::pace_frame(elapsed,|duration|requested=Some(duration));
        assert_eq!(requested,None,"requested120+FPS must not encounter a16ms or zero-duration sleep");
    }
}

/// Fake elapsed times and an injected wait verify the actual loop's pacing seam.
#[test]
fn frame_pacing_charges_render_and_present_time_to_the_budget() {
    use std::time::Duration;

    for (elapsed, expected) in [
        (Duration::ZERO, Some(Duration::from_millis(16))),
        (Duration::from_millis(5), Some(Duration::from_millis(11))),
        (Duration::from_micros(15_999), Some(Duration::from_micros(1))),
        (Duration::from_millis(16), None),
        (Duration::from_micros(16_001), None),
        (Duration::from_millis(33), None),
        (Duration::MAX, None),
    ] {
        let mut requested_wait = None;
        super::pace_with_budget(Duration::from_millis(16),elapsed, |duration| requested_wait = Some(duration));
        assert_eq!(requested_wait, expected, "elapsed {elapsed:?} must consume the frame budget, not add another full delay");
    }
}

#[test]
fn fps_gameplay_inherits_profile_and_services_live_choice_without_server_or_window_replacement() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let config=SinglePlayerLaunchConfig {installation_root:PathBuf::new(),setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,server:ServerConfig::disabled_for_test(),graphics:Ctp2GraphicsOptions {show_fps:true,camera_acceleration:true,..Ctp2GraphicsOptions::default()}};
        let mut ui=super::interface(&config,None,None).map_err(|error|error.to_string())?;
        assert!(ui.management.show_fps,"game inherits the launching menu's diagnostic setting");
        assert!(ui.management.camera_acceleration.enabled(),"game inherits the launching menu's camera opt-in");
        let id=canvas.window().id();let mut mode=config.graphics.display_mode;let mut scale=config.graphics.ui_scale;let mut camera_acceleration=false;
        crate::display::fps::set_enabled(false);
        super::service_display(canvas,&ui,&mut mode,&mut scale,&mut camera_acceleration).map_err(|error|error.to_string())?;
        assert!(camera_acceleration,"live camera choice reaches the returning menu without global mutable state");
        assert!(crate::display::fps::enabled(),"live preference available to the returning menu");
        ui.management.show_fps=false;ui.management.camera_acceleration=crate::config::ctp2_options::Ctp2Toggle::new(false);
        super::service_display(canvas,&ui,&mut mode,&mut scale,&mut camera_acceleration).map_err(|error|error.to_string())?;
        assert!(!camera_acceleration,"explicit camera off applies to the handoff immediately");
        assert!(!crate::display::fps::enabled(),"explicit off applies immediately");
        assert_eq!(canvas.window().id(),id,"no renderer/window recreation for FPS");
        Ok(())
    });
    assert!(result.is_ok(),"actual game diagnostic preference service: {result:?}");
}

#[test]
fn nation_borders_actual_bootstrap_respects_shell_political_and_influence_switches() {
    let config=SinglePlayerLaunchConfig {installation_root:PathBuf::new(),setup:crate::gameplay::setup::GameSetup {empire_count:2_u8,leader_name:"Tester".to_owned(),..crate::gameplay::setup::GameSetup::default()},seed:1_u64,server:ServerConfig::disabled_for_test(),graphics:Ctp2GraphicsOptions {political_borders:Ctp2Toggle::new(false),city_influence:Ctp2Toggle::new(false),..Ctp2GraphicsOptions::default()}};
    let (authority,state)=super::bootstrap(&config).expect("fileless explicit preview bootstrap");assert!(authority.is_none(),"no service calls in this test");assert!(!state.filters.political_borders&&!state.filters.city_influence,"actual startup must apply shell options before any paint");
}


#[test]
fn display_mode_gameplay_initialization_and_native_service_preserve_the_window() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let graphics = Ctp2GraphicsOptions { display_mode: crate::config::ctp2_options::Ctp2DisplayMode::Windowed, ..Ctp2GraphicsOptions::default() };
        let config = SinglePlayerLaunchConfig { installation_root: PathBuf::from("absent-preview-assets"), setup: crate::gameplay::setup::GameSetup::default(), seed: 1_u64, server: ServerConfig::disabled_for_test(), graphics };
        let ui = super::interface(&config, None, None).map_err(|error| error.to_string())?;
        assert_eq!(ui.management.display_mode, config.graphics.display_mode, "gameplay inherits the saved choice, not a new default");
        let id = canvas.window().id();
        let mut applied = crate::config::ctp2_options::Ctp2DisplayMode::Fullscreen;
        // with_canvas uses SDL's dummy video backend: no actual desktop effects.
        super::service_display(canvas, &ui, &mut applied, &mut crate::config::ctp2_options::ui_scale::UiScale::default(), &mut false).map_err(|error| error.to_string())?;
        assert_eq!(applied, crate::config::ctp2_options::Ctp2DisplayMode::Windowed, "successful native effect reaches the menu handoff");
        assert_eq!(canvas.window().fullscreen_state(), sdl2::video::FullscreenType::Off, "real SDL boundary leaves fullscreen");
        assert_eq!(canvas.window().id(), id, "never recreate the menu-owned window");
        super::service_display(canvas, &ui, &mut applied, &mut crate::config::ctp2_options::ui_scale::UiScale::default(), &mut false).map_err(|error| error.to_string())?;
        assert_eq!(canvas.window().id(), id, "unchanged frame retains native resources");
        Ok(())
    });
    assert!(result.is_ok(), "native display-mode service: {result:?}");
}

/// Records the actual frame service, without a mixer/device/filesystem.
#[derive(Default)]
struct AudioProbe {
    /// Preferences copied into the real gameplay interface before first paint.
    options: crate::gameplay::audio::options::AudioOptions,
    /// Number of actual game frames serviced.
    frames: u32,
    /// Requests received without opening a mixer or reading audio files.
    requests: Vec<crate::gameplay::audio::SoundRequest>,
}
impl crate::gameplay::audio::options::AudioRuntime for AudioProbe {
    fn effects(&mut self, _options: &crate::gameplay::audio::options::AudioOptions, requests: &[crate::gameplay::audio::SoundRequest]) { self.requests.extend_from_slice(requests); }
    fn options(&self) -> crate::gameplay::audio::options::AudioOptions { self.options.clone() }
    fn frame(&mut self, options: &crate::gameplay::audio::options::AudioOptions, selected_track: Option<usize>) {
        assert_eq!(options, &self.options, "gameplay inherits live menu options rather than defaults");
        assert!(selected_track.is_none(), "entering gameplay never invents a user-track request");
        self.frames = self.frames.saturating_add(1_u32);
    }
}

#[test]
fn gameplay_effect_service_delivers_once_and_drains_even_without_an_audio_device() {
    let mut probe = AudioProbe::default();
    let mut ui = crate::gameplay::ui_model::InGameUiModel::default();
    ui.sound_requests.push(crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::Settle));
    super::service_audio(&mut Some(&mut probe), &mut ui);
    super::service_audio(&mut Some(&mut probe), &mut ui);
    assert_eq!(probe.requests.len(), 1_usize, "effects use real shared frame service exactly once");
    ui.sound_requests.push(crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::EndTurn));
    super::service_audio(&mut None, &mut ui);
    assert!(ui.sound_requests.is_empty(), "missing device cannot accumulate an unbounded delayed burst");
}

#[test]
fn in_game_music_actual_gameplay_loop_services_menu_owned_audio_on_every_frame() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let config = SinglePlayerLaunchConfig { installation_root: PathBuf::from("absent-preview-assets"), setup: crate::gameplay::setup::GameSetup::default(), seed: 1_u64, server: ServerConfig::disabled_for_test(), graphics: Ctp2GraphicsOptions::default() };
        let mut audio = AudioProbe::default();
        audio.options.music.auto_repeat = true;
        audio.options.music.random_order = true;
        audio.options.sound.music_volume = 3_i32;
        let sdl = canvas.window().subsystem().sdl();
        let mut events = sdl.event_pump()?;
        let outcome = super::run_sdl_game_on_canvas(&config, canvas, &mut events, Some(3_u32), Some(&mut audio), &mut crate::config::ctp2_options::Ctp2DisplayMode::Fullscreen, &mut crate::config::ctp2_options::ui_scale::UiScale::default(), &mut false, None).map_err(|error| error.to_string())?;
        assert_eq!(outcome, crate::gameplay::GameplayOutcome::Closed, "bounded in-memory game");
        assert_eq!(audio.frames, 3_u32, "blocking gameplay must not suspend menu-owned completion checks");
        Ok(())
    });
    assert!(result.is_ok(), "actual audio handoff: {result:?}");
}

#[test]
fn unicode_input_scope_enables_events_and_restores_inactive_or_active_shell_state() {
    let result = with_canvas((80_u32, 60_u32), |canvas| {
        let video = canvas.window().subsystem();
        let input = video.text_input();
        let previous = input.is_active();
        input.stop();
        let enabled = {
            let _scope = TextInputScope::new(video);
            input.is_active()
        };
        let stopped = !input.is_active();
        input.start();
        {
            let _scope = TextInputScope::new(video);
        }
        let preserved = input.is_active();
        if !previous {
            input.stop();
        }
        if enabled && stopped && preserved {
            Ok(())
        } else {
            Err("text input was not enabled/restored across both scope lifetimes".to_owned())
        }
    });
    assert!(
        result.is_ok(),
        "SDL Unicode/IME resource lifetime: {result:?}"
    );
}
