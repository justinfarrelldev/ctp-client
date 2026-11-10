//! Bottom-left original radar frame, one seven-switch row and knowledge-safe map.

#![expect(
    clippy::default_numeric_fallback,
    reason = "Radar frame offsets are original fixed i32 pixel coordinates"
)]

use super::chrome::{draw_art, draw_art_rect, tiled_ui};
use crate::gameplay::model::{FogState, GameState};
use crate::gameplay::runtime::layout::RADAR_TOOLBAR_HEIGHT;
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
/// Released staggered rectangular chart and screenshot-style duplicate-outline regressions.
#[cfg(test)]
mod retail_tests;

/// Normal-state native source oracle; production also supplies transient switch ownership.
#[cfg(test)]
pub(in crate::gameplay::runtime) fn draw_radar(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera)->Result<(),GameplayError> {draw_radar_with_input(canvas,textures,state,camera,None)}

/// Draws released radar art and its actual transient source switch press.
pub(in crate::gameplay::runtime) fn draw_radar_with_input(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
    pressed:Option<crate::gameplay::model::radar::RadarOption>,
) -> Result<(), GameplayError> {
    let rect = crate::gameplay::runtime::radar::options::window(state);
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
    /* Released ctp2_source/ctp2_code/ui/aui_ctp2/ctp2_Switch.cpp::DrawThis centers the20px
     * upcb20..27 image in each runtime24x20 control (+2x), uses the ON image
     * during grab and bevelwidth3/IsOn, over Pattern::Draw uptg32. Installed
     * controlpanel.ldl::RADARWINDOW_TOGGLE_BUTTON and RadarWindow.TopBorder.
     * Button1..7 establish those images/pattern/bevel. Source first draws its
     * icon then bevel; stock chromakey edges are transparent across that bevel,
     * so the retained common beveled background plus centered icon is identical
     * for all fourteen actual source states (native installed-pixel oracle).
     */
    for (control,off,on) in crate::gameplay::runtime::radar::options::switches(state) {
        let crate::gameplay::runtime::controls::ControlIntent::Radar(option)=control.intent else {continue;};
        let active=pressed==Some(option)||state.filters.radar_options.enabled(option);let target=Rect::new(control.rect.x,control.rect.y,control.rect.width,control.rect.height);
        draw_art_rect(canvas,textures,if active {"radar-on"}else{"radar-off"},target)?;
        draw_art(canvas,textures,if active {on}else{off},target.x().saturating_add(2_i32),target.y())?;
    }
    /* radarwindow.cpp::radarwindow_Initialize binds Button1..7 in the single
     *36px TopBorder from controlpanel.ldl. The former second row duplicated
     * Trade/Terrain icons without source controls. No copied/changed art or
     * global scaling; the174px chart remains at its established anchor.
     */
    if state.filters.radar_options.minimized {Ok(())}else{draw_chart(canvas, Some(textures), state, camera, inner)}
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
            let content=crate::gameplay::runtime::textures::radar::uncached_content(state,projection);
            for y in rect.y()..rect.bottom() {draw_row(canvas,state,projection,rect,y,&content)?;}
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
     * Shared Projection restores the released staggered rectangular row layout.
     * Sample each pixel's exact inverse cell (including remembered terrain),
     * never paint oversized cell rectangles into hidden neighbors. Row runs
     * bound work to 174x174 even when world dimensions exceed radar resolution.
     */
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.fill_rect(rect).map_err(runtime_error)?;
    let Some(projection) = Projection::new(state) else {
        return Ok(());
    };
    let content=crate::gameplay::runtime::textures::radar::uncached_content(state,projection);
    for y in rect.y()..rect.bottom() {
        draw_row(canvas, state, projection, rect, y,&content)?;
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
    content:&crate::gameplay::runtime::radar::content::Contents,
) -> Result<(), GameplayError> {
    let mut start = rect.x();
    let mut color = Color::RGB(0, 0, 0);
    for x in rect.x()..=rect.right() {
        let next = if x == rect.right() {
            Color::RGB(0, 0, 0)
        } else {
            let [red,green,blue]=crate::gameplay::runtime::textures::radar::uncached_pixel(state,projection,x,y,content);Color::RGB(red,green,blue)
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

/// Draw original real white edges; supported wrap seams are deliberately open.
fn draw_viewports(canvas:&mut Canvas<Window>,camera:&Camera,projection:Projection)->Result<(),GameplayError> {
    /* Released RadarMap::RenderViewRect's eight lines represent ONE map view,
     * not every periodic map copy. Source seam fragments omit artificial
     * closing edges; ViewRect::lines is shared with the retained native mask.
     */
    canvas.set_draw_color(Color::RGB(255_u8,255_u8,255_u8));
    for view in projection.viewports(camera) {canvas.fill_rects(&view.lines()).map_err(runtime_error)?;}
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
