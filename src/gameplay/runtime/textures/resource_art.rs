//! Exact cached resource sprite metadata, not deposit locations or action permission.
use super::{GameplayTextures, SpriteTexture, texture_from_frame};
use crate::gameplay::{GameplayError, asset_error};
use crate::gameplay::assets::goods;

/// Copyable recipe bound to immutable art in this rendering session.
#[derive(Clone, Copy, Debug)]
pub(in crate::gameplay::runtime) struct GoodRecipe {
    /// Actual installed sprite/shading cache key.
    key: (u16, bool),
    /// Actual uploaded dimensions, never a guessed tile-sized bound.
    dimensions: (u32, u32),
    /// Actual SPR anchor, including oversized overhangs.
    hotpoint: (i32, i32),
}

impl GoodRecipe {
    /// Exact source dimensions for ordinary actor target geometry.
    pub(in crate::gameplay::runtime) const fn dimensions(self) -> (u32, u32) { self.dimensions }
    /// Exact source hotspot for ordinary actor target geometry.
    pub(in crate::gameplay::runtime) const fn hotpoint(self) -> (i32, i32) { self.hotpoint }
}

impl<'texture> GameplayTextures<'texture> {
    /// Resolves/loads on FIRST actual use, retaining the original loader/error order.
    pub(in crate::gameplay::runtime) fn good_recipe(&mut self, good_id: &str, explored: bool) -> Result<Option<GoodRecipe>, GameplayError> {
        let Some(id) = self.goods_ids.get(&good_id.to_ascii_uppercase()).copied() else { return Ok(None); };
        let Some(creator) = self.creator else { return Ok(None); };
        let key = (id, explored);
        if let alloc::collections::btree_map::Entry::Vacant(entry) = self.goods.entry(key) {
            let sprite = goods::load_good_sprite(&self.root, id)?;
            let mut frame = sprite.actions.into_iter().find_map(|action| action.frames.into_iter().next())
                .ok_or_else(|| asset_error(format!("resource sprite {id} has no idle frame")))?;
            if explored { crate::gameplay::assets::pixel::shade_explored(&mut frame.rgba, true); }
            entry.insert(texture_from_frame(creator, &frame)?);
        }
        Ok(self.goods.get(&key).map(|actor| {
            let size = actor.texture.query();
            GoodRecipe { key, dimensions: (size.width, size.height), hotpoint: actor.hotpoint }
        }))
    }

    /// The session never evicts or mutates resource art while painting a frame.
    pub(in crate::gameplay::runtime) fn loaded_good_texture(&self, recipe: GoodRecipe) -> Option<&SpriteTexture<'texture>> {
        self.goods.get(&recipe.key)
    }

    /// Former lookup API retained for an independent old-loop drawing oracle.
    #[cfg(test)]
    pub(in crate::gameplay::runtime) fn good_texture(&mut self, good_id: &str, explored: bool) -> Result<Option<&SpriteTexture<'texture>>, GameplayError> {
        let Some(recipe) = self.good_recipe(good_id, explored)? else { return Ok(None); };
        Ok(self.loaded_good_texture(recipe))
    }

    /// Installs only generated in-memory art for fileless renderer regressions.
    #[cfg(test)]
    pub(in crate::gameplay::runtime) fn install_good_for_test(
        &mut self,
        creator: &'texture sdl2::render::TextureCreator<sdl2::video::WindowContext>,
        id: &str,
        key: (u16, bool),
        sprite: SpriteTexture<'texture>,
    ) {
        self.creator = Some(creator);
        self.goods_ids.insert(id.to_ascii_uppercase(), key.0);
        self.goods.insert(key, sprite);
    }
}
