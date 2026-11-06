//! Startup PulseAudio latency policy, with no test-time environment mutation.
use std::ffi::OsStr;

/* SDL2 release-2.26.5 src/audio/pulseaudio/SDL_pulseaudio.c::{OpenDevice,
 * PlayDevice} requests only one mix-buffer of Pulse prebuffering and writes
 * it in server-requested pieces. A larger SDL chunk alone does not guarantee
 * scheduling margin at the end of each partial write. Native 32 ms device-delay
 * injection reproduced repeated underruns. A short successful 2048 / 64 ms run
 * was insufficient: long-run checking exposed underfilled prebuffer stalls.
 * The mixer adapter must round its chunk up to cover the requested Pulse target
 * at the actual negotiated rate before any music/chunks are loaded.
 * This is a process-local Linux audio policy, not a renderer/vendor override,
 * new mixer, frame limiter or original CTP2 UI/rule change. Keep native channel,
 * playlist and volume behavior. Respect an explicit user's existing setting.
 * The executable installs this default at its single-threaded entry, before
 * GTK/SDL/worker initialization; embedded callers may choose their own policy.
 * Do NOT mutate process environment from audio setup or the render loop, where
 * native/background threads may already be reading it. This helper is pure.
 */
/// Default Pulse target latency in milliseconds only when no user value exists.
#[must_use]
pub const fn pulse_latency_default(current: Option<&OsStr>) -> Option<&'static str> {
    if current.is_none() { Some("64") } else { None }
}

/// Power-of-two mixer frames covering an explicit Pulse target without allowing
/// a buffer that cannot fit SDL's native 16-bit sample-count field.
pub(crate) fn samples_for_latency(
    driver: &str,
    frequency: i32,
    base: i32,
    latency: Option<&OsStr>,
) -> Result<i32, String> {
    let frequency = u64::try_from(frequency)
        .ok()
        .filter(|value| *value > 0_u64)
        .ok_or("invalid audio sample rate")?;
    let base = u64::try_from(base)
        .ok()
        .filter(|value| *value > 0_u64)
        .ok_or("invalid audio sample count")?;
    let target = if driver == "pulseaudio" {
        latency
            .and_then(OsStr::to_str)
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|value| *value > 0_u32)
    } else {
        None
    };
    let required = target
        .map_or(Some(base), |milliseconds| {
            frequency
                .checked_mul(u64::from(milliseconds))
                .map(|samples| samples.div_ceil(1000_u64).max(base))
        })
        .and_then(u64::checked_next_power_of_two)
        .ok_or("audio latency sample count overflow")?;
    if required > u64::from(u16::MAX) {
        return Err(
            "Pulse latency exceeds SDL's supported native sample count; reduce PULSE_LATENCY_MSEC"
                .to_owned(),
        );
    }
    i32::try_from(required).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    /// Match the actual Pulse target/rate rather than assuming a larger mixer
    /// chunk alone provides enough prebuffer data on every native backend.
    #[test]
    fn pulse_chunk_covers_target_at_negotiated_rate_and_rejects_unrepresentable_counts() {
        assert_eq!(
            super::samples_for_latency("pulseaudio", 44_100_i32, 2048_i32, Some(OsStr::new("64"))),
            Ok(4096_i32),
            "64ms prebuffer exceeds a2048-sample chunk"
        );
        assert_eq!(
            super::samples_for_latency("pulseaudio", 96_000_i32, 2048_i32, Some(OsStr::new("64"))),
            Ok(8192_i32),
            "actual native rate changes required sample count"
        );
        assert_eq!(
            super::samples_for_latency("pulseaudio", 44_100_i32, 2048_i32, Some(OsStr::new("128"))),
            Ok(8192_i32),
            "explicit larger user latency stays fillable"
        );
        for latency in [
            None,
            Some(OsStr::new("")),
            Some(OsStr::new("0")),
            Some(OsStr::new("invalid")),
        ] {
            assert_eq!(
                super::samples_for_latency("pulseaudio", 44_100_i32, 2048_i32, latency),
                Ok(2048_i32),
                "Pulse ignores absent/invalid/zero explicit targets"
            );
        }
        assert_eq!(
            super::samples_for_latency("wasapi", 44_100_i32, 2048_i32, Some(OsStr::new("128"))),
            Ok(2048_i32),
            "Windows/native backends do not inherit Pulse-specific sizes"
        );
        assert!(
            super::samples_for_latency(
                "pulseaudio",
                44_100_i32,
                2048_i32,
                Some(OsStr::new("5000"))
            )
            .is_err(),
            "reject an impossible target rather than overflow/wrap/deadlock"
        );
        assert!(
            super::samples_for_latency("pulseaudio", 0_i32, 2048_i32, None).is_err(),
            "invalid native rate"
        );
        assert!(
            super::samples_for_latency("pulseaudio", 44_100_i32, 0_i32, None).is_err(),
            "invalid native count"
        );
    }

    /// Respect every explicit user setting, including a deliberately empty/zero
    /// value; querying a default must not mutate the test process environment.
    #[test]
    fn audio_startup_default_preserves_explicit_latency_and_precedes_native_startup() {
        assert_eq!(
            super::pulse_latency_default(None),
            Some("64"),
            "provide scheduling headroom only when no user policy exists"
        );
        for value in ["", "0", "32", "128", "user-policy"] {
            assert_eq!(
                super::pulse_latency_default(Some(OsStr::new(value))),
                None,
                "explicit setting {value:?} is not silently overridden"
            );
        }
        let binary = include_str!("../main.rs");
        let policy = binary
            .find("pulse_latency_default")
            .expect("actual binary applies policy");
        let startup = binary
            .find("bootstrap::run()")
            .expect("normal unchanged application entry");
        assert!(
            policy < startup,
            "native audio default must be set BEFORE GTK/SDL/background threads, never from a live frame"
        );
    }
}
