//! Actual owned tile-array paths, not a separate cache-key approximation.
use super::GameState;
use crate::gameplay::server::ServerProjection;
use serde_json::json;

/// Cloning a received model must not reallocate unchanged row-major visual data.
#[test]
fn model_tile_snapshot_clone_shares_immutable_values_until_mutable_access() {
    let state=GameState::new(16_u16,16_u16,1_u8,42_u64);let mut next=state.clone();
    assert_eq!(state.tiles.as_ptr(),next.tiles.as_ptr(),"unchanged model snapshots must not deep-copy every tile");
    let before=state.tiles[0_usize].clone();next.tiles[0_usize].river= !before.river;
    assert_ne!(state.tiles.as_ptr(),next.tiles.as_ptr(),"mutable indexing first detaches owned history");
    assert_eq!(state.tiles[0_usize],before,"current/frozen render facts never mutate through another owner");
    assert_ne!(state.tiles,next.tiles,"different actual same-domain tile values are not pointer/revision hits");
}

/// Unknown observed facts and nullable wire arrays retain their existing semantics.
#[test]
fn projected_tile_snapshot_clone_shares_without_changing_wire_or_independent_value_equality() {
    let raw=json!({"revision":7_i64,"turn":1_u32,"tiles":[{"id":"seen","x":0_u16,"y":0_u16,"terrain":"TERRAIN_PLAINS","unknown":{"private_shape":[1_u8,2_u8]}}]});
    let first:ServerProjection=serde_json::from_value(raw.clone()).expect("explicit received fixture");let mut cloned=first.clone();
    assert_eq!(first.tiles.as_ptr(),cloned.tiles.as_ptr(),"received snapshot copies share unchanged tile observations");
    let independent:ServerProjection=serde_json::from_value(raw).expect("independent fixture parse");
    assert_eq!(independent,first,"independent allocations compare actual facts, never only pointers");
    cloned.tiles[0_usize].facts["unknown"]["private_shape"][0_usize]=json!(9_u8);
    assert_ne!(cloned.tiles.as_ptr(),first.tiles.as_ptr(),"mutable fact/index access detaches observations first");
    assert_eq!(first.tiles[0_usize].facts["unknown"]["private_shape"][0_usize],json!(1_u8),"published original unknown fields survive unchanged");
    assert_ne!(cloned,first,"same revision with different values remains different");
    for tiles in [json!(null),json!([])] {
        let projection:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"tiles":tiles})).expect("existing nullable wire array");
        assert!(projection.tiles.is_empty(),"Go nil/empty arrays stay empty, not fabricated tiles");
    }
}
