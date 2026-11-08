//! Checked page placement and straight-RGBA edge replication, with no SDL state.
use alloc::{vec, vec::Vec};
use sdl2::rect::Rect;

/// Committed shelf cursor; no source region can overlap an earlier upload.
#[derive(Clone, Copy, Default)]
pub(super) struct Shelf {
    /// Next unused X coordinate in the current shelf.
    x: u32,
    /// Current shelf's top coordinate.
    y: u32,
    /// Maximum padded image height in this shelf.
    height: u32,
}
/// Immutable proposed placement; failed source/native uploads cannot consume it.
#[derive(Clone, Copy)]
pub(super) struct Placement {
    /// Complete upload, including one replicated edge pixel on every side.
    pub(super) outer: Rect,
    /// Exact original source pixels, not stretched to include the padding.
    pub(super) inner: Rect,
    /// New shelf state only after successful publication.
    pub(super) after: Shelf,
}
impl Shelf {
    /// Try this shelf, or one following shelf, without changing existing state.
    pub(super) fn place(self, size: (u32, u32), limit: u32) -> Option<Placement> {
        if !fits_page(size, limit) {
            return None;
        }
        let width = size.0.checked_add(2_u32)?;
        let height = size.1.checked_add(2_u32)?;
        let (x, y, row_height) = if self.x.checked_add(width)? > limit {
            (0_u32, self.y.checked_add(self.height)?, 0_u32)
        } else {
            (self.x, self.y, self.height)
        };
        if y.checked_add(height)? > limit {
            return None;
        }
        Some(Placement {
            outer: Rect::new(
                i32::try_from(x).ok()?,
                i32::try_from(y).ok()?,
                width,
                height,
            ),
            inner: Rect::new(
                i32::try_from(x.checked_add(1_u32)?).ok()?,
                i32::try_from(y.checked_add(1_u32)?).ok()?,
                size.0,
                size.1,
            ),
            after: Self {
                x: x.checked_add(width)?,
                y,
                height: row_height.max(height),
            },
        })
    }
}
/// Reject empty, overflowing and unbounded source dimensions before allocation.
pub(super) fn fits_page(size: (u32, u32), limit: u32) -> bool {
    size.0 > 0_u32
        && size.1 > 0_u32
        && size
            .0
            .checked_add(2_u32)
            .is_some_and(|width| width <= limit)
        && size
            .1
            .checked_add(2_u32)
            .is_some_and(|height| height <= limit)
}
/* SDL2 texture clamp-to-edge samples the edge color, not adjacent image data.
 * Copy all four channels unchanged into the source rectangle and replicate its
 * outer pixel rows/columns. No alpha multiplication or backdrop composition.
 * Integer source geometry stays untouched; padding exists only in cache storage.
 */
/// Validate tightly packed source RGBA and add a bounded one-pixel edge margin.
pub(super) fn pixels(size: (u32, u32), source: &[u8]) -> Option<Vec<u8>> {
    if !fits_page(size, super::SIDE) {
        return None;
    }
    let width = usize::try_from(size.0).ok()?;
    let height = usize::try_from(size.1).ok()?;
    let source_pitch = width.checked_mul(4_usize)?;
    if source.len() != source_pitch.checked_mul(height)? {
        return None;
    }
    let pitch = width.checked_add(2_usize)?.checked_mul(4_usize)?;
    let length = height.checked_add(2_usize)?.checked_mul(pitch)?;
    let mut padded = vec![0_u8; length];
    for y in 0_usize..height {
        let from = y.checked_mul(source_pitch)?;
        let row = source.get(from..from.checked_add(source_pitch)?)?;
        let to = y.checked_add(1_usize)?.checked_mul(pitch)?;
        let output = padded.get_mut(to..to.checked_add(pitch)?)?;
        output
            .get_mut(4_usize..source_pitch.checked_add(4_usize)?)?
            .copy_from_slice(row);
        output
            .get_mut(..4_usize)?
            .copy_from_slice(row.get(..4_usize)?);
        output
            .get_mut(source_pitch.checked_add(4_usize)?..)?
            .copy_from_slice(row.get(source_pitch.checked_sub(4_usize)?..)?);
    }
    let (top, rest) = padded.split_at_mut(pitch);
    top.copy_from_slice(rest.get(..pitch)?);
    let split = length.checked_sub(pitch)?;
    let (preceding, bottom) = padded.split_at_mut(split);
    bottom.copy_from_slice(preceding.get(split.checked_sub(pitch)?..split)?);
    Some(padded)
}
