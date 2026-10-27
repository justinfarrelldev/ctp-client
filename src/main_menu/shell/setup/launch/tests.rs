//! Every source picker maps to current server IDs; installed assets are read-only.
use super::{CustomMapField, GameSetup, GameSetupField, GameSetupState, MapSettings, NATION_IDS};
use crate::main_menu::shell::picker_data::{NATION_LEADER_NAMES, NATION_VALUES};
use alloc::collections::BTreeSet;
use std::{fs, path::Path};

#[test]
fn new_game_default_and_all_civilizations_retain_canonical_ids_and_leaders() {
    assert_eq!(
        GameSetupState::default()
            .launch_options()
            .expect("default launch"),
        GameSetup::default(),
        "constructor and visible defaults agree"
    );
    let original = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("ctp2/ctp2_data/default/gamedata/civilisation.txt"),
    )
    .expect("read-only original IDs");
    let ids = original
        .lines()
        .filter_map(|line| line.split('#').next())
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && line
                    .bytes()
                    .all(|value| value.is_ascii_uppercase() || value == b'_')
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        NATION_IDS.len(),
        NATION_VALUES.len(),
        "no missing identity slots"
    );
    for (index, id) in NATION_IDS.iter().enumerate() {
        let mut state = GameSetupState::default();
        assert!(
            state.select(GameSetupField::Nation, index),
            "source choice exists"
        );
        let captured = state
            .launch_options()
            .expect("every visible nation is launchable");
        assert_eq!(&captured.country, id, "never send plural display label");
        assert!(ids.contains(id), "original server-resolvable ID {id}");
        assert_ne!(*id, "BARBARIAN", "barbarians are not competitive slots");
        assert_eq!(
            captured.leader_name, NATION_LEADER_NAMES[index],
            "selected nation supplies its default leader"
        );
    }
    assert_eq!(
        NATION_IDS.len(),
        41_usize,
        "all original non-barbarian civilizations"
    );
}

#[test]
fn new_game_every_difficulty_risk_size_shape_and_count_maps_without_fallback() {
    let choices = [
        (
            GameSetupField::Difficulty,
            vec![
                "beginner",
                "easy",
                "medium",
                "hard",
                "very-hard",
                "impossible",
            ],
        ),
        (
            GameSetupField::BarbarianRisk,
            vec![
                "villages-only",
                "boring-hordes",
                "decent-hordes",
                "raging-hordes",
            ],
        ),
        (
            GameSetupField::MapSize,
            vec!["small", "medium", "large", "huge"],
        ),
        (GameSetupField::WorldShape, vec!["earth", "donut", "flat"]),
        (GameSetupField::Players, vec!["3", "4", "5", "6", "7", "8"]),
    ];
    for (field, expected) in choices {
        for (index, wire) in expected.iter().enumerate() {
            let mut state = GameSetupState::default();
            assert!(state.select(field, index), "source option");
            let setup = state.launch_options().expect("canonical setup");
            let actual = match field {
                GameSetupField::Difficulty => setup.difficulty,
                GameSetupField::BarbarianRisk => setup.barbarian_risk,
                GameSetupField::MapSize => setup.map_size,
                GameSetupField::WorldShape => setup.map_shape,
                GameSetupField::Players => setup.empire_count.to_string(),
                GameSetupField::Nation | GameSetupField::Rules => String::new(),
            };
            assert_eq!(&actual, wire, "exact source-to-server mapping");
        }
    }
}

#[test]
fn new_game_snapshot_preserves_switches_sliders_and_name_without_rebasing() {
    let mut state = GameSetupState::default();
    assert!(
        state.select(GameSetupField::Nation, 5_usize),
        "Native American"
    );
    state.leader_name = "Élan 雪".to_owned();
    assert!(
        state.toggle_rule(0_usize) && state.toggle_rule(1_usize),
        "independent switches"
    );
    for (field, value) in [
        (CustomMapField::WetDry, 0_i32),
        (CustomMapField::WarmCold, 10_i32),
        (CustomMapField::OceanLand, 1_i32),
        (CustomMapField::IslandContinent, 9_i32),
        (CustomMapField::HomoDiverse, 2_i32),
        (CustomMapField::GoodCount, 8_i32),
    ] {
        assert!(state.set_custom_map_value(field, value), "source slider");
    }
    let captured = state.launch_options().expect("snapshot");
    assert_eq!(
        captured.country, "NATIVE_AMERICAN",
        "no plural alias guessing"
    );
    assert_eq!(
        captured.leader_name, "Élan 雪",
        "no account-name substitution"
    );
    assert!(
        captured.bloodlust && !captured.pollution,
        "independent positive/inverse rules"
    );
    assert_eq!(
        captured.map,
        MapSettings {
            wet_dry: 0,
            warm_cold: 10,
            ocean_land: 1,
            island_continent: 9,
            homogeneous_diverse: 2,
            trade_goods: 8
        },
        "all slider directions retained"
    );
    assert!(state.select(GameSetupField::Nation, 0_usize), "later edit");
    assert_ne!(
        state.launch_options().expect("new snapshot"),
        captured,
        "edits affect only the next explicit launch"
    );
    assert_eq!(
        captured.country, "NATIVE_AMERICAN",
        "retry payload is immutable"
    );
    state.nation = "unknown label".to_owned();
    assert!(
        state.launch_options().is_err(),
        "unknown may not become first country"
    );
    state = GameSetupState::default();
    state.players = "not a number".to_owned();
    assert!(
        state.launch_options().is_err(),
        "invalid counts never default"
    );
}
