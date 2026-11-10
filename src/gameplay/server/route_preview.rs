//! Concrete read-only viewer-route protocol; never a command or movement authority.
use super::{ServerProjection,ServerTileProjection};
use crate::gameplay::{GameplayError,runtime_error,model::{MapPoint,topology::Topology},shared_vec::SharedVec};
use alloc::{collections::BTreeSet,sync::Arc};
use serde::{Deserialize,Serialize};

/// Current server `visibility/route_preview.go` wire version.
pub const VERSION:&str="ctp2-viewer-route-preview-v1";
/// Explicit server assumption, not guaranteed future execution capacity.
pub const ASSUMPTION:&str="known-current-map-and-unchanged-future-movement-capacity";
/// Actual `MaxFutureRouteCells`; the client never silently truncates a complete route.
pub const MAX_LEGS:usize=0x0010_0000_usize;
/// Source request parser's exact byte bound.
const MAX_QUERY_BYTES:usize=4096_usize;

/// Scope/membership and known navigation capture; no hidden-world or command data.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Scope {
    /// Authenticated game binding, not serialized into the body.
    game:i64,
    /// Current client session, not a client-selectable actor/controller.
    session:i64,
    /// Exact declared viewer.
    player:String,
    /// Exact subject.
    unit:String,
    /// Current physical army, empty for an independent unit.
    army:String,
    /// Complete known owned cohort; facts also invalidate same-revision changes.
    cohort:Vec<super::ServerUnitProjection>,
    /// Sorted exact membership used by the forecast.
    members:Vec<String>,
    /// Native selected roster completeness is observation-only, not source authority.
    membership_known:bool,
    /// Exact snapshot revision; zero is valid.
    revision:i64,
    /// Exact immutable content hash.
    pin:String,
    /// Current owner-year binding.
    turn:u32,
    /// Current known source tile.
    origin_id:String,
    /// Current canonical source point.
    origin:MapPoint,
    /// Requested public destination, including unknown terrain.
    target:MapPoint,
    /// Public physical topology, never inferred from chart layout.
    topology:Topology,
    /// Immutable current viewer navigation, shared rather than cloning a world.
    tiles:SharedVec<ServerTileProjection>,
}
/// Exact six-field authenticated POST read, not a command envelope.
#[derive(Debug,Clone,Serialize,PartialEq,Eq)]
pub struct Query {
    /// Current session authentication.
    session_id:i64,
    /// Exact captured revision.
    expected_revision:i64,
    /// Exact pinned content.
    content_hash:String,
    /// Current own subject.
    unit_id:String,
    /// Public destination x (zero valid).
    target_x:u16,
    /// Public destination y (zero valid).
    target_y:u16,
}
/// A server-supplied leg; absence of data never defaults to coordinate/turn zero.
#[derive(Debug,Clone,Deserialize,PartialEq,Eq)]
pub struct Leg {
    /// Actual currently observed tile ID.
    pub tile_id:String,
    /// Canonical x.
    pub x:u16,
    /// Canonical y.
    pub y:u16,
    /// Zero-based owner-turn offset supplied by the server.
    pub owner_turn_offset:u32,
}
/// Actual HTTP response shape, not a receipt/current-state wrapper.
#[derive(Debug,Clone,Deserialize,PartialEq,Eq)]
pub struct Response {
    /// Exact schema version.
    pub version:String,
    /// Authenticated viewer identity.
    pub player_id:String,
    /// Exact subject.
    pub unit_id:String,
    /// Empty only for an independent/unavailable subject.
    #[serde(default)]
    pub army_id:String,
    /// Sorted complete known own member IDs, or an unavailable prefix.
    pub member_ids:Vec<String>,
    /// Snapshot revision.
    pub revision:i64,
    /// Pinned content.
    pub content_hash:String,
    /// Current owner-year.
    pub turn:u32,
    /// Exact source tile.
    pub origin_tile_id:String,
    /// Requested destination x.
    pub target_x:u16,
    /// Requested destination y.
    pub target_y:u16,
    /// Explicit complete/partial/blocked/unknown/unavailable result.
    pub status:String,
    /// Explicit unchanged-future-capacity assumption.
    pub assumption:String,
    /// Actual known-only path, never unknown fabricated legs.
    pub legs:Vec<Leg>,
}
/// Explicit forecast outcome; no route is not automatically impassable.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status {
    /// Known path reaches requested destination.
    Complete,
    /// Known path stops at the observed frontier.
    Partial,
    /// Current known planning facts establish no legal path.
    Blocked,
    /// No known advancing prefix establishes a route.
    Unknown,
    /// Unsupported/missing dependencies, not a negative movement decision.
    Unavailable,
}
/// One validated canonical forecast step, no executable payload or local cost.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Step {
    /// Actual observed point.
    pub point:MapPoint,
    /// Actual supplied owner-turn offset.
    pub owner_turn_offset:u32,
}
/// Safely bound immutable result, shared between paint/damage/cursor readers.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Forecast {
    /// Exact originating context, not permission to send commands.
    scope:Scope,
    /// Explicit result kind.
    status:Status,
    /// Actual validated legs in server order.
    steps:Arc<[Step]>,
    /// Bounded visible-leg queries instead of cloning/scanning a million-leg route per frame.
    spatial:Arc<spatial::Index>,
}
/// Native observation binding/membership, independently of movement rules.
mod membership;
/// Fresh-known leg/privacy/status validation, independent of HTTP/UI state.
mod validation;
/// Single bounded cancellable no-store HTTP read, never the command transport.
mod http;
/// Worker-built immutable route spatial index, independent of map rendering rules.
mod spatial;
/// Exact read-only wire/context/privacy/status regressions.
#[cfg(test)]
mod tests;

impl Scope {
    /// Fetch one independently cancellable bounded read, never a command or retry.
    /// # Errors
    /// Reports unavailable, rejected, malformed, stale, or cancelled observations.
    pub fn read(&self,client:&super::ServerClient,cancel:&core::sync::atomic::AtomicBool)->Result<Forecast,GameplayError> {http::read(self,client,cancel)}
    /// Capture the exact currently authorized read context; unavailable inputs never gain defaults.
    /// # Errors
    /// Rejects invalid authentication/subject/world/identity/pin or ambiguous membership.
    pub fn capture(game:i64,session:i64,viewer:&ServerProjection,unit:&str,target:MapPoint)->Result<Self,GameplayError> {Self::capture_from(None,game,session,viewer,unit,target)}
    /// Rebind full current context while reusing origin lookup ONLY for equal immutable navigation.
    /// # Errors
    /// Same strict validation as initial capture; no revision/TTL/address authorization shortcut.
    pub fn recapture(&self,game:i64,session:i64,viewer:&ServerProjection,unit:&str,target:MapPoint)->Result<Self,GameplayError> {Self::capture_from(Some(self),game,session,viewer,unit,target)}
    /// Shared immutable array equality proves a previously verified tile lookup is still exact.
    fn capture_from(previous:Option<&Self>,game:i64,session:i64,viewer:&ServerProjection,unit:&str,target:MapPoint)->Result<Self,GameplayError> {
        /* Server docs/viewer-route-preview.md and http/service/visibility/
         * route_preview.go define this READ. Actor/controller/idempotency/source
         * work are not inputs; exact header/membership/known navigation bind its
         * result. This is not a second native source authority or rules kernel.
         */
        let error=||runtime_error("route preview context unavailable".to_owned());
        if game<=0_i64||session<=0_i64||viewer.revision<0_i64||unit.is_empty()||unit.len()>512_usize||!viewer.interface.supports("unit_route_preview") {return Err(error());}
        let player=viewer.interface.viewer_player_id.as_ref().and_then(serde_json::Value::as_str).filter(|id|!id.is_empty()).ok_or_else(error)?;
        let rules=viewer.interface.rules.as_ref().ok_or_else(error)?;let pin=rules["content_hash"].as_str().filter(|pin|!pin.is_empty()).ok_or_else(error)?;
        let topology=viewer.interface.world.as_ref().and_then(Topology::from_world).ok_or_else(error)?;
        if topology.normalize(i32::from(target.x),i32::from(target.y))!=Some(target) {return Err(error());}
        let mut subjects=viewer.units.iter().filter(|source|source.id==unit);let subject=subjects.next().filter(|source|source.owner_id==player&&!source.tile_id.is_empty()).ok_or_else(error)?;if subjects.next().is_some() {return Err(error());}
        let army=subject.facts["army_id"].as_str().unwrap_or_default();
        let mut cohort:Vec<_>=viewer.units.iter().filter(|source|if army.is_empty() {source.id==unit}else{source.facts["army_id"].as_str()==Some(army)}).cloned().collect();cohort.sort_by(|left,right|left.id.cmp(&right.id));
        if cohort.is_empty()||cohort.len()>12_usize||cohort.windows(2_usize).any(|pair|pair[0_usize].id==pair[1_usize].id)||cohort.iter().any(|member|member.owner_id!=player) {return Err(error());}
        let origin=if let Some(verified)=previous.filter(|verified|{let same_origin=verified.origin_id==subject.tile_id;same_origin&&verified.tiles==viewer.tiles}) {verified.origin}else{let mut origins=viewer.tiles.iter().filter(|tile|tile.id==subject.tile_id);let tile=origins.next().filter(|tile|!tile.stale).ok_or_else(error)?;if origins.next().is_some() {return Err(error());}MapPoint::new(tile.x,tile.y)};
        if topology.normalize(i32::from(origin.x),i32::from(origin.y))!=Some(origin) {return Err(error());}
        let members:Vec<_>=cohort.iter().map(|member|member.id.clone()).collect();let membership_known=membership::known(viewer,game,player,army,&members);
        let scope=Self {game,session,player:player.to_owned(),unit:unit.to_owned(),army:army.to_owned(),cohort,members,membership_known,revision:viewer.revision,pin:pin.to_owned(),turn:viewer.turn,origin_id:subject.tile_id.clone(),origin,target,topology,tiles:viewer.tiles.clone()};
        scope.query().encoded()?;Ok(scope)
    }
    /// Rebind against complete current observed values, not a TTL/revision/address alone.
    #[must_use]
    pub fn compatible(&self,viewer:&ServerProjection)->bool {self.recapture(self.game,self.session,viewer,&self.unit,self.target).is_ok_and(|current|current==*self)}
    /// Exact read path; no command route registration or operation ID.
    #[must_use]
    pub fn path(&self)->String {format!("/game/{}/route-preview",self.game)}
    /// The six actual HTTP fields only.
    #[must_use]
    pub fn query(&self)->Query {Query {session_id:self.session,expected_revision:self.revision,content_hash:self.pin.clone(),unit_id:self.unit.clone(),target_x:self.target.x,target_y:self.target.y}}
    /// Explicit requested destination.
    #[must_use]
    pub const fn target(&self)->MapPoint {self.target}
    /// Explicit selected source point.
    #[must_use]
    pub const fn origin(&self)->MapPoint {self.origin}
    /// Exact subject identifier.
    #[must_use]
    pub const fn unit(&self)->&String {&self.unit}
}
impl Query {
    /// Serialize exactly once without command metadata/capacity retries.
    /// # Errors
    /// Reports encoding/actual4096-byte parser bounds.
    pub fn encoded(&self)->Result<String,GameplayError> {let body=serde_json::to_string(self).map_err(|error|runtime_error(error.to_string()))?;if body.len()>MAX_QUERY_BYTES {return Err(runtime_error("route preview query exceeds server bound".to_owned()));}Ok(body)}
}
impl Forecast {
    /// Complete publication after cancellation-safe validation/index creation.
    fn new(scope:Scope,status:Status,steps:Vec<Step>,cancel:&core::sync::atomic::AtomicBool)->Result<Self,GameplayError> {let spatial=Arc::new(spatial::Index::new(scope.origin,&steps,cancel)?);Ok(Self {scope,status,steps:Arc::from(steps),spatial})}
    /// Conservative visible leg indices, in server order, with no full route scan.
    #[must_use]
    pub fn visible_indices(&self,bounds:(i32,i32,i32,i32))->Vec<usize> {self.spatial.within(bounds)}
    /// Actual explicit result, not converted from empty-leg counts.
    #[must_use]
    pub const fn status(&self)->Status {self.status}
    /// Actual current scope; callers must compare it to their present context.
    #[must_use]
    pub const fn scope(&self)->&Scope {&self.scope}
    /// Shared validated known route in server order.
    #[must_use]
    pub const fn steps(&self)->&Arc<[Step]> {&self.steps}
}
