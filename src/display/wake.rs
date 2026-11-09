//! One coalesced native wake per live subscription, with no heap event payloads.
use alloc::sync::Arc;
use core::{fmt, sync::atomic::{AtomicBool, Ordering}};
use sdl2::{EventSubsystem, event::Event};

/// Internal native wake discriminator; event type and owner window also must match.
const CODE:i32=0x4354_5001_i32;
/// Safe native event push or entirely inert test replacement.
type Push=Box<dyn Fn(Event)->Result<(),String>+Send+Sync>;

/// Thread-safe notifier owns no mutable game/window/font/render state.
pub struct Wake {
    /// SDL-reserved event identity, not a custom Rust boxed payload type.
    kind:u32,
    /// Native owner window; stale wakes cannot target another window.
    window:u32,
    /// At most one unconsumed notification per live subscription.
    queued:AtomicBool,
    /// Owner departure disables notifications before SDL/window resources drop.
    live:AtomicBool,
    /// Native sender is explicitly sendable, with no borrowed SDL pointers.
    push:Push,
}
impl fmt::Debug for Wake {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {
        f.debug_struct("Wake").field("kind",&self.kind).field("window",&self.window).finish_non_exhaustive()
    }
}
impl Wake {
    /// Injectable native boundary; tests never initialize SDL or alter files.
    fn with_push(kind:u32,window:u32,push:Push)->Self {
        Self {kind,window,queued:AtomicBool::new(false),live:AtomicBool::new(true),push}
    }
    /// Inert sender for worker publication tests; never initializes native SDL state.
    #[cfg(test)]
    pub(crate) fn for_test(push:Push)->Arc<Self> {Arc::new(Self::with_push(0x8001_u32,1_u32,push))}
    /// Publish availability only; the canonical outcome remains in its own channel.
    pub(crate) fn notify(&self) {
        if !self.live.load(Ordering::Acquire) || self.queued.swap(true,Ordering::AcqRel) {return;}
        if let Err(error)=(self.push)(self.event()) {
            self.queued.store(false,Ordering::Release);
            log::debug!("Native service wake unavailable: {error}");
        }
    }
    /// Exact payload-free event; no custom-event box can leak on window departure.
    const fn event(&self)->Event {
        Event::User {timestamp:0_u32,window_id:self.window,type_:self.kind,code:CODE,data1:core::ptr::null_mut(),data2:core::ptr::null_mut()}
    }
    /// Consume only this subscription's empty event, never another window/payload.
    pub(crate) fn consume(&self,event:&Event)->bool {
        if matches!(*event,Event::User {window_id,type_,code,data1,data2,..} if window_id==self.window&&type_==self.kind&&code==CODE&&data1.is_null()&&data2.is_null()) {
            self.queued.store(false,Ordering::Release);
            true
        } else {false}
    }
    /// Disable future posts; a racing in-flight wake is payload-free and uniquely tagged.
    fn cancel(&self) {self.live.store(false,Ordering::Release);}
}

/// UI-thread registration owner outlives the worker sender and cancels on departure.
pub struct Subscription {
    /// Main SDL event subsystem lifetime remains owned on its initializing thread.
    _events:EventSubsystem,
    /// Shared thread-safe event sender, not a shared renderer or canonical model.
    wake:Arc<Wake>,
}
impl Subscription {
    /* Released ctp2_source/ctp2_code/ctp/civapp.cpp::CivApp::Process services
     * network and input independently from retained TiledMap/aui_UI drawing.
     * This server-authoritative client uses worker delivery instead of that
     * in-process network loop. Wake SDL for AVAILABLE data, never mutate game
     * state or synthesize an input command/receipt. No LDL/style/geometry rule
     * changes; this event contains only native identity and null unmanaged data.
     */
    /// Reserve one native event on the SDL owner thread.
    pub(crate) fn new(events:EventSubsystem,window:u32)->Result<Self,String> {
        // SAFETY: Registration occurs on the live event-subsystem owner thread.
        // We reserve one event ID and send only null, unmanaged data pointers;
        // no boxed custom-event payload or Rust reference crosses SDL ownership.
        let kind=unsafe {events.register_event()?};
        let sender=events.event_sender();
        let wake=Arc::new(Wake::with_push(kind,window,Box::new(move|event|sender.push_event(event))));
        Ok(Self {_events:events,wake})
    }
    /// Worker delivery may retain only the thread-safe sender, not this SDL owner.
    pub(crate) fn sender(&self)->Arc<Wake> {Arc::clone(&self.wake)}
    /// Native loops consume exactly their own wake before ordinary input dispatch.
    pub(crate) fn consume(&self,event:&Event)->bool {self.wake.consume(event)}
}
impl Drop for Subscription {
    fn drop(&mut self) {self.wake.cancel();}
}

/// Fake sender/lifecycle/coalescing/error tests never call SDL or real services.
#[cfg(test)]
mod tests;
