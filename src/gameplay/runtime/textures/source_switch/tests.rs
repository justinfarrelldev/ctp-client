//! Synthetic memory-only source composition/corruption tests.
use super::{RgbaImage, crop, overlay};

/// Crop checks whole source metadata, not merely an accidentally in-range first row.
#[test]
fn source_switch_crop_rejects_empty_outside_overflow_truncation_and_bad_pitch() {
    let source = solid(2_u32, 2_u32, [10_u8, 20_u8, 30_u8, 255_u8]);
    let image = crop(&source, (1_u32, 1_u32, 1_u32, 1_u32)).expect("valid last pixel");
    assert_eq!(
        (image.width, image.height, image.pitch, image.data),
        (1_u32, 1_u32, 4_usize, vec![10_u8, 20_u8, 30_u8, 255_u8]),
        "native crop is exact and tightly packed"
    );
    for area in [
        (0_u32, 0_u32, 0_u32, 1_u32),
        (0, 0, 1, 0),
        (1, 0, 2, 1),
        (0, 1, 1, 2),
        (u32::MAX, 0, 1, 1),
        (0, u32::MAX, 1, 1),
    ] {
        assert!(crop(&source, area).is_err(), "invalid source area{area:?}");
    }
    let mut bad_pitch = source.clone();
    bad_pitch.pitch = 4_usize;
    assert!(
        crop(&bad_pitch, (0_u32, 0_u32, 1_u32, 1_u32)).is_err(),
        "short pitch must not alias source rows"
    );
    let mut truncated = source;
    truncated.data.pop();
    assert!(
        crop(&truncated, (0_u32, 0_u32, 1_u32, 1_u32)).is_err(),
        "truncated whole source is not certified by an early valid pixel"
    );
}
/// The original static Icon is centered and binary-keyed, never stretched/scaled.
#[test]
fn source_switch_icon_center_chromakey_and_invalid_alpha_or_buffers_are_exact() {
    let mut target = solid(4_u32, 3_u32, [10_u8, 20_u8, 30_u8, 255_u8]);
    let before = target.clone();
    let icon = RgbaImage {
        width: 2_u32,
        height: 1_u32,
        pitch: 8_usize,
        data: vec![200_u8, 100_u8, 50_u8, 255_u8, 0_u8, 0_u8, 0_u8, 0_u8],
    };
    overlay(&mut target, &icon).expect("original binary Icon");
    let mut expected = before.data;
    expected[20_usize..24_usize].copy_from_slice(&[200_u8, 100_u8, 50_u8, 255_u8]);
    assert_eq!(
        target.data, expected,
        "one native pixel at centered(1,1), transparent neighbor leaves backdrop intact"
    );
    let mut alpha = icon.clone();
    alpha.data[3_usize] = 128_u8;
    assert!(
        overlay(&mut target, &alpha).is_err(),
        "never guess original chromakey from fractional modern alpha"
    );
    let mut short = icon.clone();
    short.data.pop();
    assert!(
        overlay(&mut target, &short).is_err(),
        "truncated transparent pixel remains malformed"
    );
    let mut pitch = icon;
    pitch.pitch = 2_usize;
    assert!(
        overlay(&mut target, &pitch).is_err(),
        "malformed icon rows are not overlaid"
    );
}
/// Synthetic solid pixels, no copyrighted art or file creation.
fn solid(width: u32, height: u32, color: [u8; 4_usize]) -> RgbaImage {
    let pitch = usize::try_from(width)
        .expect("fixture width")
        .saturating_mul(4_usize);
    let count = usize::try_from(height)
        .expect("fixture height")
        .saturating_mul(usize::try_from(width).expect("fixture width"));
    RgbaImage {
        width,
        height,
        pitch,
        data: core::iter::repeat_n(color, count).flatten().collect(),
    }
}
