//! Presentation-only actor clocks. No animation changes gameplay state.
//!
//! CTP2 `spriteutils_DeltaToFacing` and `FacedSprite::Draw` define eight
//! directions backed by five stored facings. `Action::GetPosition` interpolates
//! each path leg. Unlike the original frame-count-driven loop, elapsed time
//! drives both travel and the animation table, so FPS cannot cause foot sliding.

extern crate alloc;

use alloc::collections::{BTreeMap, BTreeSet};
use core::cell::{Cell, OnceCell};

use super::Camera;
use crate::gameplay::assets::sprite::SpriteAnimation;
use crate::gameplay::model::{GameState, MapPoint, PlayerId, Unit, UnitId};

/// Borrowed lookup facts for one immutable received display cohort, never authority.
struct AnimationCohort<'cohort> {
    /// Reconciliation's FIRST matching row, including dead aliases.
    first: BTreeMap<(UnitId, &'cohort PlayerId), &'cohort Unit>,
    /// Confirmation's FIRST matching live row, not necessarily the same alias.
    live: BTreeMap<(UnitId, &'cohort PlayerId), &'cohort Unit>,
    /// Any live owner retains an existing motion, exactly like the former scan.
    alive_ids: BTreeSet<UnitId>,
}

impl<'cohort> AnimationCohort<'cohort> {
    /// Preserves original row precedence without cloning units or owner strings.
    fn new(units: &'cohort [Unit]) -> Self {
        let mut cohort = Self { first: BTreeMap::new(), live: BTreeMap::new(), alive_ids: BTreeSet::new() };
        for unit in units {
            cohort.first.entry((unit.id, &unit.owner)).or_insert(unit);
            if unit.alive {
                cohort.live.entry((unit.id, &unit.owner)).or_insert(unit);
                cohort.alive_ids.insert(unit.id);
            }
        }
        cohort
    }

    /// FIRST same-ID/same-owner row; deliberately does not require liveness.
    fn first_owned(&self, unit: &Unit) -> Option<&'cohort Unit> {
        self.first.get(&(unit.id, &unit.owner)).copied()
    }

    /// FIRST live same-ID/same-owner row; never substitutes a different owner.
    fn first_live_owned(&self, unit: &Unit) -> Option<&'cohort Unit> {
        self.live.get(&(unit.id, &unit.owner)).copied()
    }

    /// Liveness membership does not imply same-owner movement confirmation.
    fn contains_alive(&self, id: UnitId) -> bool {
        self.alive_ids.contains(&id)
    }
}

/// Positive retained-order members from received projections only; no guessed orders.
fn retained_order_units(before: &GameState, after: &GameState) -> BTreeSet<UnitId> {
    let mut members = BTreeSet::new();
    for order in before.viewer.iter().chain(after.viewer.iter()).flat_map(|viewer| &viewer.interface.movement_orders) {
        members.insert(UnitId::from_server_id(&order.unit_id));
        members.extend(order.unit_ids.iter().map(|id| UnitId::from_server_id(id)));
    }
    members
}

/// Original clockwise facing, north=0, southeast/default=3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Facing(u8);

impl Facing {
    /// Resolves signed screen displacement, not rectangular map coordinates.
    pub(super) const fn from_delta((dx, dy): (i32, i32)) -> Self {
        Self(match (dx.signum(), dy.signum()) {
            (0, -1) => 0,
            (1, -1) => 1,
            (1, 0) => 2,
            (1, 1) => 3,
            (-1, 1) => 5,
            (-1, 0) => 6,
            (-1, -1) => 7,
            _ => 4,
        })
    }

    /// Original full eight-direction index.
    #[cfg(test)]
    pub(super) const fn index(self) -> u8 {
        self.0
    }

    /// Released `UnitActor::Process` requests full idle only for default southeast3.
    pub(super) const fn allows_idle(self)->bool {self.0==3_u8}

    /// Stored facing for mirrored western directions.
    pub(super) const fn stored(self) -> u8 {
        if self.flipped() {
            8_u8.saturating_sub(self.0)
        } else {
            self.0
        }
    }

    /// Whether the source image must be reflected horizontally.
    pub(super) const fn flipped(self) -> bool {
        self.0 >= 5_u8
    }

    /// Mirroring the artwork must also reflect its hotspot about its full width.
    pub(super) fn hotpoint(self, point: (i32, i32), width: u16) -> (i32, i32) {
        if self.flipped() {
            (i32::from(width).saturating_sub(point.0), point.1)
        } else {
            point
        }
    }
}

/// Movement duration follows the original 10-speed profile, with a minimum
/// positive interval and a sane fallback for SPRs with no playback metadata.
pub(super) fn move_duration(playback: u16, speed: i32, enabled: bool) -> u64 {
    if !enabled {
        return 1;
    }
    let base = if playback == 0 {
        500
    } else {
        u64::from(playback)
    };
    base.saturating_mul(u64::try_from(10_i32.saturating_sub(speed.clamp(0, 9))).unwrap_or(1))
        .div_euclid(5)
        .max(1)
}

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::GetAnim
 * adds rand()%2000 to original idle Anim::GetDelay; AddIdle/Process preserve
 * last-facing and suppress the clip with NoIdleJustDelay outside facing3.
 * Anim.cpp::GetNextPosition and action.cpp::Action::GetSpriteFrame hold image0
 * during rest. This local per-actor/epoch presentation sampler replaces the
 * original srand(global) side effect, never using simulation/audio RNG or
 * mutating a game unit. Wide delay arithmetic intentionally fixes the original
 * uint16 addition overflow; sprite tables/art/hotpoints/LDL/scaling stay intact.
 */
/// Stable injected actor/epoch entropy, matching source0..1999ms addition range.
fn idle_delay(id:UnitId,epoch:u64)->u16 {u16::try_from(id.0.wrapping_add(u32::try_from(epoch).unwrap_or(u32::MAX)).wrapping_mul(1_664_525_u32).wrapping_add(1_013_904_223_u32).rem_euclid(2000_u32)).unwrap_or(0_u16)}

/// Samples image index, per-frame drawing offset and SDL alpha from one clock.
/// Idle delay holds frame zero like `UnitActor::AddIdle`; movement ignores delay.
pub(super) fn frame_sample(
    animation: &SpriteAnimation,
    elapsed: u64,
    duration: u64,
    looping: bool,
) -> (u16, (i32, i32), u8) {
    frame_sample_with_delay(animation,elapsed,duration,looping,u64::from(animation.delay))
}

/// Samples a source table with a separately widened per-actor idle delay, without cloning art.
pub(super) fn frame_sample_with_delay(animation:&SpriteAnimation,elapsed:u64,duration:u64,looping:bool,delay:u64)->(u16,(i32,i32),u8) {
    let duration = duration.max(1);
    let time = if looping {
        let cycle = duration.saturating_add(delay).max(1);
        let time = elapsed.rem_euclid(cycle);
        if time >= duration { 0 } else { time }
    } else {
        elapsed.min(duration.saturating_sub(1))
    };
    let count = u64::try_from(animation.frames.len()).unwrap_or(0);
    let slot = usize::try_from(time.saturating_mul(count).div_euclid(duration)).unwrap_or(0);
    let frame = animation.frames.get(slot).copied().unwrap_or(0);
    let delta = animation
        .deltas
        .get(slot)
        .copied()
        .unwrap_or((0_i32, 0_i32));
    let opacity = animation
        .transparencies
        .get(slot)
        .copied()
        .unwrap_or(15)
        .min(15)
        .saturating_mul(17);
    (frame, delta, u8::try_from(opacity).unwrap_or(255))
}

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::AddIdle/Process
 * and Anim.cpp::GetNextPosition/GetFrame hold source frames across their delay rather than
 * requiring a new displayed image for every poll. Preserve this client's exact
 * existing frame_sample cadence, delta and15-step opacity semantics; no original
 * SPR/LDL/style/geometry change or inferred gameplay motion. Deadline arithmetic
 * wakes only for a DIFFERENT sampled tuple, not duplicate table slots or a
 * source idle delay. The renderer still owns source image identity and pixels.
 */
/// Positive milliseconds until a different sample, or no remaining visual change.
pub(super) fn next_frame_change(animation: &SpriteAnimation, elapsed: u64, duration: u64, looping: bool) -> Option<u64> {next_frame_change_with_delay(animation,elapsed,duration,looping,u64::from(animation.delay))}

/// Same sampler/delay drives redraw deadlines, including long idle rests and duplicate images.
pub(super) fn next_frame_change_with_delay(animation:&SpriteAnimation,elapsed:u64,duration:u64,looping:bool,delay:u64)->Option<u64> {
    let duration = duration.max(1_u64);
    let count = u64::try_from(animation.frames.len()).ok()?;
    if count <= 1_u64 || (!looping && elapsed >= duration) { return None; }
    let cycle = duration.saturating_add(delay).max(1_u64);
    let phase = if looping { elapsed.rem_euclid(cycle) } else { elapsed };
    let current = frame_sample_with_delay(animation, elapsed, duration, looping,delay);
    [0_u64, duration].into_iter().chain((1_u64..count).filter_map(|slot| {
        u64::try_from(u128::from(slot).saturating_mul(u128::from(duration)).div_ceil(u128::from(count))).ok()
    })).filter_map(|boundary| {
        if !looping && boundary >= duration { return None; }
        let delta = if looping {
            if boundary > phase { boundary.saturating_sub(phase) }
            else { cycle.saturating_sub(phase).saturating_add(boundary) }
        } else { boundary.checked_sub(elapsed)? };
        let future = elapsed.checked_add(delta)?;
        (delta > 0_u64 && frame_sample_with_delay(animation, future, duration, looping,delay) != current).then_some(delta)
    }).min()
}

/// Source occasional idle lifecycle regressions, independent of game authority/RNG.
#[cfg(test)]
mod idle_tests;

/// Fake-clock exact sprite deadline and saturation regressions.
#[cfg(test)]
mod deadline_tests;

/// A server-confirmed path prefix, including its origin.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ConfirmedMotion {
    /// First is origin, last is the accepted endpoint, never an unaccepted tile.
    points: Vec<MapPoint>,
    /// Monotonic presentation time at receipt of the accepted projection.
    started: u64,
    /// Receipt is anchored at the first frame after synchronous HTTP returns.
    pending_start: bool,
    /// Last actual sprite leg duration sampled by the UI renderer (zero if unseen).
    sampled_duration: Cell<u64>,
}

/// Render-time pose shared by sprite, herald and selection reticle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ActorPose {
    /// Interpolated tile-image origin in screen pixels at the current zoom.
    pub(super) position: (i32, i32),
    /// Last actual travel direction, preserved while idle.
    pub(super) facing: Facing,
    /// Whether the accepted path is still being presented.
    pub(super) moving: bool,
    /// Elapsed time within this path leg or subsequent idle period.
    pub(super) elapsed: u64,
    /// Independent original0..1999ms idle delay addition, never authoritative RNG.
    pub(super) idle_delay:u16,
}

/// Bounded by live units; idle clocks and motion clocks are injectable in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ActorAnimations {
    /// Current monotonic elapsed milliseconds, updated once per frame.
    pub(super) now_ms: u64,
    /// Original profile unit-speed setting, shared by travel and frame timing.
    pub(super) speed: i32,
    /// Whether the player's graphics settings permit animated unit travel.
    pub(super) enabled: bool,
    /// Confirmed motions, retained after arrival only for last-facing/idle epoch.
    motions: BTreeMap<UnitId, ConfirmedMotion>,
    /// Temporary pixels only; canonical unit positions remain unchanged.
    provisional: BTreeSet<UnitId>,
    /// Exact submitted paths, retained only until authoritative reconciliation.
    requested: BTreeMap<UnitId, Vec<MapPoint>>,
    /// First received presentation time of visible actors; absent initial actors begin at0.
    idle_epochs:BTreeMap<UnitId,u64>,
}

impl Default for ActorAnimations {
    fn default() -> Self {
        Self {
            now_ms: 0,
            speed: 5,
            enabled: true,
            motions: BTreeMap::new(),
            provisional: BTreeSet::new(),
            requested: BTreeMap::new(),
            idle_epochs:BTreeMap::new(),
        }
    }
}

impl ActorAnimations {
    /// Starts a one-step provisional presentation without touching canonical state.
    pub(super) fn preview(&mut self, unit: &Unit, target: MapPoint) {
        if self.motions.get(&unit.id).is_some_and(|motion| motion.points.last() == Some(&unit.position)) { return; }
        if unit.movement_points <= 0 || unit.position.tile_distance(target) != 1 {
            return;
        }
        self.provisional.insert(unit.id);
        self.motions.insert(
            unit.id,
            ConfirmedMotion {
                points: vec![unit.position, target],
                started: self.now_ms,
                pending_start: true,
                sampled_duration: Cell::new(0_u64),
            },
        );
    }

    /// Queued/rejected attempts and resyncs return provisional pixels to authority.
    pub(super) fn rollback(&mut self) {
        for id in &self.provisional {
            self.motions.remove(id);
        }
        self.provisional.clear();
        self.requested.clear();
    }

    /// Remembers a user-submitted route, never a locally executed multi-turn order.
    pub(super) fn remember(&mut self, id: UnitId, path: &[MapPoint]) {
        self.requested.insert(id, path.to_vec());
    }

    /// Animates only actual owner movement observed in a complete new snapshot.
    pub(super) fn reconcile(&mut self, before: &GameState, after: &GameState) {
        let mut requested = core::mem::take(&mut self.requested);
        let provisional = self.provisional.clone();
        let mut promoted = BTreeSet::new();
        let cohort = AnimationCohort::new(&after.units);
        let retained_members = OnceCell::new();
        self.motions.retain(|id, _motion| cohort.contains_alive(*id));
        self.idle_epochs.retain(|id,_epoch|cohort.contains_alive(*id));
        let prior=AnimationCohort::new(&before.units);
        for unit in after.units.iter().filter(|unit|unit.alive) {if prior.first_owned(unit).is_none_or(|old|!old.alive||old.kind!=unit.kind) {self.idle_epochs.insert(unit.id,self.now_ms);}}
        for unit in before
            .units
            .iter()
            .filter(|unit| unit.owner == crate::gameplay::model::PlayerId::Human)
        {
            if let Some(next) = cohort.first_owned(unit) {
                if unit.position != next.position {
                    let retained = retained_members.get_or_init(|| retained_order_units(before, after)).contains(&unit.id);
                    let path = requested.remove(&unit.id).or_else(|| {
                        retained.then(|| super::journeys::world_line(after, unit.position, next.position))
                    });
                    if let Some(path) = path {
                        if let Some(live) = cohort.first_live_owned(unit) {
                            if self.confirm_unit(unit, live, after, &path) { promoted.insert(unit.id); }
                        }
                    } else {
                        self.motions.remove(&unit.id);
                    }
                }
            }
        }
        self.motions.retain(|id, _| !provisional.contains(id) || promoted.contains(id));
        self.provisional.clear();
    }

    /// Anchors new paths after event/HTTP processing, so network latency cannot
    /// consume their animation before the accepted result can be displayed.
    pub(super) fn begin_frame(&mut self, now: u64) {
        self.now_ms = now;
        for motion in self
            .motions
            .values_mut()
            .filter(|motion| motion.pending_start)
        {
            motion.started = now;
            motion.pending_start = false;
        }
    }

    /// Captures only an accepted prefix of the exact submitted path. A failed
    /// request, teleport, removal or unrelated projection cannot invent travel.
    pub(super) fn confirm(&mut self, before: &[Unit], after: &GameState, path: &[MapPoint]) {
        let cohort = AnimationCohort::new(&after.units);
        self.motions.retain(|id, _| cohort.contains_alive(*id));
        for old in before.iter().filter(|unit| unit.alive) {
            if let Some(next) = cohort.first_live_owned(old) {
                self.confirm_unit(old, next, after, path);
            }
        }
    }

    /// Shared unchanged accepted-prefix body, using already matched immutable rows.
    fn confirm_unit(&mut self, old: &Unit, next: &Unit, after: &GameState, path: &[MapPoint]) -> bool {
        /* Released gfx/spritesys/director.cpp::Director::AddMove (DQITEM_MOVE) and
         * UnitActor.cpp::PositionActor present actual movement; they do not grant
         * orders from animation state. This server adaptation still requires a
         * received same-owner endpoint on the exact requested/retained path.
         * No LDL/control/scaling changes. Pruning once per immutable cohort is
         * equivalent to pruning before each row: every inserted motion has a
         * live received endpoint, and presentation never mutates that cohort.
         */
        if !old.alive || old.position == next.position {
            return false;
        }
        let Some(endpoint) = path.iter().position(|point| *point == next.position) else {
            return false;
        };
        let mut points = vec![old.position];
        for point in path.iter().take(endpoint.saturating_add(1)) {
            if points.last().is_some_and(|last| crate::gameplay::model::topology::Topology::from_state(after).is_none_or(|topology| topology.distance(*last, *point) != 1_u16)) {
                break;
            }
            points.push(*point);
        }
        if points.last().copied() == Some(next.position) {
            self.continue_motion(old.id, points);
            return true;
        }
        false
    }

    /* Released gfx/spritesys/director.cpp::Director::AddMove queues DQITEM_MOVE;
     * action.cpp::Action::GetPosition advances the current leg rather than
     * restarting it at each notification. No LDL control is involved. Client
     * bug fix: an own receipt must promote a matching provisional leg without
     * rewinding it, and a fast following accepted move must queue after the
     * currently drawn leg. Last sampled SPR duration is presentation metadata
     * only, recorded through Cell because the renderer borrows the scene.
     * Completed/unseen idle motions start fresh, so network/idle wait cannot
     * consume a new animation. Only received validated endpoints are appended.
     */
    /// Preserves an already-visible clock while extending accepted adjacent travel.
    fn continue_motion(&mut self, id: UnitId, mut points: Vec<MapPoint>) {
        if let Some(motion) = self.motions.get_mut(&id) {
            let duration = motion.sampled_duration.get();
            let total = u64::try_from(motion.points.len().saturating_sub(1)).unwrap_or(u64::MAX).saturating_mul(duration);
            let active = motion.pending_start || (duration > 0_u64 && self.now_ms.saturating_sub(motion.started) < total);
            if active && motion.points.last() == points.first() {
                if duration > 0_u64 && !motion.pending_start {
                    let completed = usize::try_from(self.now_ms.saturating_sub(motion.started).div_euclid(duration)).unwrap_or(0_usize).min(motion.points.len().saturating_sub(2));
                    motion.points.drain(..completed);
                    motion.started = motion.started.saturating_add(u64::try_from(completed).unwrap_or(0_u64).saturating_mul(duration));
                }
                motion.points.extend(points.drain(1_usize..)); return;
            }
            if self.provisional.contains(&id) && points.starts_with(&motion.points) {
                if !active && duration > 0_u64 && points.len() > motion.points.len() {
                    points.drain(..motion.points.len().saturating_sub(1));
                } else { motion.points = points; return; }
            }
        }
        self.motions.insert(id, ConfirmedMotion { points, started:self.now_ms, pending_start:true, sampled_duration:Cell::new(0_u64) });
    }

    /// Positive delay to the next actual interpolated pixel or leg completion.
    pub(super) fn next_motion_change(&self,unit:&Unit,camera:&Camera,duration:u64)->Option<u64> {
        if !self.enabled {return None;}
        let motion=self.motions.get(&unit.id).filter(|motion|motion.points.last()==Some(&unit.position)||self.provisional.contains(&unit.id))?;
        let duration=duration.max(1_u64);
        let elapsed=self.now_ms.saturating_sub(motion.started);
        let legs=motion.points.len().saturating_sub(1_usize);
        if elapsed>=u64::try_from(legs).ok()?.saturating_mul(duration) {return None;}
        let leg=usize::try_from(elapsed.div_euclid(duration)).ok()?;
        let (from,to)=(motion.points.get(leg)?,motion.points.get(leg.saturating_add(1_usize))?);
        let end=camera.tile_to_screen(*to);
        let delta=camera.leg_delta(*from,*to);
        let start=(end.0.saturating_sub(delta.0),end.1.saturating_sub(delta.1));
        next_position_change((i64::from(end.0).saturating_sub(i64::from(start.0)),i64::from(end.1).saturating_sub(i64::from(start.1))),elapsed.rem_euclid(duration),duration)
    }

    /// Computes position and animation phase together; never mutates a unit.
    pub(super) fn pose(&self, unit: &Unit, camera: &Camera, duration: u64) -> ActorPose {
        let stationary = ActorPose {
            position: camera.tile_to_screen(unit.position),
            facing: Facing(3),
            moving: false,
            elapsed: self.now_ms.saturating_sub(self.idle_epochs.get(&unit.id).copied().unwrap_or(0_u64)),
            idle_delay:idle_delay(unit.id,self.idle_epochs.get(&unit.id).copied().unwrap_or(0_u64)),
        };
        let Some(motion) = self.motions.get(&unit.id).filter(|motion| {
            motion.points.last() == Some(&unit.position) || self.provisional.contains(&unit.id)
        }) else {
            return stationary;
        };
        let stationary = if self.provisional.contains(&unit.id) {
            ActorPose { position: camera.tile_to_screen(motion.points.last().copied().unwrap_or(unit.position)), ..stationary }
        } else { stationary };
        let duration = duration.max(1);
        motion.sampled_duration.set(duration);
        let elapsed = self.now_ms.saturating_sub(motion.started);
        let legs = motion.points.len().saturating_sub(1);
        let leg = usize::try_from(elapsed.div_euclid(duration))
            .unwrap_or(usize::MAX)
            .min(legs.saturating_sub(1));
        let (Some(from), Some(to)) = (
            motion.points.get(leg),
            motion.points.get(leg.saturating_add(1)),
        ) else {
            return stationary;
        };
        /* Released ctp2_source/ctp2_code/gfx/spritesys/action.cpp::
         * Action::GetPosition interpolates neighbor legs; gfx/spritesys/
         * UnitActor.cpp::PositionActor follows the wrapped map view. Anchor the
         * canonical end and unwrap only the confirmed leg, so crossing a seam
         * never interpolates across the entire world. Periodic copies draw/hit
         * the identical pose; canonical unit state is never altered here.
         */
        let end = camera.tile_to_screen(*to);
        let delta = camera.leg_delta(*from, *to);
        let start = (end.0.saturating_sub(delta.0), end.1.saturating_sub(delta.1));
        let facing =
            Facing::from_delta((end.0.saturating_sub(start.0), end.1.saturating_sub(start.1)));
        let total = u64::try_from(legs)
            .unwrap_or(u64::MAX)
            .saturating_mul(duration);
        if elapsed >= total || !self.enabled {
            return ActorPose {
                facing,
                elapsed: elapsed.saturating_sub(total),
                idle_delay:idle_delay(unit.id,motion.started),
                ..stationary
            };
        }
        let phase = elapsed.rem_euclid(duration);
        ActorPose {
            position: (
                interpolate(start.0, end.0, phase, duration),
                interpolate(start.1, end.1, phase, duration),
            ),
            facing,
            moving: true,
            elapsed: phase,
            idle_delay:idle_delay(unit.id,motion.started),
        }
    }
}

/* Released ctp2_source/ctp2_code/gfx/spritesys/action.cpp::Action::GetPosition and
 * UnitActor.cpp::PositionActor interpolate the same source neighbor leg as pose.
 * Integer pixels change only at ceil((pixel+1)*duration/distance), including
 * negative motion (division truncates toward zero). Leg completion also changes
 * stacking/picking semantics even if a zero-size displacement has no new pixel.
 * This schedules presentation only; it never advances canonical unit movement.
 */
/// Exact next interpolated pixel/leg boundary, not a fixed animation FPS budget.
fn next_position_change(delta:(i64,i64),phase:u64,duration:u64)->Option<u64> {
    let duration=duration.max(1_u64);
    if phase>=duration {return None;}
    let next=[delta.0.unsigned_abs(),delta.1.unsigned_abs()].into_iter().filter(|distance|*distance>0_u64).filter_map(|distance| {
        let pixel=u128::from(distance).saturating_mul(u128::from(phase)).div_euclid(u128::from(duration));
        let boundary=pixel.saturating_add(1_u128).saturating_mul(u128::from(duration)).div_ceil(u128::from(distance));
        u64::try_from(boundary).ok()?.checked_sub(phase)
    }).min();
    Some(next.unwrap_or_else(||duration.saturating_sub(phase)).min(duration.saturating_sub(phase)).max(1_u64))
}

/// Signed, overflow-safe linear interpolation. The original float-to-unsigned
/// cast made negative displacement non-portable. Division truncates toward zero.
fn interpolate(start: i32, end: i32, phase: u64, duration: u64) -> i32 {
    let delta = i128::from(end).saturating_sub(i128::from(start));
    let offset = delta
        .saturating_mul(i128::from(phase))
        .checked_div(i128::from(duration.max(1)))
        .unwrap_or(0);
    i32::try_from(i128::from(start).saturating_add(offset)).unwrap_or(end)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod reconciliation_tests;
