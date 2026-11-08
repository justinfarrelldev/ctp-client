//! Bounded lifetime and retry-safe publication on memory-only SDL surfaces.
use super::{Cache, Key, PAGE_LIMIT, REGION_LIMIT, Request, SIDE, tests::check};
use alloc::borrow::Cow;
use core::cell::Cell;
use sdl2::{pixels::PixelFormatEnum, rect::Rect, surface::Surface};

/// Four pages cannot evict current-pass sources. Next pass may reclaim only the
/// least-recent unused page, removing ALL old aliases without growing storage.
#[test]
fn pages_stay_bounded_and_current_pass_sources_survive_lru_reclamation() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let size = (SIDE.saturating_sub(2_u32), SIDE.saturating_sub(2_u32));
        let length = usize::try_from(size.0)
            .map_err(|error| error.to_string())?
            .saturating_mul(usize::try_from(size.1).map_err(|error| error.to_string())?)
            .saturating_mul(4_usize);
        let pixels = vec![83_u8; length];
        for index in 0_usize..PAGE_LIMIT {
            assert!(
                cache
                    .copy(&mut canvas, &creator, request(index, size), || Ok(
                        Cow::Borrowed(pixels.as_slice())
                    ))
                    .map_err(|error| error.to_string())?,
                "one whole padded region per page"
            );
        }
        let calls = Cell::new(0_usize);
        assert!(
            !cache
                .copy(&mut canvas, &creator, request(PAGE_LIMIT, size), || {
                    calls.set(1_usize);
                    Ok(Cow::Borrowed(pixels.as_slice()))
                })
                .map_err(|error| error.to_string())?,
            "never evict a source already drawn in this pass"
        );
        assert_eq!(
            calls.get(),
            0_usize,
            "no unadmitted cold provider/allocation/upload"
        );
        assert_eq!(
            cache.counts(),
            (PAGE_LIMIT, PAGE_LIMIT),
            "independent GPU/entry budgets"
        );
        cache.begin(&canvas);
        assert!(
            cache
                .copy(&mut canvas, &creator, request(0_usize, size), || Err(
                    crate::gameplay::asset_error("warm source provider must not run".to_owned())
                ))
                .map_err(|error| error.to_string())?,
            "refresh page0 LRU"
        );
        assert!(
            cache
                .copy(&mut canvas, &creator, request(PAGE_LIMIT, size), || Ok(
                    Cow::Borrowed(pixels.as_slice())
                ))
                .map_err(|error| error.to_string())?,
            "reuse old page1, not current page0"
        );
        assert!(
            cache.location(key(0_usize)).is_some(),
            "current page survives"
        );
        assert!(
            cache.location(key(1_usize)).is_none(),
            "evicted key cannot alias replacement pixels"
        );
        assert_eq!(
            cache.location(key(PAGE_LIMIT)),
            Some(1_usize),
            "deterministic unused-page LRU"
        );
        assert_eq!(
            cache.counts(),
            (PAGE_LIMIT, PAGE_LIMIT),
            "page count never grows"
        );
        cache.clock = u64::MAX;
        cache.begin(&canvas);
        assert_eq!(
            cache.counts(),
            (0_usize, 0_usize),
            "clock exhaustion clears resources and old key identities together"
        );
        Ok(())
    });
}
/// Tiny art cannot grow CPU metadata without bound despite free page pixels.
#[test]
fn region_count_is_bounded_independently_of_page_space() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let pixels = [1_u8, 2_u8, 3_u8, 255_u8];
        for index in 0_usize..REGION_LIMIT {
            assert!(
                cache
                    .copy(
                        &mut canvas,
                        &creator,
                        request(index, (1_u32, 1_u32)),
                        || Ok(Cow::Borrowed(pixels.as_slice()))
                    )
                    .map_err(|error| error.to_string())?,
                "bounded tiny source"
            );
        }
        assert_eq!(
            cache.counts(),
            (2_usize, REGION_LIMIT),
            "finite metadata across two submission lanes"
        );
        assert!(
            !cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(REGION_LIMIT, (1_u32, 1_u32)),
                    || Err(crate::gameplay::asset_error(
                        "unadmitted provider".to_owned()
                    ))
                )
                .map_err(|error| error.to_string())?,
            "no busy-page eviction to exceed entry bound"
        );
        cache.begin(&canvas);
        assert!(
            cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(REGION_LIMIT, (1_u32, 1_u32)),
                    || Ok(Cow::Borrowed(pixels.as_slice()))
                )
                .map_err(|error| error.to_string())?,
            "next pass reclaims unused entries"
        );
        assert_eq!(
            cache.counts(),
            (
                2_usize,
                REGION_LIMIT.div_euclid(2_usize).saturating_add(1_usize)
            ),
            "remove only evicted-page metadata; preserve the other bounded lane"
        );
        Ok(())
    });
}
/// Invalid/failed data consumes no slot/key; a valid later source can retry safely.
#[test]
fn malformed_failed_oversized_and_changed_source_shapes_never_publish_partial_regions() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        for size in [(0_u32, 1_u32), (SIDE, 1_u32), (u32::MAX, u32::MAX)] {
            assert!(
                !cache
                    .copy(&mut canvas, &creator, request(0_usize, size), || Err(
                        crate::gameplay::asset_error(
                            "geometry must reject before source access".to_owned()
                        )
                    ))
                    .map_err(|error| error.to_string())?,
                "invalid bounded geometry"
            );
        }
        assert!(
            !cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(0_usize, (1_u32, 1_u32)),
                    || Ok(Cow::Borrowed(&[1_u8, 2_u8, 3_u8]))
                )
                .map_err(|error| error.to_string())?,
            "complete four-byte pixel required"
        );
        assert!(
            cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(0_usize, (1_u32, 1_u32)),
                    || Err(crate::gameplay::asset_error(
                        "injected source failure".to_owned()
                    ))
                )
                .is_err(),
            "actual source error stays error"
        );
        assert_eq!(
            cache.counts(),
            (0_usize, 0_usize),
            "no page/entry reserved by rejected input"
        );
        assert!(
            cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(0_usize, (1_u32, 1_u32)),
                    || Ok(Cow::Borrowed(&[1_u8, 2_u8, 3_u8, 255_u8]))
                )
                .map_err(|error| error.to_string())?,
            "valid retry"
        );
        assert!(
            !cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(0_usize, (2_u32, 2_u32)),
                    || Err(crate::gameplay::asset_error(
                        "changed-size cache alias must not request data".to_owned()
                    ))
                )
                .map_err(|error| error.to_string())?,
            "same key cannot reuse changed dimensions"
        );
        assert_eq!(
            cache.counts(),
            (1_usize, 1_usize),
            "valid prior region stays intact"
        );
        canvas.set_scale(1.25_f32, 1.0_f32)?;
        cache.begin(&canvas);
        assert!(
            !cache
                .copy(
                    &mut canvas,
                    &creator,
                    request(1_usize, (1_u32, 1_u32)),
                    || Err(crate::gameplay::asset_error(
                        "fractional fallback".to_owned()
                    ))
                )
                .map_err(|error| error.to_string())?,
            "unsupported raster retains direct painter"
        );
        Ok(())
    });
}
/// Exercise native-failure deactivation without forcing OOM or destroying a
/// borrowed renderer; future passes must not allocate/upload/retry the provider.
#[test]
fn native_failure_discards_regions_and_keeps_future_passes_on_direct_fallback() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        for index in 0_usize..32_usize {
            assert!(
                cache
                    .copy(
                        &mut canvas,
                        &creator,
                        request(index.rem_euclid(2_usize), (1_u32, 1_u32)),
                        || Ok(Cow::Borrowed(&[13_u8, 31_u8, 63_u8, 255_u8]))
                    )
                    .map_err(|error| error.to_string())?,
                "both source lanes resident before injected native failure"
            );
        }
        assert_eq!(
            cache.counts(),
            (2_usize, 4_usize),
            "actual native resources before failure"
        );
        cache.disable("injected native allocation/update failure");
        for _pass in 0_usize..64_usize {
            cache.begin(&canvas);
            assert!(
                !cache
                    .copy(
                        &mut canvas,
                        &creator,
                        request(0_usize, (1_u32, 1_u32)),
                        || Err(crate::gameplay::asset_error(
                            "disabled native cache must not read/reallocate/retry".to_owned()
                        ))
                    )
                    .map_err(|error| error.to_string())?,
                "future passes preserve direct painter"
            );
        }
        assert_eq!(
            cache.counts(),
            (0_usize, 0_usize),
            "no stale source aliases or resource growth after native failure"
        );
        Ok(())
    });
}
/// Identical immutable source keys in separate renderer owners must not alias
/// native textures or reuse pixels from another installed/root resource owner.
#[test]
fn visual_sources_are_renderer_local_even_when_their_keys_are_identical() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut first_canvas =
            Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let first_creator = first_canvas.texture_creator();
        let mut first_cache = Cache::default();
        first_cache.begin(&first_canvas);
        let mut second_canvas =
            Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let second_creator = second_canvas.texture_creator();
        let mut second_cache = Cache::default();
        second_cache.begin(&second_canvas);
        let first_pixels = [17_u8, 33_u8, 65_u8, 255_u8];
        let second_pixels = [201_u8, 150_u8, 99_u8, 255_u8];
        let source_request = Request {
            destination: Rect::new(0_i32, 0_i32, 1_u32, 1_u32),
            ..request(0_usize, (1_u32, 1_u32))
        };
        assert!(
            first_cache
                .copy(&mut first_canvas, &first_creator, source_request, || Ok(
                    Cow::Borrowed(&first_pixels)
                ))
                .map_err(|error| error.to_string())?,
            "first owner actual native image"
        );
        assert!(
            second_cache
                .copy(&mut second_canvas, &second_creator, source_request, || Ok(
                    Cow::Borrowed(&second_pixels)
                ))
                .map_err(|error| error.to_string())?,
            "second owner actual native image"
        );
        assert_eq!(
            first_canvas.read_pixels(Some(source_request.destination), PixelFormatEnum::RGBA32)?,
            first_pixels,
            "first renderer keeps its own pixels"
        );
        assert_eq!(
            second_canvas.read_pixels(Some(source_request.destination), PixelFormatEnum::RGBA32)?,
            second_pixels,
            "same visual key cannot import another renderer's pixels"
        );
        assert_eq!(
            first_cache.counts(),
            (1_usize, 1_usize),
            "first native cache"
        );
        assert_eq!(
            second_cache.counts(),
            (1_usize, 1_usize),
            "second independent native cache"
        );
        Ok(())
    });
}
/// Fixed source recipe, never an actor, world revision or timestamp identity.
fn key(index: usize) -> Key {
    Key::Sprite((3_u16, index, 0_u8, 0_u16))
}
/// Small target keeps this resource proof independent of framebuffer size.
fn request(index: usize, size: (u32, u32)) -> Request {
    Request {
        key: key(index),
        size,
        destination: Rect::new(1_i32, 1_i32, 1_u32, 1_u32),
        flipped: false,
        alpha: 255_u8,
    }
}
