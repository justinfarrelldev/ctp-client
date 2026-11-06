//! Owned raster reuse across frames only under immutable, non-ABA font epochs.
use alloc::{collections::VecDeque, rc::Rc};
use core::cell::{Cell, RefCell};
use sdl2::{pixels::Color, surface::{Surface, SurfaceRef}, ttf::Font};
use crate::gameplay::{GameplayError, runtime::fonts::RenderFonts};

/// Bound retained text and native surface payload; fixed entry metadata is additional.
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// FIFO bounds independent of input label cardinality.
const MAX_ENTRIES: usize = 256;

/// Owning pixels may outlive a cache eviction, never a borrowed map entry.
type Raster = Rc<Surface<'static>>;

/// Approved scope plus independently owned hit, with no TLS borrow during callbacks.
struct Probe {
    /// Current live owner, rechecked before publication after raster callbacks.
    identity: Rc<Cell<bool>>,
    /// Immutable pixels already owned by this same frame.
    hit: Option<Raster>,
    /// Non-ABA immutable resource proof for cross-frame pixel ownership.
    epoch:Option<crate::gameplay::runtime::fonts::retention::Stamp>,
}

/// One immutable, fully keyed raster artifact; no renderer or world is retained.
struct Entry {
    /// Approved live font identity; never dereferenced or persisted across scopes.
    font: usize,
    /// None is allowed only for deliberately frame-local unmanaged test scopes.
    epoch:Option<crate::gameplay::runtime::fonts::retention::Stamp>,
    /// Complete UTF-8 input, not a hash or revision hint.
    text: String,
    /// Exact requested text color, including alpha.
    color: [u8; 4],
    /// Native wrapped/unwrapped recipe distinction.
    wrap: Option<u32>,
    /// Independently owned native pixels, shared read-only within this frame.
    surface: Raster,
    /// Actual pitch*height plus input bytes retained by this entry.
    bytes: usize,
}

/// Thread-local data has no borrowed references; its owner scope holds those roots.
struct Cache {
    /// Identity prevents an outer/out-of-order scope drop from clearing a newer one.
    identity: Rc<Cell<bool>>,
    /// Only fonts frozen by the current typed scope may reuse pixels.
    approved: Vec<usize>,
    /// Resource epochs qualify addresses; dead/changed fonts cannot alias stored pixels.
    epochs:Vec<(usize,crate::gameplay::runtime::fonts::retention::Stamp)>,
    /// Bounded insertion order, not a global lifetime cache.
    entries: VecDeque<Entry>,
    /// Sum of retained pixel/input payload.
    bytes: usize,
}

std::thread_local! {
    /// SDL/font work stays on its rendering thread; no global cross-session surface.
    static ACTIVE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

/// Immutable borrows prevent font drop/style/hinting/kerning changes during reuse.
/// Rc also prevents moving this thread-local owner to another thread.
pub(in crate::gameplay::runtime::render) struct RasterScope<'frame, 'ttf: 'frame, 'rwops: 'frame> {
    /// Actual body and management roots stay alive and immutable through Drop.
    _fonts: RenderFonts<'frame, 'ttf, 'rwops>,
    /// None when no fonts were approved; no memo is active in that case.
    identity: Option<Rc<Cell<bool>>>,
}

impl<'frame, 'ttf: 'frame, 'rwops: 'frame> RasterScope<'frame, 'ttf, 'rwops> {
    /// Nested scopes discard outer entries; never restore a possibly expired owner.
    pub(in crate::gameplay::runtime::render) fn new(fonts: RenderFonts<'frame, 'ttf, 'rwops>) -> Self {
        Self::start_epochs(fonts, fonts.raster_font_keys(),fonts.raster_epoch_keys())
    }

    /// Safe cross-frame epoch seam; legacy address-only test scopes stay frame-local.
    fn start_epochs(fonts:RenderFonts<'frame,'ttf,'rwops>,approved:Vec<usize>,epochs:Vec<(usize,crate::gameplay::runtime::fonts::retention::Stamp)>)->Self {
        let identity = (!approved.is_empty()).then(|| Rc::new(Cell::new(true)));
        let _entered = ACTIVE.try_with(|active| {
            if let Ok(mut slot) = active.try_borrow_mut() {
                let mut entries=slot.take().map_or_else(VecDeque::new,|cache|cache.entries);
                entries.retain(|entry|entry.epoch.as_ref().is_some_and(|epoch|epochs.iter().any(|binding|binding.0==entry.font && &binding.1==epoch)));
                let bytes=entries.iter().map(|entry|entry.bytes).sum();
                *slot = identity.as_ref().map(|identity| Cache { identity: Rc::clone(identity), approved, epochs, entries, bytes });
            }
        });
        Self { _fonts: fonts, identity }
    }

    /// Legacy fake addresses have no epoch and deliberately remain frame-local.
    #[cfg(test)]
    fn start(fonts:RenderFonts<'frame,'ttf,'rwops>,approved:Vec<usize>)->Self {Self::start_epochs(fonts,approved,Vec::new())}
}

impl Drop for RasterScope<'_, '_, '_> {
    fn drop(&mut self) {
        // Even unexpected borrowed TLS cannot keep an expired font owner usable.
        if let Some(identity) = self.identity.as_ref() { identity.set(false); }
        let _cleared = ACTIVE.try_with(|active| {
            if let Ok(mut slot) = active.try_borrow_mut() {
                if slot.as_ref().is_some_and(|cache| self.identity.as_ref().is_some_and(|identity| Rc::ptr_eq(identity, &cache.identity)) && cache.epochs.is_empty()) { *slot = None; }
            }
        });
    }
}

/// Ordinary callers outside an approved immutable frame keep the original raster path.
pub(super) fn with_surface(
    font: &Font<'_, '_>, text: &str, color: Color, wrap: Option<u32>,
    raster: impl FnOnce() -> Result<Surface<'static>, GameplayError>,
    draw: impl FnOnce(&SurfaceRef) -> Result<(), GameplayError>,
) -> Result<(), GameplayError> {
    with_identity(core::ptr::from_ref(font).addr(), text, [color.r, color.g, color.b, color.a], wrap, raster, draw)
}

/// Private injection seam permits fileless work/pixel tests without installed fonts.
fn with_identity(
    font: usize, text: &str, color: [u8; 4], wrap: Option<u32>,
    raster: impl FnOnce() -> Result<Surface<'static>, GameplayError>,
    draw: impl FnOnce(&SurfaceRef) -> Result<(), GameplayError>,
) -> Result<(), GameplayError> {
    /* Released ui/aui_common/aui_textbase.cpp::TextReloadFont and the installed
     * per-control LDL faces/styles remain authoritative. The typed frame owner
     * freezes those actual Font objects; identical inputs may share only their
     * owned raster pixels. Font address alone is NEVER a lifetime/epoch proof.
     * No glyph/style/control/scaling changes, GPU retention or world authority.
     * Original UI-FONT-001: TextReloadFont assigns a failed/null replacement,
     * then DrawThisText dereferences it. Do not port that failure path: native
     * fonts remain typed/optional, and failed raster admission cannot discard
     * this frame's valid font owner or previously successful pixels.
     */
    let probe = if text.len() > MAX_BYTES { None } else {
        ACTIVE.try_with(|active| {
            let mut slot = active.try_borrow_mut().ok()?;
            let cache = slot.as_mut().filter(|cache| cache.identity.get() && cache.approved.contains(&font))?;
            let epoch=cache.epochs.iter().find(|binding|binding.0==font).map(|binding|binding.1.clone());
            let index=cache.entries.iter().position(|entry| entry.font == font && entry.epoch==epoch && entry.text == text && entry.color == color && entry.wrap == wrap);
            let hit=index.and_then(|index|{let entry=cache.entries.remove(index)?;let retained=Rc::clone(&entry.surface);cache.entries.push_back(entry);Some(retained)});
            Some(Probe { identity: Rc::clone(&cache.identity), hit,epoch })
        }).ok().flatten()
    };
    let Some(probe) = probe else { let surface = raster()?; return draw(&surface); };
    if let Some(surface) = probe.hit { return draw(&surface); }
    let surface = Rc::new(raster()?);
    let bytes = usize::try_from(surface.pitch()).ok().and_then(|pitch| usize::try_from(surface.height()).ok().and_then(|height| pitch.checked_mul(height))).and_then(|pixels| pixels.checked_add(text.len()));
    if let Some(bytes) = bytes.filter(|bytes| *bytes <= MAX_BYTES) {
        let _stored = ACTIVE.try_with(|active| {
            let Ok(mut slot) = active.try_borrow_mut() else { return; };
            let Some(cache) = slot.as_mut().filter(|cache| cache.identity.get() && Rc::ptr_eq(&cache.identity, &probe.identity)) else { return; };
            while cache.entries.len() >= MAX_ENTRIES || cache.bytes.checked_add(bytes).is_none_or(|total| total > MAX_BYTES) {
                let Some(evicted) = cache.entries.pop_front() else { break; };
                cache.bytes = cache.bytes.saturating_sub(evicted.bytes);
            }
            cache.entries.push_back(Entry { font, epoch:probe.epoch.clone(),text: text.to_owned(), color, wrap, surface: Rc::clone(&surface), bytes });
            cache.bytes = cache.bytes.saturating_add(bytes);
        });
    }
    draw(&surface)
}

#[cfg(test)]
mod tests;
