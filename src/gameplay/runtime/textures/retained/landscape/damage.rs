//! Exact canonical source damage; moving units/revisions never imply terrain damage.
use alloc::collections::{BTreeMap, BTreeSet};
use crate::gameplay::{model::{GameState, MapPoint}, runtime::Camera, server::{ServerProjection, ServerTileProjection}};
use sdl2::rect::Rect;

/// Fileless visual input/duplicate/neighbor/domain regressions.
#[cfg(test)]
mod tests;

/// Returns local changed cells, or None when the entire visual domain changed.
pub(super) fn changed(before: &GameState, after: &GameState) -> Option<BTreeSet<MapPoint>> {
    if before.authoritative != after.authoritative || before.width != after.width || before.height != after.height
        || before.tiles.len() != after.tiles.len() || before.filters != after.filters || before.roster != after.roster || after.width == 0_u16 {
        return None;
    }
    let mut points = BTreeSet::new();
    for (index, (old, new)) in before.tiles.iter().zip(&after.tiles).enumerate() {
        if old != new {
            let width = usize::from(after.width);
            points.insert(MapPoint::new(u16::try_from(index.rem_euclid(width)).ok()?, u16::try_from(index.div_euclid(width)).ok()?));
        }
    }
    match (before.viewer.as_ref(), after.viewer.as_ref()) {
        (None, None) => {}
        (Some(old), Some(new)) => {
            if !same_domain(old, new) { return None; }
            let previous = observations(old);
            let current = observations(new);
            for point in previous.keys().chain(current.keys()) {
                if !same_tile(old, new, previous.get(point).copied(), current.get(point).copied()) { points.insert(*point); }
            }
        }
        (Some(_), None) | (None, Some(_)) => return None,
    }
    Some(points)
}

/// Global topology/visual-policy/palette and city-visibility changes are conservative.
fn same_domain(old: &ServerProjection, new: &ServerProjection) -> bool {
    old.interface.world == new.interface.world && old.interface.contract == new.interface.contract
        && old.interface.rules.as_ref().map(|rules| &rules["terrain_improvements"]) == new.interface.rules.as_ref().map(|rules| &rules["terrain_improvements"])
        && old.cities.len() == new.cities.len()
        && old.cities.iter().zip(&new.cities).all(|(a, b)| a.id == b.id && a.tile_id == b.tile_id && a.stale == b.stale)
        && influence_cities(old) == influence_cities(new)
}

/// `ObservedTiles::update` makes a city's influence current only while its source
/// tile is present/fresh. That membership can affect borders far from the city.
fn influence_cities(viewer: &ServerProjection) -> BTreeSet<&str> {
    let visible: BTreeSet<_> = viewer.tiles.iter().filter(|tile| !tile.stale && !tile.id.is_empty()).map(|tile| tile.id.as_str()).collect();
    viewer.cities.iter().filter(|city| !city.stale && !city.id.is_empty() && !city.tile_id.is_empty() && visible.contains(city.tile_id.as_str())).map(|city| city.id.as_str()).collect()
}

/// Match `ObservedTiles`' exact LAST-coordinate precedence, including duplicate rows.
fn observations(viewer: &ServerProjection) -> BTreeMap<MapPoint, &ServerTileProjection> {
    viewer.tiles.iter().map(|tile| (MapPoint::new(tile.x, tile.y), tile)).collect()
}

/// Only fields read by ground composition/borders/overlays/river art are damage.
fn same_tile(old_viewer: &ServerProjection, new_viewer: &ServerProjection, old: Option<&ServerTileProjection>, new: Option<&ServerTileProjection>) -> bool {
    match (old, new) {
        (Some(a), Some(b)) => a.id == b.id && a.terrain == b.terrain && a.river == b.river && a.owner_id == b.owner_id
            && a.influence_city_id == b.influence_city_id && a.stale == b.stale && super::overlays(a) == super::overlays(b)
            && super::river(old_viewer, a) == super::river(new_viewer, b),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::RepaintTiles and
 * gfx/spritesys/UnitActor.cpp::Draw retain terrain independently of animated
 * actors (including original SPR shadow pixels). Existing256px world chunks
 * were all discarded on any received fog/terrain change, causing measured
 * ~120ms moving/reveal frames. Retain canonical input cells whose original
 * ground quads can contribute to the cropped chunk, plus terrain_neighborhood's
 * nine cells. Keep the existing paint halo, but halo-only pixels are not inputs
 * to the final crop. Border neighbor ownership and observed river/overlay inputs use that same
 * neighborhood. Repeated wrapped instances retain the SAME canonical keys,
 * so damage invalidates every affected periodic copy without exposing new cells.
 * These are cache dependencies, never new movement/visibility authority. No LDL
 * control, resolution, scaling, painter order, shadow or animation changes.
 */
/// Original fixed94x72 terrain/standard overlays and inclusive grid/border line
/// endpoints can affect the crop; wrapped instances retain their own screen bounds.
/// `tile::decode_tile_rgba` returns that grid size or rejects unsupported data.
pub(super) fn footprint(state: &GameState, visible: &[(MapPoint, Camera)], halo: u32) -> BTreeSet<MapPoint> {
    let start = i32::try_from(halo).unwrap_or(i32::MAX);
    let crop = Rect::new(start, start, super::SIDE, super::SIDE);
    dependencies(state, visible.iter().filter(|&&(point, camera)| {
        let (x, y) = camera.tile_to_screen(point);
        Rect::new(x, y, camera.tile_width().saturating_add(1_u32), camera.tile_height().saturating_add(1_u32)).has_intersection(crop)
    }).map(|&(point, _)| point))
}

/// Conservative bounded source-neighbor footprint, separate from painted pixels.
pub(super) fn dependencies(state: &GameState, points: impl Iterator<Item = MapPoint>) -> BTreeSet<MapPoint> {
    let mut dependencies = BTreeSet::new();
    let topology = crate::gameplay::model::topology::Topology::from_state(state);
    for point in points {
        dependencies.insert(point);
        if let Some(topology) = topology {
            for (dx, dy) in super::super::super::NEIGHBOR_OFFSETS {
                if let Some(neighbor) = topology.offset(point, dx, dy) { dependencies.insert(neighbor); }
            }
        }
    }
    dependencies
}
