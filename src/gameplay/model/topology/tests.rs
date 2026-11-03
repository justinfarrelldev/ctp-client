//! Public topology normalization does not inspect or change any game cell.
use super::Topology;
use crate::gameplay::{model::MapPoint, server::v2::World};

#[test]
fn nonzero_domains_wrap_by_period_not_storage_size_and_reject_invalid_metadata() {
    let world = World {
        min_x: 5_i64,
        min_y: 7_i64,
        width: 20_i64,
        height: 12_i64,
        wrap_x: true,
        wrap_y: true,
        ..World::default()
    };
    let topology = Topology::from_world(&world).expect("validated domain");
    assert_eq!(
        topology.normalize(4_i32, 6_i32),
        Some(MapPoint::new(24_u16, 18_u16)),
        "negative seam relative to nonzero origin"
    );
    assert_eq!(
        topology.normalize(25_i32, 19_i32),
        Some(MapPoint::new(5_u16, 7_u16)),
        "positive seam"
    );
    assert_eq!(
        topology.delta(MapPoint::new(5_u16, 7_u16), MapPoint::new(24_u16, 18_u16)),
        (-1_i32, -1_i32),
        "both shortest negative legs"
    );
    assert_eq!(
        topology.distance(MapPoint::new(5_u16, 7_u16), MapPoint::new(24_u16, 18_u16)),
        1_u16,
        "seam is adjacent"
    );
    for invalid in [
        World {
            width: 0_i64,
            ..world.clone()
        },
        World {
            min_x: -1_i64,
            ..world.clone()
        },
        World {
            height: i64::MAX,
            ..world
        },
    ] {
        assert!(
            Topology::from_world(&invalid).is_none(),
            "invalid explicit topology never falls back to discovered maxima"
        );
    }
}

#[test]
fn mixed_axes_even_ties_and_single_cell_periods_are_deterministic() {
    let topology = Topology::from_world(&World {
        width: 20_i64,
        height: 12_i64,
        wrap_x: true,
        ..World::default()
    })
    .expect("Earth");
    assert_eq!(
        topology.normalize(-1_i32, 0_i32),
        Some(MapPoint::new(19_u16, 0_u16)),
        "X wraps"
    );
    assert_eq!(topology.normalize(0_i32, -1_i32), None, "Y bounded");
    assert_eq!(
        topology.delta(MapPoint::new(0_u16, 0_u16), MapPoint::new(10_u16, 0_u16)),
        (10_i32, 0_i32),
        "half period preserves direct sign"
    );
    assert_eq!(
        topology.delta(MapPoint::new(10_u16, 0_u16), MapPoint::new(0_u16, 0_u16)),
        (-10_i32, 0_i32),
        "reverse tie is symmetric"
    );
    let tiny = Topology::from_world(&World {
        width: 1_i64,
        height: 1_i64,
        wrap_x: true,
        wrap_y: true,
        ..World::default()
    })
    .expect("one cell torus");
    assert_eq!(
        tiny.normalize(i32::MIN, i32::MAX),
        Some(MapPoint::new(0_u16, 0_u16)),
        "extreme signed copies normalize safely"
    );
    assert_eq!(
        tiny.distance(MapPoint::new(0_u16, 0_u16), MapPoint::new(0_u16, 0_u16)),
        0_u16,
        "self is not a movement neighbor"
    );
}
