//! Exact GPU-only radar damage within retained full-density UI pixels.
use super::{super::GameplayTextures,outline,Transform};
use crate::gameplay::{GameplayError,runtime_error,model::GameState,runtime::{Camera,radar::{Projection,viewport::ViewRect}},ui_model::InGameUiModel};
use sdl2::{render::{Canvas,BlendMode},video::Window};
/// Conservative unobscured original HUD only; modal/manager lifecycle keeps ordinary paint.
pub(super) fn unobscured(state:&GameState,view:&InGameUiModel)->bool {
    let extent=crate::gameplay::display::size();
    extent.0>=800_u32&&extent.1>=600_u32&&state.filters.radar&&!state.filters.radar_options.minimized&&state.popups.is_empty()&&view.management.view.is_none()&&view.open_menu.is_none()&&view.context.is_none()&&view.map_info.is_none()&&view.great_library.is_none()&&view.operation.is_none()&&view.battle.is_none()&&view.messages.selected.is_none()
}
/// Restores old/new outline damage from retained GPU terrain, then original live markers.
pub(super) fn apply(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&InGameUiModel,camera:&Camera,previous:&[ViewRect])->Result<bool,GameplayError> {
    repair(canvas,textures,state,view,camera,Some(previous))
}
/// Changed exact chart colors/domain/marker repair only the original174x174 interior.
pub(super) fn chart(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&InGameUiModel,camera:&Camera)->Result<bool,GameplayError> {
    repair(canvas,textures,state,view,camera,None)
}
/// None requests complete chart damage; otherwise repair the exact old/new outline union.
fn repair(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,view:&InGameUiModel,camera:&Camera,previous:Option<&[ViewRect]>)->Result<bool,GameplayError> {
    if !unobscured(state,view)||!matches!(canvas.blend_mode(),BlendMode::None|BlendMode::Blend) {return Ok(false);}
    let plot=crate::gameplay::runtime::layout::radar_map_rect();
    let damage=if let Some(previous)=previous {
        let Some(projection)=Projection::new(state) else{return Ok(false);};if !textures.radar.is_prepared(projection) {return Ok(false);}
        let current=outline::runs(&projection.viewports(camera),plot);let old=outline::runs(previous,plot);
        if current==old {return Ok(true);}
        let Some(damage)=current.iter().chain(&old).copied().reduce(|bounds,rect|bounds.union(rect)).and_then(|bounds|bounds.intersection(plot)) else{return Ok(true);};damage
    }else {plot};
    let (_,density)=crate::gameplay::runtime::ui_layer::raster_extent(crate::gameplay::display::size(),canvas.scale(),crate::gameplay::display::scale().percent())?;
    let before=Transform::capture(canvas)?;let color=canvas.draw_color();let Some(mut layer)=textures.ui_layer.take() else{return Ok(false);};let mut painted=Ok(());
    /* ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::DrawThis ->
     * UpdateMap copies retained terrain then RenderViewRect; installed
     * ctp2/ctp2_data/english/uidata/layouts/controlpanel.ldl::RadarWindow.RadarMap
     * establishes the SAME opaque174x174 chart. Restore the bounded union of
     * old/new white pixels, or the full chart interior after actual sampled
     * terrain/domain/selected-marker changes, IN the existing same-density HUD
     * target. Then run the unchanged terrain/marker painter clipped to that
     * damage, not unrelated panel/menu/stat controls. This keeps
     * final fractional filtering, selected marker, alpha and overlay order exact.
     * Source HUD controls/fonts do not repaint, no CPU readback/upload stalls,
     * separate alpha-outline approximation, deferred camera step or new scaling.
     * Nonplain/overlapping/modal UI keeps full original composition.
     */
    let switched=canvas.with_texture_canvas(&mut layer,|target| {
        painted=target.set_logical_size(0_u32,0_u32).map_err(|error|runtime_error(error.to_string())).and_then(|()|target.set_scale(density,density).map_err(runtime_error)).and_then(|()| {
            target.set_viewport(None);target.set_clip_rect(damage);target.set_blend_mode(before.blend);
            crate::gameplay::runtime::render::radar::draw_chart(target,Some(textures),state,camera,plot)
        });
    }).map_err(|error|runtime_error(error.to_string()));
    let restored=before.apply(canvas);canvas.set_draw_color(color);textures.ui_layer=Some(layer);switched.and(painted).and(restored)?;Ok(true)
}
/// Whole-native-frame comparisons against original radar/SDL lines/fractional UI copy.
#[cfg(test)]
mod tests;
