//! Pure in-memory SDL surfaces; no video driver, files or process-global changes.
use super::{Cache, Key, Request};
use alloc::borrow::Cow;
use core::cell::Cell;
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::BlendMode,
    surface::Surface,
};

/// Final fallible SDL status is asserted outside a Result-returning function;
/// actual regression assertions remain inside the independent memory scenario.
pub(super) fn check(run: impl FnOnce() -> Result<(), String>) {
    let result = run();
    assert!(
        result.is_ok(),
        "memory-only actor atlas regression: {result:?}"
    );
}

/// No renderer/vendor name overrides; malformed/fractional raster uses reference.
#[test]
fn accelerated_integer_policy_preserves_software_and_fractional_fallback() {
    for scale in [
        (1.0_f32, 1.0_f32),
        (2.0_f32, 4.0_f32),
        (1.25_f32, 1.0_f32),
        (0.0_f32, 1.0_f32),
        (-1.0_f32, 1.0_f32),
        (f32::NAN, 1.0_f32),
        (f32::INFINITY, 1.0_f32),
    ] {
        let exact = super::raster(scale.0) && super::raster(scale.1);
        assert_eq!(
            super::compatible(super::ACCELERATED, scale, false),
            exact,
            "portable accelerated scale policy"
        );
        assert!(
            !super::compatible(1_u32, scale, false),
            "production software keeps original painter"
        );
        assert_eq!(
            super::compatible(1_u32, scale, true),
            exact,
            "memory surfaces test the same exact pixel contract"
        );
    }
}
/// Software reflected subrectangles use an extra ARGB crop/conversion in SDL,
/// changing blend rounding (actual Settler direction5); retain standalone copies.
#[test]
fn software_reflection_rejects_before_source_access_or_cache_publication() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        for alpha in [51_u8, 255_u8] {
            assert!(
                !cache
                    .copy(
                        &mut canvas,
                        &creator,
                        Request {
                            key: Key::Sprite((2_u16, 0_usize, 3_u8, 0_u16)),
                            size: (2_u32, 2_u32),
                            destination: Rect::new(1_i32, 1_i32, 2_u32, 2_u32),
                            flipped: true,
                            alpha
                        },
                        || Err(crate::gameplay::asset_error(
                            "unsupported reflection must keep original source copy".to_owned()
                        ))
                    )
                    .map_err(|error| error.to_string())?,
                "exact standalone software reflection path"
            );
        }
        assert_eq!(
            cache.counts(),
            (0_usize, 0_usize),
            "unsupported source is never cached or uploaded"
        );
        Ok(())
    });
}
/// Long same-texture runs stay bounded without unsafe/manual render flushing;
/// both source categories share each alternating page, then remain warm.
#[test]
fn bounded_native_copy_runs_alternate_two_visual_lanes_without_warm_uploads() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(8_u32, 8_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let pixels = source();
        let calls = Cell::new(0_usize);
        for index in 0_usize..32_usize {
            let key = if index.rem_euclid(2_usize) == 0_usize {
                Key::Sprite((3_u16, 0_usize, 0_u8, 0_u16))
            } else {
                Key::Herald((12_u16, [0_u8; 3_usize], None))
            };
            assert!(
                cache
                    .copy(
                        &mut canvas,
                        &creator,
                        Request {
                            key,
                            size: (2_u32, 2_u32),
                            destination: Rect::new(1_i32, 1_i32, 2_u32, 2_u32),
                            flipped: false,
                            alpha: 255_u8
                        },
                        || {
                            calls.set(calls.get().saturating_add(1_usize));
                            Ok(Cow::Borrowed(pixels.as_slice()))
                        }
                    )
                    .map_err(|error| error.to_string())?,
                "bounded native region"
            );
            if index == 15_usize {
                assert_eq!(
                    cache.counts(),
                    (1_usize, 2_usize),
                    "first16 copies share one texture"
                );
            }
            if index == 16_usize {
                assert_eq!(
                    cache.counts(),
                    (2_usize, 3_usize),
                    "next copy switches texture, bounding SDL geometry batches without a dummy draw or unsafe flush"
                );
            }
        }
        assert_eq!(
            calls.get(),
            4_usize,
            "each immutable visual source uploads only once in each bounded lane"
        );
        for _pass in 0_usize..4_usize {
            cache.begin(&canvas);
            for index in 0_usize..128_usize {
                let key = if index.rem_euclid(2_usize) == 0_usize {
                    Key::Sprite((3_u16, 0_usize, 0_u8, 0_u16))
                } else {
                    Key::Herald((12_u16, [0_u8; 3_usize], None))
                };
                assert!(
                    cache
                        .copy(
                            &mut canvas,
                            &creator,
                            Request {
                                key,
                                size: (2_u32, 2_u32),
                                destination: Rect::new(1_i32, 1_i32, 2_u32, 2_u32),
                                flipped: false,
                                alpha: 255_u8
                            },
                            || Err(crate::gameplay::asset_error(
                                "warm visual source must not be read or uploaded".to_owned()
                            ))
                        )
                        .map_err(|error| error.to_string())?,
                    "both alternating lanes stay warm"
                );
            }
        }
        assert_eq!(
            cache.counts(),
            (2_usize, 4_usize),
            "neither frame identity nor actor count grows resources"
        );
        Ok(())
    });
}
/// Sprite/herald sources share native pages, with no warm provider/upload.
#[test]
fn actor_regions_share_one_page_across_short_passes_without_reasking_warm_source_pixels() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(32_u32, 32_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let pixels = source();
        let calls = Cell::new(0_usize);
        let body = Key::Sprite((3_u16, 0_usize, 0_u8, 0_u16));
        let herald = Key::Herald((12_u16, [0_u8; 3_usize], None));
        for index in 0_usize..100_usize {
            if index.rem_euclid(2_usize) == 0_usize {
                cache.begin(&canvas);
            }
            let key = if index.rem_euclid(2_usize) == 0_usize {
                body
            } else {
                herald
            };
            assert!(
                cache
                    .copy(
                        &mut canvas,
                        &creator,
                        Request {
                            key,
                            size: (2_u32, 2_u32),
                            destination: Rect::new(3_i32, 5_i32, 8_u32, 8_u32),
                            flipped: false,
                            alpha: 255_u8
                        },
                        || {
                            calls.set(calls.get().saturating_add(1_usize));
                            Ok(Cow::Borrowed(pixels.as_slice()))
                        }
                    )
                    .map_err(|error| error.to_string())?,
                "source regions share without flattening"
            );
        }
        assert_eq!(
            calls.get(),
            2_usize,
            "one upload per immutable image, not actor/frame"
        );
        assert_eq!(cache.counts(), (1_usize, 2_usize), "one page/two regions");
        assert_eq!(
            cache.location(body),
            cache.location(herald),
            "same texture can batch ordered copies"
        );
        assert!(cache.location(body).is_some(), "actual resident page");
        Ok(())
    });
}
/// Clipped/reflected nearest/linear samples equal the standalone source, not a
/// neighboring atlas image. All comparisons cover complete native framebuffers.
#[test]
fn padded_regions_match_direct_filtering_clip_and_integer_raster_matrix() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(32_u32, 32_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let pixels = source();
        let mut direct = creator
            .create_texture_static(PixelFormatEnum::RGBA32, 2_u32, 2_u32)
            .map_err(|error| error.to_string())?;
        direct
            .update(None, &pixels, 8_usize)
            .map_err(|error| error.to_string())?;
        direct.set_blend_mode(BlendMode::Blend);
        let mut request = Request {
            key: Key::Sprite((3_u16, 0_usize, 0_u8, 0_u16)),
            size: (2_u32, 2_u32),
            destination: Rect::new(1_i32, 1_i32, 5_u32, 7_u32),
            flipped: false,
            alpha: 255_u8,
        };
        assert!(
            cache
                .copy(&mut canvas, &creator, request, || Ok(Cow::Borrowed(
                    pixels.as_slice()
                )))
                .map_err(|error| error.to_string())?,
            "initial source is resident"
        );
        for case in 0_u8..32_u8 {
            let linear = case & 1_u8 != 0_u8;
            let clip = (case & 2_u8 != 0_u8).then(|| Rect::new(4_i32, 4_i32, 9_u32, 11_u32));
            request.flipped = case & 4_u8 != 0_u8;
            request.alpha = if case & 8_u8 != 0_u8 { 87_u8 } else { 255_u8 };
            let scale = if case & 16_u8 != 0_u8 {
                2.0_f32
            } else {
                1.0_f32
            };
            crate::gameplay::runtime::frame::texture_sampling(&direct, linear)
                .map_err(|error| error.to_string())?;
            for page in &cache.pages {
                crate::gameplay::runtime::frame::texture_sampling(&page.texture, linear)
                    .map_err(|error| error.to_string())?;
            }
            canvas.set_scale(scale, scale)?;
            canvas.set_clip_rect(clip);
            cache.begin(&canvas);
            canvas.set_draw_color(Color::RGB(31_u8, 69_u8, 101_u8));
            canvas.clear();
            let shared = cache
                .copy(&mut canvas, &creator, request, || {
                    Err(crate::gameplay::asset_error(
                        "warm source must not be requested".to_owned(),
                    ))
                })
                .map_err(|error| error.to_string())?;
            assert_eq!(
                shared, !request.flipped,
                "software reflection retains exact standalone crop/blend path"
            );
            if !shared {
                direct.set_alpha_mod(request.alpha);
                canvas.copy_ex(
                    &direct,
                    None,
                    request.destination,
                    0.0_f64,
                    None,
                    request.flipped,
                    false,
                )?;
            }
            let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            canvas.set_draw_color(Color::RGB(31_u8, 69_u8, 101_u8));
            canvas.clear();
            direct.set_alpha_mod(request.alpha);
            canvas.copy_ex(
                &direct,
                None,
                request.destination,
                0.0_f64,
                None,
                request.flipped,
                false,
            )?;
            let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            assert_eq!(
                actual, expected,
                "full memory surface filtering/clip/flip/alpha/raster case{case}"
            );
        }
        Ok(())
    });
}
/// Partial alpha and128-alpha shadows match direct source on different backdrops.
#[test]
fn actor_atlas_pixels_equal_original_straight_rgba_not_alpha_flattened() {
    check(|| {
        let _guard = crate::sdl_test_lock::lock_sdl_for_test()?;
        let mut canvas = Surface::new(32_u32, 32_u32, PixelFormatEnum::RGBA32)?.into_canvas()?;
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        cache.begin(&canvas);
        let pixels = source();
        let mut direct = creator
            .create_texture_static(PixelFormatEnum::RGBA32, 2_u32, 2_u32)
            .map_err(|error| error.to_string())?;
        direct
            .update(None, &pixels, 8_usize)
            .map_err(|error| error.to_string())?;
        direct.set_blend_mode(BlendMode::Blend);
        for background in [
            Color::RGB(17_u8, 33_u8, 65_u8),
            Color::RGB(201_u8, 150_u8, 99_u8),
        ] {
            for flipped in [false, true] {
                for alpha in [255_u8, 127_u8, 0_u8] {
                    canvas.set_draw_color(background);
                    canvas.clear();
                    let shared = cache
                        .copy(
                            &mut canvas,
                            &creator,
                            Request {
                                key: Key::Sprite((3_u16, 0_usize, 0_u8, 0_u16)),
                                size: (2_u32, 2_u32),
                                destination: Rect::new(3_i32, 5_i32, 8_u32, 8_u32),
                                flipped,
                                alpha,
                            },
                            || Ok(Cow::Borrowed(pixels.as_slice())),
                        )
                        .map_err(|error| error.to_string())?;
                    assert_eq!(
                        shared, !flipped,
                        "preserve software standalone reflection rounding exactly"
                    );
                    if !shared {
                        direct.set_alpha_mod(alpha);
                        canvas.copy_ex(
                            &direct,
                            None,
                            Rect::new(3_i32, 5_i32, 8_u32, 8_u32),
                            0.0_f64,
                            None,
                            flipped,
                            false,
                        )?;
                    }
                    let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    canvas.set_draw_color(background);
                    canvas.clear();
                    direct.set_alpha_mod(alpha);
                    canvas.copy_ex(
                        &direct,
                        None,
                        Rect::new(3_i32, 5_i32, 8_u32, 8_u32),
                        0.0_f64,
                        None,
                        flipped,
                        false,
                    )?;
                    let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    assert_eq!(
                        actual, expected,
                        "full native framebuffer, original straight RGBA and reflection/opacity"
                    );
                }
            }
        }
        Ok(())
    });
}
/// Includes colored transparency, arbitrary partial alpha and original shadow128.
const fn source() -> [u8; 16_usize] {
    [
        19_u8, 41_u8, 73_u8, 87_u8, 0_u8, 0_u8, 0_u8, 128_u8, 110_u8, 90_u8, 70_u8, 255_u8, 1_u8,
        2_u8, 3_u8, 0_u8,
    ]
}
