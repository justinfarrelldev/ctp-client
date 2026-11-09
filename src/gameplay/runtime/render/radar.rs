//! Bottom-left original radar frame, two toolbar rows and visibility-aware map.

#![expect(
    clippy::default_numeric_fallback,
    reason = "Radar frame offsets are original fixed i32 pixel coordinates"
)]

use super::chrome::{draw_art, draw_art_rect, tiled_ui};
use super::tile_color;
use crate::gameplay::model::{FogState, GameState};
use crate::gameplay::runtime::layout::{RADAR_TOOLBAR_HEIGHT, radar_rect};
use crate::gameplay::runtime::radar::Projection;
use crate::gameplay::runtime::textures::GameplayTextures;
use crate::gameplay::runtime::view::Camera;
use crate::gameplay::{GameplayError, runtime_error};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

/// In-memory camera-oriented raster and clipping regressions.
#[cfg(test)]
mod tests;
/// Actual radar pixels must follow the same screen axes as camera panning.
#[cfg(test)]
mod direction_tests;

/// Draws the release radar art rather than a labeled debug rectangle.
pub(in crate::gameplay::runtime) fn draw_radar(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
) -> Result<(), GameplayError> {
    let rect = radar_rect();
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.fill_rect(rect).map_err(runtime_error)?;
    let inner = crate::gameplay::runtime::layout::radar_map_rect();
    tiled_ui(canvas,textures,"uptb00.rim",Rect::new(12,rect.y().saturating_add(12_i32),174,RADAR_TOOLBAR_HEIGHT.saturating_sub(12_u32)))?;
    for (name, target) in [
        ("uprb11.rim", Rect::new(12, rect.y(), 174, 12)),
        (
            "uprb44.rim",
            Rect::new(
                0,
                rect.y().saturating_add(12_i32),
                12,
                rect.height().saturating_sub(24_u32),
            ),
        ),
        (
            "uprb22.rim",
            Rect::new(
                186,
                rect.y().saturating_add(12_i32),
                12,
                rect.height().saturating_sub(24_u32),
            ),
        ),
        (
            "uprb33.rim",
            Rect::new(12, rect.bottom().saturating_sub(12_i32), 174, 12),
        ),
    ] {
        draw_art_rect(canvas, textures, name, target)?;
    }
    for (name, x, y) in [
        ("uprb01.rim", 0_i32, rect.y()),
        ("uprb02.rim", 186, rect.y()),
        ("uprb04.rim", 0, rect.bottom().saturating_sub(12_i32)),
        ("uprb03.rim", 186, rect.bottom().saturating_sub(12_i32)),
    ] {
        draw_art(canvas, textures, name, x, y)?;
    }
    for (index, name) in [
        "upcb20.rim",
        "upcb21.rim",
        "upcb22.rim",
        "upcb23u.rim",
        "upcb24.rim",
        "upcb25.rim",
        "upcb26.rim",
    ]
    .into_iter()
    .enumerate()
    {
        let x = if index == 6_usize {
            159_i32
        } else {
            12_i32.saturating_add(i32::try_from(index).map_or(0_i32, |v| v.saturating_mul(24_i32)))
        };
        let target = Rect::new(x, rect.y().saturating_add(14_i32), 24, 20);
        let background = if matches!(index, 3_usize | 6_usize) {
            "radar-off"
        } else {
            "radar-on"
        };
        draw_art_rect(canvas, textures, background, target)?;
        draw_art(canvas, textures, name, x.saturating_add(2_i32), target.y())?;
    }
    for (name, x) in [("upcb24u.rim", 12_i32), ("upcb25u.rim", 36_i32)] {
        let target = Rect::new(x, rect.y().saturating_add(34_i32), 24, 20);
        draw_art_rect(canvas, textures, "radar-off", target)?;
        draw_art(canvas, textures, name, x.saturating_add(2_i32), target.y())?;
    }
    draw_chart(canvas, Some(textures), state, camera, inner)
}

/// Uncached original row path retained as an independent native-pixel test oracle.
#[cfg(test)]
pub(super) fn draw_minimap(
    canvas: &mut Canvas<Window>,
    state: &GameState,
    camera: &Camera,
    rect: Rect,
) -> Result<(), GameplayError> {draw_chart(canvas,None,state,camera,rect)}

/// Composite retained terrain with live markers, preserving the original clip.
pub(in crate::gameplay::runtime) fn draw_chart(
    canvas: &mut Canvas<Window>,
    textures: Option<&mut GameplayTextures<'_>>,
    state: &GameState,
    camera: &Camera,
    rect: Rect,
) -> Result<(), GameplayError> {
    /* Released RadarMap::DrawThis -> UpdateMap (ui/aui_ctp2/radarmap.cpp)
     * copies the retained map then draws RenderViewRect. Preserve that separation and the installed
     * controlpanel.ldl::RadarWindow.RadarMap geometry: only terrain is cached;
     * own/observed markers and the white camera rectangle remain current.
     */
    if let Some(textures)=textures {
        canvas.set_draw_color(Color::RGB(0,0,0));
        canvas.fill_rect(rect).map_err(runtime_error)?;
        let Some(projection)=Projection::new(state) else {return Ok(());};
        if let Some(texture)=textures.radar_terrain(state,projection)? {
            canvas.copy(texture,None,rect).map_err(runtime_error)?;
        } else {
            for y in rect.y()..rect.bottom() {draw_row(canvas,state,projection,rect,y)?;}
        }
        return draw_clipped_markers(canvas,state,camera,projection,rect,Some(textures));
    }
    draw_uncached(canvas,state,camera,rect)
}

/// Explicit creator-free fallback preserves original test/diagnostic behavior.
fn draw_uncached(
    canvas: &mut Canvas<Window>,
    state: &GameState,
    camera: &Camera,
    rect: Rect,
) -> Result<(), GameplayError> {
    /* Released ui/aui_ctp2/radarmap.cpp::RenderMap/RenderTile consult the visible
     * player's knowledge; RenderViewRect tracks TiledMap, not selected units.
     * controlpanel.ldl::RadarWindow.RadarMap sits within the uprb* border art.
     * Shared Projection is the user's camera-aligned Cartesian adaptation.
     * Sample each pixel's exact inverse cell (including remembered terrain),
     * never paint oversized cell rectangles into hidden neighbors. Row runs
     * bound work to 174x174 even when world dimensions exceed radar resolution.
     */
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.fill_rect(rect).map_err(runtime_error)?;
    let Some(projection) = Projection::new(state) else {
        return Ok(());
    };
    for y in rect.y()..rect.bottom() {
        draw_row(canvas, state, projection, rect, y)?;
    }
    draw_clipped_markers(canvas,state,camera,projection,rect,None)
}

/// Moving overlays share the exact original chart intersection and clip restoration.
fn draw_clipped_markers(canvas:&mut Canvas<Window>,state:&GameState,camera:&Camera,projection:Projection,rect:Rect,textures:Option<&GameplayTextures<'_>>)->Result<(),GameplayError> {
    let previous = canvas.clip_rect();
    let clip = previous.map_or(Some(rect), |old| old.intersection(rect));
    let Some(clip) = clip else {
        return Ok(());
    };
    canvas.set_clip_rect(clip);
    let result = draw_markers(canvas, state, camera, projection,textures);
    canvas.set_clip_rect(previous);
    result
}

/// Coalesces contiguous pixels to avoid one SDL draw call per terrain sample.
fn draw_row(
    canvas: &mut Canvas<Window>,
    state: &GameState,
    projection: Projection,
    rect: Rect,
    y: i32,
) -> Result<(), GameplayError> {
    let mut start = rect.x();
    let mut color = Color::RGB(0, 0, 0);
    for x in rect.x()..=rect.right() {
        let next = if x == rect.right() {
            Color::RGB(0, 0, 0)
        } else {
            projection
                .tile_at(x, y)
                .and_then(|point| state.tile(point))
                .filter(|tile| tile.fog != FogState::Hidden)
                .map_or(Color::RGB(0, 0, 0), |tile| tile_color(tile.terrain))
        };
        if next != color || x == rect.right() {
            if color != Color::RGB(0, 0, 0) {
                canvas.set_draw_color(color);
                canvas
                    .draw_line((start, y), (x.saturating_sub(1_i32), y))
                    .map_err(runtime_error)?;
            }
            start = x;
            color = next;
        }
    }
    Ok(())
}

/// Samples clipped chart coverage; outside pixels are not part of the viewport.
fn coverage_at(coverage: &[bool], rect: Rect, x: i32, y: i32) -> bool {
    if !rect.contains_point((x, y)) {
        return false;
    }
    let index = u32::try_from(y.saturating_sub(rect.y()))
        .ok()
        .and_then(|row| row.checked_mul(rect.width()))
        .and_then(|offset| {
            u32::try_from(x.saturating_sub(rect.x()))
                .ok()
                .and_then(|column| offset.checked_add(column))
        })
        .and_then(|offset| usize::try_from(offset).ok());
    index
        .and_then(|index| coverage.get(index))
        .copied()
        .unwrap_or(false)
}

/// Draws white retail map-view rectangle boundaries, merging overlapping copies.
fn draw_viewports(
    canvas: &mut Canvas<Window>,
    camera: &Camera,
    projection: Projection,
) -> Result<(), GameplayError> {
    /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::
     * RadarMap::RenderViewRect splits the world view at supported seams;
     * controlpanel.ldl::RadarWindow.RadarMap remains one full-area chart.
     * The original uses horizontal/vertical 0xffff (white) map-view lines,
     * not a slanted physical footprint. Union the adapted rectangular extents
     * BEFORE outlining so overlapping copies have no internal edges. Clipped
     * components close on the map interior; frame/terrain/SDL clip stay intact.
     */
    let viewports = projection.viewports(camera);
    let rect = crate::gameplay::runtime::layout::radar_map_rect();
    let mut coverage = Vec::new();
    for y in rect.y()..rect.bottom() {
        for x in rect.x()..rect.right() {
            coverage.push(viewports.iter().any(|view| view.contains_point((x, y))));
        }
    }
    canvas.set_draw_color(Color::RGB(255, 255, 255));
    for y in rect.y()..rect.bottom() {
        let mut start = None;
        for x in rect.x()..=rect.right() {
            let marked = coverage_at(&coverage, rect, x, y)
                && [
                    (x.saturating_sub(1_i32), y),
                    (x.saturating_add(1_i32), y),
                    (x, y.saturating_sub(1_i32)),
                    (x, y.saturating_add(1_i32)),
                ]
                .into_iter()
                .any(|(neighbor_x, neighbor_y)| {
                    !coverage_at(&coverage, rect, neighbor_x, neighbor_y)
                });
            if marked && start.is_none() {
                start = Some(x);
            }
            if !marked {
                if let Some(begin) = start.take() {
                    canvas
                        .draw_line((begin, y), (x.saturating_sub(1_i32), y))
                        .map_err(runtime_error)?;
                }
            }
        }
    }
    Ok(())
}

/* Released ui/aui_ctp2/radarmap.cpp::DrawThis -> UpdateMap -> RenderViewRect
 * retains terrain and the white viewport within controlpanel.ldl::RadarWindow.
 * RadarMap. This client's existing yellow5x5 selected-unit marker is an explicit
 * integration addition, not claimed retail content. Share its SAME known-cell
 * gate/projection/2px offsets with damage inspection; no art/layout/scaling or
 * input/authority changes, and never infer a hidden cell from selection alone.
 */
/// Exact existing selected marker geometry/knowledge, shared with damage inspection.
pub(in crate::gameplay::runtime) fn marker(state:&GameState,projection:Projection)->Option<Rect> {
    state.selected_unit().filter(|unit|state.tile(unit.position).is_some_and(|tile|tile.fog!=FogState::Hidden)).map(|unit| {
        let (x,y)=projection.pixel(unit.position);Rect::new(x.saturating_sub(2_i32),y.saturating_sub(2_i32),5_u32,5_u32)
    })
}

/// Actual viewport and known selected position, clipped to the radar interior.
fn draw_markers(
    canvas: &mut Canvas<Window>,
    state: &GameState,
    camera: &Camera,
    projection: Projection,
    textures:Option<&GameplayTextures<'_>>,
) -> Result<(), GameplayError> {
    let retained=if let Some(textures)=textures {crate::gameplay::runtime::textures::retained::outline::draw(canvas,textures,crate::gameplay::runtime::layout::radar_map_rect(),projection.viewports(camera))?}else{false};
    if !retained {draw_viewports(canvas, camera, projection)?;}
    if let Some(bounds)=marker(state,projection) {
        canvas.set_draw_color(Color::RGB(248, 220, 80));
        canvas
            .draw_rect(bounds)
            .map_err(runtime_error)?;
    }
    Ok(())
}
