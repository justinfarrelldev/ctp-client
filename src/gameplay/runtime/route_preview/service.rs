//! Latest-scope coalescing and publication on the SDL owner, independent of command IO.
use super::{io::{Io,Job},target};
use crate::gameplay::{model::{GameState,NetworkStatus,PlayerId,UnitId},runtime::{RuntimeAuthority,MovementInputState,cursor},server::route_preview::{Scope,Forecast},ui_model::InGameUiModel};
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool,Ordering};
use std::sync::mpsc::TrySendError;

/// Small hover coalescing window; no per-frame request flood while panning/dragging.
const COALESCE_MS:u64=75_u64;
/// One active/latest context, not a queue of historical hover reads.
#[derive(Debug)]
struct Current {
    /// Exact request/viewer context.
    scope:Scope,
    /// Cancellation epoch AND exact scope are required for publication.
    cancel:Arc<AtomicBool>,
    /// Fake-clock compatible scheduling, not a cache/authority TTL.
    due:u64,
    /// Queued/started once; no automatic retry/rebase of failed observations.
    sent:bool,
    /// Rehydrate identical still-current UI state without another read.
    cached:Option<Arc<Forecast>>,
    /// Local unavailable data, not command failure/recovery.
    failed:bool,
}
/// Session-owned service; lazily creates at most one independent read worker.
#[derive(Debug,Default)]
pub(in crate::gameplay::runtime) struct Service {
    /// Latest desired context only.
    current:Option<Current>,
    /// Independent bounded IO, never command transport or canonical state.
    io:Option<Io>,
}
impl Service {
    /// Service reads/results independently of painting and authoritative command admission.
    pub(in crate::gameplay::runtime) fn tick(&mut self,authority:Option<&RuntimeAuthority>,state:&GameState,ui:&InGameUiModel,input:&mut MovementInputState,now:u64,wake:Option<Arc<crate::display::wake::Wake>>) {
        let wanted=desired(authority,state,ui,input,self.current.as_ref().map(|current|&current.scope));
        if wanted.is_none() {self.cancel();input.route.clear();let _obsolete=self.io.as_ref().and_then(|io|io.delivery.take());return;}
        if self.current.as_ref().map(|current|&current.scope)!=wanted.as_ref() {
            self.cancel();input.route.clear();
            if let Some(scope)=wanted {input.route.begin(scope.clone());self.current=Some(Current {scope,cancel:Arc::new(AtomicBool::new(false)),due:now.saturating_add(COALESCE_MS),sent:false,cached:None,failed:false});}
        }
        let Some(current)=self.current.as_mut() else {return;};
        if input.route.scope()!=Some(&current.scope) {input.route.begin(current.scope.clone());if let Some(forecast)=current.cached.as_ref() {let _accepted=input.route.deliver(Arc::clone(forecast));}else if current.failed {input.route.unavailable(&current.scope);}}
        if let Some(completion)=self.io.as_ref().and_then(|io|io.delivery.take()) {
            // Epoch identity rejects away/back races; scope/value binding is still
            // mandatory, so a pointer/counter never becomes movement authority.
            if completion.job.scope==current.scope&&Arc::ptr_eq(&completion.job.cancel,&current.cancel)&&!completion.job.cancel.load(Ordering::Relaxed) {
                match completion.result {Ok(forecast)=>{if input.route.deliver(Arc::clone(&forecast)) {current.cached=Some(forecast);}},Err(error)=>{log::debug!("Route preview read unavailable: {error}");current.failed=true;input.route.unavailable(&current.scope);}}
            }
        }
        if current.sent||now<current.due {return;}
        if self.io.is_none() {
            let Some(authority)=authority else {return;};
            match Io::start(authority.client.clone(),wake) {Ok(io)=>self.io=Some(io),Err(error)=>{log::warn!("Route preview worker unavailable: {error}");current.failed=true;current.sent=true;input.route.unavailable(&current.scope);return;}}
        }
        if let Some(io)=self.io.as_ref() {
            match io.submit(Job {scope:current.scope.clone(),cancel:Arc::clone(&current.cancel)}) {Ok(())=>current.sent=true,Err(TrySendError::Full(_job))=>{current.due=now.saturating_add(50_u64);},Err(TrySendError::Disconnected(_job))=>{current.failed=true;current.sent=true;input.route.unavailable(&current.scope);}}
        }
    }
    /// Earliest outstanding coalescing deadline, so event-driven idle never stalls a query.
    pub(in crate::gameplay::runtime) fn deadline(&self)->Option<u64> {self.current.as_ref().filter(|current|!current.sent).map(|current|current.due)}
    /// Cancel old queued/active reads without joining or blocking SDL/commands.
    fn cancel(&mut self) {if let Some(current)=self.current.take() {current.cancel.store(true,Ordering::Relaxed);}}
    /// Entirely inert async boundary for request/result/cancellation tests.
    #[cfg(test)]
    pub(super) fn inert()->(Self,std::sync::mpsc::Receiver<Job>) {let (io,jobs)=Io::inert();(Self {current:None,io:Some(io)},jobs)}
    /// Test completion slot; no transport/thread is run.
    #[cfg(test)]
    pub(super) fn delivery(&self)->Option<Arc<super::io::Delivery>> {self.io.as_ref().map(|io|Arc::clone(&io.delivery))}
}
impl Drop for Service {fn drop(&mut self) {self.cancel();}}
/// Capture only actual ordinary intent/selected journey and complete current authority scope.
fn desired(authority:Option<&RuntimeAuthority>,state:&GameState,ui:&InGameUiModel,input:&MovementInputState,previous:Option<&Scope>)->Option<Scope> {
    if !target::supported(state)||state.network!=NetworkStatus::Ready||cursor::pointer_blocked(state,ui)||ui.management.transport.targeting()||input.radar_drag||!input.camera_control.is_focused() {return None;}
    let authority=authority?;let viewer=state.viewer.as_ref()?;if authority.session.projection.as_ref()!=Some(viewer) {return None;}
    let (unit,target)=target::current(state,input).filter(|&(_,target)|super::target::ordinary(state,input,target))?;
    if state.selected_unit!=Some(unit) {return None;}
    state.units.iter().find(|source|source.id==unit&&source.owner==PlayerId::Human&&source.alive)?;
    let mut sources=viewer.units.iter().filter(|source|UnitId::from_server_id(&source.id)==unit);let source=sources.next()?;if sources.next().is_some() {return None;}
    previous.map_or_else(||Scope::capture(authority.session.game_id,authority.session.session_id,viewer,&source.id,target),|scope|scope.recapture(authority.session.game_id,authority.session.session_id,viewer,&source.id,target)).ok()
}
