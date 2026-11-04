//! Local audio preferences and the shared menu/gameplay player boundary.

use crate::config::ctp2_options::{Ctp2MusicOptions, Ctp2SoundOptions};

/// Presentation-only preferences; never part of an authoritative world snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioOptions {
    /// Original music enable/order/repeat/selected-track preferences.
    pub music: Ctp2MusicOptions,
    /// Original zero-to-ten sound levels.
    pub sound: Ctp2SoundOptions,
}

/// One owner remains alive across the blocking menu-to-gameplay handoff.
pub(crate) trait AudioRuntime {
    /// Plays local presentation requests through the same lifetime-owned mixer.
    fn effects(&mut self, options: &AudioOptions, requests: &[super::SoundRequest]);
    /// Current preferences, including unsaved changes in the calling menu.
    fn options(&self) -> AudioOptions;
    /// Applies live preferences/explicit track requests, then services completion.
    fn frame(&mut self, options: &AudioOptions, selected_track: Option<usize>);
}
