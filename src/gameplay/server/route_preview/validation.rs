//! Actual read response bindings/privacy/turn structure, never a second movement planner.
use super::{ASSUMPTION,BTreeSet,Forecast,MAX_LEGS,MapPoint,Response,Scope,Status,Step,VERSION};
use crate::gameplay::{GameplayError,runtime_error};
use alloc::collections::BTreeMap;
use core::sync::atomic::{AtomicBool,Ordering};

/// Bounded cancellation checks also cover expensive known-world/route validation.
fn live(cancel:&AtomicBool)->Result<(),GameplayError> {if cancel.load(Ordering::Relaxed) {Err(runtime_error("route preview cancelled".to_owned()))}else{Ok(())}}
impl Response {
    /// Bind a forecast to its exact request and current authorized navigation.
    /// # Errors
    /// Rejects foreign/stale/version/membership/hidden/geometry/status/turn inconsistencies.
    pub fn validate(self,scope:Scope,cancel:&AtomicBool)->Result<Forecast,GameplayError> {
        /* Actual visibility/route_preview.go::{previewMovementRoute,
         * routePreviewNavigationSnapshot,snapshotRoutePreviewRoster} supplies
         * complete/partial/blocked/unknown/unavailable, known-only tile IDs and
         * zero-based owner-turn offsets. No cost/mask/budget is recomputed here.
         * A forecast is NOT canonical command/source authority: dispatch still
         * uses actual current action intents/receipts and execution revalidates.
         */
        live(cancel)?;let invalid=||runtime_error("route preview binding/known-route validation failed".to_owned());
        if self.version!=VERSION||self.assumption!=ASSUMPTION||self.player_id!=scope.player||self.unit_id!=scope.unit||self.revision!=scope.revision||self.content_hash!=scope.pin||self.turn!=scope.turn||(self.target_x,self.target_y)!=(scope.target.x,scope.target.y)||self.legs.len()>MAX_LEGS {return Err(invalid());}
        let status=match self.status.as_str() {"complete"=>Status::Complete,"partial"=>Status::Partial,"blocked"=>Status::Blocked,"unknown"=>Status::Unknown,"unavailable"=>Status::Unavailable,_=>return Err(invalid())};
        if status==Status::Unavailable {
            // Server early-unavailable frames can have empty army/origin/member
            // placeholders. They may never smuggle foreign IDs or any route legs.
            let mut ids=BTreeSet::new();if !self.legs.is_empty()||(!self.army_id.is_empty()&&self.army_id!=scope.army)||(!self.origin_tile_id.is_empty()&&self.origin_tile_id!=scope.origin_id)||self.member_ids.iter().any(|id|!scope.members.contains(id)||!ids.insert(id)) {return Err(invalid());}
            return Forecast::new(scope,status,Vec::new(),cancel);
        }
        if !scope.membership_known||self.army_id!=scope.army||self.origin_tile_id!=scope.origin_id||self.member_ids!=scope.members {return Err(invalid());}
        let dimensions=scope.topology.size();if scope.tiles.len()>MAX_LEGS||i64::from(dimensions.0).checked_mul(i64::from(dimensions.1)).is_none_or(|area|area>i64::try_from(MAX_LEGS).unwrap_or(0_i64)) {return Err(invalid());}
        let mut tiles=BTreeMap::new();let mut points=BTreeSet::new();
        for tile in &scope.tiles {live(cancel)?;if tile.id.is_empty()||tiles.insert(tile.id.as_str(),tile).is_some()||!points.insert(MapPoint::new(tile.x,tile.y)) {return Err(invalid());}}
        let target_known=scope.tiles.iter().any(|tile|tile.x==scope.target.x&&tile.y==scope.target.y&&!tile.stale&&tile.planning.is_some());
        if matches!(status,Status::Blocked|Status::Unknown) {if !self.legs.is_empty()||(status==Status::Blocked)!=target_known {return Err(invalid());}return Forecast::new(scope,status,Vec::new(),cancel);}
        if status==Status::Partial&&target_known {return Err(invalid());}
        let mut steps=Vec::with_capacity(self.legs.len());let mut seen=BTreeSet::new();seen.insert(scope.origin_id.as_str());let mut previous=scope.origin;let mut offset=0_u32;
        for leg in &self.legs {
            let (tile_id,x,y,owner_turn_offset)=(&leg.tile_id,leg.x,leg.y,leg.owner_turn_offset);
            live(cancel)?;let tile=tiles.get(tile_id.as_str()).filter(|tile|!tile.stale&&tile.planning.is_some()).ok_or_else(invalid)?;let point=MapPoint::new(x,y);
            if (tile.x,tile.y)!=(x,y)||!seen.insert(tile_id.as_str())||scope.topology.normalize(i32::from(x),i32::from(y))!=Some(point)||scope.topology.distance(previous,point)!=1_u16||owner_turn_offset<offset||owner_turn_offset>offset.saturating_add(1_u32) {return Err(invalid());}
            steps.push(Step {point,owner_turn_offset});previous=point;offset=owner_turn_offset;
        }
        if (status==Status::Complete&&previous!=scope.target)||(status==Status::Partial&&(steps.is_empty()||previous==scope.target)) {return Err(invalid());}
        live(cancel)?;Forecast::new(scope,status,steps,cancel)
    }
}
