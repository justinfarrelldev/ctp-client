//! World-aligned native terrain retention; camera motion is not terrain damage.
use alloc::{collections::{BTreeMap,BTreeSet,VecDeque},sync::{Arc,Weak}};
use super::{super::GameplayTextures,Transform};
use crate::gameplay::{GameplayError,runtime_error,display,model::{GameState,MapPoint},runtime::Camera};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::{Canvas,Texture,BlendMode},video::Window};
/// Native logical-cell size: only exposed strips need painting during translation.
const SIDE:u32=256_u32;
/// Bound persistent GPU pixels independently of map dimensions and pan distance.
const MAX_BYTES:usize=64_usize*1024_usize*1024_usize;
/// Hard entry bound, including metadata.
const MAX_CHUNKS:usize=256_usize;
/// Exact local receipt damage and per-chunk canonical input footprints.
mod damage;
/// Owned visual-only inputs, not a cloned authoritative gameplay model.
mod inputs;
/// Optional completed native viewport reduces warm driver draw submissions.
mod presentation;
/// Integer zoom plus signed world-pixel chunk coordinates.
type Key=(u32,i32,i32);
/// Native visible chunk coordinates and exact signed destination origin.
#[derive(Clone,Copy)]
struct Region {
    /// Inclusive horizontal chunk range.
    xs:(i32,i32),
    /// Inclusive vertical chunk range.
    ys:(i32,i32),
    /// Current canonical map origin in screen pixels.
    origin:(i32,i32),
    /// Source tile width defining this retained zoom domain.
    zoom:u32,
}
impl Region {
    /// Same native chunk range for drawing and exact desired-input demand inspection.
    fn capture(camera:&Camera,extent:(u32,u32))->Option<Self> {
        let origin=camera.tile_to_screen(MapPoint::new(0_u16,0_u16));
        if origin.0.unsigned_abs()>2_147_000_000_u32||origin.1.unsigned_abs()>2_147_000_000_u32 {return None;}
        let range=|axis:i32,pixels:u32| {
            let low=i64::from(axis).saturating_neg();let high=low.saturating_add(i64::from(pixels)).saturating_sub(1_i64);
            Some((i32::try_from(low.div_euclid(i64::from(SIDE))).ok()?,i32::try_from(high.div_euclid(i64::from(SIDE))).ok()?))
        };
        let xs=range(origin.0,extent.0)?;let ys=range(origin.1,extent.1)?;
        (xs.1.saturating_sub(xs.0).saturating_add(1_i32).saturating_mul(ys.1.saturating_sub(ys.0).saturating_add(1_i32))<=192_i32).then_some(Self {xs,ys,origin,zoom:camera.tile_width()})
    }
    /// Every current visible native chunk, including unknown black regions.
    fn keys(self)->impl Iterator<Item=Key> {(self.ys.0..=self.ys.1).flat_map(move|y|(self.xs.0..=self.xs.1).map(move|x|(self.zoom,x,y)))}
}
/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::{UpdateMixFromMap,RepaintTiles,
 * ScrollMap} retains dirty desired map inputs independently of actually blitting
 * them. This renderer-owned identity advances ONLY after the exact Inputs/
 * footprint ledger proves current visible ground changed (unknown coverage
 * stays conservative). It is NOT a server revision/address/hash authorization
 * guess. Candidate raster success does not publish it to Demand: a later HUD/
 * cursor/FPS failure must still retry until the entire frame is presented.
 * No art/geometry/LDL/input/scaling change; this labels desired source pixels.
 */
/// Opaque identity of exact desired ground inputs; at most current/last-frame owners.
#[derive(Clone,Default)]
pub(in crate::gameplay::runtime) struct Scene(Arc<Change>);
/// One bounded desired-input transition, not retained canonical history.
#[derive(Default)]
struct Change {
    /// Non-owning previous proof; a broken/multiple transition stays conservative.
    previous:Weak<Change>,
    /// Same visible chunk footprints used by painting; None means global damage.
    damage:Option<Rect>,
}
impl Scene {
    /// A single EXACT ledger transition or no change; unknown history requires full paint.
    pub(in crate::gameplay::runtime) fn since(&self,old:&Self)->super::scene::Damage {
        if self==old {super::scene::Damage::Empty}else if self.0.previous.ptr_eq(&Arc::downgrade(&old.0)){self.0.damage.map_or(super::scene::Damage::Full,super::scene::Damage::Rect)}else{super::scene::Damage::Full}
    }
}
impl PartialEq for Scene {fn eq(&self,other:&Self)->bool {Arc::ptr_eq(&self.0,&other.0)}}
impl Eq for Scene {}

/// Renderer-owned bounded world-chunk storage.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Last actual world-art dependencies, not an authority/revision shortcut.
    state:Option<inputs::Inputs>,
    /// Exact desired visible input identity, separate from clean GPU texture contents.
    scene:Scene,
    /// Current native view footprint; None means conservative full-domain input damage.
    view:Option<Region>,
    /// Separate camera domains preserve warmed zoom levels.
    domains:BTreeMap<u32,Camera>,
    /// Full-native opaque chunks; None proves unknown black without GPU allocation.
    chunks:BTreeMap<Key,Option<Texture<'texture>>>,
    /// Cropped ground-quad/neighborhood inputs for each retained black/image chunk.
    dependencies:BTreeMap<Key,BTreeSet<MapPoint>>,
    /// Retained targets that must be repainted before their next visible copy.
    dirty:BTreeSet<Key>,
    /// Actual chunk-target creations, without depending on recycled native pointers.
    #[cfg(test)]
    creations:usize,
    /// Least-recently-used keys; no unbounded camera history.
    order:VecDeque<Key>,
    /// At most one bounded full-density completed ground viewport.
    presentation:presentation::Presentation<'texture>,
    /// Actual retained-ground native copies, including completed presentation copies.
    #[cfg(test)]
    copies:core::cell::Cell<usize>,
    /// Temporary halo target avoids changing line/hat clipping at inner seams.
    scratch:Option<Texture<'texture>>,
    /// Keep cold chunk construction off the native window until the batch ends.
    batch:Option<Texture<'texture>>,
}
impl<'texture> Cache<'texture> {
    /// A black metadata entry obeys the same conservative count/byte budget.
    fn reserve(&mut self) {
        while self.chunks.len()>=MAX_CHUNKS || self.chunks.len().saturating_add(1_usize).saturating_mul(256_usize*256_usize*4_usize)>MAX_BYTES {
            if let Some(old)=self.order.pop_front() {self.chunks.remove(&old);self.dependencies.remove(&old);self.dirty.remove(&old);}else{break;}
        }
    }
    /// Preserve exact unaffected chunks across local observations, not revision guesses.
    fn refresh(&mut self,state:&GameState) {
        if self.state.as_mut().is_some_and(|old|old.validate(state)) {return;}
        if let Some(points)=self.state.as_ref().and_then(|old|old.changed(state)) {
            self.dirty.extend(self.chunks.keys().filter(|key|self.dependencies.get(key).is_none_or(|dependencies|!dependencies.is_disjoint(&points))).copied());
            if !points.is_empty() {
                if let Some(view)=self.view {
                    let damage=view.keys().filter(|key|self.dependencies.get(key).is_none_or(|dependencies|!dependencies.is_disjoint(&points))).map(|key|Rect::new(key.1.saturating_mul(256_i32).saturating_add(view.origin.0),key.2.saturating_mul(256_i32).saturating_add(view.origin.1),SIDE,SIDE)).reduce(|left,right|left.union(right));
                    if let Some(damage)=damage {self.scene=Scene(Arc::new(Change {previous:Arc::downgrade(&self.scene.0),damage:Some(damage)}));}
                }else{self.scene=Scene::default();}
            }
        } else {
            self.chunks.clear();self.domains.clear();self.dirty.clear();self.scene=Scene::default();
        }
        self.dependencies.retain(|key,_|self.chunks.contains_key(key));
        self.order.retain(|key|self.chunks.contains_key(key));
        self.state=Some(inputs::Inputs::capture(state));
    }
    /// Own the old target until repaint rather than flushing/destroying it on a receipt.
    fn take_image(&mut self,key:Key)->Option<Texture<'texture>> {
        self.dependencies.remove(&key);self.dirty.remove(&key);self.order.retain(|old|*old!=key);
        self.chunks.remove(&key).flatten()
    }
}
/// Inspect the SAME exact damage ledger without any target allocation/paint/publication.
pub(in crate::gameplay::runtime) fn inspect(textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera,extent:(u32,u32))->Scene {
    let cache=&mut textures.retained.landscape;cache.view=Region::capture(camera,extent);cache.refresh(state);cache.scene.clone()
}

/// Paints only newly exposed/damaged world chunks, with the original ground painter.
pub(in crate::gameplay::runtime) fn draw<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,state:&GameState,camera:&Camera,mut paint:impl FnMut(&mut Canvas<Window>,&mut GameplayTextures<'texture>,&Camera)->Result<(),GameplayError>)->Result<(),GameplayError> {
    let transform=Transform::capture(canvas)?;
    let Some(creator)=textures.creator else {return paint(canvas,textures,camera);};
    let Some(region)=Region::capture(camera,transform.extent).filter(|_region|{let mut native=transform;native.clip=None;native.native_copy()}) else {return super::ground(canvas,textures,state,camera,|target,textures|paint(target,textures,camera));};
    let Region {xs,ys,origin,zoom:_zoom}=region;
    let mut cache=core::mem::take(&mut textures.retained.landscape);cache.view=Some(region);
    let result=(|| {
        cache.refresh(state);
        let zoom=camera.tile_width();let domain=camera.render_domain();
        if cache.domains.get(&zoom).is_some_and(|old|*old!=domain) {cache.chunks.retain(|key,_|key.0!=zoom);cache.dependencies.retain(|key,_|key.0!=zoom);cache.dirty.retain(|key|key.0!=zoom);cache.order.retain(|key|key.0!=zoom);}
        cache.domains.insert(zoom,domain);
        // Protect already-visible members before cold preparation evicts old
        // offscreen history; at most192 visible chunks fit the256-entry budget.
        for y in ys.0..=ys.1 {for x in xs.0..=xs.1 {let key=(zoom,x,y);if cache.chunks.contains_key(&key) {if let Some(index)=cache.order.iter().position(|old|*old==key) {cache.order.remove(index);}cache.order.push_back(key);}}}
        let missing:Vec<_>=(ys.0..=ys.1).flat_map(|y|(xs.0..=xs.1).map(move|x|(zoom,x,y))).filter(|key|!cache.chunks.contains_key(key)||cache.dirty.contains(key)).collect();
        let damaged=!missing.is_empty();
        if damaged {
            /* SDL restores native-window drawable metrics on every target
             * return. Batch cold scratch/crop targets inside a tiny offscreen
             * owner, returning to the actual window only once. All visible
             * chunks finish before ANY window blits; no deferred pan pixels.
             */
            let mut batch=match cache.batch.take() {Some(batch)=>batch,None=>creator.create_texture_target(PixelFormatEnum::RGBA8888,1_u32,1_u32).map_err(|error|runtime_error(error.to_string()))?};
            let mut prepared=Ok(());
            let switched=canvas.with_texture_canvas(&mut batch,|canvas| {
                prepared=(|| {
                for key in missing {
                let x=key.1;let y=key.2;
                /* ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
                 * RepaintTiles/ScrollMap retains map pixels. World-aligned chunks
                 * restore that property without hooking the released renderer.
                 * Draw our unchanged ground painter into a one-tile halo, then
                 * retain only the inner256px: hats/borders/line endpoints cannot
                 * acquire seams.256 is a bounded cache granularity, not retail
                 * layout or reduced resolution. Units/cities/goods/settler preview
                 * retain caller paint order outside this terrain-only target.
                 * Runtime terrain has no LDL control; civ3.ldl tile/font resource
                 * selection and controlpanel.ldl HUD geometry remain untouched.
                 */
                let halo=camera.tile_width().max(camera.tile_height());let side=SIDE.saturating_add(halo.saturating_mul(2_u32));
                let dx=i64::from(origin.0).saturating_add(i64::from(x).saturating_mul(i64::from(SIDE))).saturating_sub(i64::from(halo));
                let dy=i64::from(origin.1).saturating_add(i64::from(y).saturating_mul(i64::from(SIDE))).saturating_sub(i64::from(halo));
                let mut local=*camera;local.pan_pixels(i32::try_from(dx).map_err(|error|runtime_error(error.to_string()))?,i32::try_from(dy).map_err(|error|runtime_error(error.to_string()))?);
                // render/terrain.rs::draw_ground immediately skips ALL art,
                // grid and observations for hidden tiles. Over the same opaque
                // black clear, hidden black diamonds cannot change any pixel.
                // Prove this over the whole halo, not just chunk center/terrain
                // revision, before representing a fog-only chunk without pixels.
                let (black,dependencies)={let _scope=display::Scope::new((side,side));let visible=local.visible_tiles(state);let black=visible.iter().all(|&(point,_)|state.tile(point).is_none_or(|tile|tile.fog==crate::gameplay::model::FogState::Hidden&&(state.filters.fog_of_war||state.authoritative)));(black,damage::footprint(state,&visible,halo))};
                if black {drop(cache.take_image(key));cache.reserve();cache.dependencies.insert(key,dependencies);cache.chunks.insert(key,None);cache.order.push_back(key);continue;}
                if cache.scratch.as_ref().is_none_or(|image|image.query().width!=side) {cache.scratch=Some(creator.create_texture_target(PixelFormatEnum::RGBA8888,side,side).map_err(|error|runtime_error(error.to_string()))?);}
                let scratch=cache.scratch.as_mut().ok_or_else(||runtime_error("missing terrain scratch".to_owned()))?;scratch.set_blend_mode(BlendMode::None);
                let mut painted=Ok(());
                let switched=canvas.with_texture_canvas(scratch,|target| {
                    let _scope=display::Scope::new((side,side));
                    painted=target.set_scale(1.0_f32,1.0_f32).map_err(runtime_error).and_then(|()| {target.set_viewport(None);target.set_clip_rect(None);target.set_blend_mode(transform.blend);target.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));target.clear();paint(target,textures,&local)});
                }).map_err(|error|runtime_error(error.to_string()));
                let restored=transform.apply(canvas);switched.and(painted).and(restored)?;
                let mut image=if let Some(image)=cache.take_image(key) {image}else{#[cfg(test)] {cache.creations=cache.creations.saturating_add(1_usize);}creator.create_texture_target(PixelFormatEnum::RGBA8888,SIDE,SIDE).map_err(|error|runtime_error(error.to_string()))?};image.set_blend_mode(BlendMode::None);
                let source_scratch=cache.scratch.as_ref().ok_or_else(||runtime_error("missing completed terrain scratch".to_owned()))?;
                let mut cropped=Ok(());
                let crop_switch=canvas.with_texture_canvas(&mut image,|target| {
                    cropped=target.set_scale(1.0_f32,1.0_f32).map_err(runtime_error).and_then(|()| {target.set_viewport(None);target.set_clip_rect(None);target.copy(source_scratch,Rect::new(i32::try_from(halo).unwrap_or(0_i32),i32::try_from(halo).unwrap_or(0_i32),SIDE,SIDE),None).map_err(runtime_error)});
                }).map_err(|error|runtime_error(error.to_string()));
                let crop_restore=transform.apply(canvas);crop_switch.and(cropped).and(crop_restore)?;
                cache.reserve();
                cache.dependencies.insert(key,dependencies);cache.chunks.insert(key,Some(image));cache.order.push_back(key);
                }Ok(())
                })();
            }).map_err(|error|runtime_error(error.to_string()));
            cache.batch=Some(batch);let restored=transform.apply(canvas);switched.and(prepared).and(restored)?;
        }
        for y in ys.0..=ys.1 {for x in xs.0..=xs.1 {
            let key=(zoom,x,y);
            if let Some(index)=cache.order.iter().position(|old|*old==key) {cache.order.remove(index);}cache.order.push_back(key);
        }}
        let images=(ys.0..=ys.1).flat_map(|y|(xs.0..=xs.1).map(move|x|(zoom,x,y)))
            .filter(|key|cache.chunks.get(key).is_some_and(Option::is_some)).take(2_usize).count();
        let enabled=images>1_usize && (canvas.info().flags&2_u32!=0_u32 || cfg!(test));
        let mut presentation=core::mem::take(&mut cache.presentation);
        if damaged {presentation.invalidate();}
        let composed=if transform.clip.is_none() {presentation.draw(canvas,creator,camera,transform,damaged,enabled,|target|copy_chunks(target,&cache,Region {xs,ys,origin,zoom}))}else{Ok(false)};
        cache.presentation=presentation;
        if composed? {
            #[cfg(test)] {cache.copies.set(cache.copies.get().saturating_add(1_usize));}
        } else {copy_chunks(canvas,&cache,Region {xs,ys,origin,zoom})?;}
        Ok(())
    })();
    let restored=transform.apply(canvas);textures.retained.landscape=cache;result.and(restored)
}
/// Exact disjoint opaque source copies; caller supplies the same black backdrop.
fn copy_chunks(canvas:&mut Canvas<Window>,cache:&Cache<'_>,region:Region)->Result<(),GameplayError> {
    let Region {xs,ys,origin,zoom}=region;
    for y in ys.0..=ys.1 {for x in xs.0..=xs.1 {
        let image=cache.chunks.get(&(zoom,x,y)).ok_or_else(||runtime_error("missing retained terrain chunk".to_owned()))?;
        let sx=i64::from(x).saturating_mul(i64::from(SIDE)).saturating_add(i64::from(origin.0));let sy=i64::from(y).saturating_mul(i64::from(SIDE)).saturating_add(i64::from(origin.1));
        let rect=Rect::new(i32::try_from(sx).map_err(|error|runtime_error(error.to_string()))?,i32::try_from(sy).map_err(|error|runtime_error(error.to_string()))?,SIDE,SIDE);
        if canvas.clip_rect().is_some_and(|clip|!clip.has_intersection(rect)) {continue;}
        if let Some(image)=image.as_ref() {canvas.copy(image,None,rect).map_err(runtime_error)?;#[cfg(test)] {cache.copies.set(cache.copies.get().saturating_add(1_usize));}}
        // Proven unknown chunks contribute only the existing opaque black backdrop.
    }}
    Ok(())
}
#[cfg(test)]
mod tests;
/// Actual source-layer dependency and observed-row validation work.
#[cfg(test)]
mod dependency_tests;
/// Warm native submission count and complete-pixel presentation regressions.
#[cfg(test)]
mod submission_tests;
/// Original installed terrain/overlay/SPR-shadow equality through local damage.
#[cfg(test)]
mod source_tests;
