//! Exact next visual change deadlines, with no renderer, clocks or file writes.
use super::{frame_sample, next_frame_change, next_position_change, interpolate};
use crate::gameplay::assets::sprite::SpriteAnimation;

/// Complete original-style source animation table, deliberately fixture-owned.
fn animation(frames: Vec<u16>) -> SpriteAnimation {
    SpriteAnimation {animation_type:1_u16, frames, deltas:Vec::new(), transparencies:Vec::new(), playback_time:1000_u16, delay:0_u16}
}

/// An unchanged single/duplicate image must not sustain a redraw timer forever.
#[test]
fn unchanged_sprite_metadata_has_no_animation_redraw_deadline() {
    for frames in [vec![], vec![0_u16], vec![7_u16, 7_u16, 7_u16]] {
        let mut source = animation(frames);
        source.delay = 500_u16;
        for elapsed in [0_u64, 1_u64, 499_u64, 999_u64, 1000_u64, 1499_u64, u64::MAX] {
            assert_eq!(next_frame_change(&source, elapsed, 1000_u64, true), None,
                "identical source image/delta/alpha cannot require a redraw at{elapsed}");
        }
    }
}

/// Duplicate frames, source idle delay and alpha/delta changes keep exact timing.
#[test]
fn original_sprite_slots_and_delay_schedule_only_the_next_actual_change() {
    let mut source = animation(vec![3_u16, 3_u16, 8_u16, 8_u16]);
    source.delay = 200_u16;
    for (elapsed, next) in [(0_u64, 500_u64), (249_u64, 251_u64), (499_u64, 1_u64), (500_u64, 500_u64), (999_u64, 1_u64), (1000_u64, 700_u64), (1199_u64, 501_u64)] {
        assert_eq!(next_frame_change(&source, elapsed, 1000_u64, true), Some(next),
            "idle metadata boundary at{elapsed}, not a fixed presentation budget");
    }
    source.frames = vec![3_u16, 3_u16];
    source.deltas = vec![(0_i32, 0_i32), (1_i32, -1_i32)];
    assert_eq!(next_frame_change(&source, 0_u64, 1000_u64, true), Some(500_u64), "source displacement alone is visible");
    source.deltas.clear();
    source.transparencies = vec![15_u16, 12_u16];
    assert_eq!(next_frame_change(&source, 0_u64, 1000_u64, true), Some(500_u64), "source alpha alone is visible");
    assert_eq!(next_frame_change(&source, 1000_u64, 1000_u64, false), None, "completed non-looping animation cannot keep waking");
}

/// The interpolation deadline must match both axes and negative truncation exactly.
#[test]
fn motion_pixel_deadline_matches_every_small_interpolated_tick_and_completion() {
    for dx in [-94_i32,-47_i32,-1_i32,0_i32,1_i32,47_i32,94_i32] {
        for dy in [-48_i32,-24_i32,-1_i32,0_i32,1_i32,24_i32,48_i32] {
            for duration in 1_u64..=31_u64 {
                for phase in 0_u64..duration {
                    let current=(interpolate(0_i32,dx,phase,duration),interpolate(0_i32,dy,phase,duration));
                    let expected=(1_u64..=duration.saturating_sub(phase)).find(|delta| {
                        let future=phase.saturating_add(*delta);
                        future==duration || (interpolate(0_i32,dx,future,duration),interpolate(0_i32,dy,future,duration))!=current
                    });
                    assert_eq!(next_position_change((i64::from(dx),i64::from(dy)),phase,duration),expected,"exact signed pixel/completion at{dx},{dy} phase{phase}/{duration}");
                }
                assert_eq!(next_position_change((i64::from(dx),i64::from(dy)),duration,duration),None,"completed leg has no motion wake");
            }
        }
    }
    assert_eq!(next_frame_change(&animation(vec![0_u16,1_u16]),u64::MAX,1000_u64,true),None,"unrepresentable future clock cannot wrap into a busy timer");
}

/// Exhaustive small-domain reference checks ceil rounding, skipped slots and wrap.
#[test]
fn sprite_deadline_matches_the_existing_sampler_for_every_small_clock_tick() {
    for frames in [vec![0_u16, 1_u16], vec![0_u16, 0_u16, 1_u16], vec![2_u16, 1_u16, 2_u16, 2_u16, 0_u16]] {
        let mut source = animation(frames);
        for delay in [0_u16, 1_u16, 4_u16] {
            source.delay = delay;
            for duration in 1_u64..=17_u64 {
                for looping in [false, true] {
                    let cycle = duration.saturating_add(u64::from(delay));
                    for elapsed in 0_u64..cycle.saturating_mul(3_u64) {
                        let current = frame_sample(&source, elapsed, duration, looping);
                        let expected = (1_u64..=cycle.saturating_add(1_u64))
                            .find(|delta| frame_sample(&source, elapsed.saturating_add(*delta), duration, looping) != current);
                        assert_eq!(next_frame_change(&source, elapsed, duration, looping), expected,
                            "actual sampler duration{duration}, delay{delay}, elapsed{elapsed}, looping{looping}");
                    }
                }
            }
        }
    }
}
