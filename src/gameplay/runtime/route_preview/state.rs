//! Pure per-gesture/selected-journey forecast state; no worker, command or canonical mutation.
use alloc::sync::Arc;
use crate::gameplay::{model::{GameState,NetworkStatus,UnitId,MapPoint},server::route_preview::{Forecast,Scope}};

/// A local asynchronous observation lifecycle, never a canonical unit order.
#[derive(Debug,Clone,Default,PartialEq,Eq)]
enum Observation {
    /// No current forecast context.
    #[default]
    Idle,
    /// Exact bound read requested or being coalesced.
    Pending,
    /// One validated immutable read result.
    Ready(Arc<Forecast>),
    /// Read/validation/cancellation context cannot supply a usable result.
    Unavailable,
}
/// Pure source descriptor consumed by native painting/cursor/damage.
#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct State {
    /// Current exact query context, not a revision-only authorization shortcut.
    scope:Option<Scope>,
    /// Separate pending/unavailable/actual result phases.
    observation:Observation,
}
impl State {
    /// Clear transient local observation when selection/gesture/session leaves scope.
    pub(in crate::gameplay::runtime) fn clear(&mut self) {self.scope=None;self.observation=Observation::Idle;}
    /// Start only this captured read, not an operation/receipt or native-source work item.
    pub(in crate::gameplay::runtime) fn begin(&mut self,scope:Scope) {self.scope=Some(scope);self.observation=Observation::Pending;}
    /// Deliver only the exact query's validated result; stale completions are inert.
    pub(in crate::gameplay::runtime) fn deliver(&mut self,forecast:Arc<Forecast>)->bool {
        if self.scope.as_ref()!=Some(forecast.scope()) {return false;}self.observation=Observation::Ready(forecast);true
    }
    /// Failure is local unavailable data, never a failed game command or resync mutation.
    pub(in crate::gameplay::runtime) fn unavailable(&mut self,scope:&Scope) {if self.scope.as_ref()==Some(scope) {self.observation=Observation::Unavailable;}}
    /// Current scope identity permits safe latest-result publication, not authority by generation.
    pub(in crate::gameplay::runtime) const fn scope(&self)->Option<&Scope> {self.scope.as_ref()}
    /// Read only a still-current unit/target/viewer result, independent of cached gesture labels.
    pub(in crate::gameplay::runtime) fn forecast(&self,state:&GameState,unit:UnitId,target:MapPoint)->Option<Arc<Forecast>> {
        let scope=self.scope.as_ref()?;
        if state.network!=NetworkStatus::Ready||UnitId::from_server_id(scope.unit())!=unit||scope.target()!=target||state.selected_unit!=Some(unit)||!state.viewer.as_ref().is_some_and(|viewer|scope.compatible(viewer)) {return None;}
        match self.observation.clone() {Observation::Ready(forecast)=>Some(forecast),Observation::Idle|Observation::Pending|Observation::Unavailable=>None}
    }
    /// Explicit local pending versus failed-read labels; absent scope never claims a route.
    pub(in crate::gameplay::runtime) const fn pending(&self)->bool {matches!(self.observation,Observation::Pending)}
}
