//! Bounded renderer-owned text uploads, keyed by exact owned raster bytes.
use alloc::{rc::Rc,vec::Vec};
use core::{cell::{Cell,RefCell},hash::Hasher,ptr::{self,NonNull}};
use std::{collections::hash_map::DefaultHasher,thread_local};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::{BlendMode,Canvas,TextureCreator},surface::SurfaceRef,video::{Window,WindowContext}};

/// Bounded exact native text regions and shared packing, not a font/glyph cache.
mod atlas;

/// `SDL_render.h` `SDL_RENDERER_ACCELERATED` bit; avoid casting the FFI enum.
const ACCELERATED:u32=0x0000_0002_u32;
/// Upper bound on retained text entries; no unbounded per-string GPU growth.
const ENTRY_LIMIT:usize=256_usize;
/// Both GPU rasters and their exact CPU comparison bytes are independently bounded.
const BYTE_LIMIT:usize=16_usize*1024_usize*1024_usize;

thread_local! {
    /// One current renderer session on this thread, never a cross-thread GL cache.
    static CACHE:RefCell<Option<Cache>>=const {RefCell::new(None)};
    /// SDL reset generation crosses same-window menu/game resource ownership.
    static RESET:Cell<u64>=const {Cell::new(0_u64)};
}

/// Surface metadata affecting `SDL_CreateTextureFromSurface`, including alpha/color key.
#[derive(PartialEq,Eq)]
struct Metadata {
    /// Actual raster width, not logical layout width.
    width:u32,
    /// Actual raster height, including wrapped text.
    height:u32,
    /// Row storage includes any padding used by exact byte comparison.
    pitch:u32,
    /// Packed channel interpretation; indexed/palette surfaces are not admitted.
    format:PixelFormatEnum,
    /// Surface color modulation transferred by SDL's upload conversion.
    color:Color,
    /// Independent alpha modulation transferred by SDL.
    alpha:u8,
    /// Blending semantics transferred to the uploaded texture.
    blend:BlendMode,
    /// Optional chroma key, not just the underlying pixel bytes.
    key:Option<Color>,
}
impl Metadata {
    /// Reads all supported source properties without touching fonts or renderer state.
    fn new(surface:&SurfaceRef)->Self {
        Self {width:surface.width(),height:surface.height(),pitch:surface.pitch(),format:surface.pixel_format_enum(),color:surface.color_mod(),alpha:surface.alpha_mod(),blend:surface.blend_mode(),key:surface.color_key().ok()}
    }
}

/// Native SDL texture with a strong, same-thread renderer owner instead of erased borrows.
struct NativeTexture {
    /// Non-null texture allocated by `SDL_CreateTextureFromSurface` on this creator.
    raw:NonNull<sdl2::sys::SDL_Texture>,
    /// Keeps renderer/window/video subsystem alive until AFTER this texture's Drop.
    creator:Rc<TextureCreator<WindowContext>>,
}
impl NativeTexture {
    /// Allocates exactly the ordinary `SDL_ttf` surface upload; failures remain errors.
    fn new(creator:Rc<TextureCreator<WindowContext>>,surface:&SurfaceRef)->Result<Self,String> {
        // SAFETY: The strong creator owns a live renderer on this thread and the
        // borrowed surface remains valid for this synchronous SDL pixel upload.
        let raw=unsafe {sdl2::sys::SDL_CreateTextureFromSurface(creator.raw(),surface.raw())};
        NonNull::new(raw).map(|raw| {
            #[cfg(test)]
            tests::note_native_creation();
            Self {raw,creator}
        }).ok_or_else(sdl2::get_error)
    }
    /// Allocate page storage with the SAME strong creator/unique Drop as direct rasters.
    fn page(creator:Rc<TextureCreator<WindowContext>>,side:u32)->Result<Self,String> {
        let side=i32::try_from(side).map_err(|error|error.to_string())?;
        #[expect(clippy::as_conversions, reason="SDL's32-bit pixel-format enum discriminant IS the required u32 ABI code; rust-sdl2 exposes no From/TryFrom conversion for it")]
        let format=PixelFormatEnum::RGBA32 as u32;
        // SAFETY: The strong creator owns this live same-thread renderer. SDL's
        // pixel enum is exactly its32-bit ABI code (RGBA32 chooses host endian),
        // access0 is SDL_TEXTUREACCESS_STATIC. The returned unique texture is
        // immediately adopted; no safe texture wrapper/lifetime is erased.
        let raw=unsafe {sdl2::sys::SDL_CreateTexture(creator.raw(),format,0_i32,side,side)};
        let texture=NonNull::new(raw).map(|raw|Self {raw,creator}).ok_or_else(sdl2::get_error)?;
        // SAFETY: Unique successfully allocated texture remains creator-owned;
        // this synchronous setter retains no borrowed Rust reference.
        if unsafe {sdl2::sys::SDL_SetTextureBlendMode(texture.raw.as_ptr(),sdl2::sys::SDL_BlendMode::SDL_BLENDMODE_BLEND)}!=0_i32 {return Err(sdl2::get_error());}
        #[cfg(test)]
        tests::note_native_creation();
        Ok(texture)
    }
    /// Publish a completely padded unused region; SDL synchronizes queued readers.
    fn update(&self,rect:Rect,pixels:&[u8],pitch:usize)->Result<(),String> {
        let pitch=i32::try_from(pitch).map_err(|error|error.to_string())?;
        // SAFETY: Strong same-thread creator keeps this unique native texture
        // live. Checked packing and exact padded rows bound rect/pixels/pitch;
        // SDL_UpdateTexture is synchronous and retains no Rust byte references.
        let result=unsafe {sdl2::sys::SDL_UpdateTexture(self.raw.as_ptr(),rect.raw(),pixels.as_ptr().cast(),pitch)};
        if result==0_i32 {Ok(())}else{Err(sdl2::get_error())}
    }
    /// Copies only on the creating renderer, restoring nearest after a filtered use.
    fn copy(&self,canvas:&mut Canvas<Window>,source:Option<Rect>,destination:Rect,linear:bool)->Result<(),String> {
        if canvas.raw()!=self.creator.raw() {return Err("Text texture belongs to another SDL renderer".to_owned());}
        let mode=if linear {sdl2::sys::SDL_ScaleMode::SDL_ScaleModeLinear}else{sdl2::sys::SDL_ScaleMode::SDL_ScaleModeNearest};
        // SAFETY: Rc ownership prevents renderer/texture destruction throughout
        // both synchronous calls. This !Send/!Sync owner stays on its SDL thread.
        // Rect::raw is valid through RenderCopy; SDL retains no Rust reference.
        let filtering=unsafe {sdl2::sys::SDL_SetTextureScaleMode(self.raw.as_ptr(),mode)};
        if filtering!=0_i32 {return Err(sdl2::get_error());}
        // SAFETY: Same verified renderer and retained texture as above; null
        // source means the complete raster; a checked atlas source contains the
        // identical original pixels plus clamp-equivalent replicated edge padding.
        let copied=unsafe {sdl2::sys::SDL_RenderCopy(canvas.raw(),self.raw.as_ptr(),source.as_ref().map_or(ptr::null(),Rect::raw),destination.raw())};
        if copied==0_i32 {Ok(())}else{Err(sdl2::get_error())}
    }
}
impl Drop for NativeTexture {
    fn drop(&mut self) {
        // SAFETY: This uniquely owned pointer is destroyed once. The creator Rc
        // field still owns its native renderer until after this Drop completes.
        unsafe {sdl2::sys::SDL_DestroyTexture(self.raw.as_ptr());}
    }
}

/// One exact raster, with either original standalone storage or an immutable region.
enum Raster {
    /// Unsupported/exhausted/page-failed source conversion keeps ordinary upload semantics.
    Direct(Rc<NativeTexture>),
    /// Strong page ownership prevents reset/recycle while any retained copy uses it.
    Packed {
        /// Strong storage owner, not a borrowed font or recycled native address.
        page:Rc<atlas::Page>,
        /// Exact original raster bounds, excluding replicated storage margin.
        source:Rect,
    },
}
impl Raster {
    /// Native source geometry never changes original destination/filtering/painter order.
    #[expect(clippy::pattern_type_mismatch, reason="Borrow non-Copy native resource owners without cloning or moving storage for each text copy")]
    fn copy(&self,canvas:&mut Canvas<Window>,destination:Rect,linear:bool)->Result<(),String> {
        match self {Self::Direct(texture)=>texture.copy(canvas,None,destination,linear),Self::Packed {page,source}=>page.native().copy(canvas,Some(*source),destination,linear)}
    }
}

/// One exact raster and its retained GPU resource; no borrowed font/surface identities.
struct Entry {
    /// Geometry and SDL surface conversion properties.
    metadata:Metadata,
    /// Lookup accelerator ONLY; collisions still compare every owned raster byte.
    fingerprint:u64,
    /// Full owned comparison pixels, never a source pointer or revision shortcut.
    pixels:Vec<u8>,
    /// Safe sharing allows an evicted/in-use texture to finish its synchronous copy.
    texture:Rc<Raster>,
}

/// One bounded LRU per active renderer, shared by same-window menu/game sessions.
struct Cache {
    /// Strong owner prevents native renderer pointer reuse while this cache exists.
    creator:Rc<TextureCreator<WindowContext>>,
    /// Active guards; zero invalidates even if TLS was borrowed during guard Drop.
    scopes:Rc<Cell<usize>>,
    /// Oldest first, bounded small enough for linear metadata/hash lookup.
    entries:Vec<Entry>,
    /// Aggregate retained raster bytes; GPU and owned CPU copies share this bound.
    bytes:usize,
    /// One optional page, charged to the same native byte budget as retained direct rasters.
    page:Option<Rc<atlas::Page>>,
    /// Optional native allocation/update failure stops repeated attempts, never direct drawing.
    page_failed:bool,
    /// Entry budget (injectable in fileless tests).
    entry_limit:usize,
    /// Raster byte budget (injectable in fileless tests).
    byte_limit:usize,
}
impl Cache {
    /// Exact lookup with allocation-free hits and bounded least-recently-used eviction.
    fn texture(&mut self,surface:&SurfaceRef,pixels:&[u8])->Result<Option<Rc<Raster>>,String> {
        if pixels.len()>self.byte_limit.saturating_sub(self.page.as_ref().map_or(0_usize,|_page|atlas::BYTES)) || self.entry_limit==0_usize {return Ok(None);}
        let metadata=Metadata::new(surface);
        let mut hasher=DefaultHasher::new();hasher.write(pixels);let fingerprint=hasher.finish();
        if let Some(index)=self.entries.iter().position(|entry|entry.metadata==metadata && entry.fingerprint==fingerprint && entry.pixels==pixels) {
            let entry=self.entries.remove(index);let texture=Rc::clone(&entry.texture);self.entries.push(entry);return Ok(Some(texture));
        }
        let packed=!self.page_failed&&atlas::Page::compatible(&metadata)&&(self.page.is_some()||atlas::BYTES.saturating_add(pixels.len())<=self.byte_limit);
        let had_page=self.page.is_some();
        let texture=match self.raster(surface,&metadata,packed) {Ok(texture)=>Rc::new(texture),Err(error)=>{if !had_page {self.page=None;}return Err(error);}};
        let reserve=if self.page.is_some() {atlas::BYTES}else{0_usize};
        while !self.entries.is_empty() && (self.entries.len()>=self.entry_limit || self.bytes.saturating_add(pixels.len()).saturating_add(reserve)>self.byte_limit) {
            let old=self.entries.remove(0_usize);self.bytes=self.bytes.saturating_sub(old.pixels.len());
        }
        self.bytes=self.bytes.saturating_add(pixels.len());
        self.entries.push(Entry {metadata,fingerprint,pixels:pixels.to_vec(),texture:Rc::clone(&texture)});
        Ok(Some(texture))
    }
    /// Optional page admission never changes a strict ordinary source upload error.
    fn raster(&mut self,surface:&SurfaceRef,metadata:&Metadata,packed:bool)->Result<Raster,String> {
        if packed {
            if self.page.is_none() {match atlas::Page::new(Rc::clone(&self.creator)){Ok(page)=>self.page=Some(Rc::new(page)),Err(_error)=>self.page_failed=true}}
            if let Some(page)=self.page.as_ref().filter(|_page|!self.page_failed) {
                if Rc::strong_count(page)==1_usize {page.empty();}
                match page.insert(surface,metadata) {Ok(Some(source))=>return Ok(Raster::Packed {page:Rc::clone(page),source}),Ok(None)=>{},Err(_error)=>self.page_failed=true}
            }
        }
        NativeTexture::new(Rc::clone(&self.creator),surface).map(|texture|Raster::Direct(Rc::new(texture)))
    }
}

/// Session guard: renderer ownership only, deliberately independent of font lifetimes.
pub struct Scope {
    /// Shared active count; nested gameplay on the menu canvas preserves the cache.
    scopes:Option<Rc<Cell<usize>>>,
}
impl Scope {
    /// Starts or joins a same-renderer session; unexpected borrowed TLS stays uncached.
    pub fn new(canvas:&Canvas<Window>)->Self {
        if canvas.info().flags & ACCELERATED==0_u32 {return Self {scopes:None};}
        Self::begin(canvas)
    }

    /// Exercises the accelerated-cache policy on deterministic memory SDL in tests.
    #[cfg(test)]
    pub fn for_memory_test(canvas:&Canvas<Window>)->Self {Self::begin(canvas)}

    /// Admits a known cache-worthy renderer; tests use memory SDL for exact oracles.
    fn begin(canvas:&Canvas<Window>)->Self {
        let scopes=CACHE.with(|slot| {
            let Ok(mut slot)=slot.try_borrow_mut() else {return None;};
            if let Some(cache)=slot.as_ref().filter(|cache|cache.creator.raw()==canvas.raw() && cache.scopes.get()>0_usize) {
                cache.scopes.set(cache.scopes.get().saturating_add(1_usize));return Some(Rc::clone(&cache.scopes));
            }
            let scopes=Rc::new(Cell::new(1_usize));
            *slot=Some(Cache {creator:Rc::new(canvas.texture_creator()),scopes:Rc::clone(&scopes),entries:Vec::new(),bytes:0_usize,page:None,page_failed:false,entry_limit:ENTRY_LIMIT,byte_limit:BYTE_LIMIT});
            Some(scopes)
        });
        Self {scopes}
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let Some(scopes)=self.scopes.as_ref() else {return;};
        scopes.set(scopes.get().saturating_sub(1_usize));
        if scopes.get()==0_usize {
            CACHE.with(|slot| {
                if let Ok(mut slot)=slot.try_borrow_mut() {
                    if slot.as_ref().is_some_and(|cache|Rc::ptr_eq(&cache.scopes,scopes)) {*slot=None;}
                }
            });
        }
    }
}

/// Looks up exact CPU raster output only within a live matching renderer session.
fn texture(canvas:&Canvas<Window>,surface:&SurfaceRef)->Result<Option<Rc<Raster>>,String> {
    if surface.pixel_format_enum().byte_size_per_pixel()!=4_usize {return Ok(None);}
    let Some(pixels)=surface.without_lock() else {return Ok(None);};
    CACHE.with(|slot| {
        let Ok(mut slot)=slot.try_borrow_mut() else {return Ok(None);};
        if slot.as_ref().is_some_and(|cache|cache.scopes.get()==0_usize) {*slot=None;}
        let Some(cache)=slot.as_mut().filter(|cache|cache.creator.raw()==canvas.raw()) else {return Ok(None);};
        cache.texture(surface,pixels)
    })
}

/// Copies unchanged text without repeated GPU upload/destruction; ordinary fallback remains.
pub fn copy(canvas:&mut Canvas<Window>,surface:&SurfaceRef,destination:Rect,linear:bool)->Result<(),String> {
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_bitmapfont.cpp::aui_BitmapFont::Load/DrawString
     * retains drawing resources; ctp2_source/ctp2_code/ui/aui_common/aui_textbase.cpp::DrawThisText owns text.
     * ctp2/ctp2_data/english/uidata/layouts/ctp_template.ldl::{CTP2_STANDARD_FONT,CTP_GREY_TITLE_FONT}
     * and existing gameplay/menu layout still supply all raster/position/color decisions.
     * Our accelerated SDL path formerly created/destroyed one texture per label;
     * SDL2 SDL_DestroyTexture flushes commands referencing it, and translated
     * GL drivers amplify repeated glTexImage/delete into severe frame stalls.
     * Retain exact raster uploads instead. No font-pointer lifetime/ABA keys,
     * guessed glyph atlas, changed typography, clipping or skipped labels.
     * Hashes only narrow candidates; owned full bytes + conversion metadata
     * prove reuse even after fonts/surfaces reload. Explicit filtering resets
     * shared texture state. Out-of-scope/oversized/locked/indexed surfaces retain
     * ordinary upload/error behavior. Copy calls occur outside TLS borrows;
     * construction/eviction hold only this thread's cache borrow and never call
     * user callbacks. Software renderers retain their cheaper transient path.
     */
    let texture=match texture(canvas,surface)? {
        Some(texture)=>texture,
        None=>Rc::new(Raster::Direct(Rc::new(NativeTexture::new(Rc::new(canvas.texture_creator()),surface)?))),
    };
    texture.copy(canvas,destination,linear)
}

/// Discards native resources after SDL target/device reset, preserving live scopes.
///
/// # Errors
/// Returns an error if reset is attempted reentrantly during a cache borrow.
pub fn invalidate()->Result<(),String> {
    RESET.with(|reset|reset.set(reset.get().saturating_add(1_u64)));
    CACHE.try_with(|slot| {
        let mut slot=slot.try_borrow_mut().map_err(|error|error.to_string())?;
        if let Some(cache)=slot.as_mut() {cache.entries.clear();cache.bytes=0_usize;cache.page=None;cache.page_failed=false;}
        Ok(())
    }).map_err(|error|error.to_string())?
}

/// Resource invalidation signal only; never a visual/authority state equality key.
pub fn reset_epoch()->u64 {RESET.with(Cell::get)}

/// Reports retained native uploads for fileless production text-routing regressions.
#[cfg(test)]
pub fn entries_for_test()->usize {
    CACHE.with(|slot|slot.try_borrow().ok().and_then(|slot|slot.as_ref().map(|cache|cache.entries.len())).unwrap_or(0_usize))
}

#[cfg(test)]
mod tests;
