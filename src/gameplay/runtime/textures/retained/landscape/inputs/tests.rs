//! Pure exact visual-input ownership and cache-hit decisions; no files/services.
use super::Inputs;
use crate::gameplay::{
    model::{GameState, MapPoint},
    server::ServerProjection,
};
use alloc::collections::BTreeSet;
use serde_json::json;

/// Explicit own observation/domain, independent of any running game or rule engine.
fn state() -> GameState {
    let viewer:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","color_index":0_u8}],"contract":{"version":2_u32,"features":{"observed_river_geometry":true}},"world":{"width":16_i64,"height":12_i64,"wrap_x":true,"wrap_y":true},"rules":{"terrain_improvements":[{"id":"TILEIMP_FARMS","build_turns":3_u32}],"units":[{"id":"UNIT_WARRIOR"}]},"tiles":[{"id":"a","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS","owner_id":"human"},{"id":"b","x":4_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS","influence_city_id":"c"}],"cities":[{"id":"c","tile_id":"a","name":"Rome","queue":[]}]})).expect("explicit viewer fixture");
    GameState::from_server_projection(&viewer, 1_u8, 42_u64)
}
/// Model fog/art/grid/borders retain exact damage while other source layers stay independent.
#[test]
fn model_ground_fields_and_only_actual_ground_flags_control_damage() {
    let original=state();let inputs=Inputs::capture(&original);let point=MapPoint::new(3_u16,3_u16);let index=3_usize.saturating_mul(usize::from(original.width)).saturating_add(3_usize);
    for case in 0_u8..13_u8 {
        let mut next=original.clone();
        match case {
            0_u8=>next.filters.fog_of_war= !next.filters.fog_of_war,
            1_u8=>next.filters.grid= !next.filters.grid,
            2_u8=>next.filters.political_borders= !next.filters.political_borders,
            3_u8=>next.filters.city_influence= !next.filters.city_influence,
            4_u8=>next.filters.radar= !next.filters.radar,
            5_u8=>next.filters.city_names= !next.filters.city_names,
            6_u8=>next.filters.trade_routes= !next.filters.trade_routes,
            7_u8=>next.tiles[index].terrain=crate::gameplay::model::TerrainKind::Desert,
            8_u8=>next.tiles[index].art_base_type=if next.tiles[index].art_base_type==Some(0_u8) {Some(1_u8)}else{Some(0_u8)},
            9_u8=>next.tiles[index].river= !next.tiles[index].river,
            10_u8=>next.tiles[index].feature=Some(crate::gameplay::model::TileFeature::Ruin),
            11_u8=>next.tiles[index].fog=crate::gameplay::model::FogState::Explored,
            _=>next.tiles[index].good_id=Some("separately-painted-deposit".to_owned()),
        }
        let warm=(4_u8..=6_u8).contains(&case)||case==12_u8;
        assert_eq!(inputs.matches(&next),warm,"actual ground dependency case{case}");
        let expected=if case<4_u8 {None}else if warm {Some(BTreeSet::new())}else {Some(BTreeSet::from([point]))};
        assert_eq!(inputs.changed(&next),expected,"exact global/local/no-damage case{case}");
    }
}

/// River geometry admission reads the current envelope revision even when rows are shared.
#[test]
fn same_immutable_rows_cannot_hide_a_changed_river_geometry_revision_admission() {
    let mut original=state();let viewer=original.viewer.as_mut().expect("viewer");viewer.tiles[0_usize].river=Some(true);viewer.tiles[0_usize].facts["river_geometry"]=json!({"version":"ctp2-river-edges-v1","observed_revision":8_i64,"edges":5_u8,"beach":true});
    let inputs=Inputs::capture(&original);let mut next=original.clone();next.viewer.as_mut().expect("viewer").revision=8_i64;
    assert!(!inputs.matches(&next),"immutable row identity alone cannot conceal future-to-current river geometry admission");
    assert_eq!(inputs.changed(&next),Some(BTreeSet::from([MapPoint::new(3_u16,3_u16)])),"exact newly admitted geometry damages its existing observed source cell");
}

/// Full DTO churn in actor/queue/rule/report data cannot replace a warm visual key.
#[test]
fn nonvisual_changes_are_warm_without_retaining_their_payloads() {
    let original = state();
    let inputs = Inputs::capture(&original);
    let mut next = original.clone();
    next.gold = 41_i32;
    next.public_works = 23_i32;
    next.turn = 2_u32;
    let viewer = next.viewer.as_mut().expect("fixture viewer");
    viewer.revision = 8_i64;
    viewer.turn = 2_u32;
    viewer.interface.rules.as_mut().expect("fixture rules")["units"] =
        json!([{"id":"different nonvisual rule"}]);
    viewer.interface.legal_actions.push(
        serde_json::from_value(json!({"route":"move","payload":{"large_unused_command":"unused"}}))
            .expect("synthetic legal action"),
    );
    viewer.cities[0_usize].facts["name"] = json!("new caption");
    viewer.cities[0_usize].facts["queue"] = json!([{"id":"UNIT_WARRIOR"}]);
    assert!(
        inputs.matches(&next),
        "warm comparison ignores exactly the nonvisual fields"
    );
    assert_eq!(
        inputs.changed(&next),
        Some(BTreeSet::new()),
        "no damage from gameplay/actor/UI payloads"
    );
    assert!(
        inputs.matches(&original),
        "later DTO mutation cannot alter owned original inputs"
    );
}
/// A cache-hit decision must reject every source field that can alter ground;
/// deriving damage correctly is insufficient if matches incorrectly skips it.
#[test]
fn warm_match_checks_every_local_observation_channel_even_at_the_same_revision() {
    let original = state();
    let inputs = Inputs::capture(&original);
    for field in [
        "id",
        "x",
        "terrain",
        "owner_id",
        "influence_city_id",
        "river",
        "stale",
        "overlays",
    ] {
        let mut next = original.clone();
        let tile = &mut next.viewer.as_mut().expect("viewer").tiles[1_usize];
        match field {
            "id" => tile.id = "new-source".to_owned(),
            "x" => tile.x = 5_u16,
            "terrain" => tile.terrain = "TERRAIN_DESERT".to_owned(),
            "owner_id" => tile.owner_id = Some("other".to_owned()),
            "influence_city_id" => tile.influence_city_id = Some("other-city".to_owned()),
            "river" => tile.river = Some(true),
            "stale" => tile.stale = true,
            "overlays" => {
                tile.facts["overlays"] =
                    json!([{"improvement_id":"TILEIMP_FARMS","remaining":1_u32}]);
            }
            _ => {}
        }
        assert!(
            !inputs.matches(&next),
            "same-revision local visual input {field} is not warm"
        );
        let changed = inputs
            .changed(&next)
            .expect("independent neighbor remains local damage");
        assert!(
            changed.contains(&MapPoint::new(4_u16, 3_u16)),
            "original cell is damaged for {field}"
        );
    }
}
/// Explicit missing/null policy and city visibility remain conservative, not
/// collapsed merely because nonvisual rules/actions are no longer retained.
#[test]
fn global_policy_availability_and_last_coordinate_precedence_are_preserved() {
    let original = state();
    let inputs = Inputs::capture(&original);
    for change in 0_u8..4_u8 {
        let mut next = original.clone();
        let viewer = next.viewer.as_mut().expect("viewer");
        match change {
            0_u8 => viewer.interface.rules = None,
            1_u8 => {
                viewer.interface.rules.as_mut().expect("rules")["terrain_improvements"] = json!([]);
            }
            2_u8 => viewer.tiles[0_usize].stale = true,
            _ => viewer.interface.contract = None,
        }
        assert!(
            !inputs.matches(&next),
            "global source change {change} is not warm"
        );
        assert_eq!(
            inputs.changed(&next),
            None,
            "global visual context invalidates conservatively"
        );
    }
    let mut duplicate = original;
    let viewer = duplicate.viewer.as_mut().expect("viewer");
    let mut earlier = viewer.tiles[1_usize].clone();
    earlier.owner_id = Some("nonwinning-source".to_owned());
    viewer.tiles.insert(1_usize, earlier);
    assert!(
        !inputs.matches(&duplicate),
        "changed row order must update retained ownership"
    );
    assert_eq!(
        inputs.changed(&duplicate),
        Some(BTreeSet::new()),
        "nonwinning earlier duplicate never dirties pixels"
    );
    let captured = Inputs::capture(&duplicate);
    duplicate
        .viewer
        .as_mut()
        .expect("viewer")
        .tiles
        .swap(1_usize, 2_usize);
    assert!(
        !captured.matches(&duplicate),
        "reordered LAST source is not a warm alias"
    );
    assert_eq!(
        captured.changed(&duplicate),
        Some(BTreeSet::from([MapPoint::new(4_u16, 3_u16)])),
        "LAST-coordinate ownership exactly matches original observations"
    );
}
