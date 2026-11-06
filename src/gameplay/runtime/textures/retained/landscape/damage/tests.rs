//! Canonical damage fingerprints match only source ground inputs; no I/O/services.
use super::{BTreeSet, changed, dependencies};
use crate::gameplay::{model::{GameState, MapPoint}, server::ServerProjection};
use serde_json::json;

/// An explicit current city/influence source and independent observed neighbor.
fn fixture() -> GameState {
    let viewer: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,
        "contract":{"version":2_u32,"features":{"observed_river_geometry":true}},
        "world":{"width":16_i32,"height":12_i32,"wrap_x":true,"wrap_y":true},
        "tiles":[{"id":"city-tile","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS","owner_id":"human"},{"id":"neighbor","x":4_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS","owner_id":"human","influence_city_id":"city"}],
        "cities":[{"id":"city","owner_id":"human","tile_id":"city-tile","name":"Rome","population":3_u32,"queue":[]}]
    })).expect("explicit visual source");
    GameState::from_server_projection(&viewer, 1_u8, 42_u64)
}

#[test]
fn visual_damage_ignores_revision_units_queue_and_accounting_but_tracks_tile_fields() {
    let before = fixture();
    let mut after = before.clone();
    after.gold = 41_i32;
    let viewer = after.viewer.as_mut().expect("viewer");
    viewer.revision = 8_i64;
    viewer.cities[0_usize].facts["queue"] = json!([{"id":"UNIT_WARRIOR"}]);
    viewer.cities[0_usize].facts["name"] = json!("new caption outside ground");
    viewer.units.push(serde_json::from_value(json!({"id":"u","type_id":"UNIT_WARRIOR","owner_id":"human","tile_id":"neighbor"})).expect("moving sprite is separate"));
    assert_eq!(changed(&before, &after), Some(BTreeSet::new()), "receipts and source sprites/shadows do not dirty terrain");
    for field in ["terrain", "owner_id", "influence_city_id", "river", "stale", "overlays"] {
        let mut next = before.clone();
        let tile = &mut next.viewer.as_mut().expect("viewer").tiles[1_usize];
        match field {
            "terrain" => tile.terrain = "TERRAIN_DESERT".to_owned(),
            "owner_id" => tile.owner_id = Some("other".to_owned()),
            "influence_city_id" => tile.influence_city_id = Some("other-city".to_owned()),
            "river" => tile.river = Some(true),
            "stale" => tile.stale = true,
            "overlays" => tile.facts["overlays"] = json!([{"improvement_id":"TILEIMP_FARMS","remaining":1_u32}]),
            _ => {}
        }
        assert_eq!(changed(&before, &next), Some(BTreeSet::from([MapPoint::new(4_u16, 3_u16)])), "only actual local visual field {field}");
    }
}

#[test]
fn source_row_removal_relocation_and_last_coordinate_precedence_are_local_damage() {
    let before = fixture();
    let mut after = before.clone();
    after.viewer.as_mut().expect("viewer").tiles[1_usize].x = 5_u16;
    assert_eq!(changed(&before, &after), Some(BTreeSet::from([MapPoint::new(4_u16, 3_u16), MapPoint::new(5_u16, 3_u16)])), "old AND new coordinate");
    after.viewer.as_mut().expect("viewer").tiles.pop();
    assert_eq!(changed(&before, &after), Some(BTreeSet::from([MapPoint::new(4_u16, 3_u16)])), "removed source is not stale retained art");
    let mut duplicate = before.clone();
    let viewer = duplicate.viewer.as_mut().expect("viewer");
    let mut last = viewer.tiles[1_usize].clone();
    last.owner_id = Some("other".to_owned());
    viewer.tiles.insert(1_usize, last);
    assert_eq!(changed(&before, &duplicate), Some(BTreeSet::new()), "nonwinning earlier duplicate has no visual effect");
    duplicate.viewer.as_mut().expect("viewer").tiles.swap(1_usize, 2_usize);
    assert_eq!(changed(&before, &duplicate), Some(BTreeSet::from([MapPoint::new(4_u16, 3_u16)])), "LAST duplicate wins exactly like ObservedTiles");
}

#[test]
fn global_policy_and_city_influence_visibility_changes_require_full_invalidation() {
    let before = fixture();
    let mut after = before.clone();
    after.viewer.as_mut().expect("viewer").tiles[0_usize].stale = true;
    assert_eq!(changed(&before, &after), None, "a city's current influence may affect distant border cells");
    let mut policy = fixture();
    policy.filters.city_influence = !policy.filters.city_influence;
    assert_eq!(changed(&before, &policy), None, "global display filter");
    let mut contract = before.clone();
    contract.viewer.as_mut().expect("viewer").interface.contract = None;
    assert_eq!(changed(&before, &contract), None, "changed river/observation semantics");
    let mut missing = fixture();
    missing.viewer = None;
    assert_eq!(changed(&before, &missing), None, "no projection cannot reuse projected border art");
}

#[test]
fn chunk_footprints_include_all_transition_neighbors_and_wrapped_seams() {
    let state = fixture();
    let footprint = dependencies(&state, core::iter::once(MapPoint::new(0_u16, 0_u16)));
    assert_eq!(footprint.len(), 9_usize, "center plus eight source neighbors");
    for point in [MapPoint::new(15_u16, 11_u16), MapPoint::new(15_u16, 0_u16), MapPoint::new(0_u16, 11_u16), MapPoint::new(1_u16, 1_u16)] {
        assert!(footprint.contains(&point), "canonical seam-neighbor input {point:?}");
    }
    let mut invalid = state;
    invalid.viewer.as_mut().expect("viewer").interface.world.as_mut().expect("world").width = 0_i64;
    assert_eq!(dependencies(&invalid, core::iter::once(MapPoint::new(0_u16, 0_u16))), BTreeSet::from([MapPoint::new(0_u16, 0_u16)]), "invalid topology never invents neighbor coordinates");
}
