//! Fileless sound identity/quiet-asset regressions; no mixer or filesystem writes.
use super::{GameplaySound, SoundManifest, SoundRequest, UnitSound, UnitSoundCatalog};

#[test]
fn gameplay_sound_catalog_keeps_each_unit_and_each_cue_exact_without_settler_fallback() {
    let units = UnitSoundCatalog::parse(
        "UNIT_SETTLER { SoundSelect1 SET1 SoundSelect2 SET2 SoundAcknowledge SETACK SoundWork QUIET } UNIT_WARRIOR { SoundSelect1 WAR1 SoundAttack WARATT } UNIT_ARCHER { SoundSelect1 ARC1 SoundMove ARCMOVE } UNIT_UNKNOWN { SoundWork MISSING }",
    );
    let manifest = SoundManifest::parse(
        "SET1 \"HOWHERE.WAV\"\nSET2 \"SET2.WAV\"\nSETACK \"ACK.WAV\"\nWAR1 \"WAR.WAV\"\nWARATT \"SWORD.WAV\"\nARC1 \"ARC.WAV\"\nARCMOVE \"WALK.WAV\"\nQUIET \"NULL.WAV\"\nSOUND_ID_ENDTURN \"GENDTURN.WAV\"\nSOUND_ID_SETTLE_CITY \"GTFX04.WAV\"\nSOUND_ID_BUTTONCLICK \"CCLICK1.WAV\"\n",
    );
    for (unit, cue, expected) in [
        ("UNIT_SETTLER", UnitSound::Select1, Some("HOWHERE.WAV")),
        ("UNIT_SETTLER", UnitSound::Select2, Some("SET2.WAV")),
        ("UNIT_SETTLER", UnitSound::Acknowledge, Some("ACK.WAV")),
        ("UNIT_WARRIOR", UnitSound::Select1, Some("WAR.WAV")),
        ("UNIT_WARRIOR", UnitSound::Attack, Some("SWORD.WAV")),
        ("UNIT_ARCHER", UnitSound::Move, Some("WALK.WAV")),
        ("UNIT_ARCHER", UnitSound::Death, None),
        ("UNIT_SETTLER", UnitSound::Work, None),
        ("UNKNOWN", UnitSound::Select1, None),
    ] {
        assert_eq!(
            units.entry(&manifest, &SoundRequest::Unit(unit.to_owned(), cue)),
            expected,
            "exact original {unit}/{cue:?}"
        );
    }
    assert_eq!(
        units.entry(&manifest, &SoundRequest::Game(GameplaySound::EndTurn)),
        Some("GENDTURN.WAV"),
        "not the UI click fallback"
    );
    assert_eq!(
        units.entry(&manifest, &SoundRequest::Game(GameplaySound::Settle)),
        Some("GTFX04.WAV"),
        "city event, not silent settler work"
    );
}

#[test]
fn gameplay_original_installed_unit_tables_resolve_distinct_settler_warrior_archer_assets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let units = UnitSoundCatalog::load(&root).expect("read-only released unit table");
    let manifest =
        SoundManifest::load_from_installation(&root).expect("read-only released sound table");
    let production = SoundRequest::Game(GameplaySound::ProductionStarted);
    assert_eq!(
        units.entry(&manifest, &production),
        Some("GUSV00-1A.WAV"),
        "original production-started voice asset"
    );
    assert!(
        production.voice(),
        "production uses original voice volume, not SFX"
    );
    let completed=SoundRequest::Game(GameplaySound::ProductionComplete);
    assert_eq!(units.entry(&manifest,&completed),Some("GUSV00A.WAV"),"original Building Complete recording");
    assert!(completed.voice(),"BuildQueue::BuildFront uses original voice volume too");
    assert!(manifest.required_entries().iter().any(|entry|entry=="GUSV00A.WAV"),"startup loading must include the actual completion WAV");
    assert!(
        !SoundRequest::Game(GameplaySound::UiClick).voice(),
        "UI clicks retain effects volume"
    );
    for (id, cue, expected) in [
        ("UNIT_SETTLER", UnitSound::Select2, "GUV282.WAV"),
        ("UNIT_WARRIOR", UnitSound::Select1, "GUV241.WAV"),
        ("UNIT_ARCHER", UnitSound::Select1, "GUV195.WAV"),
        ("UNIT_WARRIOR", UnitSound::Move, "WGOOSTEP1.WAV"),
        ("UNIT_ARCHER", UnitSound::Attack, "AARROWS1.WAV"),
    ] {
        assert_eq!(
            units.entry(&manifest, &SoundRequest::Unit(id.to_owned(), cue)),
            Some(expected),
            "released {id}/{cue:?}"
        );
    }
}

/// Installed carriers declare `CargoData.Load/Unload`, not the unused old scalar
/// `SoundLoad/Unload` slots. Request identity alone did not prove actual playback.
#[test]
fn original_cargo_sound_assignments_resolve_all_eleven_carriers_to_declared_wav_files() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let units = UnitSoundCatalog::load(&root).expect("read-only installed units");
    let manifest = SoundManifest::load_from_installation(&root).expect("read-only sounds");
    for (id, load, unload) in [
        ("UNIT_AIRCRAFT_CARRIER", "GUXX36.WAV", "GUXX36.WAV"),
        ("UNIT_BOMBER", "GSERVO1A.WAV", "GSERVO1B.WAV"),
        ("UNIT_CARGO_HELICOPTER", "GUXX07A.WAV", "GUXX07A.WAV"),
        ("UNIT_CARRACK", "GUXX07A.WAV", "GUXX07A.WAV"),
        ("UNIT_CATAMARAN", "GUXX07A.WAV", "GUXX07A.WAV"),
        ("UNIT_CRAWLER", "GSERVO1A.WAV", "GSERVO1B.WAV"),
        ("UNIT_LONGSHIP", "GUXX07A.WAV", "GUXX07A.WAV"),
        ("UNIT_NUCLEAR_SUBMARINE", "GSERVO1A.WAV", "GSERVO1B.WAV"),
        ("UNIT_SPACE_PLANE", "GSERVO1A.WAV", "GSERVO1B.WAV"),
        ("UNIT_STEALTH_BOMBER", "GSERVO1A.WAV", "GSERVO1B.WAV"),
        ("UNIT_TROOP_SHIP", "GUXX07A.WAV", "GUXX07A.WAV"),
    ] {
        for (cue, file) in [(UnitSound::Load, load), (UnitSound::Unload, unload)] {
            let request = SoundRequest::Unit(id.to_owned(), cue);
            assert_eq!(
                units.entry(&manifest, &request),
                Some(file),
                "literal installed {id}/{cue:?} must not be silently dropped"
            );
            assert!(
                !request.voice(),
                "carrier transfer respects SFX, not voice volume"
            );
        }
    }
}
/// Original explicit scalar override wins; unrelated/nested/doubled/quiet symbols
/// never manufacture a usable cue or override a real unit selection voice.
#[test]
fn cargo_sound_binding_is_scope_exact_and_preserves_explicit_and_intentional_silence() {
    let units = UnitSoundCatalog::parse(
        r#"A { SoundLoad OLD CargoData { MaxCargo 1 Load NEW Unload QUIET } SoundSelect1 ROOT Other { SoundSelect1 WRONG } } B { Description "CargoData" Other { Load WRONG } CargoData { MaxCargo 2 Load NEW Unload MISSING } } C { Other { Load NEW Unload NEW } } D { CargoData { Load NEW Load WRONG } } E { CargoData { Load NEW } CargoData { Load WRONG } } F { CargoData { Description "{" Load NEW Unload PLACEHOLDER } } G { SoundLoad QUIET CargoData { Load NEW } } H { CargoData { Other { Load WRONG } Load NEW } }"#,
    );
    let manifest = SoundManifest::parse(
        "OLD \"OLD.WAV\"\nNEW \"NEW.WAV\"\nQUIET \"NULL.WAV\"\nPLACEHOLDER \"ANONE1.WAV\"\nROOT \"ROOT.WAV\"\nWRONG \"WRONG.WAV\"\n",
    );
    for (id, cue, expected) in [
        ("A", UnitSound::Load, Some("OLD.WAV")),
        ("A", UnitSound::Unload, None),
        ("A", UnitSound::Select1, Some("ROOT.WAV")),
        ("B", UnitSound::Load, Some("NEW.WAV")),
        ("B", UnitSound::Unload, None),
        ("C", UnitSound::Load, None),
        ("D", UnitSound::Load, None),
        ("E", UnitSound::Load, None),
        ("F", UnitSound::Load, Some("NEW.WAV")),
        ("F", UnitSound::Unload, None),
        ("G", UnitSound::Load, None),
        ("H", UnitSound::Load, Some("NEW.WAV")),
    ] {
        assert_eq!(
            units.entry(&manifest, &SoundRequest::Unit(id.to_owned(), cue)),
            expected,
            "source exact scope/quiet/ambiguity {id}/{cue:?}"
        );
    }
}
#[test]
fn gameplay_selection_probability_and_both_voices_match_released_selecteditem() {
    assert_eq!(
        super::selection("UNIT_SETTLER", true, 0_u32),
        Some(SoundRequest::Unit(
            "UNIT_SETTLER".to_owned(),
            UnitSound::Select2
        )),
        "one third selection gate, even choice"
    );
    assert_eq!(
        super::selection("UNIT_WARRIOR", true, 3_u32),
        Some(SoundRequest::Unit(
            "UNIT_WARRIOR".to_owned(),
            UnitSound::Select1
        )),
        "odd choice"
    );
    assert_eq!(
        super::selection("UNIT_ARCHER", false, 0_u32),
        Some(SoundRequest::Unit(
            "UNIT_ARCHER".to_owned(),
            UnitSound::CantMove
        )),
        "exhausted unit voice"
    );
    assert_eq!(
        super::selection("UNIT_ARCHER", true, 1_u32),
        None,
        "do not chatter every click"
    );
}
