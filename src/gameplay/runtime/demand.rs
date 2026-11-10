//! Exact current visual values and future wake deadlines, without GPU uploads.
use alloc::{borrow::Cow, collections::BTreeMap, sync::Arc};
use super::{Camera, MovementInputState, cursor, textures::{GameplayTextures, units::probe::Visual}};
use crate::{display::demand::Demand, gameplay::{GameplayError, model::{FogState, GameState, MapPoint, PlayerId, UnitId}, ui_model::{InGameUiModel,battle::Side}}};

/// Exact desired pixels plus a renderer-only proof lease, NEVER authority identity.
pub(super) struct Key {
    /// Complete typed drawable values; independent states still compare exact content.
    pixels:Values,
    /// Shared ONLY after actual drawable equality, to identify a completed native scene.
    lease:Arc<()>,
}
impl core::ops::Deref for Key {type Target=Values;fn deref(&self)->&Values {&self.pixels}}
impl PartialEq for Key {fn eq(&self,other:&Self)->bool {Arc::ptr_eq(&self.lease,&other.lease)||self.pixels==other.pixels}}
impl Eq for Key {}
/// Immutable frame dependencies; time and controller tick bookkeeping are excluded.
#[derive(PartialEq,Eq)]
pub(super) struct Values {
    /// Unproved/overlapping UI consumers alone retain complete authorized model equality.
    state:Option<Arc<GameState>>,
    /// Same exact ordinary HUD decisions, or conservative complete exceptional UI.
    ui:Ui,
    /// Non-ground map facts are independent of canonical command/visibility metadata.
    objects:Option<super::render::scene_inputs::Map>,
    /// Independent exact chart colors can change outside main-map ground footprints.
    radar:Option<super::textures::radar::inputs::Inputs>,
    /// Existing overlay density and independently painted FPS visibility.
    style:(u16,bool),
    /// Actual map/view topology and camera transform.
    camera:Camera,
    /// Native output dimensions, including DPI-only changes.
    output:(u32,u32),
    /// Actual unchanged landscape raster extent, independent of virtual UI scaling.
    map_extent:(u32,u32),
    /// Exact desired ground-input identity from the same source damage ledger.
    ground:super::textures::retained::landscape::Scene,
    /// Drawable route and cursor dependencies, not prior picking descriptors.
    input:Input,
    /// Actual ordered local/server path lines/labels, shared with the painter.
    paths:super::render::movement::scene::Scene,
    /// Source actor samples, with no raw pointer or elapsed-time-only identity.
    actors:Vec<Actor>,
    /// Explicit battle source/death samples; no inferred chronology/roster.
    battle:Vec<Option<Visual>>,
}
/// Ordinary root demand reuses the SAME proved HUD inputs as retained UI pixels.
#[derive(PartialEq,Eq)]
enum Ui {
    /// No full model/UI/command snapshot is needed for the ordinary unit HUD.
    Plain(alloc::boxed::Box<super::render::hud_inputs::Plain>),
    /// Unknown/expanded/manager/modal consumers remain conservatively exact.
    Full(Arc<InGameUiModel>),
}
impl Ui {
    /// Only exceptional consumers retain their full immutable semantic input owner.
    #[expect(clippy::pattern_type_mismatch,reason="Borrow a non-Copy UI owner without extra ownership clones merely to inspect its variant")]
    const fn full(&self)->Option<&Arc<InGameUiModel>> {match self {Self::Plain(_)=>None,Self::Full(owner)=>Some(owner)}}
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
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_mouse.cpp::aui_Mouse::SetCursor and installed
     * english/uidata/layouts/civ3.ldl::CivMouse own source hotspots/art. Our
     * render.rs::draw_cursor paints AFTER the overlay transform using display::
     * map_point's retained exact native pair. At175%,701->702 is one actual
     * cursor pixel despite the same logical UI coordinate. Inspect those SAME
     * pixels here; this fixes stale cursor demand, not UI scaling/geometry.
     */
    /// Exact native pointer pixels, not quantized overlay input coordinates.
    pointer:Option<(i32,i32)>,
    /// Original live yellow map diamond is independent of equal footer text.
    hovered:Option<MapPoint>,
    /// Exact resolved original pointer art, including current picking/stale guards.
    cursor:cursor::CursorKind,
}
/// Exact permitted cohort-member appearance, membership, health and current ownership.
#[derive(PartialEq,Eq)]
struct Actor {
    /// Exact permitted unit identity, never a guessed army.
    id:UnitId,
    /// Conservative complete component envelopes in every visible periodic instance.
    bounds:Vec<sdl2::rect::Rect>,
    /// Current source-clock appearance only for possible on-screen/cohort contributors.
    moment:Option<Moment>,
    /// Exact canonical grouping/picking origin, not merely its interpolated pixels.
    canonical:MapPoint,
    /// Current own/foreign membership also controls picking and representative validity.
    owner:PlayerId,
    /// Same actual source RGB used by fallback body/herald/flag.
    color:sdl2::pixels::Color,
    /// Selected member wins within an actual source group.
    selected:bool,
    /// Only drawn active/selected brackets read movement feedback; no unrelated AP key.
    feedback:Option<bool>,
    /// Actual supplied fortification overlay, never an order inference.
    fortified:bool,
    /// Exact member fraction bits preserve actual source stack arithmetic, including unknown.
    health:Option<u64>,
}
/// Source-clock fields do not invalidate pixels for a completely excluded cohort.
#[derive(PartialEq,Eq)]
struct Moment {
    /// Actual native interpolated anchor, not canonical destination alone.
    position:(i32,i32),
    /// Completion changes actual grouping even at the same integer pixel.
    moving:bool,
    /// None preserves ordinary missing-art fallback for a possible visible member.
    visual:Option<Visual>,
    /// Only traveling groups read exact supplied owner/army identity.
    army:Option<(String,String)>,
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
    /// Source component damage uses this exact captured desired-value sample.
    pub(super) fn scene_request(&self,previous:&Demand<Key>,textures:&mut GameplayTextures<'_>,fonts:super::fonts::RenderFonts<'_, '_, '_>)->Result<super::textures::retained::scene::Request,GameplayError> {damage::request(self,previous,textures,fonts)}
    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
     * UpdateMixFromMap/RepaintTiles and gfx/spritesys/UnitActor.cpp::Process/Draw
     * separate retained ground from source-clock actor work. Existing client
     * frame_sample/pose now supply exact visible tuple/pixel deadlines; raw time
     * passing does not invalidate a whole frame. Ordinary HUD/map/radar fields
     * and the SAME exact ground ledger describe desired pixels; only unproved
     * UI consumers retain full canonical/semantic snapshots. Source actor member
     * identity/health/palette/group inputs stay exact, not revision/pointer
     * guesses. No source animation, geometry, controls or authority are removed.
     */
    /// Inspect metadata only; no native texture frame is uploaded to decide demand.
    pub(super) fn capture(previous:&Demand<Key>,textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,input:&MovementInputState,output:(u32,u32))->Result<Self,GameplayError> {
        let _ui_scope=crate::gameplay::display::UiScope::new(ui.management.ui_scale);
        let now=input.actors.now_ms;
        let mut next=input.camera_control.next_tick(now);
        let sources=state.viewer.as_ref().map_or_else(BTreeMap::new,|viewer|viewer.units.iter().map(|unit|(UnitId::from_server_id(&unit.id),unit)).collect::<BTreeMap<_,_>>());
        let mut actors=Vec::new();let mut visible_cells=alloc::collections::BTreeSet::new();
        for unit in state.units.iter().filter(|unit|unit.alive&&(unit.owner==PlayerId::Human||state.tile(unit.position).is_some_and(|tile|tile.fog==FogState::Visible))) {
            let sprite=textures.unit_sprite(unit,sources.get(&unit.id).copied())?;
            let duration=textures.unit_duration(sprite.unwrap_or_else(||unit.kind.sprite_id()),input.actors.speed,input.actors.enabled);
            let pose=input.actors.pose(unit,camera,duration);
            let probe=if let Some(sprite)=sprite {textures.unit_probe(sprite,pose,duration,input.actors.enabled)?}else{None};
            next=next.into_iter().chain(probe.as_ref().and_then(|probe|probe.next)).chain(input.actors.next_motion_change(unit,camera,duration)).min();
            let source=sources.get(&unit.id).copied();let selected=state.selected_unit==Some(unit.id);
            let fortified=source.is_some_and(|source|source.facts["fortified"].as_bool()==Some(true));let visual=probe.map(|probe|probe.visual);
            let bounds=super::render::scene_inputs::actor_bounds(textures,camera,pose,visual,fortified,selected||input.active_unit()==Some(unit.id));
            if output!=crate::gameplay::display::map_size()||!bounds.is_empty() {visible_cells.insert(unit.position);}
            actors.push(Actor {id:unit.id,bounds,moment:Some(Moment {position:pose.position,moving:pose.moving,visual,army:pose.moving.then(||source.and_then(|source|source.facts["army_id"].as_str().filter(|id|!id.is_empty()).map(|id|(source.owner_id.clone(),id.to_owned())))).flatten()}),canonical:unit.position,owner:unit.owner.clone(),color:textures.player_color(state,&unit.owner,false),selected,feedback:(selected||input.active_unit()==Some(unit.id)).then_some(unit.movement_points>0_i16),fortified,health:source.and_then(|source|crate::gameplay::ui_model::stack::health::ratio(&source.facts)).map(f64::to_bits)});
        }
        /* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::
         * Draw/DrawHerald/DrawHealthBar and gs/world/cellunitlist.cpp's cohort
         * mean require every possible same-cell contributor, not only a member's
         * own body. Retain current poses for ALL members of any potentially
         * visible canonical cohort (including travelers toward it). Only fully
         * excluded cohorts omit clock-only appearance. Conservative source/motion
         * deadlines remain active to inspect entry/overhang before any repaint.
         */
        for actor in &mut actors {if !visible_cells.contains(&actor.canonical) {actor.moment=None;}}
        let battle_elapsed=ui.battle.as_ref().map(crate::gameplay::ui_model::battle::View::elapsed_ms);
        let mut battle=Vec::new();
        if let Some(view)=ui.battle.as_ref().filter(|view|!view.closed()) {
            for actor in &view.frame().actors {
                let pose=super::animation::ActorPose {position:(0_i32,0_i32),facing:super::animation::Facing::from_delta(if actor.side==Side::Attacker {(1_i32,-1_i32)}else{(-1_i32,1_i32)}),moving:false,elapsed:actor.elapsed_ms.saturating_add(battle_elapsed.unwrap_or(0_u64)),idle_delay:0_u16};
                let probe=textures.battle_probe(actor.sprite,pose,actor.action)?;
                if view.animating() {next=next.into_iter().chain(probe.as_ref().and_then(|probe|probe.next)).min();}
                battle.push(probe.map(|probe|probe.visual));
            }
        }
        let ground=super::textures::retained::landscape::inspect(textures,state,camera,crate::gameplay::display::map_size());
        let plain=super::render::hud_inputs::Plain::capture(textures,state,ui)?;
        let objects=plain.as_ref().map(|_plain|super::render::scene_inputs::Map::capture(previous.last().and_then(|key|key.objects.as_ref()),textures,state,ui,input));
        let radar=plain.as_ref().and_then(|_plain|textures.radar_inputs(previous.last().and_then(|key|key.radar.as_ref()),state,camera));
        let state_owner=plain.is_none().then(||previous.last().and_then(|key|key.state.as_ref()).filter(|owner|owner.as_ref()==state).map_or_else(||Arc::new(state.clone()),Arc::clone));
        let ui_owner=plain.map_or_else(||Ui::Full(previous.last().and_then(|key|key.ui.full()).filter(|owner|owner.as_ref()==ui).map_or_else(||Arc::new(ui.clone()),Arc::clone)),|plain|Ui::Plain(alloc::boxed::Box::new(plain)));
        let pixels=Values {state:state_owner,ui:ui_owner,objects,radar,style:(ui.management.ui_scale.percent(),ui.management.show_fps),camera:*camera,output,map_extent:crate::gameplay::display::map_size(),ground,actors,battle,paths:super::render::movement::scene::Scene::capture(state,input),input:Input {active:input.active_unit(),origin:input.planned_path_origin(),path:input.planned_path().to_vec(),bad_origin:input.planned_bad_path_origin(),bad_path:input.planned_bad_path().to_vec(),pointer:ui.pointer.map(|(x,y)|crate::gameplay::display::map_point(x,y)),hovered:ui.hovered_tile,cursor:cursor::cursor_for_frame(state,ui,input)}};
        let lease=previous.last().filter(|old|old.pixels==pixels).map_or_else(||Arc::new(()),|old|Arc::clone(&old.lease));
        Ok(Self {key:Key {pixels,lease},next:next.map(|delay|now.saturating_add(delay)),battle_elapsed})
    }
    /// Only identical actually presented actor samples/order/origins/owners and transform
    /// can renew fresh picking after a nonvisual receipt; no command/drag intent changes.
    pub(super) fn refresh_picking(&mut self,previous:&Demand<Key>,state:&GameState,ui:&InGameUiModel,input:&mut MovementInputState) {
        let same=previous.last().is_some_and(|old|old.actors==self.key.actors&&old.camera==self.key.camera&&old.output==self.key.output&&old.map_extent==self.key.map_extent);
        if same&&input.retain_equivalent_presentation(state) {let cursor=cursor::cursor_for_frame(state,ui,input);if self.key.pixels.input.cursor!=cursor {self.key.pixels.input.cursor=cursor;self.key.lease=Arc::new(());}}
    }
    /// Complete current input inspection before deciding draw demand or cursor feedback.
    pub(super) fn with_current_picking(mut self,previous:&Demand<Key>,state:&GameState,ui:&InGameUiModel,input:&mut MovementInputState)->Self {self.refresh_picking(previous,state,ui,input);self}
    /// Adopt only exactly equal current visual/witness metadata, without a native Present.
    pub(super) fn retained(self,demand:&mut Demand<Key>)->bool {demand.refresh_matching(self.key)}
    /// Force diagnostics/exposure/idle output or retain only an exactly matching key.
    pub(super) fn for_paint(self,demand:&mut Demand<Key>,force:bool)->Option<Self> {
        if force||self.needs(demand) {Some(self)}else{let _retained=self.retained(demand);None}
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

/// Exact old/new source component and overlay damage, shared with completed scene storage.
mod damage;

/// Source-shaped clocks and actual native pixels; all protocol data is explicit in RAM.
#[cfg(test)]
mod tests;
/// Complete forced original-source frames certify narrowed root scene dependencies.
#[cfg(test)]
mod pixel_tests;
