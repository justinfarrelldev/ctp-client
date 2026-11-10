//! One independent cancellable read worker, never the command/receipt channels.
use crate::gameplay::{GameplayError,server::{ServerClient,route_preview::{Scope,Forecast}}};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool,Ordering};
use std::{sync::{Mutex,mpsc::{self,SyncSender,Receiver,RecvTimeoutError,TrySendError}},thread,time::Duration};

/// One exact immutable query with independently cancellable lifetime.
#[derive(Debug)]
pub(super) struct Job {
    /// Full captured viewer/actor/target context.
    pub scope:Scope,
    /// Cancellation generation, not authority by address or counter alone.
    pub cancel:Arc<AtomicBool>,
}
/// A read completion cannot enter canonical sync/receipt recovery.
#[derive(Debug)]
pub(super) struct Completion {
    /// Actual originating request.
    pub job:Job,
    /// Validated immutable forecast or local read/validation failure.
    pub result:Result<Arc<Forecast>,GameplayError>,
}
/// Exactly one newest result; short lock only exchanges an owned value.
#[derive(Debug)]
pub(super) struct Delivery {
    /// A latest-value slot avoids old-result channel capacity dropping a newer result.
    latest:Mutex<Option<Completion>>,
    /// Optional payload-free native wake, independently of command/SSE workers.
    wake:Option<Arc<crate::display::wake::Wake>>,
}
impl Delivery {
    /// No thread/service is created by the slot itself.
    pub const fn new(wake:Option<Arc<crate::display::wake::Wake>>)->Self {Self {latest:Mutex::new(None),wake}}
    /// Publish only after complete validation; no UI/canonical data is touched.
    pub fn publish(&self,completion:Completion) {
        let mut slot=match self.latest.lock() {Ok(slot)=>slot,Err(poison)=>poison.into_inner()};*slot=Some(completion);drop(slot);if let Some(wake)=self.wake.as_ref() {wake.notify();}
    }
    /// Nonblocking in semantic terms: lock only covers an Option take, never IO/work.
    pub fn take(&self)->Option<Completion> {let mut slot=match self.latest.lock() {Ok(slot)=>slot,Err(poison)=>poison.into_inner()};slot.take()}
}
/// Bounded independent read transport; no SDL or command worker ownership.
#[derive(Debug)]
pub(super) struct Io {
    /// At most one queued request; the UI retains/coalesces only its newest pending scope.
    pub jobs:SyncSender<Job>,
    /// One newest read completion.
    pub delivery:Arc<Delivery>,
    /// Cooperative worker shutdown; active reads have their own cancellation flag.
    pub stop:Arc<AtomicBool>,
}
impl Io {
    /// Lazily start only when the server actually advertises the capability.
    pub fn start(client:ServerClient,wake:Option<Arc<crate::display::wake::Wake>>)->Result<Self,String> {
        let (jobs,receiver)=mpsc::sync_channel(1_usize);let delivery=Arc::new(Delivery::new(wake));let stop=Arc::new(AtomicBool::new(false));let worker_stop=Arc::clone(&stop);let sink=Arc::clone(&delivery);
        thread::Builder::new().name("ctp-route-read".to_owned()).spawn(move||run(&receiver,&worker_stop,&sink,|job|job.scope.read(&client,&job.cancel))).map_err(|error|error.to_string())?;
        Ok(Self {jobs,delivery,stop})
    }
    /// A full queue never blocks SDL and does not discard the caller's newest pending scope.
    pub fn submit(&self,job:Job)->Result<(),TrySendError<Job>> {self.jobs.try_send(job)}
    /// Inert boundary for exact async lifecycle tests, with no threads/sockets/files.
    #[cfg(test)]
    pub fn inert()->(Self,Receiver<Job>) {let (jobs,receiver)=mpsc::sync_channel(1_usize);(Self {jobs,delivery:Arc::new(Delivery::new(None)),stop:Arc::new(AtomicBool::new(false))},receiver)}
}
impl Drop for Io {fn drop(&mut self) {self.stop.store(true,Ordering::Relaxed);}}
/// Worker receives/validates owned read data only; cancelled queued jobs perform no IO.
fn run(receiver:&Receiver<Job>,stop:&AtomicBool,delivery:&Delivery,mut read:impl FnMut(&Job)->Result<Forecast,GameplayError>) {
    while !stop.load(Ordering::Relaxed) {
        let job=match receiver.recv_timeout(Duration::from_millis(50_u64)) {Ok(job)=>job,Err(RecvTimeoutError::Timeout)=>continue,Err(RecvTimeoutError::Disconnected)=>break};
        if job.cancel.load(Ordering::Relaxed) {continue;}let result=read(&job).map(Arc::new);if !job.cancel.load(Ordering::Relaxed)&&!stop.load(Ordering::Relaxed) {delivery.publish(Completion {job,result});}
    }
}
