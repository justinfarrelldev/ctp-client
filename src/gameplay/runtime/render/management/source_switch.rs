//! Exact source cargo switch texture plus normal source label ownership.
use super::{
    Canvas, Font, GameplayError, GameplayTextures, ManagerWidget, Window, art_name, labels, rect,
    runtime_error,
};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/ctp2_Switch.cpp::DrawThis and
 * ctp2_Switch.h defaultbevel2 compose Icon then shade actual surface edges.
 * Installed controlpanel.ldl::TransportSelect.Cargo0..4 has no PatternBase
 * bitmap: the descriptor's immutable upfg53 crop is the underlying surface.
 * textures/source_switch.rs caches exact pixels without framebuffer readback.
 */
/// Source composition is retained; no native gray/orange replacement or scaling.
pub(super) fn draw(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    widget: &ManagerWidget,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    let background = widget
        .node
        .field("source-switch-background")
        .ok_or_else(|| runtime_error("Missing source switch background".to_owned()))?;
    let coordinate = |key| {
        widget
            .node
            .integer(key)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| runtime_error(format!("Invalid source switch {key}")))
    };
    let bounds = rect(widget);
    let area = (
        coordinate("source-switch-x")?,
        coordinate("source-switch-y")?,
        bounds.width(),
        bounds.height(),
    );
    let icon = widget.node.field("image0").map(art_name);
    let bevel = u32::try_from(widget.node.integer("bevelwidth").unwrap_or(2_i32))
        .map_err(|error| runtime_error(error.to_string()))?;
    if let Some(texture) =
        textures.source_switch(background, area, icon.as_deref(), (bevel, widget.selected))?
    {
        canvas.copy(texture, None, bounds).map_err(runtime_error)?;
    }
    labels::draw(canvas, widget, font)
}
