//! Optional preparation uses inert immutable packets and explicit thread barriers only.
use super::{DisplayContext, PreparedProjection, Preparer};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};
use std::{sync::mpsc, thread, time::Duration};
use crate::gameplay::server::ServerProjection;

/// Complete sparse 9,800-cell view, never a live server or renderer.
fn projection(revision: i64) -> ServerProjection {
    serde_json::from_value(serde_json::json!({"revision":revision,"turn":1_u32,"world":{"min_x":0_u16,"min_y":0_u16,"width":140_u16,"height":70_u16},"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"plains"}]})).expect("immutable viewer packet")
}

/// Only tests wait for optional work; UI code must use nonblocking take/fallback.
pub(in crate::gameplay::runtime) fn wait_ready(packet: &PreparedProjection) {
    let (guard, _) = packet.ready.finished.wait_timeout_while(packet.ready.value.lock().expect("unpoisoned data-only slot"), Duration::from_secs(2), |ready| ready.is_none()).expect("bounded preparation completion");
    let completed = guard.is_some();
    drop(guard);
    assert!(completed, "optional worker completed before explicit test deadline");
}

/// Stop/join every test-created worker; normal SDL shutdown never joins it.
pub(in crate::gameplay::runtime) fn finish(preparer: &Preparer) {
    preparer.cancel();
    let join = preparer.join.lock().expect("test join slot").take().expect("test worker handle");
    join.join().expect("preparation worker joined");
}

#[test]
fn prepared_display_moves_ready_worker_material_without_ui_reconstruction() {
    let context = DisplayContext { empire_count:1, seed:42 };
    let preparer = Preparer::start(context, Arc::new(AtomicBool::new(false))).expect("owned preparation lane");
    let packet = preparer.submit(projection(9));
    wait_ready(&packet);
    let (source, material) = packet.into_parts();
    finish(&preparer);
    let material = material.expect("completed privately bound material");
    assert_ne!(material.made_on, thread::current().id(), "ready conversion must have happened off the UI/consuming thread, not be rebuilt there");
    assert_eq!(material.state.tiles.len(), 9_800, "actual large derived model");
    assert_eq!(material.state.viewer.as_ref(), Some(source.as_ref()), "material is bound to the exact original response");
    assert!(material.into_state(context).is_some(), "same immutable constructor context can be adopted");
}

/// Dense response/material snapshots share immutable rows, never mutable aliases.
#[test]
fn ready_dense_9800_packet_keeps_exact_original_response_ownership() {
    let context = DisplayContext { empire_count:1, seed:42 };
    let preparer = Preparer::start(context, Arc::new(AtomicBool::new(false))).expect("optional worker");
    let mut source = projection(9);
    source.tiles = (0_u16..70).flat_map(|y| (0_u16..140).map(move |x| crate::gameplay::server::ServerTileProjection { id:format!("tile-{x}-{y}"), x, y, terrain:"plains".to_owned(), ..crate::gameplay::server::ServerTileProjection::default() })).collect();
    let original_tiles = source.tiles.as_ptr();
    let packet = preparer.submit(source);
    wait_ready(&packet);
    let (original, material) = packet.into_parts();
    finish(&preparer);
    let mut material = material.expect("completed dense conversion");
    assert_eq!(original.tiles.len(), 9_800, "dense full packet");
    assert_eq!(original.tiles.as_ptr(), original_tiles, "ready worker releases its source Arc before publication; no original-response copy");
    assert_eq!(material.state.viewer.as_ref(), Some(original.as_ref()), "every received field is retained exactly");
    assert_eq!(material.state.viewer.as_ref().expect("viewer").tiles.as_ptr(),original_tiles,"unchanged worker/material views share immutable row ownership");
    material.state.viewer.as_mut().expect("viewer").tiles[0_usize].terrain="different observed terrain".to_owned();
    assert_ne!(material.state.viewer.as_ref().expect("viewer").tiles.as_ptr(),original_tiles,"actual writable material access first detaches, never aliases source");
    assert_eq!(original.tiles[0_usize].terrain,"plains","original full response remains byte/value intact after material mutation");
}

/// A blocked optional lane cannot delay taking original data, and only its latest job runs.
#[test]
fn optional_model_coalescing_and_cancellation_never_block_or_remove_raw_responses() {
    let context = DisplayContext { empire_count:1, seed:42 };
    let (entered_sink, entered) = mpsc::sync_channel(1);
    let (release, released) = mpsc::sync_channel(1);
    let preparer = Preparer::spawn(context, Arc::new(AtomicBool::new(false)), move || {
        let _entered = entered_sink.send(());
        let _released = released.recv();
    }).expect("gated optional worker");
    entered.recv_timeout(Duration::from_secs(2)).expect("worker explicitly blocked");
    let first = preparer.submit(projection(9));
    let latest = preparer.submit(projection(10));
    let cancelled = Arc::clone(&first.cancellation.0);
    let (original, missing) = first.into_parts();
    assert_eq!(original.revision, 9, "coalescing derived jobs never discards original receipt/model data");
    assert!(missing.is_none(), "UI does not wait or reconstruct optional work at envelope boundary");
    assert!(cancelled.load(Ordering::Relaxed), "consumed/discarded envelopes cancel optional work");
    release.send(()).expect("release optional worker after UI take");
    wait_ready(&latest);
    let (source, material) = latest.into_parts();
    finish(&preparer);
    assert_eq!(source.revision, 10, "latest full original source retained");
    assert!(material.is_some(), "only latest optional material is needed");
}

/// Context/private binding mismatches can never attach another model to a response.
#[test]
fn optional_material_context_binding_and_busy_slot_fall_back_to_original() {
    let context = DisplayContext { empire_count:1, seed:42 };
    let preparer = Preparer::start(context, Arc::new(AtomicBool::new(false))).expect("optional worker");
    let packet = preparer.submit(projection(9));
    wait_ready(&packet);
    let (_, material) = packet.into_parts();
    assert!(material.expect("ready").into_state(DisplayContext { empire_count:2, seed:43 }).is_none(), "changed current constructor context uses ordinary UI fallback");
    let mut first = preparer.submit(projection(10));
    wait_ready(&first);
    let second = preparer.submit(projection(11));
    wait_ready(&second);
    first.ready = Arc::clone(&second.ready);
    let (source, rejected) = first.into_parts();
    assert_eq!(source.revision, 10, "wrong-result binding cannot replace original data");
    assert!(rejected.is_none(), "private per-packet identity is mandatory");
    let busy = preparer.submit(projection(12));
    wait_ready(&busy);
    let slot = Arc::clone(&busy.ready);
    let held = slot.value.lock().expect("test holds optional slot");
    let (busy_source, absent) = busy.into_parts();
    drop(held);
    finish(&preparer);
    assert_eq!(busy_source.revision, 12, "busy optional slot never blocks original publication");
    assert!(absent.is_none(), "busy optional data uses ordinary fallback");
}

/// Optional work budget is not a new map/server admission rule.
#[test]
fn optional_preparation_requires_known_bounded_geometry_but_keeps_raw_availability() {
    let normal = projection(9);
    assert!(super::eligible(&normal), "9800-cell workloads are eligible");
    let mut unknown = normal;
    unknown.interface.world = None;
    assert!(!super::eligible(&unknown), "unknown legacy geometry uses existing UI constructor");
    let huge: ServerProjection = serde_json::from_value(serde_json::json!({"revision":10_i64,"turn":1_u32,"world":{"min_x":0_u16,"min_y":0_u16,"width":u16::MAX,"height":u16::MAX}})).expect("bounded input fixture, no material allocation");
    assert!(!super::eligible(&huge), "derived allocation budget cannot allocate an unbounded optional world");
}

