//! Renderer-owned native layers with conservative exact (not revision-only) dependencies.
use super::GameplayTextures;
use alloc::sync::Arc;
use crate::gameplay::{GameplayError,runtime_error,model::GameState,runtime::Camera};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::{Canvas,Texture,BlendMode},video::Window};

/// All native transform/dependency inputs to ground rasterization.
#[derive(Clone,Copy,PartialEq,Eq)]
struct Transform {
    /// Full active target size, never an internally reduced resolution.
    extent:(u32,u32),
    /// Logical renderer dimensions.
    logical:(u32,u32),
    /// Exact positive/negative floating transform bits, not approximate equality.
    scale:(u32,u32),
    /// Source viewport and clip, in SDL's own coordinate convention.
    viewport:Rect,
    /// Explicit source clipping.
    clip:Option<Rect>,
    /// Draw blending can affect observation primitives.
    blend:BlendMode,
}
impl Transform {
    /// Reads the active target, not only the physical window.
    fn capture(canvas:&Canvas<Window>)->Result<Self,GameplayError> {
        let scale=canvas.scale();
        Ok(Self {extent:canvas.output_size().map_err(runtime_error)?,logical:canvas.logical_size(),scale:(scale.0.to_bits(),scale.1.to_bits()),viewport:canvas.viewport(),clip:canvas.clip_rect(),blend:canvas.blend_mode()})
    }
    /// Whether a physical copy already uses precisely the current renderer space.
    fn native_copy(self)->bool {self.logical==(0_u32,0_u32) && self.scale==(1.0_f32.to_bits(),1.0_f32.to_bits()) && self.clip.is_none() && self.viewport==Rect::new(0_i32,0_i32,self.extent.0,self.extent.1)}
    /// Restores source coordinates after native target switches/compositing.
    fn apply(self,canvas:&mut Canvas<Window>)->Result<(),GameplayError> {
        canvas.set_logical_size(self.logical.0,self.logical.1).map_err(|error|runtime_error(error.to_string()))?;
        canvas.set_scale(f32::from_bits(self.scale.0),f32::from_bits(self.scale.1)).map_err(runtime_error)?;
        canvas.set_viewport(self.viewport);canvas.set_clip_rect(self.clip);canvas.set_blend_mode(self.blend);Ok(())
    }
}
/// Exact model/camera snapshot. Same-revision changes must invalidate too.
struct GroundKey {
    /// Conservative actual state, including all projected observation/terrain inputs.
    state:GameState,
    /// Wrapped/panned/zoomed camera.
    camera:Camera,
    /// Native transform and output size.
    transform:Transform,
}
/// Renderer-owned composed ground. Time-independent city/goods/preview art may join ground; unit poses/labels/cursor stay live.
#[derive(Default)]
struct Ground<'texture> {
    /// Last successful actual inputs.
    key:Option<GroundKey>,
    /// Full-density opaque target.
    target:Option<Texture<'texture>>,
    /// Original painter's final draw color.
    color:Option<Color>,
}
/// Retained layers owned by exactly one GameplayTextures/creator/session.
#[derive(Default)]
pub(super) struct Layers<'texture> {
    /// Native static landscape independently of animated actors.
    ground:Ground<'texture>,
    /// Successful UI target dependencies; the existing native UI surface owns pixels.
    ui:Option<UiKey>,
    /// World-aligned native chunks survive camera translation and unrelated receipts.
    landscape:landscape::Cache<'texture>,
    /// Static tiled chrome survives changed queues/radar/UI values.
    patterns:core::cell::RefCell<patterns::Cache<'texture>>,
    /// Exact current radar outline, independent of HUD values and terrain.
    outline:core::cell::RefCell<outline::Cache>,
    /// Native authored diamond-line pixels, independent of map translation.
    diamonds:core::cell::RefCell<diamonds::Cache<'texture>>,
}
/// Conservative exact UI/renderer/font dependencies, including live battle state.
struct UiKey {
    /// Exact owned received/render state, shared only after full value equality.
    state:Arc<GameState>,
    /// All semantic/hover/query/dialog/battle state.
    ui:crate::gameplay::ui_model::InGameUiModel,
    /// Actual source tip/terrain description, not merely a hovered coordinate.
    footer:String,
    /// Actual rectangular radar projection pixels, not raw map translation.
    viewports:Option<Vec<crate::gameplay::runtime::radar::viewport::ViewRect>>,
    /// Native display/clip/scale/output state.
    transform:Transform,
    /// Virtual UI extent and independent user scaling.
    extent:(u32,u32,u16),
    /// Weak non-ABA font lifetimes/style epochs.
    fonts:Vec<crate::gameplay::runtime::fonts::retention::Stamp>,
    /// Preserve the painter's terminal SDL state on warm copies too.
    color:Color,
    /// Original final primitive blending, independent of the texture's blend mode.
    blend:BlendMode,
}
/// Reuses existing UI pixels while all actual dependencies remain equal.
pub(in crate::gameplay::runtime) fn ui<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,state:&GameState,view:&crate::gameplay::ui_model::InGameUiModel,camera:&Camera,fonts:crate::gameplay::runtime::fonts::RenderFonts<'_, '_, '_>,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    if textures.creator.is_none() {return crate::gameplay::runtime::ui_layer::draw(canvas,textures,paint);}
    let transform=Transform::capture(canvas)?;let size=crate::gameplay::display::size();
    let extent=(size.0,size.1,crate::gameplay::display::scale().percent());let font_key=fonts.retention_key();
    // Only radar reads camera within this UI painter. Reuse HUD until the exact
    // RadarMap::RenderViewRect-derived rectangles change; units/cursor stay live.
    let viewports=state.filters.radar.then(||crate::gameplay::runtime::radar::Projection::new(state).map(|projection|projection.viewports(camera))).flatten();
    /* Actual HUD camera/status damage must repaint, but cannot repeatedly
     * deep-clone the unchanged authoritative rules/tile projection. Retain the
     * same immutable owned snapshot ONLY after exact full value equality.
     * New receipts/metadata still capture independent state; no revision,
     * address, TTL or stale-authorization shortcut. This changes ownership,
     * not render/LDL geometry, colors, inputs, density or draw order.
     */
    let snapshot=textures.retained.ui.as_ref().filter(|key|key.state.as_ref()==state).map(|key|Arc::clone(&key.state));
    let footer=view.footer_status(state).into_owned();let mut camera_changed=false;
    let mut warm=textures.ui_layer.is_some() && textures.retained.ui.as_mut().is_some_and(|key| {
        /* render.rs::draw_cursor paints the native pointer AFTER this target;
         * render/context.rs::draw_context is the only UI painter reading raw
         * pointer coordinates. AUI ui/aui_common/aui_mouse.cpp::SetCursor and
         * civ3.ldl::CivMouse retain that separate cursor/hotspot behavior.
         * Outside context menus, preserve exact hover/status/focus/query state
         * but do not rebuild the HUD just because the native cursor moved1px.
         */
        if key.ui.context.is_none() && view.context.is_none() {
            key.ui.pointer=view.pointer;
            /* Released ctp2_source/ctp2_code/ui/aui_ctp2/InfoBar.cpp::InfoBar::
             * SetTextFromMap (INFOBAR_UNEXPLORED) and ui/interface/StatusBar.cpp::
             * StatusBar::SetText; english/uidata/layouts/controlpanel.ldl::
             * ControlPanelWindow.ControlPanel.StatusBar. Exact text, not hovered
             * coordinate, invalidates this cache. Map highlighting stays LIVE outside
             * this HUD. Ignore coordinate-only changes ONLY when the actual
             * permission-safe footer string is identical. Explicit tip changes
             * still repaint, including raw pointer moves between source controls.
             */
            if key.footer==footer {key.ui.hovered_tile=view.hovered_tile;}
        }
        camera_changed=key.viewports!=viewports;
        snapshot.is_some() && &key.ui==view && key.footer==footer && key.transform==transform && key.extent==extent && key.fonts==font_key
    });
    if warm&&camera_changed {let previous=textures.retained.ui.as_ref().and_then(|key|key.viewports.clone()).unwrap_or_default();warm=match radar_patch::apply(canvas,textures,state,view,camera,&previous) {Ok(applied)=>applied,Err(error)=>{textures.retained.ui=None;return Err(error);}};if warm {if let Some(key)=textures.retained.ui.as_mut() {key.viewports.clone_from(&viewports);}}}
    let sparse=radar_patch::unobscured(state,view)&&state.network==crate::gameplay::model::NetworkStatus::Ready&&!view.stack_expanded&&view.active_tab==crate::gameplay::ui_model::ControlPanelTab::Unit&&view.management.panel.name=="ControlPanelWindow";
    let result=crate::gameplay::runtime::ui_layer::draw_cached(canvas,textures,warm,sparse,paint);
    if result.is_err() {textures.retained.ui=None;}
    else if warm {
        if let Some(key)=textures.retained.ui.as_ref() {canvas.set_draw_color(key.color);canvas.set_blend_mode(key.blend);}
    } else {
        textures.retained.ui=Some(UiKey {state:snapshot.unwrap_or_else(||Arc::new(state.clone())),ui:view.clone(),footer,viewports,transform,extent,fonts:font_key,color:canvas.draw_color(),blend:canvas.blend_mode()});
    }
    result
}
/// Paints/reuses opaque native ground; caller starts on the original black backdrop.
/// The painter/installation assets must remain fixed within this texture owner.
pub(in crate::gameplay::runtime) fn ground<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,state:&GameState,camera:&Camera,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    let Some(creator)=textures.creator else {return paint(canvas,textures);};
    let transform=Transform::capture(canvas)?;
    let mut layer=core::mem::take(&mut textures.retained.ground);
    let warm=layer.key.as_ref().is_some_and(|key|&key.state==state && key.camera==*camera && key.transform==transform);
    let result=(|| {
        if !warm {
            layer.key=None;
            if layer.target.as_ref().is_none_or(|texture|{let size=texture.query();(size.width,size.height)!=transform.extent}) {
                let mut texture=creator.create_texture_target(PixelFormatEnum::RGBA8888,transform.extent.0,transform.extent.1).map_err(|error|runtime_error(error.to_string()))?;
                texture.set_blend_mode(BlendMode::None);layer.target=Some(texture);
            }
            let target=layer.target.as_mut().ok_or_else(||runtime_error("missing retained ground target".to_owned()))?;
            let mut painted=Ok(());let mut color=canvas.draw_color();
            let switched=canvas.with_texture_canvas(target,|target| {
                painted=transform.apply(target).and_then(|()| {
                    target.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));target.clear();paint(target,textures)
                });color=target.draw_color();
            }).map_err(|error|runtime_error(error.to_string()));
            let restored=transform.apply(canvas);canvas.set_draw_color(color);
            switched.and(painted).and(restored)?;
            layer.color=Some(color);
            layer.key=Some(GroundKey {state:state.clone(),camera:*camera,transform});
        }
        let target=layer.target.as_ref().ok_or_else(||runtime_error("missing warm ground target".to_owned()))?;
        compose(canvas,target,transform)?;
        if let Some(color)=layer.color {canvas.set_draw_color(color);}
        Ok(())
    })();
    if result.is_err() {layer.key=None;}
    textures.retained.ground=layer;result
}
/// Copies physical pixels1:1 and restores the caller's coordinate/blend state.
fn compose(canvas:&mut Canvas<Window>,texture:&Texture<'_>,transform:Transform)->Result<(),GameplayError> {
    // At native1:1/full viewport no state changes are needed. SDL logical-size
    // resets otherwise requery drawable geometry/queue viewport commands even
    // when nothing changed; do not replace retained drawing with window-query work.
    if transform.native_copy() {return canvas.copy(texture,None,None).map_err(runtime_error);}
    let copied=(|| {
        canvas.set_logical_size(0_u32,0_u32).map_err(|error|runtime_error(error.to_string()))?;
        canvas.set_scale(1.0_f32,1.0_f32).map_err(runtime_error)?;canvas.set_viewport(None);canvas.set_clip_rect(None);
        canvas.copy(texture,None,None).map_err(runtime_error)
    })();
    let restored=transform.apply(canvas);copied.and(restored)
}
/// Spatial terrain caching for interactive map motion, not only idle frames.
pub(in crate::gameplay::runtime) mod landscape;
/// Exact opaque UI background expansion instead of repeated tiny tile quads.
pub(in crate::gameplay::runtime) mod patterns;
/// White radar view mask is rasterized only when actual rectangle coverage changes.
pub(in crate::gameplay::runtime) mod outline;
/// Reusable exact map overlay line shapes; do not resubmit per-pixel preview points.
pub(in crate::gameplay::runtime) mod diamonds;
/// Exact damage update avoids switching the full HUD target during camera-only motion.
mod radar_patch;
#[cfg(test)]
mod tests;
/// Complete-frame cached/cold comparisons with moving native cursor and data changes.
#[cfg(test)]
mod pixel_tests;
