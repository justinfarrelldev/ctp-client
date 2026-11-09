//! Visible presented stacks: stationary cells differ from traveling army actors.
use crate::gameplay::{
    GameplayError,
    model::{FogState, GameState, MapPoint, PlayerId, Unit, UnitId},
    runtime::{Camera, MovementInputState, animation::ActorPose, textures::GameplayTextures},
};
use alloc::collections::{BTreeMap, btree_map::Entry};
/// One permitted representative and already-measured frame pose, not game state.
#[derive(Clone,Copy)]
pub(super) struct Presented<'state> {
    /// Exact currently permitted model identity.
    pub unit: &'state Unit,
    /// Exact cached sprite ID, without cloning unused portrait/icon/name strings.
    pub sprite: Option<u16>,
    /// Shared animation cadence used by both position and sprite sampling.
    pub duration: u64,
    /// Actual current presentation anchor/facing, not canonical destination alone.
    pub pose: ActorPose,
    /// Actual immutable source image metadata, available before any native realization.
    pub visual:Option<crate::gameplay::runtime::textures::units::probe::Visual>,
    /// Exact permitted fortification fact, not an order/rule inference.
    pub fortified:bool,
    /// Number of permitted members in this actual presented group.
    pub count: usize,
    /// Projected health of this exact presented cohort, absent if any member is unknown.
    pub health: Option<super::health::Sample>,
}
#[cfg(test)]
std::thread_local! {
    /// Actual scene and primary preparation entries; inert thread-local counters.
    static WORK:core::cell::Cell<(u32,u32)>=const {core::cell::Cell::new((0_u32,0_u32))};
}
/// Observe real preparation work without timing, native hooks or global races.
#[cfg(test)]
pub(super) fn work(reset:bool)->(u32,u32) {WORK.with(|work|{let previous=work.get();if reset {work.set((0_u32,0_u32));}previous})}

/// A moving army is identified only by received owner/army ID and matching
/// pose/destination; coincident independent units cannot invent membership.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group<'state> {
    /// Resting actors share the current observed cell.
    Cell(MapPoint),
    /// Exact received traveling army currently presented at this anchor.
    Army(&'state str, &'state str, MapPoint, (i32, i32)),
    /// No authoritative army identity: one moving unit remains independent.
    MovingUnit(UnitId),
}
/// Prepares periodic groups independently, then sorts the entire visible scene.
pub(super) fn prepare_scene<'state>(
    textures: &mut GameplayTextures<'_>, state: &'state GameState,
    camera: &Camera, input: &MovementInputState,
) -> Result<Vec<Presented<'state>>, GameplayError> {
    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
     * CalculateWrap/CalculateHatWrap translates canonical actor domains;
     * gfx/spritesys/UnitActor.cpp::{Process,Draw,DrawHerald} supplies one source
     * pose/group. Current Camera copies differ only by projected period offsets
     * at the same zoom, so derive translations from the same signed origin.
     * Prepare source/membership/health/primary poses once; translate complete
     * groups, then globally depth-sort exactly as before. Never merge periodic
     * copies, inflate stacks, infer army membership or advance canonical units.
     * Culling later uses complete source overhang, not a tile-sized shortcut.
     */
    #[cfg(test)]
    WORK.with(|work|{let current=work.get();work.set((current.0.saturating_add(1_u32),current.1));});
    let primary=prepare(textures,state,camera,input)?;
    let origin=camera.tile_to_screen(MapPoint::new(0_u16,0_u16));
    let mut scene=Vec::new();
    for instance in camera.copies() {
        let translated=instance.tile_to_screen(MapPoint::new(0_u16,0_u16));
        let shift=(translated.0.saturating_sub(origin.0),translated.1.saturating_sub(origin.1));
        for actor in &primary {
            let mut copy=*actor;
            copy.pose.position=(actor.pose.position.0.saturating_add(shift.0),actor.pose.position.1.saturating_add(shift.1));
            scene.push(copy);
        }
    }
    scene.sort_by_key(|actor| (actor.pose.position.1, actor.pose.position.0, actor.unit.id));
    Ok(scene)
}

/// Independent pre-optimization wrapped preparation remains the complete pixel oracle.
#[cfg(test)]
pub(super) fn reference<'state>(textures:&mut GameplayTextures<'_>,state:&'state GameState,camera:&Camera,input:&MovementInputState)->Result<Vec<Presented<'state>>,GameplayError> {
    let mut scene=Vec::new();
    for instance in camera.copies() {scene.extend(prepare(textures,state,&instance,input)?);}
    scene.sort_by_key(|actor|(actor.pose.position.1,actor.pose.position.0,actor.unit.id));
    Ok(scene)
}

/// Filters before representative/count/art lookup, including when fog is disabled.
fn permitted(state: &GameState, unit: &Unit) -> bool {
    unit.alive
        && (unit.owner == PlayerId::Human
            || state
                .tile(unit.position)
                .is_some_and(|tile| tile.fog == FogState::Visible))
}
/// Resolves each visible pose exactly once and never loads hidden unit artwork.
pub(super) fn prepare<'state>(
    textures: &mut GameplayTextures<'_>,
    state: &'state GameState,
    camera: &Camera,
    input: &MovementInputState,
) -> Result<Vec<Presented<'state>>, GameplayError> {
    #[cfg(test)]
    WORK.with(|work|{let current=work.get();work.set((current.0,current.1.saturating_add(1_u32)));});
    let sources = state.viewer.as_ref().map_or_else(BTreeMap::new, |viewer| {
        viewer
            .units
            .iter()
            .map(|unit| (UnitId::from_server_id(&unit.id), unit))
            .collect::<BTreeMap<_, _>>()
    });
    let mut candidates = Vec::new();
    for unit in state.units.iter().filter(|unit| permitted(state, unit)) {
        let sprite = textures.unit_sprite(unit, sources.get(&unit.id).copied())?;
        let duration = textures.unit_duration(
            sprite.unwrap_or_else(|| unit.kind.sprite_id()),
            input.actors.speed,
            input.actors.enabled,
        );
        let pose = input.actors.pose(unit, camera, duration);
        let visual=sprite.map(|sprite|textures.unit_visual(sprite,pose,duration,input.actors.enabled)).transpose()?.flatten();
        let fortified=sources.get(&unit.id).is_some_and(|source|source.facts["fortified"].as_bool()==Some(true));
        candidates.push(Presented {
            unit,
            sprite,
            duration,
            pose,
            visual,
            fortified,
            count: 1_usize,
            health:super::health::Sample::new(sources.get(&unit.id).copied()),
        });
    }
    Ok(group(state, candidates))
}
/// O(n log n) grouping replaces repeated scans of all canonical co-located units.
/// Selection wins only within a presented group. Hidden/dead members never count.
pub(super) fn group<'state>(
    state: &'state GameState,
    candidates: Vec<Presented<'state>>,
) -> Vec<Presented<'state>> {
    let memberships = state.viewer.as_ref().map_or_else(BTreeMap::new, |viewer| {
        viewer
            .units
            .iter()
            .filter_map(|unit| {
                unit.facts["army_id"]
                    .as_str()
                    .filter(|army| !army.is_empty())
                    .map(|army| {
                        (
                            UnitId::from_server_id(&unit.id),
                            (unit.owner_id.as_str(), army),
                        )
                    })
            })
            .collect::<BTreeMap<_, _>>()
    });
    let mut groups = BTreeMap::<Group<'state>, Presented<'state>>::new();
    for actor in candidates
        .into_iter()
        .filter(|actor| permitted(state, actor.unit))
    {
        let key = if actor.pose.moving {
            memberships
                .get(&actor.unit.id)
                .copied()
                .map_or(Group::MovingUnit(actor.unit.id), |(owner, army)| {
                    Group::Army(owner, army, actor.unit.position, actor.pose.position)
                })
        } else {
            Group::Cell(actor.unit.position)
        };
        match groups.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(actor);
            }
            Entry::Occupied(mut slot) => {
                let current = slot.get_mut();
                let count = current.count.saturating_add(actor.count);
                let health=current.health.and_then(|left|actor.health.and_then(|right|left.merge(right)));
                if state.selected_unit == Some(actor.unit.id) {
                    *current = actor;
                }
                current.count = count;
                current.health=health;
            }
        }
    }
    let mut presented = groups.into_values().collect::<Vec<_>>();
    presented.sort_by_key(|actor| (actor.pose.position.1, actor.pose.position.0, actor.unit.id));
    presented
}
