//! Painter work is bounded by emitted cells, with no geometry/order changes.
use super::{MapPoint, painter_columns, painter_order};

/// The real iterator's candidate ranges must not scan off-map columns.
#[test]
fn painter_depths_visit_exactly_one_candidate_per_actual_cell() {
    for (width, height) in [(0_u16, 0_u16), (1, 1), (20, 12), (140, 70), (70, 140), (1, 100), (100, 1)] {
        let candidates: usize = (0..u32::from(width).saturating_add(u32::from(height))).map(|depth| painter_columns(width, height, depth).len()).sum();
        assert_eq!(candidates, usize::from(width).saturating_mul(usize::from(height)), "dimensions {width}/{height} cannot scan rejected off-map columns");
    }
}

/// Frozen former full-width/filter algorithm is an independent order oracle.
#[test]
fn bounded_painter_order_matches_full_width_scan_for_rectangular_maps() {
    for (width, height) in [(0_u16, 0_u16), (0, 10), (10, 0), (1, 1), (2, 3), (3, 2), (20, 12), (26, 52), (140, 70), (70, 140)] {
        let expected: Vec<_> = (0_u32..u32::from(width).saturating_add(u32::from(height))).flat_map(|depth| {
            (0_u16..width).filter_map(move |x| {
                let y = depth.checked_sub(u32::from(x)).and_then(|value| u16::try_from(value).ok()).filter(|value| *value < height)?;
                Some(MapPoint::new(x, y))
            })
        }).collect();
        assert_eq!(painter_order(width, height).collect::<Vec<_>>(), expected, "exact legacy depth/X order for {width}/{height}");
    }
}

/// Extreme thin/empty dimensions must be lazy, bounded and overflow-safe.
#[test]
fn bounded_painter_handles_full_u16_thin_and_empty_dimensions() {
    assert_eq!(painter_order(u16::MAX, 0).next(), None, "empty height never scans billions of rejected columns");
    assert_eq!(painter_order(0, u16::MAX).next(), None, "empty width has no cells");
    for (width, height) in [(u16::MAX, 1_u16), (1_u16, u16::MAX)] {
        let points: Vec<_> = painter_order(width, height).collect();
        assert_eq!(points.len(), usize::from(u16::MAX), "thin extent visits each actual cell once");
        assert_eq!(points.first(), Some(&MapPoint::new(0, 0)), "first depth is canonical origin");
        assert_eq!(points.last(), Some(&MapPoint::new(width.saturating_sub(1), height.saturating_sub(1))), "last depth is actual far corner");
    }
    assert_eq!(painter_order(u16::MAX, u16::MAX).take(3).collect::<Vec<_>>(), vec![MapPoint::new(0, 0), MapPoint::new(0, 1), MapPoint::new(1, 0)], "large extent remains lazy and preserves the first tied depth");
}
