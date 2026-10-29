extern crate alloc;

use crate::config::GameInstallation;
use log::{debug, error, info, warn};
use std::path::{Path, PathBuf};

use super::VideoResult;
use super::input::SkipEventListener;
use super::process::{run_process_with_skip, spawn_ffplay, spawn_vlc};
use super::presentation::PlaybackOptions;

/// Backend used to play an already-resolved intro video file.
pub(super) trait IntroVideoBackend {
    /// Plays the supplied video path and reports how playback ended.
    fn play_video_file(&mut self, video_path: &Path, options: PlaybackOptions) -> VideoResult;
}

/// Production backend that delegates playback to the configured external players.
struct ExternalIntroVideoBackend;

impl IntroVideoBackend for ExternalIntroVideoBackend {
    fn play_video_file(&mut self, video_path: &Path, options: PlaybackOptions) -> VideoResult {
        let Some(path_str) = video_path.to_str() else {
            error!("Invalid video path encoding");
            return VideoResult::Failed("Invalid video path encoding".to_owned());
        };

        info!("Playing video: {path_str}");
        play_video_standalone(path_str, options)
    }
}

/// Plays the intro video for the supplied installation by delegating to external players.
///
/// # Returns
///
/// A [`VideoResult`] describing whether playback completed, was skipped, or failed because an
/// appropriate video file or player executable could not be located.
pub(super) fn play_intro_video(installation: &GameInstallation) -> VideoResult {
    let mut backend = ExternalIntroVideoBackend;
    let options = intro_video_options();
    play_intro_video_with_backend(installation, options, &mut backend, find_intro_video)
}

/// Loads one Graphics snapshot before playback, matching menu defaults on failure.
fn intro_video_options() -> PlaybackOptions {
    crate::config::AppConfig::load().map_or_else(
        |error| {
            warn!("Could not load intro display preferences; using fullscreen defaults: {error}");
            PlaybackOptions::default()
        },
        |config| PlaybackOptions::from_graphics(&config.ctp2_options.graphics),
    )
}

/// Resolves and plays with injected discovery/backend and one saved preference snapshot.
/// Tests supply an in-memory path resolver rather than writing placeholder movies.
///
/// # Returns
///
/// A [`VideoResult`] describing discovery and playback outcome.
pub(super) fn play_intro_video_with_backend<B>(
    installation: &GameInstallation,
    options: PlaybackOptions,
    backend: &mut B,
    find: impl FnOnce(&GameInstallation) -> Option<PathBuf>,
) -> VideoResult
where
    B: IntroVideoBackend,
{
    info!("Playing intro video for {}", installation.display_name);

    let Some(video_path) = find(installation) else {
        warn!("No intro video found for {}", installation.display_name);
        return VideoResult::Failed("Intro video not found".to_owned());
    };

    info!("Found intro video at: {}", video_path.display());
    backend.play_video_file(&video_path, options)
}

/// Plays the resolved file through the existing external players and skip listener.
/// Presentation provenance/capability limits are documented in `presentation.rs`.
fn play_video_standalone(file_path: &str, options: PlaybackOptions) -> VideoResult {
    info!("Attempting to play video with FFmpeg: {file_path}");
    info!("Playing video with ffplay in separate window. Click or press Space/Esc/Start to skip.");

    let mut skip_listener = match SkipEventListener::start() {
        Ok(listener) => {
            info!(
                "Skip overlay initialized; keyboard, mouse, and controller shortcuts are captured globally."
            );
            Some(listener)
        }
        Err(err) => {
            warn!(
                "Skip listener unavailable ({err}); intro video can only be skipped by closing the player window."
            );
            None
        }
    };

    play_with_fallback(file_path, options, |player, path, snapshot| {
        let process = match player {
            PlayerKind::Ffplay => spawn_ffplay(path, snapshot),
            PlayerKind::Vlc => spawn_vlc(path, snapshot),
        }?;
        Ok(run_process_with_skip(process, player.label(), skip_listener.take()))
    })
}

/// Existing finite player fallback order, independent of native process execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlayerKind {
    /// Preferred `FFmpeg` player with IV50 decoding/audio.
    Ffplay,
    /// Existing fallback when ffplay cannot be spawned.
    Vlc,
}

impl PlayerKind {
    /// Stable diagnostics for the existing process/skip monitor.
    const fn label(self) -> &'static str {
        match self { Self::Ffplay => "ffplay", Self::Vlc => "VLC" }
    }
}

/* IntroMovieWin.cpp::CloseIntroMovieAction::Execute returns to the landing menu
 * after one movie completes/skips; see presentation.rs for the complete released
 * source/LDL chain. Preserve this client's existing ffplay -> VLC -> ffplay
 * launch-failure fallback and one skip listener. Every attempt receives the SAME
 * saved preference, never a fallback's hardcoded window. An actual playback
 * completion/skip/codec failure is terminal, not permission to replay the movie.
 */
/// Injectable attempts prove mode propagation without processes, files or input hooks.
pub(super) fn play_with_fallback(
    file_path: &str,
    options: PlaybackOptions,
    mut start: impl FnMut(PlayerKind, &str, PlaybackOptions) -> Result<VideoResult, String>,
) -> VideoResult {
    for player in [PlayerKind::Ffplay, PlayerKind::Vlc, PlayerKind::Ffplay] {
        match start(player, file_path, options) {
            Ok(result) => return result,
            Err(error) => warn!("Could not start {}: {error}", player.label()),
        }
    }
    VideoResult::Failed("No suitable video player found. Please install ffmpeg or vlc.".to_owned())
}

/// Searches for the intro video within the installation directory using a case-insensitive scan
/// and multiple standard folder locations.
pub(super) fn find_intro_video(installation: &GameInstallation) -> Option<PathBuf> {
    let (data_folder, _) = installation.version.required_folders();

    let video_paths = [
        format!("{data_folder}/default/videos"),
        format!("{data_folder}/english/videos"),
    ];

    let intro_filenames = ["gm001.avi", "GM001.avi", "GM001.AVI", "gm001.AVI"];

    for video_dir in &video_paths {
        let full_video_dir = installation.path.join(video_dir);
        debug!("Checking video directory: {}", full_video_dir.display());

        if full_video_dir.exists() && full_video_dir.is_dir() {
            for filename in &intro_filenames {
                let video_file = full_video_dir.join(filename);
                debug!("Checking for video file: {}", video_file.display());

                if video_file.exists() && video_file.is_file() {
                    info!("Found intro video: {}", video_file.display());
                    return Some(video_file);
                }
            }
        }
    }

    for video_dir in &video_paths {
        let full_video_dir = installation.path.join(video_dir);
        if let Ok(entries) = std::fs::read_dir(&full_video_dir) {
            for entry in entries.flatten() {
                let file_name = entry.file_name();
                if let Some(name_str) = file_name.to_str() {
                    if name_str.to_lowercase() == "gm001.avi" {
                        let video_file = entry.path();
                        info!(
                            "Found intro video (case-insensitive): {}",
                            video_file.display()
                        );
                        return Some(video_file);
                    }
                }
            }
        }
    }

    None
}
