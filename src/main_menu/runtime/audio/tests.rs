//! Audio scheduling budget tests use fake durations only, never devices or files.
use core::time::Duration;

/// Observed desktop callbacks can arrive23ms apart even when the render loop is
/// healthy. Request at least32ms of samples without exceeding50ms per chunk;
/// device.rs separately expands this base to cover a Pulse target at its rate.
#[test]
fn mixer_requested_chunk_budget_has_headroom_with_bounded_duration() {
    let samples = u32::try_from(super::MIXER_CHUNK_SIZE).expect("positive sample count");
    let frequency = u32::try_from(super::MIXER_FREQUENCY).expect("positive native output rate");
    let period = Duration::from_micros(
        u64::from(samples)
            .saturating_mul(1_000_000_u64)
            .div_euclid(u64::from(frequency)),
    );
    assert!(
        period >= Duration::from_millis(32_u64),
        "request more than observed23ms callback gaps with sample-budget headroom, got {period:?}"
    );
    assert!(
        period <= Duration::from_millis(50_u64),
        "requested chunk duration remains below50ms, not an end-to-end device latency guarantee: {period:?}"
    );
    assert!(
        samples.is_power_of_two(),
        "portable native backends receive a supported power-of-two sample count"
    );
}
