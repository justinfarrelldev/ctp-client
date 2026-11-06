//! Fileless scoped raster work/ownership tests use generated pixels, never font files.
use super::{ACTIVE, MAX_BYTES, MAX_ENTRIES, RasterScope, with_identity};
use alloc::rc::Rc;
use crate::gameplay::{GameplayError, runtime_error, runtime::fonts::RenderFonts};
use core::cell::Cell;
use sdl2::{pixels::{Color, PixelFormatEnum}, surface::Surface};

/// Generated immutable pixels have the same ownership contract as native TTF rasters.
fn raster() -> Result<Surface<'static>, GameplayError> {
    let mut surface = Surface::new(4, 3, PixelFormatEnum::RGBA32).map_err(runtime_error)?;
    surface.fill_rect(None, Color::RGBA(17, 91, 203, 211)).map_err(runtime_error)?;
    Ok(surface)
}

#[test]
fn immutable_font_epochs_reuse_rasters_across_frames_but_replacement_and_unscoped_calls_do_not() {
    let owner=crate::gameplay::runtime::fonts::retention::Epoch::default();let calls=Cell::new(0_usize);
    for _frame in 0_u8..3_u8 {
        let _scope=RasterScope::start_epochs(RenderFonts::from(None),vec![1_usize],vec![(1_usize,owner.stamp())]);
        with_identity(1_usize,"static city header",[1_u8,2_u8,3_u8,255_u8],None,||{calls.set(calls.get().saturating_add(1_usize));raster()},|_|Ok(())).expect("epoch-bound raster");
    }
    assert_eq!(calls.get(),1_usize,"UI damage/queue changes must not rerasterize unchanged labels every frame");
    let replacement=crate::gameplay::runtime::fonts::retention::Epoch::default();
    {let _scope=RasterScope::start_epochs(RenderFonts::from(None),vec![1_usize],vec![(1_usize,replacement.stamp())]);
    with_identity(1_usize,"static city header",[1_u8,2_u8,3_u8,255_u8],None,||{calls.set(calls.get().saturating_add(1_usize));raster()},|_|Ok(())).expect("replacement raster");}
    assert_eq!(calls.get(),2_usize,"reused native addresses cannot alias another font epoch");
    with_identity(1_usize,"static city header",[1_u8,2_u8,3_u8,255_u8],None,||{calls.set(calls.get().saturating_add(1_usize));raster()},|_|Ok(())).expect("unscoped ordinary raster");
    assert_eq!(calls.get(),3_usize,"owned old pixels never authorize calls outside a live typed frame");
}

#[test]
fn typed_frame_reuses_duplicate_native_raster_without_skipping_draws() {
    let _scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    let rasters = Cell::new(0_usize);
    let draws = Cell::new(0_usize);
    for _ in 0_u8..2 {
        with_identity(1, "current label", [1, 2, 3, 255], None, || {
            rasters.set(rasters.get().saturating_add(1));
            raster()
        }, |surface| {
            draws.set(draws.get().saturating_add(1));
            assert_eq!((surface.width(), surface.height()), (4, 3), "actual native pixel dimensions");
            Ok(())
        }).expect("generated native raster");
    }
    assert_eq!(rasters.get(), 1, "same approved immutable font/text/color/wrap rasterized once in frame");
    assert_eq!(draws.get(), 2, "every draw still composites current pixels");
}

/// Complete keys distinguish all native raster inputs, not only a font address.
#[test]
fn frame_raster_keys_include_font_text_rgba_and_wrapping() {
    let _scope = RasterScope::start(RenderFonts::from(None), vec![1, 2]);
    let rasters = Cell::new(0_usize);
    for (font, text, color, wrap) in [(1_usize, "one", [1_u8, 2, 3, 255], None), (2, "one", [1, 2, 3, 255], None), (1, "two", [1, 2, 3, 255], None), (1, "one", [1, 2, 3, 254], None), (1, "one", [1, 2, 4, 255], None), (1, "one", [1, 2, 3, 255], Some(20_u32)), (1, "one", [1, 2, 3, 255], Some(21_u32))] {
        for _ in 0_u8..2 {
            with_identity(font, text, color, wrap, || { rasters.set(rasters.get().saturating_add(1)); raster() }, |_| Ok(())).expect("fully keyed raster");
        }
    }
    assert_eq!(rasters.get(), 7, "each complete key rasterizes exactly once, never aliases another recipe");
}

/// Outside/unknown fonts always raster, and no previous frame can certify a new one.
#[test]
fn frame_raster_lifetime_unknown_fonts_nested_scopes_and_expired_owner_fall_back() {
    let calls = Cell::new(0_usize);
    let draw = || with_identity(1, "one", [0; 4], None, || { calls.set(calls.get().saturating_add(1)); raster() }, |_| Ok(())).expect("ordinary raster");
    draw();
    let outer = RasterScope::start(RenderFonts::from(None), vec![1]);
    draw(); draw();
    assert_eq!(calls.get(), 2, "one unscoped and one scoped raster");
    with_identity(2, "unknown", [0; 4], None, raster, |_| Ok(())).expect("unknown font ordinary path");
    ACTIVE.with(|active| assert_eq!(active.borrow().as_ref().expect("current scope").entries.len(), 1, "unknown font never admitted"));
    {
        let _nested = RasterScope::start(RenderFonts::from(None), vec![1]);
        draw(); draw();
    }
    draw();
    assert_eq!(calls.get(), 4, "nested drop never resurrects suspended font-address entries");
    drop(outer);
    draw();
    assert_eq!(calls.get(), 5, "outside scope remains ordinary");
    let scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    draw();
    ACTIVE.with(|active| { let _held = active.borrow_mut(); drop(scope); });
    draw();
    assert_eq!(calls.get(), 7, "expired liveness flag refuses hits even if TLS was borrowed during Drop");
}

/// Raster failures never enter the memo; drawing errors are still executed/reported.
#[test]
fn frame_raster_and_copy_errors_preserve_their_original_boundaries() {
    let _scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    let draws = Cell::new(0_usize);
    assert!(with_identity(1, "failure", [0; 4], None, || Err(runtime_error("native raster failure".to_owned())), |_| { draws.set(1); Ok(()) }).is_err(), "native raster failure remains an error");
    assert_eq!(draws.get(), 0, "failed rasters cannot draw or publish a prefix");
    ACTIVE.with(|active| assert!(active.borrow().as_ref().expect("current scope").entries.is_empty(), "errors do not install negative entries"));
    let rasters = Cell::new(0_usize);
    for _ in 0_u8..2 {
        let error = with_identity(1, "failure", [0; 4], None, || { rasters.set(rasters.get().saturating_add(1)); raster() }, |_| { draws.set(draws.get().saturating_add(1)); Err(runtime_error("native copy failure".to_owned())) });
        assert!(error.is_err(), "each actual native copy error is preserved");
    }
    assert_eq!((rasters.get(), draws.get()), (1, 2), "successful immutable pixels may be reused, but copy work/errors are never cached");
}

/// Failed alternate native work cannot discard an existing valid owner or pixels.
#[test]
fn failed_alternate_raster_keeps_valid_pixels_and_optional_font_fallback() {
    let scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    with_identity(1, "valid", [0; 4], None, raster, |_| Ok(())).expect("valid current pixels");
    assert!(with_identity(1, "failed alternate", [0; 4], None, || Err(runtime_error("native font/raster unavailable".to_owned())), |_| Ok(())).is_err(), "failed alternate remains an explicit error");
    ACTIVE.with(|active| {
        let slot = active.borrow(); let cache = slot.as_ref().expect("live owner retained");
        assert!(cache.identity.get() && Rc::ptr_eq(&cache.identity, scope.identity.as_ref().expect("typed owner")), "failure cannot replace/drop the current valid owner");
        assert_eq!(cache.entries.len(), 1, "only valid original pixels remain");
        assert_eq!(cache.entries[0].text, "valid", "failed work never overwrites successful pixels");
    });
    drop(scope);
    let _optional_fonts = RasterScope::new(RenderFonts::from(None));
    ACTIVE.with(|active| assert!(active.borrow().is_none(), "absent optional fonts never install a null/guessed native font identity"));
    with_identity(1, "ordinary fallback", [0; 4], None, raster, |_| Ok(())).expect("unmanaged native work remains ordinary");
}

/// FIFO byte/entry budgets own their data; evicted handles are independent values.
#[test]
fn frame_raster_retention_is_bounded_owned_and_oversized_inputs_bypass() {
    let _scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    with_identity(1, "held", [0; 4], None, raster, |_| Ok(())).expect("first raster");
    let held = ACTIVE.with(|active| Rc::clone(&active.borrow().as_ref().expect("scope").entries[0].surface));
    for index in 0..MAX_ENTRIES.saturating_add(1) {
        with_identity(1, &format!("label-{index}"), [0; 4], None, raster, |_| Ok(())).expect("bounded raster");
    }
    ACTIVE.with(|active| {
        let slot = active.borrow(); let cache = slot.as_ref().expect("scope");
        assert_eq!(cache.entries.len(), MAX_ENTRIES, "fixed FIFO entry bound");
        assert!(cache.bytes <= MAX_BYTES, "bounded retained payload");
        assert!(!cache.entries.iter().any(|entry| entry.text == "held"), "cold old roots are evicted");
    });
    assert_eq!((held.width(), held.height()), (4, 3), "eviction cannot invalidate independently owned pixels");
    for index in 0_u8..10 {
        with_identity(1, &format!("megabyte-{index}"), [0; 4], None,
            || Surface::new(512, 512, PixelFormatEnum::RGBA32).map_err(runtime_error), |_| Ok(())).expect("bounded large native pixels");
    }
    ACTIVE.with(|active| {
        let slot = active.borrow(); let cache = slot.as_ref().expect("scope");
        assert!(cache.bytes <= MAX_BYTES && cache.entries.len() < 10, "aggregate byte limit evicts before entry limit");
        assert_eq!(cache.bytes, cache.entries.iter().map(|entry| entry.bytes).sum::<usize>(), "actual owned pitch/input accounting is exact");
    });
    let large = || Surface::new(1024, 2049, PixelFormatEnum::RGBA32).map_err(runtime_error);
    let calls = Cell::new(0_usize);
    for _ in 0_u8..2 {
        with_identity(1, "oversized pixels", [0; 4], None, || { calls.set(calls.get().saturating_add(1)); large() }, |_| Ok(())).expect("oversized uncached raster remains available");
    }
    assert_eq!(calls.get(), 2, "oversized pixels never retained");
    let text = "x".repeat(MAX_BYTES.saturating_add(1));
    with_identity(1, &text, [0; 4], None, raster, |_| Ok(())).expect("oversized text keeps ordinary availability");
    ACTIVE.with(|active| assert!(active.borrow().as_ref().expect("scope").entries.iter().all(|entry| entry.text != "oversized pixels" && entry.text != text), "neither oversized key nor pixels retained"));
}

/// Read-only shared surfaces preserve exact pixel bytes on every reuse.
#[test]
fn frame_raster_hits_preserve_actual_pixels_without_borrowing_cache_storage() {
    let _scope = RasterScope::start(RenderFonts::from(None), vec![1]);
    let expected = raster().expect("generated original").with_lock(<[u8]>::to_vec);
    for _ in 0_u8..3 {
        with_identity(1, "pixels", [17, 91, 203, 211], Some(40), raster, |surface| {
            assert_eq!(surface.with_lock(<[u8]>::to_vec), expected, "all actual pitch/alpha bytes match the ordinary raster");
            // A callback can borrow TLS independently: no cache RefCell guard escapes.
            ACTIVE.with(|active| assert!(active.try_borrow_mut().is_ok(), "draw holds no TLS borrow"));
            Ok(())
        }).expect("same read-only raster pixels");
    }
}

