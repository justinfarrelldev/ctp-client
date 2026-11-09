//! In-game sound-effect identifiers and CTP2 sound database helpers.
#![expect(clippy::pub_use, reason = "Keep the shared audio request API at its existing owner while splitting installed-data parsing from legacy effects")]

extern crate alloc;

/// Shared local preferences and session-spanning playback service.
pub mod options;
/// Original per-unit sound identities and presentation requests.
mod catalog;
pub use catalog::{SoundRequest, UnitSound, UnitSoundCatalog, selection};
#[cfg(test)]
mod catalog_tests;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use std::fs;
use std::path::Path;

/// Sound archive path relative to the CTP2 installation root.
pub const SOUND_ARCHIVE: &str = "ctp2_data/default/sound/sound.zfs";
/// Default sound database path relative to the CTP2 installation root.
pub const SOUND_DATABASE: &str = "ctp2_data/default/gamedata/sounds.txt";

/// Runtime sound effect requested by model/UI interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GameplaySound {
    /// Standard interface click.
    UiClick,
    /// End-turn button/shortcut sound.
    EndTurn,
    /// Unit acknowledges a selection/order.
    UnitAcknowledge,
    /// Unit movement effect.
    UnitMove,
    /// Settler founds a city.
    Settle,
    /// First actual item enters an empty owned-city production queue.
    ProductionStarted,
    /// Authoritative owned-city production completion, including units/wonders.
    ProductionComplete,
    /// Unit combat impact.
    Combat,
    /// Unit death effect.
    UnitDeath,
    /// Ruin/hut resolved.
    Ruin,
    /// Popup/message opened.
    Popup,
    /// Great Library opened.
    GreatLibrary,
}

impl GameplaySound {
    /* Released sound/gamesounds.cpp's g_gameSounds maps GAMESOUNDS_ENDTURN
     * and GAMESOUNDS_SETTLE_CITY to SOUND_ID_ENDTURN/SOUND_ID_SETTLE_CITY;
     * sound/soundevent.cpp::SoundCreateCityEvent plays the city event, not the
     * intentionally silent Units.txt SoundWork for a settler. AUI templates
     * use SOUND_ID_BUTTONCLICK; MessageBoxDialog.cpp constructor uses POPUP.
     * Installed sounds.txt owns GENDTURN.WAV/GTFX04.WAV/CCLICK1.WAV/CWINMAX.WAV.
     * Runtime unit cues use UnitSoundCatalog instead of these legacy defaults.
     */
    /// Returns the CTP2 sound database key preferred for this effect.
    #[must_use]
    pub const fn database_key(self) -> &'static str {
        match self {
            Self::UiClick | Self::GreatLibrary => "SOUND_ID_BUTTONCLICK",
            Self::EndTurn => "SOUND_ID_ENDTURN",
            Self::UnitAcknowledge => "SOUND_ACKNOWLEDGE_SETTLER",
            Self::UnitMove => "SOUND_MOVE_SETTLER",
            Self::Settle => "SOUND_ID_SETTLE_CITY",
            Self::ProductionStarted => "SOUND_ID_BUILDING_STARTED",
            Self::ProductionComplete => "SOUND_ID_BUILDING_COMPLETE",
            Self::Combat => "SOUND_ATTACK_SETTLER",
            Self::UnitDeath => "SOUND_DEATH_SETTLER",
            Self::Ruin | Self::Popup => "SOUND_ID_POPUP",
        }
    }

    /// Returns a fallback WAV entry known to exist in base CTP2 installs.
    #[must_use]
    pub const fn fallback_entry(self) -> &'static str {
        match self {
            Self::UiClick | Self::GreatLibrary => "CCLICK1.WAV",
            Self::EndTurn => "GENDTURN.WAV",
            Self::Popup | Self::Ruin => "CWINMAX.WAV",
            Self::UnitAcknowledge => "GUV045.WAV",
            Self::UnitMove => "GUMX02.WAV",
            Self::Settle => "GTFX04.WAV",
            Self::ProductionStarted => "GUSV00-1A.WAV",
            Self::ProductionComplete => "GUSV00A.WAV",
            Self::Combat => "GUAX01.WAV",
            Self::UnitDeath => "GUDX01.WAV",
        }
    }
}

/// Sound database mapping from CTP2 symbolic identifiers to WAV entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundManifest {
    /// Parsed sound-key to WAV-entry mapping.
    pub entries: BTreeMap<String, String>,
}

impl SoundManifest {
    /// Loads original Windows-1252 or modded UTF-8 `sounds.txt` read-only.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the database cannot be read.
    pub fn load_from_installation(installation_root: &Path) -> std::io::Result<Self> {
        Self::load_with_reader(installation_root, |path| fs::read(path))
    }

    /// Injectable original-data byte boundary; tests never create an installation.
    fn load_with_reader(
        root: &Path,
        reader: impl FnOnce(&Path) -> std::io::Result<Vec<u8>>,
    ) -> std::io::Result<Self> {
        let bytes = reader(&root.join(SOUND_DATABASE))?;
        Ok(Self::parse(&super::assets::text::decode(&bytes)))
    }

    /// Parses CTP2 `sounds.txt` content.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut entries = BTreeMap::new();
        for line in text.lines() {
            if let Some((key, value)) = parse_sound_line(line) {
                entries.insert(key, value);
            }
        }
        Self { entries }
    }

    /// Resolves a gameplay sound to a WAV entry name.
    #[must_use]
    pub fn entry_for(&self, sound: GameplaySound) -> String {
        self.entries
            .get(sound.database_key())
            .cloned()
            .unwrap_or_else(|| sound.fallback_entry().to_owned())
    }

    /// Returns all sound entries requested by the current in-game implementation.
    #[must_use]
    pub fn required_entries(&self) -> Vec<String> {
        [
            GameplaySound::UiClick,
            GameplaySound::EndTurn,
            GameplaySound::UnitAcknowledge,
            GameplaySound::UnitMove,
            GameplaySound::Settle,
            GameplaySound::ProductionStarted,
            GameplaySound::ProductionComplete,
            GameplaySound::Combat,
            GameplaySound::UnitDeath,
            GameplaySound::Ruin,
            GameplaySound::Popup,
            GameplaySound::GreatLibrary,
        ]
        .into_iter()
        .map(|sound| self.entry_for(sound))
        .collect()
    }
}

/// Parses one `KEY "VALUE.WAV"` line from `sounds.txt`.
fn parse_sound_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let mut quoted_parts = trimmed.split('"');
    let before_value = quoted_parts.next()?;
    let value = quoted_parts.next()?.to_owned();
    let _after_value = quoted_parts.next()?;
    let key = before_value.split_whitespace().next()?.to_owned();
    Some((key, value))
}

#[cfg(test)]
mod tests {
    use super::{GameplaySound, SoundManifest};

    #[test]
    fn ansi_sound_comments_and_utf8_mod_filenames_load_through_injected_readers() {
        let mut reads = Vec::new();
        let manifest = SoundManifest::load_with_reader(
            std::path::Path::new("read-only-installation"),
            |path| {
                reads.push(path.to_path_buf());
                Ok(b"# Settler\x92s original sounds\nSOUND_MOVE_SETTLER \"GUMX02.WAV\"\n".to_vec())
            },
        )
        .expect("valid original ANSI sound database");
        assert_eq!(
            manifest.entry_for(GameplaySound::UnitMove),
            "GUMX02.WAV",
            "ANSI comments do not prevent gameplay audio initialization"
        );
        assert_eq!(
            reads,
            vec![std::path::Path::new("read-only-installation").join(super::SOUND_DATABASE)],
            "one read-only original database access"
        );
        let modern = SoundManifest::load_with_reader(std::path::Path::new("unused"), |_path| {
            Ok("SOUND_MOVE_SETTLER \"移動.WAV\"\n".as_bytes().to_vec())
        })
        .expect("UTF-8 mod database");
        assert_eq!(
            modern.entry_for(GameplaySound::UnitMove),
            "移動.WAV",
            "UTF-8 remains intact"
        );
        let error = SoundManifest::load_with_reader(std::path::Path::new("unused"), |_path| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "mock read denied",
            ))
        })
        .expect_err("retain real I/O failures");
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::PermissionDenied,
            "preserve filesystem error kind"
        );
    }

    #[test]
    fn parses_sound_database_lines_and_uses_fallbacks() {
        let manifest = SoundManifest::parse(
            "# comment\nSOUND_MOVE_SETTLER \"GUMX02.WAV\"\nSOUND_ACKNOWLEDGE_SETTLER \"ACK.WAV\"\n",
        );

        assert_eq!(
            manifest.entry_for(GameplaySound::UnitMove),
            "GUMX02.WAV",
            "known sound keys should resolve from sounds.txt"
        );
        assert_eq!(
            manifest.entry_for(GameplaySound::UiClick),
            "CCLICK1.WAV",
            "missing abstract UI keys should resolve to safe UI fallback"
        );
    }
}
