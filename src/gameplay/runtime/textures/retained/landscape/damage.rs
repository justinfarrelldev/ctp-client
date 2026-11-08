//! Exact canonical source damage; moving units/revisions never imply terrain damage.
use alloc::collections::BTreeSet;
use crate::gameplay::{model::{GameState, MapPoint}, runtime::Camera};
use sdl2::rect::Rect;

/// Fileless visual input/duplicate/neighbor/domain regressions.
#[cfg(test)]
mod tests;

/// Original fileless damage cases exercise the same owned visual-input path;
/// production keeps that snapshot rather than cloning the complete `GameState`.
#[cfg(test)]
pub(super) fn changed(before:&GameState,after:&GameState)->Option<BTreeSet<MapPoint>> {super::inputs::Inputs::capture(before).changed(after)}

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
