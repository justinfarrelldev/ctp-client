//! Only explicit own carrier-link transitions authorize original load/unload cues.
use crate::gameplay::{
    audio::{SoundRequest, UnitSound},
    model::GameState,
    server::{ServerProjection, ServerUnitProjection},
    ui_model::InGameUiModel,
};
use alloc::collections::{BTreeMap, BTreeSet};

/* Released ctp2_source/ctp2_code/gs/gameobj/ArmyData.cpp::MoveIntoTransport
 * (GetLoadSoundID around6193) and FinishUnloadOrder(GetUnloadSoundID around6431)
 * use the TRANSPORT's Units.txt SoundLoad/SoundUnload, not the passenger's Move.
 * UnitControlPanel::TransportImageCallback/GetSelectedCargo and installed
 * controlpanel.ldl::SingleSelect.Icon/TransportSelect.Cargo0..4 remain local;
 * server units.go::{embark,disembarkContext} publishes explicit transport_id /
 * empty tile_id transitions. Receipt-only adaptation: require the same unique
 * own passenger and same own carrier in both snapshots. No inferred disappearance,
 * hidden foreign cargo, cross-carrier history, death or synthetic movement SFX.
 * Shared UnitSoundCatalog/mixer retains NULL silence and independent SFX volume.
 */
/// Emit each actual carrier/cue once in this received projection, not on enqueue.
pub(super) fn received(before: &GameState, after: &GameState, ui: &mut InGameUiModel) {
    let (Some(old), Some(new), Some(owner)) = (
        before.viewer.as_ref(),
        after.viewer.as_ref(),
        after.roster.viewer(),
    ) else {
        return;
    };
    if before.roster.viewer() != Some(owner) {
        return;
    }
    // One linearithmic snapshot index, not a full roster scan per unit. Duplicate
    // identities remain explicitly unknown instead of last-record-wins aliases.
    let old_units = index(old);
    let new_units = index(new);
    let mut emitted = BTreeSet::new();
    for unit in &new.units {
        let (Some(previous), Some(current)) = (
            own(&old_units, owner, &unit.id),
            own(&new_units, owner, &unit.id),
        ) else {
            continue;
        };
        if previous.type_id != current.type_id || current.type_id.is_empty() {
            continue;
        }
        let (old_link, new_link) = (parent(previous), parent(current));
        let (carrier, cue) = match (old_link, new_link) {
            (Link::Free, Link::Carried(carrier))
                if !previous.tile_id.is_empty() && current.tile_id.is_empty() =>
            {
                (carrier, UnitSound::Load)
            }
            (Link::Carried(carrier), Link::Free)
                if previous.tile_id.is_empty() && !current.tile_id.is_empty() =>
            {
                (carrier, UnitSound::Unload)
            }
            _ => continue,
        };
        let (Some(old_ship), Some(new_ship)) = (
            own(&old_units, owner, carrier),
            own(&new_units, owner, carrier),
        ) else {
            continue;
        };
        if old_ship.type_id.is_empty()
            || old_ship.type_id != new_ship.type_id
            || !on_map(old_ship)
            || !on_map(new_ship)
            || old_ship.facts["cargo_capacity"]
                .as_u64()
                .is_none_or(|capacity| capacity == 0_u64)
            || new_ship.facts["cargo_capacity"]
                .as_u64()
                .is_none_or(|capacity| capacity == 0_u64)
        {
            continue;
        }
        if emitted.insert((carrier.to_owned(), cue)) {
            ui.sound_requests
                .push(SoundRequest::Unit(new_ship.type_id.clone(), cue));
        }
    }
}
/// A visible position alone does not turn cargo/space/stale metadata into walking.
pub(super) fn on_map(unit: &ServerUnitProjection) -> bool {
    !unit.tile_id.is_empty()
        && parent(unit) == Link::Free
        && clear(unit, "stale")
        && clear(unit, "in_space")
}
/// Explicit known-free/known-carried/unknown facts never collapse null to empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link<'unit> {
    /// Omitted/empty Go transport identity is a known free unit.
    Free,
    /// Exact parent transport identity.
    Carried(&'unit str),
    /// Malformed explicit metadata, not a membership transition.
    Unknown,
}
/// Go omitted/empty parent is known absent; malformed explicit null stays unknown.
fn parent(unit: &ServerUnitProjection) -> Link<'_> {
    unit.facts.get("transport_id").map_or(Link::Free, |value| {
        value.as_str().map_or(Link::Unknown, |id| {
            if id.is_empty() {
                Link::Free
            } else {
                Link::Carried(id)
            }
        })
    })
}
/// Stable unique raw identities; explicit duplicate IDs become unknown entries.
fn index(viewer: &ServerProjection) -> BTreeMap<&str, Option<&ServerUnitProjection>> {
    let mut units = BTreeMap::new();
    for unit in &viewer.units {
        units
            .entry(unit.id.as_str())
            .and_modify(|entry| *entry = None)
            .or_insert(Some(unit));
    }
    units
}
/// Private audio never derives own identity from display colors or hashed collisions.
fn own<'viewer>(
    units: &BTreeMap<&str, Option<&'viewer ServerUnitProjection>>,
    owner: &str,
    id: &str,
) -> Option<&'viewer ServerUnitProjection> {
    let unit = units.get(id).copied().flatten()?;
    (!id.is_empty() && unit.owner_id == owner && clear(unit, "stale") && clear(unit, "in_space"))
        .then_some(unit)
}
/// Known false/omitted is usable, not malformed strings or unknown boolean values.
fn clear(unit: &ServerUnitProjection, key: &str) -> bool {
    unit.facts
        .get(key)
        .is_none_or(|value| value.as_bool() == Some(false))
}
