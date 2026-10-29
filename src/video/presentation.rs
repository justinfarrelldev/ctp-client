//! Saved Graphics preferences translated into real external movie-player options.
use crate::config::ctp2_options::{Ctp2DisplayMode, Ctp2GraphicsOptions};

/* Released ctp2_source/ctp2_code/ctp/civapp.cpp::InitializeAppUI calls
 * ui/interface/IntroMovieWin.cpp::intromoviewin_Initialize/DisplayIntroMovie;
 * victorymovie.txt::VICTORY_INTRO resolves GM001.avi. IntroMovieWindow.cpp::
 * InitCommonLdl constructs MovieButton and SetFullScreen(true), then
 * ui/aui_common/aui_moviebutton.cpp::Idle opens/plays/processes it with ONSCREEN.
 * English uidata/layouts/intromovie.ldl::IntroMovieWindow/MovieButton declares
 * a centered640x384 movie region, not an independent borderless800x600 window.
 * MovieButtonCallback -> CloseIntroMovieAction::Execute cleans up and opens the
 * landing menu after completion/skip. Keep that existing client lifecycle.
 * Honoring the user's saved Fullscreen/Borderless/Windowed choice is an explicit
 * extension, not a retail window-mode control. No movie resizing/filter policy
 * or game scaling changes are introduced: players retain aspect-ratio handling.
 *
 * This client still uses external ffplay/VLC for IV50/audio. ffplay -fs uses
 * SDL_WINDOW_FULLSCREEN_DESKTOP (FFmpeg fftools/ffplay.c::video_open), so both
 * fullscreen choices are player-managed desktop fullscreen, not our game's
 * exclusive SDL True. Borderless additionally disables native decorations;
 * Windowed enables ordinary decorations and uses the saved restore size.
 * ffplay centers by default (screen_left/screen_top=SDL_WINDOWPOS_CENTERED).
 * Neither player's portable CLI exposes maximization; do not invent flags or
 * force movie Windowed into fullscreen to simulate it. Game maximization stays
 * unchanged. Authority: https://ffmpeg.org/ffplay.html and FFmpeg n5.1.7
 * fftools/ffplay.c::{video_open,options}; VLC3 --longhelp --advanced documents
 * --[no-]fullscreen, --[no-]video-deco, --width/--height. No user VLC profile
 * may override our explicit mode/decorations on its fallback path.
 */
/// One immutable resolution/mode snapshot shared by every playback attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PlaybackOptions {
    /// Saved restore width; zero is clamped before reaching a player.
    width: u32,
    /// Saved restore height; zero is clamped before reaching a player.
    height: u32,
    /// Same persisted preference used by the menu and gameplay.
    mode: Ctp2DisplayMode,
}

impl Default for PlaybackOptions {
    fn default() -> Self { Self::from_graphics(&Ctp2GraphicsOptions::default()) }
}

impl PlaybackOptions {
    /// Copies presentation only, without loading configuration or changing files.
    pub(super) const fn from_graphics(graphics: &Ctp2GraphicsOptions) -> Self {
        Self { width: graphics.resolution.width, height: graphics.resolution.height, mode: graphics.display_mode }
    }

    /// Nonzero width accepted by both player command lines.
    const fn width(self) -> u32 { if self.width == 0 { 1 } else { self.width } }

    /// Nonzero height accepted by both player command lines.
    const fn height(self) -> u32 { if self.height == 0 { 1 } else { self.height } }
}

/// Builds a shell-free ffplay argv; input paths remain a single final argument.
pub(super) fn ffplay_arguments(file_path: &str, options: PlaybackOptions) -> Vec<String> {
    let mut arguments = vec![
        "-autoexit".to_owned(), "-window_title".to_owned(), "CTP Intro Video".to_owned(),
        "-x".to_owned(), options.width().to_string(), "-y".to_owned(), options.height().to_string(),
    ];
    match options.mode {
        Ctp2DisplayMode::Fullscreen => arguments.push("-fs".to_owned()),
        Ctp2DisplayMode::Borderless => arguments.extend(["-fs".to_owned(), "-noborder".to_owned()]),
        Ctp2DisplayMode::Windowed => {}
    }
    arguments.push(file_path.to_owned());
    arguments
}

/// VLC fallback explicitly overrides saved VLC fullscreen/decorations preferences.
pub(super) fn vlc_arguments(file_path: &str, options: PlaybackOptions) -> Vec<String> {
    let mut arguments = vec![
        "--intf=dummy".to_owned(), "--play-and-exit".to_owned(),
        "--width".to_owned(), options.width().to_string(), "--height".to_owned(), options.height().to_string(),
        "--quiet".to_owned(),
    ];
    let flags = match options.mode {
        Ctp2DisplayMode::Fullscreen => ["--fullscreen", "--video-deco"],
        Ctp2DisplayMode::Borderless => ["--fullscreen", "--no-video-deco"],
        Ctp2DisplayMode::Windowed => ["--no-fullscreen", "--video-deco"],
    };
    arguments.extend(flags.map(str::to_owned));
    arguments.push(file_path.to_owned());
    arguments
}

/// Exact command/invalid-dimension regressions; never launches a player.
#[cfg(test)]
mod tests;
