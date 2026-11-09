//! Ground rendering and tile-local fog, using original CTP2 diamond coverage.

use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use super::actors::{FrameGoods, draw_settlement_preview};
use crate::gameplay::runtime::actor_hits::ActorHit;
use super::cities::draw_cities;
use super::{draw_tile_diamond, tile_color};
use crate::gameplay::assets::tile::{TILE_PIXEL_HEADROOM, TILE_PIXEL_HEIGHT, TILE_PIXEL_WIDTH};
use crate::gameplay::model::{FogState, GameState, TerrainKind};
use crate::gameplay::runtime::textures::GameplayTextures;
use crate::gameplay::runtime::{
    Camera, MovementInputState,
};
use crate::gameplay::{GameplayError, runtime_error};

/// Unretained reference route preserves independent pixel/work comparisons.
#[cfg(test)]
pub(in crate::gameplay::runtime) fn draw_map(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    view: &Camera,
    input: &MovementInputState,
) -> Result<(), GameplayError> {
    draw_ground(canvas,textures,state,view)?;
    draw_static_objects(canvas,textures,state,view)?;
    super::actors::draw_reference(canvas,textures,state,view,input)?;
    for instance in view.copies() {super::actors::draw_city_selection(canvas,textures,state,&instance)?;}
    Ok(())
}

/// Production world-aligned terrain survives pan; objects keep original paint order.
#[cfg(test)]
pub(in crate::gameplay::runtime) fn draw_map_retained(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&Camera,input:&MovementInputState)->Result<(),GameplayError> {
    draw_map_presented(canvas,textures,state,view,input).map(|_targets|())
}
/// Paint the same source layers and return only their actual successful actor descriptors.
pub(super) fn draw_map_presented(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&Camera,input:&MovementInputState)->Result<Vec<ActorHit>,GameplayError> {
    /* Released gfx/tilesys/tiledmap.cpp::TiledMap::RepaintTiles paints a retained
     * map surface; UnitActor/GoodActor painting is separate. Keep source painter
     * order/black backdrop/full native density, but skip unchanged terrain work.
     * Actual state/camera/transform equality (not server revision) invalidates;
     * observed server changes remain authoritative. No LDL or scaling changes.
     */
    crate::gameplay::runtime::textures::retained::landscape::draw(canvas,textures,state,view,|target,textures,local|draw_ground(target,textures,state,local))?;
    draw_static_objects(canvas,textures,state,view)?;
    draw_map_actors(canvas,textures,state,view,input)
}

/// Ground/observations in original painter order; no animated objects or captions.
fn draw_ground(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&Camera)->Result<(),GameplayError> {
    // This borrowed frame cannot change during drawing. Validate exact source
    // index dependencies once here, never repeatedly for every visible cell.
    if let Some(viewer) = state.viewer.as_ref() {
        textures.observe_tiles(viewer);
    }
    // Painter order follows screen depth, not map row-major storage. Terrain
    // hats can overhang their neighbors and must never be erased by a back row.
    /* Released TiledMap::CalculateWrap/CalculateHatWrap (gfx/tilesys/tiledmap.cpp)
     * draw the opposite-edge tile's own art. Enumerate signed visible instances
     * globally in depth order, retaining canonical fog/texture/cache identities;
     * no LDL geometry, scaling or hidden map facts are changed here.
     */
    for (point, instance) in view.visible_tiles(state) {
        let camera = &instance;
        let Some(tile) = state.tile(point) else {
            continue;
        };
        let (screen_x, screen_y) = camera.tile_to_screen(point);
        let target = Rect::new(
            screen_x,
            screen_y,
            camera.tile_width(),
            camera.tile_height(),
        );
        if target.x() >= crate::gameplay::display::map_signed().0
            || target.y() >= crate::gameplay::display::map_signed().1
            || target.right() <= 0_i32
            || target.bottom() <= 0_i32
        {
            continue;
        }
        let fog =
            if state.filters.fog_of_war || (state.authoritative && tile.fog == FogState::Hidden) {
                tile.fog
            } else {
                FogState::Visible
            };
        if fog == FogState::Hidden {
            // Unknown land is an opaque ground diamond, not a dim preview
            // of the terrain or a black mountain-shaped information leak.
            if !draw_cached_hidden(canvas,textures,camera,screen_x,screen_y)? {
                draw_fallback_tile(canvas,camera,tile.terrain,screen_x,screen_y,FogState::Hidden)?;
            }
            continue;
        }
        if let Some(texture) = textures.prepared_terrain_texture(state, point)? {
            // Cached fog variants reproduce the source 16/32 packed-channel
            // blend while preserving diamond/hat alpha. Never shade a tile's
            // whole bounding rectangle or mutate a shared texture's tint.
            canvas.copy(texture, None, target).map_err(runtime_error)?;
        } else {
            draw_fallback_tile(canvas, camera, tile.terrain, screen_x, screen_y, fog)?;
        }
        if state.filters.grid {
            draw_tile_diamond(canvas, camera, screen_x, screen_y, Color::RGB(20, 20, 20))?;
        }
        super::observations::draw_prepared(canvas, textures, state, camera, point)?;
    }
    Ok(())
}

/// These recipes consume only immutable model/camera inputs (no animation clock).
/// Preserve per-copy goods -> city art -> settler preview before animated units.
fn draw_static_objects(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&Camera)->Result<(),GameplayError> {
    let copies = view.copies();
    let mut goods = FrameGoods::new(state);
    for instance in &copies {
        goods.draw(canvas, textures, instance)?;
        draw_cities(canvas, textures, state, instance)?;
        draw_settlement_preview(canvas,textures, state, instance)?;
    }
    Ok(())
}

/// Unit poses/sequences and selection overlays still sample every presented frame.
fn draw_map_actors(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&Camera,input:&MovementInputState)->Result<Vec<ActorHit>,GameplayError> {
    let targets=super::actors::draw_presented(canvas,textures,state,view,input)?;
    for instance in view.copies() {
        super::actors::draw_city_selection(canvas, textures, state, &instance)?;
    }
    Ok(targets)
}

/// Uses a retained exact hidden-ground raster when the native transform is pixel-aligned.
fn draw_cached_hidden(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,camera:&Camera,x:i32,y:i32)->Result<bool,GameplayError> {
    /* Released gfx/tilesys/tiledmap.cpp::TiledMap::BlackTile and
     * tileutils.cpp::tileutils_BorkifyTile establish opaque black ground and
     * staircase coverage (see textures/hidden_ground.rs). Keep the same painter
     * position/order/headroom and nearest integer zoom; no LDL/input/scaling or
     * known/explored art changes. Fractional native densities and unusual draw
     * blending retain the original scanlines: a resampled alpha edge/additive
     * copy is not assumed equivalent to separately transformed fill rectangles.
     */
    let scale=canvas.scale();
    // Recognize exact1x..4x native densities without lossy float casts. Other
    // densities keep scanlines; this is NOT a UI-scale clamp or resampling rule.
    let density=|value:f32|(1_u16..=4_u16).find(|factor|f32::from(*factor).to_bits()==value.to_bits()).map(u32::from);
    let Some((density_x,density_y))=density(scale.0).zip(density(scale.1)) else {return Ok(false);};
    if !matches!(canvas.blend_mode(),sdl2::render::BlendMode::None|sdl2::render::BlendMode::Blend) {return Ok(false);}
    let zoom=camera.tile_width().div_euclid(u32::from(TILE_PIXEL_WIDTH));
    let Some(texture)=textures.hidden_ground_texture((zoom.saturating_mul(density_x),zoom.saturating_mul(density_y)))? else {return Ok(false);};
    canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));
    canvas.copy(texture,None,Rect::new(x,y,camera.tile_width(),camera.tile_height())).map_err(runtime_error)?;
    Ok(true)
}

#[cfg(test)]
mod tests;
/// Native storage recycling must preserve queued original source pixels.
#[cfg(test)]
mod pool_tests;

/// Draws fallback ground when original tiles are unavailable.
fn draw_fallback_tile(
    canvas: &mut Canvas<Window>,
    camera: &Camera,
    terrain: TerrainKind,
    screen_x: i32,
    screen_y: i32,
    fog: FogState,
) -> Result<(), GameplayError> {
    let color = tile_color(terrain);
    let mut pixel = [color.r, color.g, color.b, 255_u8];
    match fog {
        FogState::Visible => {}
        FogState::Explored => crate::gameplay::assets::pixel::shade_explored(&mut pixel, true),
        FogState::Hidden => pixel = [0_u8, 0_u8, 0_u8, 255_u8],
    }
    canvas.set_draw_color(Color::RGBA(pixel[0], pixel[1], pixel[2], pixel[3]));
    let zoom = camera.tile_width().div_euclid(u32::from(TILE_PIXEL_WIDTH));
    let scale = i32::try_from(zoom).map_or(1_i32, |value| value);
    let width = i32::from(TILE_PIXEL_WIDTH);
    let height = i32::from(TILE_PIXEL_HEIGHT);
    let half_height = height.div_euclid(2_i32);
    // Use the original ground raster from tileutils_BorkifyTile, including its
    // two-pixel staircase edges. A shrunken rectangle leaves holes between cells;
    // stretching a full rectangle instead would paint into neighbors/headroom.
    for row in 0_i32..height {
        let inset = if row < half_height {
            half_height
                .saturating_sub(1_i32)
                .saturating_sub(row)
                .saturating_mul(2_i32)
        } else {
            row.saturating_sub(half_height).saturating_mul(2_i32)
        };
        let span_width = u32::try_from(width.saturating_sub(inset.saturating_mul(2_i32)))
            .map_or(0_u32, |value| value);
        canvas
            .fill_rect(Rect::new(
                screen_x.saturating_add(inset.saturating_mul(scale)),
                screen_y.saturating_add(
                    i32::from(TILE_PIXEL_HEADROOM)
                        .saturating_add(row)
                        .saturating_mul(scale),
                ),
                span_width.saturating_mul(zoom),
                zoom,
            ))
            .map_err(runtime_error)?;
    }
    Ok(())
}
