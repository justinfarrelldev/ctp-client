//! Compatible in-place publication with explicit native upload failure ownership.

/// Reuse only a compatible resource. A failed mutating update cannot be called
/// warm again: discard that possibly partial image. A failed new candidate never
/// replaces an intact old image; publication happens only after complete upload.
pub(super) fn publish<T, E>(
    slot: &mut Option<T>,
    compatible: impl Fn(&T) -> bool,
    create: impl FnOnce() -> Result<T, E>,
    update: impl FnOnce(&mut T) -> Result<(), E>,
) -> Result<(), E> {
    match slot.as_mut() {
        Some(image) if compatible(image) => {
            let result = update(image);
            if result.is_err() {
                *slot = None;
            }
            result
        }
        Some(_) | None => {
            let mut candidate = create()?;
            update(&mut candidate)?;
            *slot = Some(candidate);
            Ok(())
        }
    }
}
/// Entirely memory-only partial-upload/candidate-failure lifetime regressions.
#[cfg(test)]
mod tests;
