//! Cached original gameplay WAV chunks owned by the existing menu mixer lifetime.
use crate::gameplay::audio::{SoundManifest, SoundRequest, UnitSoundCatalog};
use crate::gameplay::audio::options::AudioOptions;
use alloc::collections::BTreeMap;
use sdl2::mixer::{self, Chunk};
use std::path::Path;

/// Missing entries are cached too: never scan an archive again every frame.
pub(super) struct Effects {
    /// Installed symbolic WAV mappings.
    manifest: SoundManifest,
    /// Installed exact unit cue assignments.
    units: UnitSoundCatalog,
    /// Loaded chunks stay alive until the mixer has stopped.
    chunks: BTreeMap<String, Option<Chunk>>,
}
impl Effects {
    /// Reads only original metadata; WAV payloads are loaded once on first use.
    pub(super) fn new(root: &Path) -> Self {
        Self { manifest: SoundManifest::load_from_installation(root).unwrap_or_default(), units: UnitSoundCatalog::load(root).unwrap_or_default(), chunks: BTreeMap::new() }
    }
    /* Released sound/soundmanager.cpp::{AddSound,SetVolume} has separate
     * SOUNDTYPE_VOICE and SOUNDTYPE_SFX lists/levels. Original soundscreen.cpp
     * SoundWindow sliders control these independently. Reserve channel0 for
     * voice, with other channels overlapping one-shot SFX; each request uses
     * its actual original Units.txt/sounds.txt assignment. No filesystem writes,
     * extracted assets, new mixer owner or guessed settler sound fallback.
     */
    /// Services captured presentation requests with current live volume preferences.
    pub(super) fn play(&mut self, root: &Path, options: &AudioOptions, requests: &[SoundRequest]) {
        for request in requests {
            let Some(entry) = self.units.entry(&self.manifest, request) else { continue; };
            let chunk = self.chunks.entry(entry.to_owned()).or_insert_with(|| super::load_optional_sound_chunk(root, entry, "gameplay effect"));
            let Some(chunk) = chunk.as_ref() else { continue; };
            let level = if request.voice() { options.sound.voice_volume } else { options.sound.sound_volume };
            if level <= 0_i32 { continue; }
            let channel = if request.voice() { mixer::Channel(0_i32) } else { mixer::Channel::all() };
            match channel.play(chunk, 0_i32) {
                Ok(playing) => { playing.set_volume(super::option_volume_to_mixer_volume(level)); }
                Err(error) => log::debug!("Gameplay sound channel unavailable: {error}"),
            }
        }
    }
}
