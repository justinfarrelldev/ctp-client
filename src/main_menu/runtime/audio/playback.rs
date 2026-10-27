//! Mockable playback lifecycle, independent of SDL, files and wall-clock timing.

use crate::gameplay::audio::options::AudioOptions;
use super::{initial_music_track_number_from_seed, next_music_track_after_finish};

/// Mixer operations injected into the same lifecycle used by the real runtime.
pub(super) trait MusicOutput {
    /// Whether a track is currently playing (including SDL's paused state).
    fn playing(&self) -> bool;
    /// Whether playback is deliberately paused.
    fn paused(&self) -> bool;
    /// Loads and plays one track once, never using unchangeable mixer loops.
    fn play(&mut self, track: usize) -> Result<(), String>;
    /// Pauses or resumes the currently loaded stream.
    fn enable(&mut self, enabled: bool);
    /// Applies the actual mixer volume levels.
    fn volumes(&mut self, options: &AudioOptions);
}

/// Playlist identity and preferences survive every menu/gameplay transition.
pub(super) struct Playback {
    /// Current live settings.
    pub(super) options: AudioOptions,
    /// Playing/paused track, or None after deliberate playlist exhaustion.
    current: Option<usize>,
    /// Explicit user selection differs from a sequential/random playlist start.
    user_selected: bool,
    /// A track selected while disabled must not briefly leak audible playback.
    deferred_track: Option<usize>,
}

impl Playback {
    /// Creates a stopped player with the given persisted settings.
    pub(super) const fn new(options: AudioOptions) -> Self {
        Self { options, current: None, user_selected: false, deferred_track: None }
    }

    /* Released ctp2_source/ctp2_code/sound/soundmanager.cpp::
     * ProcessRedbook/PickNextTrack poll completion and consult CURRENT repeat/style,
     * called from CivApp::Process/CivApp::ProcessProfile (ctp/civapp.cpp).
     * Do not delegate user repeat to SDL's infinite loop: turning repeat OFF
     * during that song must take effect at its next natural completion.
     * SDL pause/resume is an intentional existing client QoL difference from
     * original DisableMusic/TerminateMusic; it must never advance while paused.
     */
    /// Initializes levels and starts only if enabled.
    pub(super) fn start(&mut self, output: &mut dyn MusicOutput, seed: u64) {
        output.volumes(&self.options);
        if self.options.music.music_enabled {
            self.start_playlist(output, seed);
        }
    }

    /// Applies live controls without restarting an unchanged playing track.
    pub(super) fn apply(&mut self, options: &AudioOptions, selected: Option<usize>, output: &mut dyn MusicOutput, seed: u64) {
        let enabled_changed = options.music.music_enabled != self.options.music.music_enabled;
        let order_changed = options.music.random_order != self.options.music.random_order;
        let restart = enabled_changed || order_changed || (!self.options.music.auto_repeat && options.music.auto_repeat);
        if options.sound != self.options.sound { output.volumes(options); }
        self.options = options.clone();
        if order_changed { self.user_selected = false; }
        if let Some(track) = selected {
            self.user_selected = true;
            self.deferred_track = Some(track);
        }
        if self.options.music.music_enabled && self.deferred_track.is_some() {
            if let Some(track) = self.deferred_track.take() { self.play(track, output); }
        } else if self.current.is_none() && self.options.music.music_enabled && restart {
            self.start_playlist(output, seed);
        }
        if enabled_changed || selected.is_some() { output.enable(self.options.music.music_enabled); }
    }

    /// Services one frame; stopped playlists stay stopped until a real user change.
    pub(super) fn tick(&mut self, output: &mut dyn MusicOutput, seed: u64) {
        if !self.options.music.music_enabled || output.playing() || output.paused() { return; }
        let Some(current) = self.current else { return; };
        let next = next_music_track_after_finish(current, self.options.music.auto_repeat, self.options.music.random_order, self.user_selected, seed);
        self.current = None;
        if let Some(track) = next { self.play(track, output); }
    }

    /// Selects the playlist's configured/random initial row.
    fn start_playlist(&mut self, output: &mut dyn MusicOutput, seed: u64) {
        let track = initial_music_track_number_from_seed(self.options.music.selected_track, self.options.music.random_order && !self.user_selected, seed);
        self.play(track, output);
    }

    /// Failed loads stop the chain instead of retrying/logging every frame.
    fn play(&mut self, track: usize, output: &mut dyn MusicOutput) {
        match output.play(track) {
            Ok(()) => self.current = Some(track),
            Err(error) => { self.current = None; log::warn!("Music track {track} could not be played: {error}"); }
        }
    }
}

#[cfg(test)]
mod tests;
