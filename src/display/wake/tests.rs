//! Inert senders plus dummy native SDL; no desktop, threads, files or real services.
use super::Wake;
use alloc::sync::Arc;
use core::sync::atomic::{AtomicUsize,Ordering};
use sdl2::event::Event;

/// Native registration/sender lifecycle uses dummy memory SDL, not desktop effects.
#[test]
fn subscription_registers_one_payload_free_event_and_cancels_retained_worker_sender() {
    let result=crate::gameplay::runtime::test_support::with_canvas((32_u32,32_u32),|canvas| {
        let sdl=canvas.window().subsystem().sdl();
        let mut events=sdl.event_pump()?;
        let subscription=super::Subscription::new(sdl.event()?,canvas.window().id())?;
        let sender=subscription.sender();
        for _attempt in 0_u8..100_u8 {sender.notify();}
        let mut owned=0_u8;
        for event in events.poll_iter() {if subscription.consume(&event) {owned=owned.saturating_add(1_u8);}}
        assert_eq!(owned,1_u8,"actual dummy native queue contains only one coalesced empty wake");
        drop(subscription);
        sender.notify();
        assert!(events.poll_iter().all(|event|!sender.consume(&event)),"retained worker sender cannot wake a departed subscription");
        Ok(())
    });
    assert!(result.is_ok(),"native payload-free wake lifecycle: {result:?}");
}

/// Availability can repeat arbitrarily without filling SDL's native event queue.
#[test]
fn repeated_worker_delivery_coalesces_one_native_wake_until_consumed() {
    let calls=Arc::new(AtomicUsize::new(0_usize));let captured=Arc::clone(&calls);
    let wake=Wake::with_push(0x8001_u32,17_u32,Box::new(move|event| {
        assert!(matches!(event,Event::User {window_id:17_u32,type_:0x8001_u32,data1,data2,..} if data1.is_null()&&data2.is_null()),"exact payload-free native envelope");
        captured.fetch_add(1_usize,Ordering::Relaxed);Ok(())
    }));
    for _tick in 0_u16..1000_u16 {wake.notify();}
    assert_eq!(calls.load(Ordering::Relaxed),1_usize,"one outstanding native wake, not one event per stream refresh");
    assert!(wake.consume(&wake.event()),"owner consumes queued availability");
    wake.notify();
    assert_eq!(calls.load(Ordering::Relaxed),2_usize,"fresh data after consumption may wake again");
}

/// A rejected SDL queue push cannot permanently suppress the next real delivery.
#[test]
fn failed_native_push_retries_and_departed_owner_never_posts_again() {
    let calls=Arc::new(AtomicUsize::new(0_usize));let captured=Arc::clone(&calls);
    let wake=Wake::with_push(0x8002_u32,21_u32,Box::new(move|_event| {
        if captured.fetch_add(1_usize,Ordering::Relaxed)==0_usize {Err("injected full native queue".to_owned())}else{Ok(())}
    }));
    wake.notify();wake.notify();wake.notify();
    assert_eq!(calls.load(Ordering::Relaxed),2_usize,"one failed push, then one queued successful retry");
    wake.cancel();wake.notify();
    assert_eq!(calls.load(Ordering::Relaxed),2_usize,"worker sender cannot post after SDL owner departure");
}

/// Other windows, event types and payloads cannot acknowledge this subscription.
#[test]
fn unrelated_native_events_never_clear_the_live_pending_wake() {
    let calls=Arc::new(AtomicUsize::new(0_usize));let captured=Arc::clone(&calls);
    let wake=Wake::with_push(0x8003_u32,25_u32,Box::new(move|_event| {captured.fetch_add(1_usize,Ordering::Relaxed);Ok(())}));
    wake.notify();
    for event in [Event::Quit {timestamp:0_u32},Event::User {timestamp:0_u32,window_id:26_u32,type_:0x8003_u32,code:super::CODE,data1:core::ptr::null_mut(),data2:core::ptr::null_mut()},Event::User {timestamp:0_u32,window_id:25_u32,type_:0x8004_u32,code:super::CODE,data1:core::ptr::null_mut(),data2:core::ptr::null_mut()}] {
        assert!(!wake.consume(&event),"foreign events remain available for their actual owner");
    }
    wake.notify();
    assert_eq!(calls.load(Ordering::Relaxed),1_usize,"unrelated input cannot clear the outstanding availability token");
}
