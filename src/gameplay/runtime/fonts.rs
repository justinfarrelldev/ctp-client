//! Session-owned source fonts: correct faces/sizes without leaks or per-frame loading.

use crate::gameplay::assets::layout::LayoutNode;
use crate::gameplay::ui_model::management::{ManagementUi, typography::SourceFont};
use crate::gameplay::{GameplayError, runtime_error};

/// Shared licensed-system/opted-in installation policy for all gameplay text.
pub(super) mod discovery;
/// Source metrics plus bounded session-owned output-density faces.
pub(super) mod density;
/// Safe non-owning retained-layer font epoch keys.
pub(super) mod retention;
pub(super) use density::Font;
/// Fileless installation-first/font-name path-boundary regressions.
#[cfg(test)]
mod discovery_tests;
/// Source font/word-geometry agreement without filesystem writes.
#[cfg(test)]
mod tests;
use alloc::collections::BTreeMap;
use sdl2::ttf::{FontStyle, Hinting, Sdl2TtfContext};

/// Loaded once per SDL session/capture; lifetimes enforce shutdown before TTF context.
pub(super) struct ManagementFonts<'ttf> {
    /// Resolved source styles; no raw pointers or globally leaked TTF resources.
    faces: BTreeMap<SourceFont, Font<'ttf, 'static>>,
    /// Runtime-created map labels have their own original Arial string-table face.
    map_key: SourceFont,
}
impl<'ttf> ManagementFonts<'ttf> {
    /// Loads authorized originals or common style-matched system substitutes.
    pub(super) fn load(
        context: &'ttf Sdl2TtfContext,
        ui: &ManagementUi,
    ) -> Result<Self, GameplayError> {
        let mut faces = BTreeMap::new();
        for key in ui.font_keys() {
            let (path, exact) = discovery::find(ui.book.installation_root(), &key)
                .ok_or_else(|| runtime_error(format!("No installed font for {}", key.name)))?;
            if !exact {
                log::warn!(
                    "Source font {} unavailable; using {}. Exact font pixel parity cannot be certified.",
                    key.name,
                    path.display()
                );
            }
            let mut font = Font::load(context, &path, key.pixel_size())
                .map_err(runtime_error)?;
            font.set_hinting(&Hinting::Mono);
            let mut style = FontStyle::NORMAL;
            /* Original ctp2_source/ctp2_code/ui/aui_common/aui_textbase.cpp::
             * TextReloadFont passes explicit flags alongside the named face
             * (ctp_template.ldl::CTP2_STANDARD_FONT and per-control overrides).
             * Exact authorized files retain that behavior; sizes are unchanged.
             * Our open fallback already resolves their combined bold/italic face;
             * synthesizing those flags again would incorrectly double-embolden it.
             */
            if exact && key.bold {
                style |= FontStyle::BOLD;
            }
            if exact && key.italic {
                style |= FontStyle::ITALIC;
            }
            font.set_style(style);
            faces.insert(key, font);
        }
        Ok(Self {
            faces,
            map_key: SourceFont::tiled_map(&ui.book),
        })
    }
    /// Loads and measures once before accepting interactive source-control input.
    pub(super) fn load_measured(
        context: &'ttf Sdl2TtfContext,
        ui: &mut ManagementUi,
    ) -> Result<Self, GameplayError> {
        let fonts = Self::load(context, ui)?;
        fonts.measure(ui);
        Ok(fonts)
    }

    /// Same style for native painting and measured semantic link rectangles.
    pub(super) fn get(&self, key: &SourceFont) -> Option<&Font<'ttf, 'static>> {
        self.faces.get(key)
    }
    /// Warms the pure UI metadata using actual loaded source-style glyph metrics.
    pub(super) fn measure(&self, ui: &mut ManagementUi) {
        ui.measure_source_fonts(
            |key, text| {
                self.get(key)
                    .and_then(|font| font.size_of(text).ok())
                    .map_or(0_u32, |size| size.0)
            },
            |key| {
                self.get(key)
                    .and_then(|font| u32::try_from(font.height()).ok())
                    .unwrap_or(16_u32)
            },
        );
    }
    /// Query typing/pointer prefix measurements use the actual field style too.
    pub(super) fn measure_query(&self, ui: &mut ManagementUi) {
        let key = ui
            .layouts
            .get(&crate::gameplay::ui_model::management::ManagerKind::Library)
            .and_then(|root| root.child("SearchWord"))
            .map_or_else(SourceFont::default, SourceFont::from_node);
        if let Some(font) = self.get(&key) {
            ui.measure_query(|text| font.size_of(text).map_or(0_u32, |size| size.0));
        }
    }
}

/// Borrowed frame font choices keep legacy map/HUD drawing unchanged.
#[derive(Clone, Copy)]
pub(super) struct RenderFonts<'draw, 'ttf, 'rwops> {
    /// Existing gameplay font for map/panel and explicit bitmap-only tests.
    pub body: Option<&'draw Font<'ttf, 'rwops>>,
    /// Source controls use the session's actual per-control font styles.
    pub management: Option<&'draw ManagementFonts<'ttf>>,
}
impl<'draw, 'ttf, 'rwops> From<Option<&'draw Font<'ttf, 'rwops>>>
    for RenderFonts<'draw, 'ttf, 'rwops>
{
    fn from(body: Option<&'draw Font<'ttf, 'rwops>>) -> Self {
        Self {
            body,
            management: None,
        }
    }
}
impl<'draw, 'ttf, 'rwops> RenderFonts<'draw, 'ttf, 'rwops> {
    /// Immutable resource epochs invalidate composed text after replacement/mutation.
    pub(super) fn retention_key(self)->Vec<retention::Stamp> {
        let mut keys=Vec::new();
        if let Some(font)=self.body {keys.push(font.retention_stamp());}
        if let Some(fonts)=self.management {keys.extend(fonts.faces.values().map(Font::retention_stamp));}
        keys
    }
    /// Native raster addresses are only reusable across frames WITH these owner epochs.
    pub(super) fn raster_epoch_keys(self)->Vec<(usize,retention::Stamp)> {
        let mut keys=Vec::new();
        if let Some(font)=self.body {keys.extend(font.raster_keys().map(|key|(key,font.retention_stamp())));}
        if let Some(fonts)=self.management {for font in fonts.faces.values() {keys.extend(font.raster_keys().map(|key|(key,font.retention_stamp())));}}
        keys
    }
    /// Identities of live immutable roots held by the typed raster-frame scope.
    pub(super) fn raster_font_keys(self) -> Vec<usize> {
        let mut keys = Vec::new();
        if let Some(font) = self.body { keys.extend(font.raster_keys()); }
        if let Some(fonts) = self.management {
            keys.extend(fonts.faces.values().flat_map(Font::raster_keys));
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Original `TiledMap` label font, separate from the generic UI body face.
    pub(super) fn map(self) -> Option<&'draw Font<'ttf, 'rwops>> {
        self.management
            .and_then(|fonts| fonts.get(&fonts.map_key))
            .or(self.body)
    }

    /// Native source style when available, or the caller's explicit fallback.
    pub(super) fn control(self, node: &LayoutNode) -> Option<&'draw Font<'ttf, 'rwops>> {
        self.management
            .and_then(|fonts| fonts.get(&SourceFont::from_node(node)))
            .or(self.body)
    }
}
