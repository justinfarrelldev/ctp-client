//! Native-value lifetime/retention policy tested entirely with memory-only stubs.
use super::Cache;
use crate::gameplay::{GameplayError, runtime_error};
use alloc::rc::Rc;
use core::cell::Cell;

/// Drop count models native texture ownership without allocating a GPU or file.
struct Image {
    /// Immutable synthetic visual identity.
    id: usize,
    /// Shared test-only destructor observation.
    drops: Rc<Cell<usize>>,
}
impl Drop for Image {
    fn drop(&mut self) {
        self.drops.set(self.drops.get().saturating_add(1_usize));
    }
}
/// Fixed visual key, not an actor/world position/revision cache identity.
fn key(index: usize) -> super::super::TerrainTextureKey {
    (
        1_u8,
        u16::try_from(index).expect("bounded test image index"),
        [1_u8; 4_usize],
        None,
        false,
    )
}
/// Fill the actual production limit using stub values, not installed assets.
fn full(drops: &Rc<Cell<usize>>) -> Result<Cache<Image>, GameplayError> {
    let mut cache = Cache::default();
    for id in 0_usize..super::super::TERRAIN_CACHE_LIMIT {
        cache.get_or_try_insert(key(id), || {
            Ok(Image {
                id,
                drops: Rc::clone(drops),
            })
        })?;
    }
    Ok(cache)
}
/// Capacity admission drops ONE least-recent image, retaining a recently used
/// original image and all other warm native allocations.
#[test]
fn full_inventory_replaces_only_the_coldest_image_and_keeps_hot_sources_warm() {
    let drops = Rc::new(Cell::new(0_usize));
    let mut cache = full(&drops).expect("memory-only source fill");
    assert_eq!(
        cache
            .get_or_try_insert(key(0_usize), || Err(runtime_error(
                "warm provider must not execute".to_owned()
            )))
            .expect("warm original image")
            .id,
        0_usize,
        "touch original image without reupload"
    );
    let id = super::super::TERRAIN_CACHE_LIMIT;
    cache
        .get_or_try_insert(key(id), || {
            Ok(Image {
                id,
                drops: Rc::clone(&drops),
            })
        })
        .expect("one new source");
    assert_eq!(
        drops.get(),
        1_usize,
        "one capacity miss cannot drop the entire512-image native inventory"
    );
    assert_eq!(
        cache.len(),
        super::super::TERRAIN_CACHE_LIMIT,
        "hard native image bound"
    );
    assert!(
        cache.images.contains_key(&key(0_usize)),
        "hot original source survives"
    );
    assert!(
        !cache.images.contains_key(&key(1_usize)),
        "actual oldest source is evicted"
    );
    assert!(
        cache.images.contains_key(&key(id)),
        "new fully built source published"
    );
    for _request in 0_usize..4096_usize {
        cache
            .get_or_try_insert(key(0_usize), || {
                Err(runtime_error(
                    "warm source cannot allocate/read/upload".to_owned(),
                ))
            })
            .expect("unchanged warm original");
    }
    assert_eq!(
        cache.order.len(),
        cache.len(),
        "touches never grow duplicate/time-key metadata"
    );
    assert_eq!(
        drops.get(),
        1_usize,
        "warm lookups cannot destroy native images"
    );
    drop(cache);
    assert_eq!(
        drops.get(),
        id.saturating_add(1_usize),
        "renderer owner eventually releases every image exactly once"
    );
}
/// Composition/upload failure must not discard a useful cached source or advance
/// chronology merely because a new image was requested at capacity.
#[test]
fn failed_cold_provider_keeps_all_existing_images_and_lru_order() {
    let drops = Rc::new(Cell::new(0_usize));
    let mut cache = full(&drops).expect("memory-only source fill");
    let order = cache.order.clone();
    let failed = cache.get_or_try_insert(key(super::super::TERRAIN_CACHE_LIMIT), || {
        Err(runtime_error("injected cold upload failure".to_owned()))
    });
    assert!(failed.is_err(), "actual provider failure propagates");
    assert_eq!(
        drops.get(),
        0_usize,
        "failure does not evict hot or cold native resources"
    );
    assert_eq!(
        cache.order, order,
        "failed admission cannot disturb working chronology"
    );
    assert_eq!(
        cache.len(),
        super::super::TERRAIN_CACHE_LIMIT,
        "bounded prior inventory remains complete"
    );
}
/// Fog/river/neighborhood variants remain different visual identities; a warmer
/// image with the same base index must never replace an alternate source recipe.
#[test]
fn exact_visual_recipe_variants_do_not_alias() {
    let mut cache = Cache::default();
    let base = key(0_usize);
    let mut fog = base;
    fog.4 = true;
    let mut river = base;
    river.3 = Some(1_usize);
    let mut neighbor = base;
    neighbor.2[0_usize] = 2_u8;
    for (value, recipe) in [base, fog, river, neighbor].into_iter().enumerate() {
        assert_eq!(
            *cache
                .get_or_try_insert(recipe, || Ok(value))
                .expect("distinct memory image"),
            value,
            "exact original visual key"
        );
    }
    assert_eq!(cache.len(), 4_usize, "all visual channels preserved");
    assert_eq!(
        *cache
            .get_or_try_insert(base, || Err(runtime_error(
                "unchanged base source".to_owned()
            )))
            .expect("original base retained"),
        0_usize,
        "warm base still exact"
    );
}
