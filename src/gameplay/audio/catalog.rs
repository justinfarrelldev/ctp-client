//! Exact installed unit sound assignments, independent of art/capability inference.
use super::{GameplaySound, SoundManifest};
use alloc::collections::BTreeMap;
use std::path::Path;

/// Original unit-record cue; voice and animation effects are deliberately separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnitSound {
    /// First selection voice.
    Select1,
    /// Alternate selection voice (settler placement suggestion).
    Select2,
    /// Accepted movement-order voice.
    Acknowledge,
    /// Exhausted/unmovable selection voice.
    CantMove,
    /// Movement animation effect.
    Move,
    /// Attack animation effect.
    Attack,
    /// Work animation effect.
    Work,
    /// Victory effect.
    Victory,
    /// Death effect.
    Death,
    /// Loading effect.
    Load,
    /// Unloading effect.
    Unload,
}
impl UnitSound {
    /// Original cue fields; Load/Unload also have installed nested `CargoData` bindings.
    const FIELDS: [(Self, &'static str); 11] = [(Self::Select1,"SoundSelect1"),(Self::Select2,"SoundSelect2"),(Self::Acknowledge,"SoundAcknowledge"),(Self::CantMove,"SoundCantMove"),(Self::Move,"SoundMove"),(Self::Attack,"SoundAttack"),(Self::Work,"SoundWork"),(Self::Victory,"SoundVictory"),(Self::Death,"SoundDeath"),(Self::Load,"SoundLoad"),(Self::Unload,"SoundUnload")];
    /// Original `SoundManager` voice/SFX mixer distinction.
    #[must_use]
    pub const fn voice(self) -> bool { matches!(self, Self::Select1 | Self::Select2 | Self::Acknowledge | Self::CantMove) }
}
/// Local presentation event; never serialized as a gameplay command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundRequest {
    /// Original game/UI sound identifier.
    Game(GameplaySound),
    /// Exact received unit type and original `UnitRecord` cue.
    Unit(String, UnitSound),
    /// Original AUI slider movement.
    SliderUp,
    /// Original AUI slider release.
    SliderDown,
}
impl SoundRequest {
    /* Released gs/gameobj/bldque.cpp::BuildFront/InsertTail/InsertBefore
     * call AddSound(SOUNDTYPE_VOICE) for BUILDING_COMPLETE/BUILDING_STARTED.
     * Preserve that original sound-options voice slider, not the effects slider.
     */
    /// Selects the voice-volume channel independently of the effects slider.
    #[must_use]
    pub const fn voice(&self) -> bool { match *self { Self::Unit(_, cue) => cue.voice(), Self::Game(GameplaySound::ProductionStarted | GameplaySound::ProductionComplete) => true, Self::Game(_) | Self::SliderUp | Self::SliderDown => false } }
}
/// Cached symbolic assignments from the installed Units.txt, not hardcoded unit families.
#[derive(Debug, Default)]
pub struct UnitSoundCatalog {
    /// All declared cues keyed by the exact original unit ID.
    units: BTreeMap<String, BTreeMap<UnitSound, String>>,
}
impl UnitSoundCatalog {
    /* Released gs/gameobj/Unit.cpp::{GetSelect1SoundID,GetSelect2SoundID,
     * GetMoveSoundID,GetAcknowledgeSoundID,GetCantMoveSoundID,GetAttackSoundID,
     * GetWorkSoundID,GetVictorySoundID,GetDeathSoundID,GetLoadSoundID,
     * GetUnloadSoundID} delegates to UnitRecord. Installed default/gamedata/
     * Units.txt Sound* fields and sounds.txt provide actual asset names.
     * There is no shared settler fallback; NULL.WAV is intentional silence.
     */
    /* Released ctp2_source/ctp2_code/gs/gameobj/Unit.cpp::{GetLoadSoundID,
     * GetUnloadSoundID} reads top-level GetSoundLoad/UnloadIndex, but installed
     * default/gamedata/Units.txt's eleven carriers declare CargoData.Load/Unload.
     * gs/newdb/{unit.cdb,UnitRecord.cpp}::CargoData::Parse/ResolveDBReferences
     * retain those nested records while missing old scalar indices become-1.
     * Intentional original bug fix: preserve an explicit old scalar (even NULL),
     * otherwise use the exact installed CargoData key. No guessed family cue,
     * nested sibling alias, silent-asset fallback, callback I/O or volume change.
     */
    /// Parses scoped original fields, including the installed cargo sound records.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let units = crate::gameplay::assets::database::scoped_records(text).into_iter().map(|(id, fields)| {
            let cues = UnitSound::FIELDS.into_iter().filter_map(|(cue, field)| cue_field(&fields,cue,field).map(|key| (cue, key.to_owned()))).collect();
            (id, cues)
        }).collect();
        Self { units }
    }
    /// Reads the original unit sound table without copying or modifying assets.
    ///
    /// # Errors
    /// Returns the original read error for a missing/unreadable installation.
    pub fn load(root: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(root.join("ctp2_data/default/gamedata/Units.txt"))?;
        Ok(Self::parse(&crate::gameplay::assets::text::decode(&bytes)))
    }
    /// Resolves only declared usable sounds; unknown and intentional silence stay quiet.
    #[must_use]
    #[expect(clippy::pattern_type_mismatch, reason = "Borrow exact opaque unit identities without cloning them for manifest lookup")]
    pub fn entry<'manifest>(&self, manifest: &'manifest SoundManifest, request: &SoundRequest) -> Option<&'manifest str> {
        let key = match request {
            SoundRequest::Game(sound) => sound.database_key(),
            SoundRequest::Unit(id, cue) => self.units.get(id)?.get(cue)?.as_str(),
            SoundRequest::SliderUp => return Some("CSLIDEUP.WAV"),
            SoundRequest::SliderDown => return Some("CSLIDEDN.WAV"),
        };
        manifest.entries.get(key).map(String::as_str).filter(|entry| !entry.eq_ignore_ascii_case("NULL.WAV") && !entry.eq_ignore_ascii_case("ANONE1.WAV"))
    }
}
/// Exact declared root overrides even silence; only absent scalar uses `CargoData`.
fn cue_field<'fields>(fields:&'fields crate::gameplay::assets::database::RecordFields,cue:UnitSound,field:&str)->Option<&'fields str> {
    if fields.declares(field) {return fields.field(field);}
    match cue {
        UnitSound::Load=>fields.child_field("CargoData","Load"),
        UnitSound::Unload=>fields.child_field("CargoData","Unload"),
        UnitSound::Select1|UnitSound::Select2|UnitSound::Acknowledge|UnitSound::CantMove|UnitSound::Move|UnitSound::Attack|UnitSound::Work|UnitSound::Victory|UnitSound::Death=>None,
    }
}
/* Released ui/aui_ctp2/SelItem.cpp::PlaySelectedSound gates one in three,
 * chooses Select1/Select2 equally, and substitutes CantMove for exhausted units.
 * Original controlpanel.ldl UnitButton/UnitControlPanel::SetUnit and map
 * SelectedItem paths select the same unit; this pure sampler is shared by both.
 * Entropy is presentation-only and never advances authoritative simulation RNG.
 */
/// Samples the original selection voice policy using injected presentation entropy.
#[must_use]
pub fn selection(id: &str, can_move: bool, sample: u32) -> Option<SoundRequest> {
    (sample % 3_u32 == 0_u32).then(|| SoundRequest::Unit(id.to_owned(), if !can_move { UnitSound::CantMove } else if sample % 2_u32 == 0_u32 { UnitSound::Select2 } else { UnitSound::Select1 }))
}
