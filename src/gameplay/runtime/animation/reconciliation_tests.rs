//! Indexed presentation must preserve the former scan/alias semantics exactly.
use super::{ActorAnimations, AnimationCohort, ConfirmedMotion};
use crate::gameplay::model::{GameState, MapPoint, PlayerId, Unit, UnitId};
use crate::gameplay::server::{ServerProjection, v2::MovementOrder};

mod legacy;

/// Reconciliation sees FIRST owned even if dead; confirmation sees FIRST live owned.
#[test]
fn animation_cohort_distinguishes_first_owned_live_owned_and_liveness() {
    let state = GameState::new(24, 18, 1, 42);
    let own = state.units[0].clone();
    let mut dead = own.clone();
    dead.alive = false;
    let foreign = Unit { owner: PlayerId::Server("foreign".to_owned()), ..own.clone() };
    let rows = vec![dead, foreign.clone(), own.clone(), own.clone()];
    let cohort = AnimationCohort::new(&rows);
    assert!(core::ptr::eq(cohort.first_owned(&own).expect("first owned"), &rows[0]), "FIRST owned preserves the dead alias");
    assert!(core::ptr::eq(cohort.first_live_owned(&own).expect("live owned"), &rows[2]), "confirmation requires FIRST live matching owner");
    assert!(core::ptr::eq(cohort.first_owned(&foreign).expect("foreign alias"), &rows[1]), "owners never coalesce");
    assert!(cohort.contains_alive(own.id), "a live alias retains the motion");
    assert!(!cohort.contains_alive(UnitId(u32::MAX)), "missing identity is not live");
    let dead_only = AnimationCohort::new(&rows[..1]);
    assert!(!dead_only.contains_alive(own.id), "dead-only identity does not retain motion");
    assert!(dead_only.first_live_owned(&own).is_none(), "dead alias cannot confirm movement");
    let missing = Unit { id: UnitId(u32::MAX), ..own };
    assert!(cohort.first_owned(&missing).is_none(), "missing ownership is not inferred");
    assert!(cohort.first_live_owned(&missing).is_none(), "no live fallback for missing identity");
}

/// Populated 9,800-cell synthetic worlds exercise presentation, not game authority.
fn fixture(count: usize, seed: usize) -> (GameState, GameState, ActorAnimations) {
    let mut before = GameState::new(140, 70, 1, 42);
    let template = before.units[0].clone();
    before.units.clear();
    let mut after = before.clone();
    let mut actors = ActorAnimations { now_ms: 37, ..ActorAnimations::default() };
    let mut before_view = ServerProjection::default();
    let mut after_view = ServerProjection::default();
    for index in 0..count {
        let wire_id = format!("unit-{index}");
        let mut unit = template.clone();
        unit.id = UnitId::from_server_id(&wire_id);
        unit.owner = if index.rem_euclid(3) == 0 { PlayerId::Server("foreign".to_owned()) } else { PlayerId::Human };
        unit.position = MapPoint::new(5, 5);
        unit.alive = index.saturating_add(seed).rem_euclid(19) != 0;
        before.units.push(unit.clone());
        let step = MapPoint::new(6, 5);
        actors.motions.insert(unit.id, ConfirmedMotion { points: vec![unit.position, step], started: 13, pending_start: false, sampled_duration:core::cell::Cell::new(0_u64) });
        if index.rem_euclid(4) == 0 { actors.preview(&unit, step); }
        if index.rem_euclid(5) == 0 { actors.remember(unit.id, &[step, MapPoint::new(7, 5)]); }
        let order = MovementOrder { unit_id: wire_id.clone(), unit_ids: vec![wire_id], ..MovementOrder::default() };
        if index.rem_euclid(3) == 0 { before_view.interface.movement_orders.push(order); }
        else if index.rem_euclid(3) == 1 { after_view.interface.movement_orders.push(order); }
        append_received(&mut after.units, &unit, index, seed);
    }
    if seed & 1 != 0 { after.units.reverse(); }
    before.viewer = Some(before_view);
    after.viewer = Some(after_view);
    (before, after, actors)
}

/// Deliberate aliases probe FIRST-any versus FIRST-live matching and captures.
fn append_received(rows: &mut Vec<Unit>, unit: &Unit, index: usize, seed: usize) {
    let variant = index.saturating_add(seed);
    if variant.rem_euclid(11) == 0 { return; }
    let mut next = unit.clone();
    next.position = match variant.rem_euclid(4) {
        0 => unit.position,
        1 => MapPoint::new(6, 5),
        2 => MapPoint::new(7, 5),
        _ => MapPoint::new(6, 6),
    };
    if variant.rem_euclid(7) == 0 { next.owner = PlayerId::Server("captor".to_owned()); }
    if variant.rem_euclid(13) == 0 { next.alive = false; }
    if variant.rem_euclid(17) == 0 {
        let mut alias = next.clone();
        alias.alive = false;
        alias.position = unit.position;
        rows.push(alias);
    }
    if variant.rem_euclid(23) == 0 {
        let mut alias = next.clone();
        alias.owner = PlayerId::Server("other-owner".to_owned());
        rows.push(alias);
    }
    rows.push(next);
}

/// Complete actor state includes pending clocks, requested routes and provisional rollback.
#[test]
fn indexed_reconcile_matches_frozen_scans_without_mutating_received_worlds() {
    for count in [0_usize, 1, 64, 512] {
        for seed in 0_usize..8 {
            let (before, after, mut actual) = fixture(count, seed);
            let originals = (before.clone(), after.clone());
            let mut expected = actual.clone();
            legacy::reconcile(&mut expected, &before, &after);
            // Deliberate new idle lifecycle is independently checked by linear
            // owner/kind/birth scans, while every former motion/rollback field
            // must still equal the frozen implementation. Do not erase fields
            // from the comparison to hide the new behavior's alias semantics.
            expected.idle_epochs.retain(|id,_epoch|after.units.iter().any(|unit|unit.id==*id&&unit.alive));
            for unit in after.units.iter().filter(|unit|unit.alive) {
                if before.units.iter().find(|old|old.id==unit.id&&old.owner==unit.owner).is_none_or(|old|!old.alive||old.kind!=unit.kind) {expected.idle_epochs.insert(unit.id,expected.now_ms);}
            }
            actual.reconcile(&before, &after);
            assert_eq!(actual, expected, "reconcile count {count} seed {seed} preserves full actor state");
            assert_eq!((before, after), originals, "presentation never changes either input world");
        }
    }
}

/// Direct confirmation retains all former ownership, path, alive and alias checks.
#[test]
fn indexed_confirmation_matches_frozen_scans_for_rejected_and_accepted_prefixes() {
    for count in [0_usize, 1, 64, 512] {
        for seed in 0_usize..8 {
            let (before, after, initial) = fixture(count, seed);
            for path in [vec![], vec![MapPoint::new(6, 5)], vec![MapPoint::new(6, 5), MapPoint::new(7, 5)], vec![MapPoint::new(7, 5)]] {
                let mut actual = initial.clone();
                let mut expected = initial.clone();
                legacy::confirm(&mut expected, &before.units, &after, &path);
                actual.confirm(&before.units, &after, &path);
                assert_eq!(actual, expected, "confirm count {count} seed {seed} path {path:?} preserves complete prefix/clocks");
            }
        }
    }
}
