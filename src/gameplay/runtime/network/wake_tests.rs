//! Inert publication/wake ordering; never threads, SDL, files or live services.
use super::{Outcome,workers::Delivery};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicUsize,Ordering};
use std::sync::{Mutex,mpsc};

/// Ordered outcomes are already in their channel when the native loop wakes.
#[test]
fn receipt_delivery_wakes_only_after_the_complete_outcome_is_available() {
    let (sink,results)=mpsc::sync_channel(8_usize);
    let results=Arc::new(Mutex::new(results));let captured=Arc::clone(&results);
    let calls=Arc::new(AtomicUsize::new(0_usize));let delivered=Arc::clone(&calls);
    let wake=crate::display::wake::Wake::for_test(Box::new(move|_event| {
        let outcome=captured.lock().map_err(|error|error.to_string())?.try_recv().map_err(|error|error.to_string())?;
        assert!(matches!(outcome,Outcome::Receipt(snapshot) if snapshot.revision==8_i64),"wake carries availability, not an invented receipt");
        delivered.fetch_add(1_usize,Ordering::Relaxed);Ok(())
    }));
    let delivery=Delivery::new(7_i64,sink);delivery.subscribe(wake);
    delivery.emit(Outcome::Receipt(Box::new(crate::gameplay::server::ServerProjection {revision:8_i64,..crate::gameplay::server::ServerProjection::default()})));
    assert_eq!(calls.load(Ordering::Relaxed),1_usize,"receipt publication notifies the independent native loop");
    assert!(results.lock().expect("inert receiver").try_recv().is_err(),"one real outcome was available and consumed exactly once");
}

/// Stream wakes cannot require a locked ledger or replace ordered acknowledgements.
#[test]
fn stream_delivery_releases_its_ledger_before_notifying_the_native_loop() {
    let (sink,results)=mpsc::sync_channel(8_usize);let delivery=Arc::new(Delivery::new(7_i64,sink));
    let weak=Arc::downgrade(&delivery);let calls=Arc::new(AtomicUsize::new(0_usize));let delivered=Arc::clone(&calls);
    let wake=crate::display::wake::Wake::for_test(Box::new(move|_event| {
        let owner=weak.upgrade().ok_or("inert delivery owner")?;
        assert!(matches!(owner.take_stream(),Some(Outcome::Snapshot(snapshot)) if snapshot.revision==9_i64),"newest complete stream data is immediately available without blocking");
        delivered.fetch_add(1_usize,Ordering::Relaxed);Ok(())
    }));
    delivery.subscribe(wake);
    delivery.stream(Box::new(crate::gameplay::server::ServerProjection {revision:9_i64,..crate::gameplay::server::ServerProjection::default()}));
    assert_eq!(calls.load(Ordering::Relaxed),1_usize,"stream availability wakes native service");
    assert!(results.try_recv().is_err(),"stream snapshot cannot masquerade as an own receipt");
}
