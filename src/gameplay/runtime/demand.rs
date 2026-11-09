//! Exact current visual values and future wake deadlines, without GPU uploads.
use alloc::{borrow::Cow, collections::BTreeMap, sync::Arc};
use super::{Camera, MovementInputState, cursor, textures::{GameplayTextures, units::probe::Visual}};
use crate::{display::demand::Demand, gameplay::{GameplayError, model::{FogState, GameState, MapPoint, PlayerId, UnitId}, ui_model::{InGameUiModel,battle::Side}}};

/// Immutable frame dependencies; time and controller tick bookkeeping are excluded.
#[derive(PartialEq,Eq)]
pub(super) struct Key {
    /// Conservative complete authorized model; reuse requires actual value equality.
    state:Arc<GameState>,
    /// Raw semantic UI, not a continuously increasing battle-clock copy.
    ui:Arc<InGameUiModel>,
    /// Actual map/view topology and camera transform.
    camera:Camera,
    /// Native output dimensions, including DPI-only changes.
    output:(u32,u32),
    /// Drawable route and cursor dependencies, not prior picking descriptors.
    input:Input,
    /// Source actor samples, with no raw pointer or elapsed-time-only identity.
    actors:Vec<Actor>,
    /// Explicit battle source/death samples; no inferred chronology/roster.
    battle:Vec<Option<Visual>>,
}
/// Only movement-controller fields consumed by the painters/cursor decision.
#[derive(PartialEq,Eq)]
struct Input {
    /// Reticle/route owner.
    active:Option<UnitId>,
    /// Original current legal-path start, including an empty path.
    origin:Option<MapPoint>,
    /// Exact current legal path.
    path:Vec<MapPoint>,
    /// Stop-feedback source cell.
    bad_origin:Option<MapPoint>,
    /// Exact invalid continuation.
    bad_path:Vec<MapPoint>,
    /// Exact resolved original pointer art, including current picking/stale guards.
    cursor:cursor::CursorKind,
}
/// Per-unit source appearance; grouping/health/visibility remain in model dependencies.
#[derive(PartialEq,Eq)]
struct Actor {
    /// Exact permitted unit identity, never a guessed army.
    id:UnitId,
    /// Actual native interpolated position, not just canonical destination.
    position:(i32,i32),
    /// Completion changes stack/picking semantics even at the same integer pixel.
    moving:bool,
    /// None preserves ordinary missing-art fallback.
    visual:Option<Visual>,
}
/// One inspection may wake again without granting a new draw/present transaction.
pub(super) struct Inspection {
    /// Current complete visual dependencies.
    key:Key,
    /// Earliest absolute presentation/navigation deadline in the session clock.
    next:Option<u64>,
    /// One immutable battle clock sample shared with actual painting.
    battle_elapsed:Option<u64>,
}
impl Inspection {
    /* Released TiledMap::UpdateMixFromMap/RepaintTiles and UnitActor::Process/Draw
     * separate retained ground from source-clock actor work. Existing client
     * frame_sample/pose now supply exact visible tuple/pixel deadlines; raw time
     * passing does not invalidate a whole frame. Model/UI ownership here remains
     * conservative and exact (to be narrowed separately), never revision/pointer
     * guesses. No source animation, geometry, controls or authority are removed.
     */
    /// Inspect metadata only; no native texture frame is uploaded to decide demand.
    pub(super) fn capture(previous:&Demand<Key>,textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,input:&MovementInputState,output:(u32,u32))->Result<Self,GameplayError> {
        let now=input.actors.now_ms;
        let mut next=input.camera_control.next_tick(now);
        let sources=state.viewer.as_ref().map_or_else(BTreeMap::new,|viewer|viewer.units.iter().map(|unit|(UnitId::from_server_id(&unit.id),unit)).collect::<BTreeMap<_,_>>());
        let mut actors=Vec::new();
        for unit in state.units.iter().filter(|unit|unit.alive&&(unit.owner==PlayerId::Human||state.tile(unit.position).is_some_and(|tile|tile.fog==FogState::Visible))) {
            let sprite=textures.unit_sprite(unit,sources.get(&unit.id).copied())?;
            let duration=textures.unit_duration(sprite.unwrap_or_else(||unit.kind.sprite_id()),input.actors.speed,input.actors.enabled);
            let pose=input.actors.pose(unit,camera,duration);
            let probe=if let Some(sprite)=sprite {textures.unit_probe(sprite,pose,duration,input.actors.enabled)?}else{None};
            next=next.into_iter().chain(probe.as_ref().and_then(|probe|probe.next)).chain(input.actors.next_motion_change(unit,camera,duration)).min();
            actors.push(Actor {id:unit.id,position:pose.position,moving:pose.moving,visual:probe.map(|probe|probe.visual)});
        }
        let battle_elapsed=ui.battle.as_ref().map(crate::gameplay::ui_model::battle::View::elapsed_ms);
        let mut battle=Vec::new();
        if let Some(view)=ui.battle.as_ref().filter(|view|!view.closed()) {
            for actor in &view.frame().actors {
                let pose=super::animation::ActorPose {position:(0_i32,0_i32),facing:super::animation::Facing::from_delta(if actor.side==Side::Attacker {(1_i32,-1_i32)}else{(-1_i32,1_i32)}),moving:false,elapsed:actor.elapsed_ms.saturating_add(battle_elapsed.unwrap_or(0_u64))};
                let probe=textures.battle_probe(actor.sprite,pose,actor.action)?;
                if view.animating() {next=next.into_iter().chain(probe.as_ref().and_then(|probe|probe.next)).min();}
                battle.push(probe.map(|probe|probe.visual));
            }
        }
        let state_owner=previous.last().filter(|key|key.state.as_ref()==state).map_or_else(||Arc::new(state.clone()),|key|Arc::clone(&key.state));
        let ui_owner=previous.last().filter(|key|key.ui.as_ref()==ui).map_or_else(||Arc::new(ui.clone()),|key|Arc::clone(&key.ui));
        let key=Key {state:state_owner,ui:ui_owner,camera:*camera,output,actors,battle,input:Input {active:input.active_unit(),origin:input.planned_path_origin(),path:input.planned_path().to_vec(),bad_origin:input.planned_bad_path_origin(),bad_path:input.planned_bad_path().to_vec(),cursor:cursor::cursor_for_frame(state,ui,input)}};
        Ok(Self {key,next:next.map(|delay|now.saturating_add(delay)),battle_elapsed})
    }
    /// Services and deadline wakes never force unchanged visual samples to redraw.
    pub(super) fn needs(&self,demand:&Demand<Key>)->bool {demand.needs(&self.key)}
    /// Animation/navigation wake is separate from output presentation permission.
    pub(super) const fn deadline(&self)->Option<u64> {self.next}
    /// Paint a single frozen current battle-clock sample, not a second Instant read.
    pub(super) fn draw_ui<'ui>(&self,ui:&'ui InGameUiModel)->Cow<'ui,InGameUiModel> {
        if let (Some(view),Some(elapsed))=(ui.battle.as_ref(),self.battle_elapsed) {
            let mut sampled=ui.clone();sampled.battle=Some(view.sampled_at(elapsed));Cow::Owned(sampled)
        } else {Cow::Borrowed(ui)}
    }
    /// Picking publication can change cursor feedback without another input event.
    pub(super) fn cursor_changed(&self,state:&GameState,ui:&InGameUiModel,input:&MovementInputState)->bool {self.key.input.cursor!=cursor::cursor_for_frame(state,ui,input)}
    /// Publish only after successful full drawing, actor picking and native Present.
    pub(super) fn presented(self,demand:&mut Demand<Key>) {demand.presented(self.key);}
}

/// Source-shaped clocks and actual native pixels; all protocol data is explicit in RAM.
#[cfg(test)]
mod tests;
