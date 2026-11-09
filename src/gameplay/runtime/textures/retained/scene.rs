//! Transactional completed native scene pixels, independent of the window backbuffer.
/// Fileless candidate/proof/restore/failure/lifetime regressions.
#[cfg(test)]
mod tests;
use super::{Transform,super::GameplayTextures};
use crate::gameplay::{GameplayError,runtime_error,runtime::{actor_hits::ActorHit,fonts::retention::Stamp}};
use alloc::sync::Arc;
use sdl2::{pixels::Color,rect::Rect,render::{Canvas,Texture,BlendMode},video::Window};
/// At most two16MiB full-density scene images, irrespective of world size/history.
const IMAGE_LIMIT:u64=16_u64*1024_u64*1024_u64;
/// Exact conservative old/new screen-space footprint result.
#[derive(Clone,Copy)]
pub(in crate::gameplay::runtime) enum Damage {
    /// Moving/zoomed views and unproved UI consumers keep the old direct frame path.
    Direct,
    /// Unproved consumers/transforms or global desired-input change.
    Full,
    /// Current native source pixels are exactly the previous completed pixels.
    Empty,
    /// Restore and replay this inclusive component union, not tile-sized sprites.
    Rect(Rect),
}
/// One already-inspected desired frame; never owns canonical authority/commands.
pub(in crate::gameplay::runtime) struct Request {
    /// Last successfully presented pixel proof, if any.
    pub before:Option<Arc<()>>,
    /// New desired proof established by exact current drawable values.
    pub after:Arc<()>,
    /// Component/ground damage under the unchanged native transform.
    pub damage:Damage,
}
/// Resource owner retains ONLY a completed scene and one unpublished candidate.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Last successfully composed native scene, never an assumed SDL backbuffer.
    front:Option<Texture<'texture>>,
    /// Reusable transactional paint image; failed contents are never published.
    spare:Option<Texture<'texture>>,
    /// Only this previous successful repair can differ in the retired buffer.
    /// None means unknown/full contents (initial/global paint or failed candidate).
    stale:Option<Rect>,
    /// Exact renderer-only desired-input lease of front pixels.
    proof:Option<Arc<()>>,
    /// Masks/order are the actual full source sample of those successful pixels.
    targets:Vec<ActorHit>,
    /// Original painter's terminal draw color, including skipped clipped primitives.
    color:Option<Color>,
    /// Original terminal primitive blend state, independent of texture blend modes.
    blend:Option<BlendMode>,
    /// Exact native target/output/viewport/blend conditions of completed pixels.
    transform:Option<Transform>,
    /// Non-ABA native face/style/reset lifetime witnesses, not raw font pointers.
    fonts:Vec<Stamp>,
    /// Stop optional native allocation failures until renderer resource reset.
    unavailable:bool,
}
/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::{
 * RepaintTiles,UpdateMixFromMap,RestoreMixFromMap,CopyMixDirtyRects,ScrollMap}, gfx/spritesys/UnitActor.cpp::
 * Draw/DrawHerald/DrawHealthBar/DrawSelectionBrackets and TileHighlight.cpp::
 * DrawLegalMove/DrawCityRadius restore dirty source surfaces before painting
 * intersecting source layers. aui_common/aui_ui.cpp::Draw and aui_mouse.cpp::
 * SetCursor own controls/pointer; installed controlpanel.ldl/civ3.ldl keep all
 * source dimensions/art/hotspots. Modern SDL does NOT retain a window backbuffer
 * after Present: maintain explicit opaque native images instead. Source old/
 * new dirty-list restoration is not its optional actor m_paintTwice/frame-only
 * shortcut: current health/selection/membership/overlap remain exact. Copy the last
 * completed scene to an unpublished candidate, erase/replay only exact old/new
 * component damage in original order, then copy the WHOLE completed image to
 * output. In steady partial repair, the two buffers differ ONLY in the last
 * completed dirty rectangle: synchronize just THAT rectangle before painting
 * the next one, not another full4MP blit. Initial/global/failed candidates sync
 * the whole image conservatively. Unchanged UI pixels use their cache, never alpha-flatten
 * twice. No scaling, downsampling, omitted animation/shadow/control/authority.
 * A later paint/copy error cannot commit either candidate pixels or picking.
 */
/// Fixed native density/byte admission; no low-resolution or per-world-size fallback.
fn supported(extent:(u32,u32),native:bool,accelerated:bool)->bool {native&&accelerated&&extent.0>0_u32&&extent.1>0_u32&&u64::from(extent.0).checked_mul(u64::from(extent.1)).and_then(|pixels|pixels.checked_mul(4_u64)).is_some_and(|bytes|bytes<=IMAGE_LIMIT)}
/// Only this checked scene transaction may replace full-frame clear with scissored erase.
pub(in crate::gameplay::runtime) const fn repairing(textures:&GameplayTextures<'_>)->bool {textures.retained.repair}
/// Optional native scene repair; unsupported output retains the original full painter.
pub(in crate::gameplay::runtime) fn draw<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,request:Request,fonts:Vec<Stamp>,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<Vec<ActorHit>,GameplayError>)->Result<Vec<ActorHit>,GameplayError> {
    let transform=Transform::capture(canvas)?;
    if !supported(transform.extent,transform.native_copy(),canvas.info().flags&2_u32!=0_u32||cfg!(test)) {textures.retained.scene.proof=None;return paint(canvas,textures);}
    let Some(creator)=textures.creator else{return paint(canvas,textures);};
    let mut cache=core::mem::take(&mut textures.retained.scene);
    let result=(|| {
        if matches!(request.damage,Damage::Direct) {cache.proof=None;return paint(canvas,textures);}
        if cache.unavailable {return paint(canvas,textures);}
        if cache.front.as_ref().is_none_or(|front|{let size=front.query();(size.width,size.height)!=transform.extent}) {
            /* Match the original output's native channel format. RGBA8888
             * instead of the renderer default changed software alpha rounding
             * on real Warrior shadow edges (source pixel RED), even though the
             * completed scene itself is opaque. Never tolerate changed pixels.
             */
            let allocate=||creator.create_texture_target(None,transform.extent.0,transform.extent.1).map(|mut image|{image.set_blend_mode(BlendMode::None);image});
            match allocate().and_then(|front|allocate().map(|spare|(front,spare))) {
                Ok((front,spare))=>{cache.front=Some(front);cache.spare=Some(spare);cache.proof=None;},
                Err(_error)=>{cache.unavailable=true;return paint(canvas,textures);}
            }
        }
        let matches=request.before.as_ref().zip(cache.proof.as_ref()).is_some_and(|(before,proof)|Arc::ptr_eq(before,proof))&&cache.fonts==fonts&&cache.transform==Some(transform);
        let damage=if matches {request.damage}else{Damage::Full};
        if matches&&matches!(damage,Damage::Empty) {
            canvas.copy(cache.front.as_ref().ok_or_else(||runtime_error("missing completed native scene".to_owned()))?,None,None).map_err(runtime_error)?;
            if let Some(color)=cache.color {canvas.set_draw_color(color);}
            if let Some(blend)=cache.blend {canvas.set_blend_mode(blend);}cache.proof=Some(request.after);return Ok(cache.targets.clone());
        }
        let mut candidate=cache.spare.take().ok_or_else(||runtime_error("missing unpublished native scene".to_owned()))?;
        let mut sampled=Ok(Vec::new());let mut color=canvas.draw_color();let original_color=color;let mut blend=canvas.blend_mode();
        let switched=canvas.with_texture_canvas(&mut candidate,|target| {
            sampled=(|| {
                target.set_logical_size(0_u32,0_u32).map_err(|error|runtime_error(error.to_string()))?;target.set_scale(1.0_f32,1.0_f32).map_err(runtime_error)?;target.set_viewport(None);target.set_clip_rect(None);target.set_blend_mode(transform.blend);
                if let Damage::Rect(rect)=damage {
                    target.copy(cache.front.as_ref().ok_or_else(||runtime_error("missing previous scene pixels".to_owned()))?,cache.stale,cache.stale).map_err(runtime_error)?;target.set_clip_rect(rect);
                }
                textures.retained.repair=matches!(damage,Damage::Rect(_));
                let result=paint(target,textures);textures.retained.repair=false;color=target.draw_color();blend=target.blend_mode();result
            })();
        }).map_err(|error|runtime_error(error.to_string()));
        let restored=transform.apply(canvas);let completed=switched.and(sampled).and_then(|targets|restored.map(|()|targets));
        match completed {
            Err(error)=>{cache.spare=Some(candidate);cache.stale=None;canvas.set_draw_color(original_color);Err(error)},
            Ok(targets)=> {
                let copied=canvas.copy(&candidate,None,None).map_err(runtime_error);if let Err(error)=copied {cache.spare=Some(candidate);cache.stale=None;canvas.set_draw_color(original_color);return Err(error);}
                cache.spare=cache.front.replace(candidate);cache.stale=if let Damage::Rect(rect)=damage {Some(rect)}else{None};cache.proof=Some(request.after);cache.targets.clone_from(&targets);cache.color=Some(color);cache.blend=Some(blend);cache.transform=Some(transform);cache.fonts=fonts;canvas.set_draw_color(color);canvas.set_blend_mode(blend);Ok(targets)
            }
        }
    })();
    textures.retained.scene=cache;result
}
