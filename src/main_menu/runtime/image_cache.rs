//! Original menu artwork owned by one renderer/installation session.
use alloc::rc::Rc;
use core::cell::RefCell;
use std::path::{Path,PathBuf};
use sdl2::{render::{Texture,TextureCreator},video::WindowContext};
use crate::{display::asset_memo::Memo,main_menu::{MainMenuError,MenuAssetReference}};
use super::{assets::{RgbaImage,create_texture_from_rgba,load_rim_rgba_entry},runtime_error,BUTTON_CHROMA_KEY,SHELL_ART_ARCHIVE};

/// Immutable installed sources and their renderer-bound uploads; never game facts.
pub(super) struct ImageCache<'texture> {
    /// Correct creator lifetime for every retained texture, with no raw/lifetime erasure.
    creator:&'texture TextureCreator<WindowContext>,
    /// Read-only installation identity; a new session gets an independent cache.
    root:PathBuf,
    /// Bounded successful and negative lookup results, keyed by exact source policy.
    images:RefCell<Memo<Texture<'texture>,MainMenuError>>,
}
impl<'texture> ImageCache<'texture> {
    /// Binds a cache to the same installation and SDL renderer as the menu owner.
    pub(super) fn new(creator:&'texture TextureCreator<WindowContext>,root:&Path)->Self {
        Self {creator,root:root.to_path_buf(),images:RefCell::new(Memo::default())}
    }
    /// Retains a source background/pattern with its original chroma interpretation.
    pub(super) fn asset(&self,asset:&MenuAssetReference)->Result<Rc<Texture<'texture>>,MainMenuError> {
        self.asset_using(asset,None,||load_rim_rgba_entry(&self.root,asset.archive_relative_path,asset.entry_name,None))
    }
    /// Retains an LDL control image using the original packed-art chroma rule.
    pub(super) fn ldl(&self,name:&str)->Result<Rc<Texture<'texture>>,MainMenuError> {
        let entry=ldl_entry(name);
        self.load(SHELL_ART_ARCHIVE,&entry,Some(BUTTON_CHROMA_KEY),||load_rim_rgba_entry(&self.root,SHELL_ART_ARCHIVE,&entry,Some(BUTTON_CHROMA_KEY)))
    }
    /// Injectable decode seam proves that warm requests skip BOTH decode and upload.
    fn asset_using(&self,asset:&MenuAssetReference,chroma:Option<(u8,u8,u8)>,load:impl FnOnce()->Result<RgbaImage,MainMenuError>)->Result<Rc<Texture<'texture>>,MainMenuError> {
        self.load(asset.archive_relative_path,asset.entry_name,chroma,load)
    }
    /// Cache identity includes archive and chroma policy, never only the RIM basename.
    fn load(&self,archive:&str,entry:&str,chroma:Option<(u8,u8,u8)>,load:impl FnOnce()->Result<RgbaImage,MainMenuError>)->Result<Rc<Texture<'texture>>,MainMenuError> {
        /* Released ctp2_source/ctp2_code/ui/interface/{spscreen,spnewgamescreen}.cpp
         * initialize their LDL hierarchy once; ui/aui_common/aui_imagelist.cpp::
         * aui_ImageList::aui_ImageListInfo::Load and aui_ui.h::LoadImage retain
         * native image owners. Installed ctp2/ctp2_data/english/uidata/layouts/
         * spnewgame.ldl::SPWindow.Background establishes upsg002; SPNewGameWindow
         * and ctp_template.ldl supply control/image-set inheritance. Existing
         * client shell/new_game.rs::new_game_screen's upsg003 choice is preserved,
         * not newly certified as an installed LDL rule. Preserve all existing asset
         * choices, source-size tiling, chroma, alpha and fallback behavior. Only
         * their ownership changes: no per-paint archive parse/RIM decode/streaming
         * upload. Negative results last for this session (no asset hot-reload UI
         * exists); a new installation/renderer owner starts cold. Bounded LRU
         * eviction/oversized sources retain ordinary loading/error semantics.
         */
        let key=format!("{archive}:{}:{chroma:?}",entry.to_ascii_lowercase());
        self.images.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?.get(key,|| {
            let image=load()?;create_texture_from_rgba(self.creator,&image)
        },|texture| {
            let size=texture.query();usize::try_from(size.width).unwrap_or(usize::MAX).saturating_mul(usize::try_from(size.height).unwrap_or(usize::MAX)).saturating_mul(4_usize)
        })
    }
}
/// Converts only the final original LDL TGA suffix to the packed RIM entry.
pub(super) fn ldl_entry(name:&str)->String {
    let lower=name.to_ascii_lowercase();lower.strip_suffix(".tga").map_or_else(||lower.clone(),|stem|format!("{stem}.rim"))
}

#[cfg(test)]
mod tests;
