//! Pure setup contracts: no file effects, network or local gameplay simulation.
use super::{GameSetup, MapSettings};

#[test]
fn new_game_rules_preserve_all_sliders_directions_and_switches() {
    let setup = GameSetup {
        difficulty: "very-hard".to_owned(),
        barbarian_risk: "raging-hordes".to_owned(),
        bloodlust: true,
        pollution: false,
        map: MapSettings {
            wet_dry: 0,
            warm_cold: 10,
            ocean_land: 1,
            island_continent: 9,
            homogeneous_diverse: 2,
            trade_goods: 8,
        },
        ..GameSetup::default()
    };
    assert!(
        setup.validate().is_ok(),
        "supported current server contract"
    );
    assert_eq!(
        setup.rules(),
        vec![
            "difficulty:very-hard",
            "barbarian-risk:raging-hordes",
            "bloodlust:on",
            "pollution:off",
            "map-wet-dry:0",
            "map-warm-cold:10",
            "map-ocean-land:1",
            "map-island-continent:9",
            "map-homogeneous-diverse:2",
            "map-trade-goods:8"
        ],
        "do not convert directions, quantize climate or leak labels"
    );
    for bloodlust in [true, false] {
        for pollution in [true, false] {
            let switches = GameSetup {
                bloodlust,
                pollution,
                ..GameSetup::default()
            };
            let rules = switches.rules();
            assert!(
                rules.contains(&format!(
                    "bloodlust:{}",
                    if bloodlust { "on" } else { "off" }
                )),
                "independent Bloodlust"
            );
            assert!(
                rules.contains(&format!(
                    "pollution:{}",
                    if pollution { "on" } else { "off" }
                )),
                "independent pollution"
            );
        }
    }
    for value in 0_i32..=10_i32 {
        let boundary = GameSetup {
            map: MapSettings {
                wet_dry: value,
                warm_cold: value,
                ocean_land: value,
                island_continent: value,
                homogeneous_diverse: value,
                trade_goods: value,
            },
            ..GameSetup::default()
        };
        assert!(
            boundary.validate().is_ok(),
            "every original slider coordinate remains valid"
        );
    }
}

#[test]
fn new_game_invalid_setup_is_rejected_before_any_server_operation() {
    let mut invalid = Vec::new();
    for count in [0_u8, 9_u8, u8::MAX] {
        invalid.push(GameSetup {
            empire_count: count,
            ..GameSetup::default()
        });
    }
    for name in ["line\nbreak".to_owned(), "x".repeat(129_usize)] {
        invalid.push(GameSetup {
            leader_name: name,
            ..GameSetup::default()
        });
    }
    invalid.push(GameSetup {
        country: "Native Americans".to_owned(),
        ..GameSetup::default()
    });
    invalid.push(GameSetup {
        country: "BARBARIAN".to_owned(),
        ..GameSetup::default()
    });
    invalid.push(GameSetup {
        difficulty: "Very Hard".to_owned(),
        ..GameSetup::default()
    });
    invalid.push(GameSetup {
        barbarian_risk: "Raiders".to_owned(),
        ..GameSetup::default()
    });
    invalid.push(GameSetup {
        map_size: "Gigantic".to_owned(),
        ..GameSetup::default()
    });
    invalid.push(GameSetup {
        map_shape: "Doughnut World".to_owned(),
        ..GameSetup::default()
    });
    for index in 0_usize..6_usize {
        for value in [-1_i32, 11_i32] {
            let mut setup = GameSetup::default();
            let targets = [
                &mut setup.map.wet_dry,
                &mut setup.map.warm_cold,
                &mut setup.map.ocean_land,
                &mut setup.map.island_continent,
                &mut setup.map.homogeneous_diverse,
                &mut setup.map.trade_goods,
            ];
            *targets.into_iter().nth(index).expect("six sliders") = value;
            invalid.push(setup);
        }
    }
    for setup in invalid {
        assert!(
            setup.validate().is_err(),
            "invalid input cannot silently become a default: {setup:?}"
        );
    }
    for count in 1_u8..=8_u8 {
        assert!(
            GameSetup {
                empire_count: count,
                ..GameSetup::default()
            }
            .validate()
            .is_ok(),
            "exact supported participant count"
        );
    }
    assert!(
        GameSetup {
            leader_name: String::new(),
            ..GameSetup::default()
        }
        .validate()
        .is_ok(),
        "empty explicitly delegates to the server civilization default"
    );
    assert!(
        GameSetup {
            leader_name: "雪".repeat(128_usize),
            ..GameSetup::default()
        }
        .validate()
        .is_ok(),
        "server limit is Unicode characters, not bytes"
    );
}
