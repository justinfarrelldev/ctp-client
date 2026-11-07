//! Fileless disjoint alpha, invalid metadata and native retained-resource checks.
use super::{
    BYTE_LIMIT, Color, GameplayTextures, LIMIT, RgbaImage, compose, copies, draw, uploads,
};
use crate::gameplay::runtime::test_support::with_canvas;
use sdl2::render::BlendMode;
use std::path::Path;

/// Disjoint copies must retain128-alpha original shadows, never flatten twice.
#[test]
fn herald_recipe_keeps_exact_original_alpha_and_unknown_vs_known_zero_health() {
    let herald = RgbaImage {
        width: 2_u32,
        height: 2_u32,
        pitch: 8_usize,
        data: vec![
            0_u8, 255_u8, 255_u8, 255_u8, 255_u8, 0_u8, 255_u8, 255_u8, 19_u8, 41_u8, 73_u8, 87_u8,
            0_u8, 0_u8, 0_u8, 0_u8,
        ],
    };
    let flag = solid(1_u32, 1_u32, [0_u8, 255_u8, 255_u8, 255_u8]);
    let color = Color::RGB(70_u8, 90_u8, 110_u8);
    let (known, top) = compose(&herald, &flag, color, Some((0_u32, [255_u8, 0_u8, 0_u8])))
        .expect("checked recipe")
        .expect("small source icons");
    assert_eq!(
        (known.width, known.height, top),
        (2_u32, 8_u32, 6_i32),
        "source flag gap/bar/anchor, no fitted sprite dimensions"
    );
    assert_eq!(
        pixel(&known, 0_usize, 0_usize),
        [70_u8, 90_u8, 110_u8, 255_u8],
        "original player mask tint"
    );
    assert_eq!(
        pixel(&known, 0_usize, 1_usize),
        [0_u8; 4_usize],
        "original gap remains transparent"
    );
    for y in 2_usize..6_usize {
        for x in 0_usize..2_usize {
            assert_eq!(
                pixel(&known, x, y),
                [0_u8, 0_u8, 0_u8, 255_u8],
                "known zero retains4px black frame"
            );
        }
    }
    assert_eq!(
        pixel(&known, 0_usize, 6_usize),
        [70_u8, 90_u8, 110_u8, 255_u8],
        "herald stays at original shield anchor"
    );
    assert_eq!(
        pixel(&known, 1_usize, 6_usize),
        [0_u8, 0_u8, 0_u8, 128_u8],
        "original magenta shadow stays straight128-alpha"
    );
    assert_eq!(
        pixel(&known, 0_usize, 7_usize),
        [19_u8, 41_u8, 73_u8, 87_u8],
        "non-mask RGBA stays byte-exact, no premultiplication"
    );
    let (unknown, _top) = compose(&herald, &flag, color, None)
        .expect("recipe")
        .expect("bounded");
    assert_eq!(
        pixel(&unknown, 0_usize, 2_usize),
        [0_u8; 4_usize],
        "unknown is not a fake known-zero frame"
    );
}
/// Checked corrupt/oversized inputs never publish a partial or unbounded texture.
#[test]
fn herald_recipe_checks_complete_source_pitch_buffer_dimensions_and_memory_budget() {
    let good = solid(2_u32, 2_u32, [255_u8, 255_u8, 255_u8, 255_u8]);
    for case in 0_u8..4_u8 {
        let mut invalid = good.clone();
        match case {
            0_u8 => invalid.pitch = 1_usize,
            1_u8 => {
                invalid.data.pop();
            }
            2_u8 => invalid.width = 0_u32,
            _ => invalid.height = 0_u32,
        }
        assert!(
            compose(&invalid, &good, Color::BLACK, None).is_err(),
            "invalid whole source{case}"
        );
        assert!(
            compose(&good, &invalid, Color::BLACK, None).is_err(),
            "invalid whole flag{case}"
        );
    }
    let large = solid(512_u32, 4096_u32, [1_u8, 2_u8, 3_u8, 255_u8]);
    assert_eq!(
        large.data.len(),
        BYTE_LIMIT,
        "bounded synthetic source, not copyrighted art"
    );
    assert!(
        compose(&large, &good, Color::BLACK, None)
            .expect("valid but oversized atlas")
            .is_none(),
        "independent recipe budget preserves original painter instead of huge allocation"
    );
}
/// Current actual keys reuse uploads; LRU resource bounds are not time/actor caches.
#[test]
fn native_herald_cache_reuses_and_bounds_recipes_without_cross_renderer_state() {
    for _renderer in 0_u8..2_u8 {
        let result = with_canvas((64_u32, 64_u32), |canvas| {
            let creator = canvas.texture_creator();
            let mut textures = GameplayTextures::load(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
                &creator,
                true,
            )
            .map_err(|error| error.to_string())?;
            if copies(&textures) != 0_u64 || uploads(&textures) != 0_u64 {
                return Err("another renderer leaked herald state".to_owned());
            }
            for _frame in 0_u16..100_u16 {
                if !draw(
                    canvas,
                    &mut textures,
                    6_u16,
                    Color::RGB(44_u8, 55_u8, 66_u8),
                    (10_i32, 30_i32),
                    |_| Some((3_u32, Color::RED)),
                )
                .map_err(|error| error.to_string())?
                {
                    return Err("source atlas missing".to_owned());
                }
            }
            if copies(&textures) != 100_u64 || uploads(&textures) != 1_u64 {
                return Err(
                    "warm source atlas copies uploaded or painted more than once".to_owned(),
                );
            }
            for index in 0_usize..LIMIT.saturating_add(2_usize) {
                let color = Color::RGB(
                    u8::try_from(index.rem_euclid(256_usize)).map_err(|error| error.to_string())?,
                    u8::try_from(index.div_euclid(256_usize)).map_err(|error| error.to_string())?,
                    77_u8,
                );
                if !draw(
                    canvas,
                    &mut textures,
                    6_u16,
                    color,
                    (10_i32, 30_i32),
                    |_| None,
                )
                .map_err(|error| error.to_string())?
                {
                    return Err("source recipe unexpectedly unavailable".to_owned());
                }
            }
            if textures.heralds.entries.len() > LIMIT || textures.heralds.bytes > BYTE_LIMIT {
                return Err("herald recipe cache grew beyond its independent budgets".to_owned());
            }
            textures.heralds.clock = u64::MAX;
            if !draw(
                canvas,
                &mut textures,
                6_u16,
                Color::RED,
                (10_i32, 30_i32),
                |_| None,
            )
            .map_err(|error| error.to_string())?
                || textures.heralds.entries.len() != 1_usize
            {
                return Err("exhausted LRU clock failed to reset safely".to_owned());
            }
            Ok(())
        });
        assert!(
            result.is_ok(),
            "bounded renderer-owned herald resources: {result:?}"
        );
    }
}
/// Exceptional raster/primitive states never promise pixel equivalence from an atlas.
#[test]
fn native_herald_unsupported_state_or_missing_source_keeps_original_fallback_available() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
            &creator,
            true,
        )
        .map_err(|error| error.to_string())?;
        canvas.set_scale(1.25_f32, 1.25_f32)?;
        if draw(
            canvas,
            &mut textures,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |_| None,
        )
        .map_err(|error| error.to_string())?
        {
            return Err("fractional raster incorrectly used retained source atlas".to_owned());
        }
        canvas.set_scale(1.0_f32, 1.0_f32)?;
        canvas.set_blend_mode(BlendMode::Add);
        if draw(
            canvas,
            &mut textures,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |_| None,
        )
        .map_err(|error| error.to_string())?
        {
            return Err("unsupported primitive blend used an atlas".to_owned());
        }
        canvas.set_blend_mode(BlendMode::Blend);
        if draw(
            canvas,
            &mut textures,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |width| Some((width, Color::RED)),
        )
        .map_err(|error| error.to_string())?
        {
            return Err("out-of-frame health silently clamped".to_owned());
        }
        if draw(
            canvas,
            &mut textures,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |_| Some((0_u32, Color::RGBA(1_u8, 2_u8, 3_u8, 4_u8))),
        )
        .map_err(|error| error.to_string())?
        {
            return Err("transparent primitive health changed blending".to_owned());
        }
        textures.icons.remove(&23_u16);
        if draw(
            canvas,
            &mut textures,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |_| None,
        )
        .map_err(|error| error.to_string())?
        {
            return Err("missing source flag manufactured art".to_owned());
        }
        let mut empty = GameplayTextures::empty();
        if draw(
            canvas,
            &mut empty,
            6_u16,
            Color::RED,
            (10_i32, 30_i32),
            |_| None,
        )
        .map_err(|error| error.to_string())?
            || copies(&textures) != 0_u64
            || uploads(&textures) != 0_u64
        {
            return Err("fallback had retained side effects".to_owned());
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "source-equivalent fallback boundaries: {result:?}"
    );
}
/// Synthetic pixels only; no installation, output files or process environment.
fn solid(width: u32, height: u32, color: [u8; 4_usize]) -> RgbaImage {
    let pitch = usize::try_from(width)
        .expect("fixture width")
        .saturating_mul(4_usize);
    let count = usize::try_from(width)
        .expect("width")
        .saturating_mul(usize::try_from(height).expect("height"));
    RgbaImage {
        width,
        height,
        pitch,
        data: core::iter::repeat_n(color, count).flatten().collect(),
    }
}
/// Checked known synthetic pixel, no production composition helper in the oracle.
fn pixel(image: &RgbaImage, x: usize, y: usize) -> [u8; 4_usize] {
    let offset = y
        .saturating_mul(image.pitch)
        .saturating_add(x.saturating_mul(4_usize));
    image.data[offset..offset.saturating_add(4_usize)]
        .try_into()
        .expect("complete known source pixel")
}
