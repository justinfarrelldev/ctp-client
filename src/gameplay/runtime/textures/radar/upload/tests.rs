//! Native ownership modeled by fileless values; no renderer/files/services.
use super::publish;
use alloc::rc::Rc;
use core::cell::Cell;

/// Synthetic native pixels and destructor observation.
struct Image {
    /// Native owner identity.
    id: u8,
    /// Uploaded synthetic pixel value.
    pixels: u8,
    /// Shared fileless resource destruction count.
    drops: Rc<Cell<u8>>,
}
impl Drop for Image {
    fn drop(&mut self) {
        self.drops.set(self.drops.get().saturating_add(1_u8));
    }
}
/// A fresh stub native owner, with no side effects beyond test memory.
fn image(id: u8, drops: &Rc<Cell<u8>>) -> Image {
    Image {
        id,
        pixels: 0_u8,
        drops: Rc::clone(drops),
    }
}

/// Mutated failed bytes must never remain a warm old chart. Retry allocates a
/// fresh owner and publishes only a fully successful image/sampling operation.
#[test]
fn failed_compatible_update_invalidates_partial_pixels_and_retry_is_fresh() {
    let drops = Rc::new(Cell::new(0_u8));
    let mut slot = Some(image(1_u8, &drops));
    let failed = publish(
        &mut slot,
        |_| true,
        || Err("compatible image cannot allocate"),
        |target| {
            target.pixels = 9_u8;
            Err("partial upload failed")
        },
    );
    assert_eq!(
        failed,
        Err("partial upload failed"),
        "original mutating error preserved"
    );
    assert!(
        slot.is_none(),
        "partial pixels cannot match old warm metadata"
    );
    assert_eq!(drops.get(), 1_u8, "invalid resource released once");
    publish(
        &mut slot,
        |_| true,
        || Ok(image(2_u8, &drops)),
        |target| {
            target.pixels = 3_u8;
            Ok::<(), &str>(())
        },
    )
    .expect("fresh retry");
    let restored = slot.as_ref().expect("fully uploaded retry");
    assert_eq!(
        (restored.id, restored.pixels),
        (2_u8, 3_u8),
        "new owner contains only successful retry pixels"
    );
    drop(slot);
    assert_eq!(drops.get(), 2_u8, "retry owner released exactly once");
}
/// Resized/new format candidates cannot discard a working old chart on failure,
/// whether native allocation or subsequent upload/nearest sampling fails.
#[test]
fn failed_incompatible_candidates_preserve_old_owner_until_successful_publish() {
    let drops = Rc::new(Cell::new(0_u8));
    let mut slot = Some(image(1_u8, &drops));
    let created = publish(
        &mut slot,
        |_| false,
        || Err("candidate creation failed"),
        |_| Ok(()),
    );
    assert_eq!(
        created,
        Err("candidate creation failed"),
        "native creation error propagated"
    );
    assert_eq!(
        slot.as_ref().expect("old owner").id,
        1_u8,
        "creation failure preserves working old owner"
    );
    assert_eq!(drops.get(), 0_u8, "no working owner released");
    let uploaded = publish(
        &mut slot,
        |_| false,
        || Ok(image(2_u8, &drops)),
        |target| {
            target.pixels = 9_u8;
            Err("candidate sampling failed")
        },
    );
    assert_eq!(
        uploaded,
        Err("candidate sampling failed"),
        "candidate error propagated"
    );
    let old = slot.as_ref().expect("working old pixels");
    assert_eq!(
        (old.id, old.pixels),
        (1_u8, 0_u8),
        "candidate never mutates old resource"
    );
    assert_eq!(drops.get(), 1_u8, "only failed candidate released");
    publish(
        &mut slot,
        |_| false,
        || Ok(image(3_u8, &drops)),
        |target| {
            target.pixels = 4_u8;
            Ok::<(), &str>(())
        },
    )
    .expect("complete candidate publication");
    let current = slot.as_ref().expect("new owner");
    assert_eq!(
        (current.id, current.pixels),
        (3_u8, 4_u8),
        "complete new candidate replaces old chart"
    );
    assert_eq!(
        drops.get(),
        2_u8,
        "old chart released only on successful publication"
    );
    drop(slot);
    assert_eq!(drops.get(), 3_u8, "final native owner released once");
}
