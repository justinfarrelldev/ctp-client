//! Fileless admission, retry, native-pixel and renderer-state invariants.
use super::{Presentation, supported};
use crate::gameplay::{model::GameState, runtime::{Camera, test_support::with_canvas}};
use sdl2::{pixels::{Color, PixelFormatEnum}, rect::Rect};

/// Optional memory is bounded before SDL allocation, including hostile extents.
#[test]
fn presentation_admission_is_native_bounded_and_explicitly_enabled() {
    assert!(supported((2560_u32, 1600_u32), true), "current4MP output fits16MiB");
    for extent in [(0_u32, 600_u32), (800_u32, 0_u32), (3840_u32, 2160_u32), (u32::MAX, u32::MAX)] {
        assert!(!supported(extent, true), "invalid/oversized output retains ordinary chunks: {extent:?}");
    }
    assert!(!supported((800_u32, 600_u32), false), "software/disabled output cannot allocate optional pixels");
}

/// Native candidate failure cannot discard old pixels or create a retry storm.
#[test]
fn optional_creation_failure_preserves_old_storage_and_is_not_retried_each_frame() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = Presentation::default();
        assert!(cache.prepare((16_u32, 16_u32), || creator.create_texture_target(None, 16_u32, 16_u32).map_err(|error| error.to_string())), "first candidate admitted");
        let original = cache.image.as_ref().ok_or("initial image")?.raw();
        let mut failures = 0_u8;
        for _step in 0_u8..4_u8 {
            assert!(!cache.prepare((32_u32, 32_u32), || {failures = failures.saturating_add(1_u8); Err("injected optional allocation failure".to_owned())}), "failed extent falls back");
        }
        assert_eq!(failures, 1_u8, "identical frames cannot retry allocation failures");
        assert_eq!(cache.image.as_ref().ok_or("old image")?.raw(), original, "failed replacement preserves native owner");
        assert!(cache.prepare((16_u32, 16_u32), || Err("must reuse old image".to_owned())), "returning to old dimensions reuses storage");
        assert!(cache.prepare((48_u32, 48_u32), || creator.create_texture_target(None, 48_u32, 48_u32).map_err(|error| error.to_string())), "different extent can admit a candidate");
        assert_eq!(cache.failed, None, "successful replacement clears optional failure");
        Ok(())
    });
    assert!(result.is_ok(), "transactional optional presentation storage: {result:?}");
}

/// An interrupted target paint cannot publish apparently warm ground pixels.
#[test]
fn failed_composition_retries_and_warm_success_restores_exact_pixels_and_state() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let state = GameState::new(8_u16, 8_u16, 1_u8, 42_u64);
        let camera = Camera::centered_on_selected(&state);
        let transform = super::super::super::Transform::capture(canvas).map_err(|error| error.to_string())?;
        let mut cache = Presentation::default();
        let original = Color::RGBA(19_u8, 29_u8, 39_u8, 255_u8);
        canvas.set_draw_color(original);
        let failed = cache.draw(canvas, &creator, &camera, transform, false, true, |target| {
            target.set_draw_color(Color::RGB(255_u8, 0_u8, 0_u8));
            target.clear();
            Err(crate::gameplay::runtime_error("injected partial ground composition".to_owned()))
        });
        assert!(failed.is_err(), "real painter failure is propagated");
        assert!(cache.key.is_none(), "partial target must never become warm");
        assert_eq!(canvas.draw_color(), original, "failed optional paint restores caller color");
        assert!(super::super::super::Transform::capture(canvas).map_err(|error| error.to_string())? == transform, "failed target restores caller transform");
        let mut paints = 0_u8;
        for frame in 0_u8..2_u8 {
            canvas.set_draw_color(original);
            canvas.clear();
            assert!(cache.draw(canvas, &creator, &camera, transform, false, true, |target| {
                paints = paints.saturating_add(1_u8);
                target.set_draw_color(Color::RGB(51_u8, 102_u8, 153_u8));
                target.fill_rect(Rect::new(3_i32, 4_i32, 9_u32, 10_u32)).map_err(crate::gameplay::runtime_error)
            }).map_err(|error| error.to_string())?, "completed target is submitted");
            let pixels = canvas.read_pixels(Some(Rect::new(0_i32, 0_i32, 16_u32, 16_u32)), PixelFormatEnum::RGBA32)?;
            assert_eq!(&pixels[0_usize..4_usize], &[0_u8, 0_u8, 0_u8, 255_u8], "transparent/unknown holes keep original black ground");
            let index = (4_usize * 16_usize + 3_usize) * 4_usize;
            assert_eq!(&pixels[index..index + 4_usize], &[51_u8, 102_u8, 153_u8, 255_u8], "native samples survive completed copy at frame{frame}");
            assert_eq!(canvas.draw_color(), original, "warm/cold paths preserve caller color");
        }
        assert_eq!(paints, 1_u8, "same completed inputs skip chunk resubmission");
        assert!(cache.draw(canvas, &creator, &camera, transform, true, true, |_| {paints = paints.saturating_add(1_u8); Ok(())}).map_err(|error| error.to_string())?, "visible damage repaints even at same camera");
        assert_eq!(paints, 2_u8, "explicit visible damage is never ignored");
        Ok(())
    });
    assert!(result.is_ok(), "completed native presentation retry: {result:?}");
}

/// Continuous panning must not add a full viewport target rebuild every frame.
#[test]
fn changing_camera_uses_direct_chunks_until_the_view_stabilizes() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let state = GameState::new(8_u16, 8_u16, 1_u8, 42_u64);
        let mut camera = Camera::centered_on_selected(&state);
        let transform = super::super::super::Transform::capture(canvas).map_err(|error| error.to_string())?;
        let mut cache = Presentation::default();
        assert!(cache.draw(canvas, &creator, &camera, transform, false, true, |_| Ok(())).map_err(|error| error.to_string())?, "initial stable view composes");
        let mut paints = 0_u8;
        for _step in 0_u8..8_u8 {
            camera.pan_pixels(2_i32, 1_i32);
            assert!(!cache.draw(canvas, &creator, &camera, transform, false, true, |_| {paints = paints.saturating_add(1_u8); Ok(())}).map_err(|error| error.to_string())?, "moving camera retains direct chunk submission without extra FBO work");
        }
        assert_eq!(paints, 0_u8, "panning must never rebuild the optional completed viewport");
        assert!(cache.draw(canvas, &creator, &camera, transform, false, true, |_| {paints = paints.saturating_add(1_u8); Ok(())}).map_err(|error| error.to_string())?, "stopped camera composes its exact new view once");
        assert_eq!(paints, 1_u8, "stable view builds only one completed image");
        Ok(())
    });
    assert!(result.is_ok(), "no continuous camera target-switch regression: {result:?}");
}

/// Unknown transforms retain the exact original direct painter, not guessed copies.
#[test]
fn disabled_and_clipped_presentations_do_not_allocate_or_call_the_painter() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let state = GameState::new(8_u16, 8_u16, 1_u8, 42_u64);
        let camera = Camera::centered_on_selected(&state);
        let mut cache = Presentation::default();
        for enabled in [false, true] {
            if enabled { canvas.set_clip_rect(Rect::new(0_i32, 0_i32, 4_u32, 4_u32)); }
            let transform = super::super::super::Transform::capture(canvas).map_err(|error| error.to_string())?;
            let mut paints = 0_u8;
            assert!(!cache.draw(canvas, &creator, &camera, transform, false, enabled, |_| {paints = paints.saturating_add(1_u8); Ok(())}).map_err(|error| error.to_string())?, "unsupported output takes direct fallback");
            assert_eq!(paints, 0_u8, "fallback does not pre-submit source chunks");
            assert!(cache.image.is_none(), "unsupported output does not allocate optional target");
        }
        Ok(())
    });
    assert!(result.is_ok(), "safe direct presentation fallback: {result:?}");
}
