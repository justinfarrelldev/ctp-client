//! Fileless native terrain-slot startup, reuse, failure and lifetime contracts.
use super::{Pool, RESERVE};
use alloc::rc::Rc;
use core::cell::Cell;

/// Native allocation identity and release observation, without a renderer/file.
struct Image {
    /// Synthetic opaque native handle.
    id: usize,
    /// Synthetic completely uploaded visual recipe.
    recipe: usize,
    /// Resource destruction observer.
    drops: Rc<Cell<usize>>,
}
impl Drop for Image {
    fn drop(&mut self) {
        self.drops.set(self.drops.get().saturating_add(1_usize));
    }
}
/// One synthetic native allocation, counted before creation.
fn allocate(created: &Cell<usize>, drops: &Rc<Cell<usize>>) -> Image {
    let id = created.get();
    created.set(id.saturating_add(1_usize));
    Image {
        id,
        recipe: 0_usize,
        drops: Rc::clone(drops),
    }
}

/// Bounded distinct source identity for the actual composed-image cache.
fn key(index: usize) -> super::super::TerrainTextureKey {
    (
        1_u8,
        u16::try_from(index).expect("bounded source identity"),
        [1_u8; 4_usize],
        None,
        false,
    )
}

/// The actual composed-image admission core returns evicted storage, not stale
/// recipes. More than4096 distinct sources never allocate/release native slots.
#[test]
fn composed_cache_recycles_storage_across_capacity_and_failed_upload() {
    let created = Cell::new(0_usize);
    let drops = Rc::new(Cell::new(0_usize));
    {
        let mut pool = Pool::default();
        pool.prepare(true, || {
            Ok::<_, crate::gameplay::GameplayError>(allocate(&created, &drops))
        })
        .expect("startup slots");
        let mut cache = super::super::terrain::Cache::default();
        for recipe in 0_usize..4096_usize {
            let (image, retired) = cache
                .get_or_try_insert_with_evicted(key(recipe), || {
                    let mut image = pool.take().ok_or_else(|| {
                        crate::gameplay::runtime_error(
                            "startup spare unexpectedly exhausted".to_owned(),
                        )
                    })?;
                    image.recipe = recipe;
                    Ok(image)
                })
                .expect("complete uploaded source admission");
            assert_eq!(
                image.recipe, recipe,
                "reused storage must contain new complete image"
            );
            pool.recycle(retired);
            assert_eq!(
                cache.len().saturating_add(pool.free.len()),
                RESERVE,
                "unchanged total native source budget"
            );
            assert_eq!(
                drops.get(),
                0_usize,
                "capacity misses recycle, never destroy native sources"
            );
        }
        for _ in 0_usize..4096_usize {
            let (image, retired) = cache
                .get_or_try_insert_with_evicted(key(4095_usize), || {
                    Err(crate::gameplay::runtime_error(
                        "warm native provider must not run".to_owned(),
                    ))
                })
                .expect("warm retained source");
            assert_eq!(image.recipe, 4095_usize, "last complete recipe retained");
            assert!(retired.is_none(), "warm hit has no native retirement");
        }
        assert_eq!(
            created.get(),
            RESERVE,
            "all successful source churn reuses initial native owners"
        );
        let failed = cache.get_or_try_insert_with_evicted(key(5000_usize), || {
            let mut candidate = pool.take().expect("transactional spare");
            candidate.recipe = 5000_usize;
            drop(candidate);
            Err(crate::gameplay::runtime_error(
                "synthetic partial native upload".to_owned(),
            ))
        });
        assert!(failed.is_err(), "failed candidate is not published");
        assert_eq!(
            cache.len(),
            super::super::TERRAIN_CACHE_LIMIT,
            "all working cache images retained"
        );
        assert_eq!(drops.get(), 1_usize, "only failed spare released");
        let (image, retired) = cache
            .get_or_try_insert_with_evicted(key(5000_usize), || {
                let mut candidate = pool.take().unwrap_or_else(|| allocate(&created, &drops));
                candidate.recipe = 5000_usize;
                Ok(candidate)
            })
            .expect("ordinary lazy fallback repairs missing spare");
        assert_eq!(
            image.recipe, 5000_usize,
            "retry publishes only new complete image"
        );
        pool.recycle(retired);
        assert_eq!(
            cache.len().saturating_add(pool.free.len()),
            RESERVE,
            "repaired native budget stays bounded"
        );
        assert_eq!(
            created.get(),
            RESERVE.saturating_add(1_usize),
            "one fallback allocation replaces the one failed spare"
        );
    }
    assert_eq!(
        drops.get(),
        created.get(),
        "all native owners destroyed exactly once at teardown"
    );
}
/// A queued native copy must retain its original pixels even when its exact
/// owner is recycled later in the SAME renderer command generation.
#[test]
fn recycled_native_owner_cannot_change_an_earlier_queued_copy() {
    let result = crate::gameplay::runtime::test_support::with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut pool = Pool::default();
        pool.prepare(true, || {
            creator
                .create_texture_static(sdl2::pixels::PixelFormatEnum::RGBA32, 2_u32, 2_u32)
                .map(|mut texture| {
                    texture.set_blend_mode(sdl2::render::BlendMode::None);
                    texture
                })
                .map_err(|error| error.to_string())
        })?;
        let mut cache = super::super::terrain::Cache::default();
        canvas.set_draw_color(sdl2::pixels::Color::BLACK);
        canvas.clear();
        for index in 0_usize..=4096_usize {
            let pixels = [
                u8::try_from(index.rem_euclid(251_usize)).map_err(|error| error.to_string())?,
                37_u8,
                53_u8,
                255_u8,
            ]
            .repeat(4_usize);
            let (image, retired) = cache
                .get_or_try_insert_with_evicted(key(index), || {
                    let mut image = pool.take().ok_or_else(|| {
                        crate::gameplay::runtime_error(
                            "complete native reserve exhausted".to_owned(),
                        )
                    })?;
                    image
                        .update(None, &pixels, 8_usize)
                        .map_err(|error| crate::gameplay::runtime_error(error.to_string()))?;
                    Ok(image)
                })
                .map_err(|error| error.to_string())?;
            if index == 0_usize {
                canvas.copy(
                    image,
                    None,
                    sdl2::rect::Rect::new(0_i32, 0_i32, 32_u32, 32_u32),
                )?;
            }
            if index == 4096_usize {
                canvas.copy(
                    image,
                    None,
                    sdl2::rect::Rect::new(32_i32, 32_i32, 32_u32, 32_u32),
                )?;
            }
            pool.recycle(retired);
        }
        let actual = canvas.read_pixels(None, sdl2::pixels::PixelFormatEnum::RGBA32)?;
        assert_eq!(
            &actual[0_usize..4_usize],
            &[0_u8, 37_u8, 53_u8, 255_u8],
            "SDL_UpdateTexture must flush earlier reads before the recycled slot receives other recipes"
        );
        assert_eq!(
            cache.len().saturating_add(pool.free.len()),
            RESERVE,
            "native source budget stays fixed through queued recycling"
        );
        Ok(())
    });
    assert!(result.is_ok(), "queued native source ownership: {result:?}");
}

/// Actual SDL software/missing creators keep the existing lazy code path.
#[test]
fn software_and_missing_creators_do_not_prepare_native_slots() {
    let result = crate::gameplay::runtime::test_support::with_canvas((32_u32, 32_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut textures = super::super::GameplayTextures::with_creator_for_test(&creator);
        textures.prepare_terrain_pool(canvas.info().flags);
        assert!(
            textures.terrain_pool.free.is_empty(),
            "software renderer cannot allocate accelerated reserve"
        );
        assert!(
            !textures.terrain_pool.ready,
            "ordinary software textures remain lazy"
        );
        let mut missing = super::super::GameplayTextures::without_assets_for_test();
        missing.prepare_terrain_pool(2_u32);
        assert!(
            missing.terrain_pool.free.is_empty(),
            "no renderer means no native allocation"
        );
        Ok(())
    });
    assert!(result.is_ok(), "renderer reserve gate: {result:?}");
}

/// Startup creates the same512 retained+one candidate budget exactly once;
/// repeated loans/retirement never allocate, release or grow metadata.
#[test]
fn one_startup_reserve_reuses_slots_without_native_lifetime_churn() {
    let created = Cell::new(0_usize);
    let drops = Rc::new(Cell::new(0_usize));
    {
        let mut pool = Pool::default();
        pool.prepare(true, || Ok::<_, &str>(allocate(&created, &drops)))
            .expect("native startup reserve");
        assert_eq!(
            created.get(),
            RESERVE,
            "loading reserves retained budget plus transactional candidate"
        );
        pool.prepare(true, || Err("warm startup must not retry"))
            .expect("startup is idempotent");
        for recipe in 0_usize..4096_usize {
            let mut image = pool.take().expect("reserved source slot");
            image.recipe = recipe;
            assert!(image.id < RESERVE, "native source belongs to this owner");
            pool.recycle(Some(image));
            assert_eq!(
                pool.free.len(),
                RESERVE,
                "one returned identity, no chronological metadata growth"
            );
        }
        assert_eq!(
            created.get(),
            RESERVE,
            "cold updates after loading do not allocate native sources"
        );
        assert_eq!(
            drops.get(),
            0_usize,
            "no native source destruction while pool lives"
        );
    }
    assert_eq!(
        drops.get(),
        RESERVE,
        "owner teardown destroys every retained allocation exactly once"
    );
}
/// Disabled/software owners never allocate; failed reserve drops only its
/// partial candidates and remains lazy for the entire renderer lifetime.
#[test]
fn disabled_and_failed_startup_keep_lazy_fallback_without_retry_storms() {
    let mut disabled = Pool::<u8>::default();
    disabled
        .prepare(false, || Err("software cannot allocate reserve"))
        .expect("ordinary software fallback");
    assert!(
        disabled.take().is_none(),
        "disabled reserve remains ordinary lazy path"
    );
    disabled
        .prepare(true, || Err("same renderer cannot retry disabled startup"))
        .expect("one renderer attempt");
    let created = Cell::new(0_usize);
    let drops = Rc::new(Cell::new(0_usize));
    let mut failed = Pool::default();
    let result = failed.prepare(true, || {
        if created.get() == 3_usize {
            return Err("synthetic native reserve exhaustion");
        }
        Ok(allocate(&created, &drops))
    });
    assert_eq!(
        result,
        Err("synthetic native reserve exhaustion"),
        "original startup error visible for diagnostic fallback"
    );
    assert_eq!(
        drops.get(),
        3_usize,
        "incomplete reserve released completely"
    );
    assert!(
        failed.take().is_none(),
        "failed reserve is never partially active"
    );
    failed
        .prepare(true, || Err("failed startup cannot retry each frame"))
        .expect("failed startup idempotence");
    failed.recycle(Some(allocate(&created, &drops)));
    assert_eq!(
        drops.get(),
        4_usize,
        "lazy path does not accumulate returned slots"
    );
}
