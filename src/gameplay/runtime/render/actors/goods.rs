//! Frame-local permitted resource preparation, never a world/authority cache.
use alloc::collections::BTreeMap;
use sdl2::{rect::Rect, render::Canvas, video::Window};
use crate::gameplay::{GameplayError, runtime_error};
use crate::gameplay::model::{FogState, GameState, MapPoint};
use crate::gameplay::runtime::{Camera, textures::{GameplayTextures, GoodRecipe}};

/// One actual permitted model cell, borrowed only for its immutable render frame.
struct GoodCell<'frame> {
    /// Canonical cell, not a repeated display-domain identity.
    point: MapPoint,
    /// Explicit actual model good ID, never inferred from terrain.
    id: &'frame str,
    /// Exact current fog preference and remembered status.
    explored: bool,
}

/// Sparse painter-ordered cells and lazy art recipes reused across camera copies.
pub(in crate::gameplay::runtime::render) struct FrameGoods<'frame> {
    /// Only known non-hidden deposits; order matches the former whole-world loop.
    cells: Vec<GoodCell<'frame>>,
    /// Session art metadata only; no world/visibility result persists beyond a frame.
    recipes: BTreeMap<(&'frame str, bool), Option<GoodRecipe>>,
}

impl<'frame> FrameGoods<'frame> {
    /// Scans the actual immutable model once; no asset loads or errors move earlier.
    pub(in crate::gameplay::runtime::render) fn new(state: &'frame GameState) -> Self {
        let cells = crate::gameplay::runtime::view::painter_order(state.width, state.height).filter_map(|point| {
            let tile = state.tile(point).filter(|tile| tile.fog != FogState::Hidden)?;
            Some(GoodCell { point, id: tile.good_id.as_deref()?, explored: state.filters.fog_of_war && tile.fog == FogState::Explored })
        }).collect();
        Self { cells, recipes: BTreeMap::new() }
    }

    /// Keeps FIRST-use loader/errors and per-copy painter/layer order unchanged.
    pub(in crate::gameplay::runtime::render) fn draw(&mut self, canvas: &mut Canvas<Window>, textures: &mut GameplayTextures<'_>, camera: &Camera) -> Result<(), GameplayError> {
        /* Released gfx/spritesys/goodactor.cpp::GoodActor::Draw supplies actor
         * center offsets and fogged shading to GoodSpriteGroup::Draw. Keep that
         * same actual SPR extent/hotpoint, never terrain bounds or guessed padding.
         * These recipes only reuse permitted artwork; they do not discover goods.
         * No LDL/control/scaling change, and no original paintTwice/frame identity
         * shortcut: every currently visible copy is still composited each frame.
         */
        let region = DrawRegion::from_canvas(canvas);
        let zoom = i32::try_from(camera.tile_width()).map_or(1_i32, |value| value.div_euclid(94));
        for cell in &self.cells {
            let Some(recipe) = cached_recipe(&mut self.recipes, cell.id, cell.explored, || textures.good_recipe(cell.id, cell.explored))? else { continue; };
            let (width, height) = recipe.dimensions();
            let target = super::unit_target_rect(width, height, recipe.hotpoint(), camera.tile_to_screen(cell.point), zoom);
            draw_in_region(region, target, || {
                let actor = textures.loaded_good_texture(recipe).ok_or_else(|| runtime_error("prepared resource art unavailable".to_owned()))?;
                canvas.copy(&actor.texture, None, target).map_err(runtime_error)
            })?;
        }
        Ok(())
    }
}

/// Native copy bounds, with uncertainty distinct from an explicitly empty region.
#[derive(Clone, Copy)]
enum DrawRegion {
    /// Non-unit scale/unknown conversion must keep ordinary SDL clipping.
    Uncertain,
    /// Explicit native viewport and clip have no intersection.
    Empty,
    /// Exact native destination coordinates relative to the current viewport.
    Bounds(Rect),
}

impl DrawRegion {
    /// SDL destinations/clip are viewport-relative; only unit scale admits this proof.
    fn from_canvas(canvas: &Canvas<Window>) -> Self {
        let (scale_x, scale_y) = canvas.scale();
        if scale_x.to_bits() != 1.0_f32.to_bits() || scale_y.to_bits() != 1.0_f32.to_bits() { return Self::Uncertain; }
        let viewport = canvas.viewport();
        let bounds = Rect::new(0, 0, viewport.width(), viewport.height());
        canvas.clip_rect().map_or(Self::Bounds(bounds), |clip| bounds.intersection(clip).map_or(Self::Empty, Self::Bounds))
    }
}

/// Injectable copy-work boundary; exact full exclusion alone can omit a draw.
fn draw_in_region(region: DrawRegion, target: Rect, draw: impl FnOnce() -> Result<(), GameplayError>) -> Result<(), GameplayError> {
    let visible = match region {
        DrawRegion::Uncertain => true,
        DrawRegion::Empty => false,
        DrawRegion::Bounds(bounds) => bounds.has_intersection(target),
    };
    if visible { draw() } else { Ok(()) }
}

/// Memoizes immutable art recipes for one actual frame; errors are never entries.
fn cached_recipe<'id, Recipe: Copy, Error>(
    cache: &mut BTreeMap<(&'id str, bool), Option<Recipe>>,
    id: &'id str,
    explored: bool,
    resolve: impl FnOnce() -> Result<Option<Recipe>, Error>,
) -> Result<Option<Recipe>, Error> {
    if let Some(recipe) = cache.get(&(id, explored)) { return Ok(*recipe); }
    let recipe = resolve()?;
    cache.insert((id, explored), recipe);
    Ok(recipe)
}

#[cfg(test)]
mod tests;
