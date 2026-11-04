//! Fileless sound identity/quiet-asset regressions; no mixer or filesystem writes.
use super::{GameplaySound, SoundManifest, SoundRequest, UnitSound, UnitSoundCatalog};

#[test]
fn gameplay_sound_catalog_keeps_each_unit_and_each_cue_exact_without_settler_fallback() {
    let units = UnitSoundCatalog::parse("UNIT_SETTLER { SoundSelect1 SET1 SoundSelect2 SET2 SoundAcknowledge SETACK SoundWork QUIET } UNIT_WARRIOR { SoundSelect1 WAR1 SoundAttack WARATT } UNIT_ARCHER { SoundSelect1 ARC1 SoundMove ARCMOVE } UNIT_UNKNOWN { SoundWork MISSING }");
    let manifest = SoundManifest::parse("SET1 \"HOWHERE.WAV\"\nSET2 \"SET2.WAV\"\nSETACK \"ACK.WAV\"\nWAR1 \"WAR.WAV\"\nWARATT \"SWORD.WAV\"\nARC1 \"ARC.WAV\"\nARCMOVE \"WALK.WAV\"\nQUIET \"NULL.WAV\"\nSOUND_ID_ENDTURN \"GENDTURN.WAV\"\nSOUND_ID_SETTLE_CITY \"GTFX04.WAV\"\nSOUND_ID_BUTTONCLICK \"CCLICK1.WAV\"\n");
    for (unit, cue, expected) in [("UNIT_SETTLER", UnitSound::Select1, Some("HOWHERE.WAV")), ("UNIT_SETTLER", UnitSound::Select2, Some("SET2.WAV")), ("UNIT_SETTLER", UnitSound::Acknowledge, Some("ACK.WAV")), ("UNIT_WARRIOR", UnitSound::Select1, Some("WAR.WAV")), ("UNIT_WARRIOR", UnitSound::Attack, Some("SWORD.WAV")), ("UNIT_ARCHER", UnitSound::Move, Some("WALK.WAV")), ("UNIT_ARCHER", UnitSound::Death, None), ("UNIT_SETTLER", UnitSound::Work, None), ("UNKNOWN", UnitSound::Select1, None)] {
        assert_eq!(units.entry(&manifest, &SoundRequest::Unit(unit.to_owned(), cue)), expected, "exact original {unit}/{cue:?}");
    }
    assert_eq!(units.entry(&manifest, &SoundRequest::Game(GameplaySound::EndTurn)), Some("GENDTURN.WAV"), "not the UI click fallback");
    assert_eq!(units.entry(&manifest, &SoundRequest::Game(GameplaySound::Settle)), Some("GTFX04.WAV"), "city event, not silent settler work");
}

#[test]
fn gameplay_original_installed_unit_tables_resolve_distinct_settler_warrior_archer_assets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let units = UnitSoundCatalog::load(&root).expect("read-only released unit table");
    let manifest = SoundManifest::load_from_installation(&root).expect("read-only released sound table");
    let production = SoundRequest::Game(GameplaySound::ProductionStarted);
    assert_eq!(units.entry(&manifest, &production), Some("GUSV00-1A.WAV"), "original production-started voice asset");
    assert!(production.voice(), "production uses original voice volume, not SFX");
    assert!(!SoundRequest::Game(GameplaySound::UiClick).voice(), "UI clicks retain effects volume");
    for (id, cue, expected) in [("UNIT_SETTLER", UnitSound::Select2, "GUV282.WAV"), ("UNIT_WARRIOR", UnitSound::Select1, "GUV241.WAV"), ("UNIT_ARCHER", UnitSound::Select1, "GUV195.WAV"), ("UNIT_WARRIOR", UnitSound::Move, "WGOOSTEP1.WAV"), ("UNIT_ARCHER", UnitSound::Attack, "AARROWS1.WAV")] {
        assert_eq!(units.entry(&manifest, &SoundRequest::Unit(id.to_owned(), cue)), Some(expected), "released {id}/{cue:?}");
    }
}

#[test]
fn gameplay_selection_probability_and_both_voices_match_released_selecteditem() {
    assert_eq!(super::selection("UNIT_SETTLER", true, 0_u32), Some(SoundRequest::Unit("UNIT_SETTLER".to_owned(), UnitSound::Select2)), "one third selection gate, even choice");
    assert_eq!(super::selection("UNIT_WARRIOR", true, 3_u32), Some(SoundRequest::Unit("UNIT_WARRIOR".to_owned(), UnitSound::Select1)), "odd choice");
    assert_eq!(super::selection("UNIT_ARCHER", false, 0_u32), Some(SoundRequest::Unit("UNIT_ARCHER".to_owned(), UnitSound::CantMove)), "exhausted unit voice");
    assert_eq!(super::selection("UNIT_ARCHER", true, 1_u32), None, "do not chatter every click");
}
