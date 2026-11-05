//! Exact shell-free player commands and mocked fallback; no files/processes/devices.
use super::{PlaybackOptions, ffplay_arguments, vlc_arguments};
use crate::config::ctp2_options::{Ctp2DisplayMode, Ctp2GraphicsOptions, Ctp2Resolution};
use crate::video::VideoResult;
use crate::video::player::{PlayerKind, play_with_fallback};

#[test]
fn fps_diagnostic_is_explicitly_excluded_from_external_video_players() {
    let off=Ctp2GraphicsOptions::default();
    let on=Ctp2GraphicsOptions {show_fps:true,..Ctp2GraphicsOptions::default()};
    assert_eq!(ffplay_arguments("inert.avi",PlaybackOptions::from_graphics(&off)),ffplay_arguments("inert.avi",PlaybackOptions::from_graphics(&on)),"FPS preference cannot alter the external intro pipeline");
    assert_eq!(vlc_arguments("inert.avi",PlaybackOptions::from_graphics(&off)),vlc_arguments("inert.avi",PlaybackOptions::from_graphics(&on)),"VLC fallback also stays unchanged");
}

/// Non-default restore dimensions make size-only/default substitutions observable.
fn options(mode: Ctp2DisplayMode) -> PlaybackOptions {
    PlaybackOptions::from_graphics(&Ctp2GraphicsOptions {
        resolution: Ctp2Resolution { width: 1366, height: 768 }, display_mode: mode,
        ..Ctp2GraphicsOptions::default()
    })
}

#[test]
fn intro_ffplay_exact_commands_honor_every_saved_mode_and_keep_paths_literal() {
    let path = r"C:\Games\Call to Power II\gm001.avi";
    for (mode, flags) in [
        (Ctp2DisplayMode::Fullscreen, vec!["-fs"]),
        (Ctp2DisplayMode::Borderless, vec!["-fs", "-noborder"]),
        (Ctp2DisplayMode::Windowed, vec![]),
    ] {
        let mut expected = vec!["-autoexit", "-window_title", "CTP Intro Video", "-x", "1366", "-y", "768"];
        expected.extend(flags); expected.push(path);
        assert_eq!(ffplay_arguments(path, options(mode)), expected, "{mode:?} must use supported ffplay flags, not an always-borderless window");
    }
}

#[test]
fn intro_vlc_exact_commands_override_external_fullscreen_and_decorations_preferences() {
    let path = "/mock/Call to Power II/gm001.avi";
    for (mode, flags) in [
        (Ctp2DisplayMode::Fullscreen, ["--fullscreen", "--video-deco"]),
        (Ctp2DisplayMode::Borderless, ["--fullscreen", "--no-video-deco"]),
        (Ctp2DisplayMode::Windowed, ["--no-fullscreen", "--video-deco"]),
    ] {
        let mut expected = vec!["--intf=dummy", "--play-and-exit", "--width", "1366", "--height", "768", "--quiet"];
        expected.extend(flags); expected.push(path);
        assert_eq!(vlc_arguments(path, options(mode)), expected, "VLC fallback must not override {mode:?} with its own saved settings");
    }
}

#[test]
fn intro_invalid_restore_dimensions_are_clamped_without_changing_the_mode() {
    let snapshot = PlaybackOptions::from_graphics(&Ctp2GraphicsOptions {
        resolution: Ctp2Resolution { width: 0, height: 0 }, display_mode: Ctp2DisplayMode::Windowed,
        ..Ctp2GraphicsOptions::default()
    });
    let ffplay = ffplay_arguments("/mock/gm001.avi", snapshot);
    assert!(ffplay.windows(2).any(|pair| pair == ["-x", "1"]), "nonzero width");
    assert!(ffplay.windows(2).any(|pair| pair == ["-y", "1"]), "nonzero height");
    assert!(!ffplay.iter().any(|argument| matches!(argument.as_str(), "-fs" | "-noborder")), "invalid dimensions cannot change Windowed mode");
    let vlc = vlc_arguments("/mock/gm001.avi", snapshot);
    assert!(vlc.windows(2).any(|pair| pair == ["--width", "1"]), "same VLC width clamp");
    assert!(vlc.windows(2).any(|pair| pair == ["--height", "1"]), "same VLC height clamp");
    assert!(vlc.iter().any(|argument| argument == "--no-fullscreen"), "still Windowed");
}

#[test]
fn intro_fallback_and_retry_preserve_the_same_saved_mode_and_resolution() {
    for (mode, _) in Ctp2DisplayMode::CHOICES {
        let snapshot = options(mode);
        let mut attempts = Vec::new();
        let result = play_with_fallback("/mock/gm001.avi", snapshot, |player, path, received| {
            attempts.push(player);
            assert_eq!(received, snapshot, "every launch gets the same owned snapshot");
            assert_eq!(path, "/mock/gm001.avi", "same resolved movie");
            let command = match player { PlayerKind::Ffplay => ffplay_arguments(path, received), PlayerKind::Vlc => vlc_arguments(path, received) };
            let expected = match player { PlayerKind::Ffplay => ffplay_arguments(path, snapshot), PlayerKind::Vlc => vlc_arguments(path, snapshot) };
            assert_eq!(command, expected, "no backend/retry default substitution");
            if attempts.len() == 3_usize { Ok(VideoResult::Skipped) } else { Err("mock missing player".to_owned()) }
        });
        assert_eq!(result, VideoResult::Skipped, "final mocked attempt used normal skip result");
        assert_eq!(attempts, [PlayerKind::Ffplay, PlayerKind::Vlc, PlayerKind::Ffplay], "existing finite fallback sequence");
    }
}

#[test]
fn intro_success_skip_and_codec_failure_never_replay_a_started_movie() {
    for result in [VideoResult::Completed, VideoResult::Skipped, VideoResult::Failed("codec unavailable".to_owned())] {
        for first_player_missing in [false, true] {
            let mut attempts = Vec::new();
            let actual = play_with_fallback("/mock/gm001.avi", options(Ctp2DisplayMode::Windowed), |player, _, _| {
                attempts.push(player);
                if first_player_missing && attempts.len() == 1_usize { Err("mock missing ffplay".to_owned()) } else { Ok(result.clone()) }
            });
            assert_eq!(actual, result, "started process is terminal regardless of result");
            let expected = if first_player_missing { vec![PlayerKind::Ffplay, PlayerKind::Vlc] } else { vec![PlayerKind::Ffplay] };
            assert_eq!(attempts, expected, "no replay/retry after skip, completion or codec failure");
        }
    }
}

#[test]
fn intro_unavailable_players_fail_after_only_the_existing_three_attempts() {
    let mut attempts = Vec::new();
    let result = play_with_fallback("/mock/gm001.avi", PlaybackOptions::default(), |player, _, _| {
        attempts.push(player); Err("mock unavailable".to_owned())
    });
    assert_eq!(attempts, [PlayerKind::Ffplay, PlayerKind::Vlc, PlayerKind::Ffplay], "bounded failures");
    assert_eq!(result, VideoResult::Failed("No suitable video player found. Please install ffmpeg or vlc.".to_owned()), "normal diagnostic returns to the existing menu handoff");
}
