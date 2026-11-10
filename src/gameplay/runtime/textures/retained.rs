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
    /// Completed native scene plus unpublished candidate, never window backbuffer pixels.
    scene:scene::Cache<'texture>,
    /// Scoped native damage erase only, never a general canvas clipping semantic change.
    repair:bool,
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
/// Exact typed ordinary/conservative exceptional UI plus renderer/font dependencies.
struct UiKey {
    /// Proved ordinary draw-only facts, or conservative exact exceptional consumers.
    content:UiContent,
    /// Actual chart domain/selected outline; terrain samples live in its separate cache.
    chart:Option<(crate::gameplay::runtime::radar::Projection,Option<Rect>)>,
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
/// Plain HUD never owns canonical reports/quotes merely to retain its source pixels.
enum UiContent {
    /// Exact ordinary source panel/menu decisions, with no model or complete UI snapshot.
    Plain(alloc::boxed::Box<crate::gameplay::runtime::render::hud_inputs::Plain>),
    /// Unproved/overlapping/manager consumers remain fully exact, not partially synthesized.
    Conservative {
        /// Complete immutable currently permitted display facts.
        state:Arc<GameState>,
        /// Full semantic/battle/dialog/query state including exceptional draw dependencies.
        ui:alloc::boxed::Box<crate::gameplay::ui_model::InGameUiModel>,
    },
}
impl UiContent {
    /// Only exceptional consumers own canonical state; ordinary keys expose none.
    #[expect(clippy::pattern_type_mismatch,reason="Borrow the non-Copy frozen state owner without cloning it merely to inspect the enum variant")]
    const fn conservative_state(&self)->Option<&Arc<GameState>> {
        match self {Self::Conservative {state,..}=>Some(state),Self::Plain(_)=>None}
    }
    /// Compare proved draw inputs or preserve full exceptional draw dependencies.
    #[expect(clippy::pattern_type_mismatch,reason="Borrow non-Copy typed/boxed UI variants without extra ownership clones or moving canonical values")]
    fn matches(&mut self,plain:Option<&crate::gameplay::runtime::render::hud_inputs::Plain>,view:&crate::gameplay::ui_model::InGameUiModel,previous_footer:&str,footer:&str,same_state:bool)->bool {
        match self {
            Self::Plain(previous)=>plain.is_some_and(|current|previous.as_ref()==current),
            Self::Conservative {ui:previous,..}=> {
                if plain.is_some() {return false;}
                /* Released ui/aui_common/aui_mouse.cpp::SetCursor/civ3.ldl::CivMouse
                 * retain independent cursor art. render/context.rs alone uses raw
                 * pointer coordinates in this UI target. InfoBar.cpp::SetTextFromMap
                 * (INFOBAR_UNEXPLORED), StatusBar.cpp::SetText and controlpanel.ldl::
                 * ControlPanelWindow.ControlPanel.StatusBar own permission-safe
                 * footer text. Preserve exact context hover; outside context menus,
                 * only equal actual tip text can ignore coordinate-only changes.
                 */
                if previous.context.is_none()&&view.context.is_none() {
                    previous.pointer=view.pointer;
                    if previous_footer==footer {previous.hovered_tile=view.hovered_tile;}
                }
                same_state&&previous.as_ref()==view
            },
        }
    }
}
/// Reuses existing UI pixels while all actual dependencies remain equal.
/// `paint` must be the exact panel/menu/modal group in `render::paint_frame`;
/// additional unrelated overlays need their own audited dependencies, not this key.
pub(in crate::gameplay::runtime) fn ui<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,state:&GameState,view:&crate::gameplay::ui_model::InGameUiModel,camera:&Camera,fonts:crate::gameplay::runtime::fonts::RenderFonts<'_, '_, '_>,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    if textures.creator.is_none() {return crate::gameplay::runtime::ui_layer::draw(canvas,textures,paint);}
    /* ui_layer::draw_impl always paints controls with an unclipped native UI
     * target. Destination repair scissoring affects ONLY its final composite,
     * never those source UI pixels; exclude that scissor from the paint key.
     * Original controlpanel.ldl/aui_UI provenance remains below/at UiContent.
     */
    let mut transform=Transform::capture(canvas)?;transform.clip=None;let size=crate::gameplay::display::size();
    let extent=(size.0,size.1,crate::gameplay::display::scale().percent());let font_key=fonts.retention_key();
    // Only radar reads camera within this UI painter. Reuse HUD until the exact
    // RadarMap::RenderViewRect-derived rectangles change; units/cursor stay live.
    let radar_visible=state.filters.radar&&!state.filters.radar_options.minimized;
    let viewports=radar_visible.then(||crate::gameplay::runtime::radar::Projection::new(state).map(|projection|projection.viewports(camera))).flatten();
    /* Ordinary source HUD helpers record exactly its drawable labels/art/
     * health/enabled/palette/cargo/style facts (see render/hud_inputs.rs's
     * released callback/LDL chain), not unrelated terrain/quotes/closed managers.
     * Chart colors/marker/domain/outline remain independent exact damage below.
     * Exceptional/overlapping consumers preserve the original full model/UI
     * snapshot ONLY after actual value equality. No canonical DTO is stripped,
     * no revision/address/TTL authorization shortcut, and current inputs still
     * read full current facts. Source geometry/density/order stay unchanged.
     */
    let plain=crate::gameplay::runtime::render::hud_inputs::Plain::capture(textures,state,view)?;
    let snapshot=plain.is_none().then(||textures.retained.ui.as_ref().and_then(|key|key.content.conservative_state()).filter(|previous|previous.as_ref()==state).map(Arc::clone)).flatten();
    let chart=radar_visible.then(||crate::gameplay::runtime::radar::Projection::new(state).map(|projection|(projection,crate::gameplay::runtime::render::radar::marker(state,projection)))).flatten();
    let chart_stale=plain.is_some()&&radar_visible&&chart.is_some_and(|(projection,_)|!textures.radar.current(state,projection));
    let footer=view.footer_status(state).into_owned();let mut camera_changed=false;let mut chart_changed=false;
    let mut warm=textures.ui_layer.is_some() && textures.retained.ui.as_mut().is_some_and(|key| {
        let content_matches=key.content.matches(plain.as_ref(),view,&key.footer,&footer,snapshot.is_some());
        camera_changed=key.viewports!=viewports;chart_changed=key.chart!=chart||chart_stale;
        content_matches && key.footer==footer && key.transform==transform && key.extent==extent && key.fonts==font_key
    });
    if warm&&(camera_changed||chart_changed) {
        let repaired=if chart_changed {radar_patch::chart(canvas,textures,state,view,camera)}else {
            let previous=textures.retained.ui.as_ref().and_then(|key|key.viewports.clone()).unwrap_or_default();radar_patch::apply(canvas,textures,state,view,camera,&previous)
        };
        warm=match repaired {Ok(applied)=>applied,Err(error)=>{textures.retained.ui=None;return Err(error);}};
        if warm {if let Some(key)=textures.retained.ui.as_mut() {key.viewports.clone_from(&viewports);key.chart=chart;}}
    }
    let sparse=radar_patch::unobscured(state,view)&&state.network==crate::gameplay::model::NetworkStatus::Ready&&!view.stack_expanded&&view.active_tab==crate::gameplay::ui_model::ControlPanelTab::Unit&&view.management.panel.name=="ControlPanelWindow";
    let result=crate::gameplay::runtime::ui_layer::draw_cached(canvas,textures,warm,sparse,paint);
    if result.is_err() {textures.retained.ui=None;}
    else if warm {
        if let Some(key)=textures.retained.ui.as_ref() {canvas.set_draw_color(key.color);canvas.set_blend_mode(key.blend);}
    } else {
        let content=plain.map_or_else(||UiContent::Conservative {state:snapshot.unwrap_or_else(||Arc::new(state.clone())),ui:alloc::boxed::Box::new(view.clone())},|plain|UiContent::Plain(alloc::boxed::Box::new(plain)));
        textures.retained.ui=Some(UiKey {content,chart,footer,viewports,transform,extent,fonts:font_key,color:canvas.draw_color(),blend:canvas.blend_mode()});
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
/// Transactional completed native scene and screen-space damaged-region replay.
pub(in crate::gameplay::runtime) mod scene;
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
/// Exact plain-HUD versus independent chart invalidation/work/pixel proofs.
#[cfg(test)]
mod hud_tests;
