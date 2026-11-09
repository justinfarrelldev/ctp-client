//! Fileless native mask identity/phase regressions; no desktop/files/services.
use super::{Cache, retained};
use crate::gameplay::{runtime::test_support::with_canvas, runtime_error};
use alloc::rc::Rc;
use core::cell::Cell;

/// Fileless native-value ownership observer, independent of an SDL backend.
struct Image {
    /// Synthetic immutable image identity.
    id: usize,
    /// Test-only release counter.
    drops: Rc<Cell<usize>>,
}
impl Drop for Image {
    fn drop(&mut self) {
        self.drops.set(self.drops.get().saturating_add(1_usize));
    }
}
/// Create a synthetic native allocation; no actual files or GPU resources.
fn image(id: usize, drops: &Rc<Cell<usize>>) -> Image {
    Image {
        id,
        drops: Rc::clone(drops),
    }
}

/// Warm phases never call the provider or create/drop resources. Replacements
/// commit a complete pair, and a failed second allocation preserves the old pair.
#[test]
fn warm_provider_and_transactional_pair_lifetimes_are_bounded() {
    let drops = Rc::new(Cell::new(0_usize));
    {
        let mut cache = Cache::default();
        assert_eq!(
            cache
                .get((1_u32, 1_u32), || Ok((
                    image(1_usize, &drops),
                    image(2_usize, &drops)
                )))
                .expect("first exact pair")
                .id,
            1_usize,
            "first lane starts immediately"
        );
        for request in 1_usize..4096_usize {
            let expected = if request.div_euclid(16_usize).rem_euclid(2_usize) == 0_usize {
                1_usize
            } else {
                2_usize
            };
            assert_eq!(
                cache
                    .get((1_u32, 1_u32), || Err(runtime_error(
                        "warm provider must not run".to_owned()
                    )))
                    .expect("warm pair")
                    .id,
                expected,
                "fixed phase at request{request}"
            );
        }
        assert_eq!(
            drops.get(),
            0_usize,
            "warm requests never create/drop native values"
        );
        assert_eq!(
            cache
                .get((2_u32, 3_u32), || Ok((
                    image(3_usize, &drops),
                    image(4_usize, &drops)
                )))
                .expect("new exact pair")
                .id,
            3_usize,
            "new magnification resets phase"
        );
        assert_eq!(
            drops.get(),
            2_usize,
            "successful replacement releases exactly previous pair"
        );
        let result = cache.get((3_u32, 3_u32), || {
            let candidate = image(5_usize, &drops);
            drop(candidate);
            Err(runtime_error("synthetic second upload failure".to_owned()))
        });
        assert!(result.is_err(), "failed second allocation is not published");
        assert_eq!(drops.get(), 3_usize, "only failed candidate is released");
        assert_eq!(
            cache
                .get((2_u32, 3_u32), || Err(runtime_error(
                    "working pair must survive".to_owned()
                )))
                .expect("old exact pair after failed replacement")
                .id,
            3_usize,
            "old magnification/phase/values remain usable"
        );
    }
    assert_eq!(
        drops.get(),
        5_usize,
        "creator/cache teardown releases the final two values once"
    );
}
/// An empty provider failure never fabricates a warm resource or advances phase.
#[test]
fn empty_failed_pair_creation_remains_cold_and_retryable() {
    let mut cache = Cache::<u8>::default();
    assert!(
        cache
            .get((1_u32, 1_u32), || Err(runtime_error(
                "synthetic first upload failure".to_owned()
            )))
            .is_err(),
        "explicit cold error"
    );
    assert!(cache.mask.is_none(), "no incomplete pair retained");
    assert_eq!(
        *cache
            .get((1_u32, 1_u32), || Ok((7_u8, 8_u8)))
            .expect("fresh retry"),
        7_u8,
        "retry starts with first complete lane"
    );
}
/// Native maximum source size stays bounded; invalid/no-creator requests do not
/// allocate, discard or advance an existing pair. Uses only SDL memory surfaces.
#[test]
fn unsupported_requests_preserve_pair_and_maximum_native_dimensions() {
    let result = with_canvas((64_u32, 64_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        for magnification in [
            (0_u32, 1_u32),
            (1_u32, 0_u32),
            (13_u32, 1_u32),
            (u32::MAX, u32::MAX),
        ] {
            assert!(
                retained(Some(&creator), &mut cache, magnification)
                    .map_err(|error| error.to_string())?
                    .is_none(),
                "unsupported raster expansion never allocates"
            );
            assert!(cache.mask.is_none(), "unsupported request remains empty");
        }
        let size = retained(Some(&creator), &mut cache, (12_u32, 12_u32))
            .map_err(|error| error.to_string())?
            .ok_or("maximum mask missing")?
            .query();
        assert_eq!(
            (size.width, size.height),
            (1128_u32, 864_u32),
            "fixed maximum exact source raster"
        );
        let phase = cache.mask.as_ref().ok_or("retained maximum pair")?.phase;
        assert!(
            retained(None, &mut cache, (1_u32, 1_u32))
                .map_err(|error| error.to_string())?
                .is_none(),
            "no creator uses original fallback"
        );
        assert!(
            retained(Some(&creator), &mut cache, (1_u32, 13_u32))
                .map_err(|error| error.to_string())?
                .is_none(),
            "unsupported expansion uses original fallback"
        );
        let mask = cache.mask.as_ref().ok_or("original pair retained")?;
        assert_eq!(
            mask.magnification,
            (12_u32, 12_u32),
            "fallback cannot replace working pair"
        );
        assert_eq!(
            mask.phase, phase,
            "fallback cannot consume native draw phase"
        );
        Ok(())
    });
    assert!(
        result.is_ok(),
        "bounded native mask source dimensions: {result:?}"
    );
}

/// An unbounded identical-texture run reproduces the native merge cliff. Copy17
/// must use another source-identical owner, without flushing/reordering draws.
#[test]
fn seventeenth_hidden_copy_switches_owner_then_reuses_only_two_native_masks() {
    let result = with_canvas((320_u32, 240_u32), |canvas| {
        let creator = canvas.texture_creator();
        let mut cache = Cache::default();
        let mut identities = Vec::new();
        for _ in 0_u16..1025_u16 {
            identities.push(
                retained(Some(&creator), &mut cache, (1_u32, 1_u32))
                    .map_err(|error| error.to_string())?
                    .ok_or("native mask unavailable")?
                    .raw(),
            );
        }
        assert!(
            identities[..16_usize]
                .iter()
                .all(|identity| *identity == identities[0_usize]),
            "first16 copies share exact native ownership"
        );
        assert_ne!(
            identities[16_usize], identities[0_usize],
            "copy17 must break the unbounded native geometry run"
        );
        for (index, identity) in identities.iter().enumerate() {
            let expected = if index.div_euclid(16_usize).rem_euclid(2_usize) == 0_usize {
                identities[0_usize]
            } else {
                identities[16_usize]
            };
            assert_eq!(
                *identity, expected,
                "exact two-mask phase/reuse at copy{index}"
            );
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "bounded native hidden-mask ownership: {result:?}"
    );
}
