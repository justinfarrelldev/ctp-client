//! Native mixer startup must cover Pulse prebuffering at the negotiated rate.
use sdl2::mixer::{self, DEFAULT_CHANNELS, DEFAULT_FORMAT};
use std::ffi::OsStr;

/* SDL2 release-2.26.5 src/audio/pulseaudio/SDL_pulseaudio.c::{PULSEAUDIO_OpenDevice,
 * PULSEAUDIO_PlayDevice,WaitForPulseOperation} requests one chunk, writes server-
 * requested portions and blocks in pa_mainloop_iterate after each write. Pulse
 * stream.c::patch_buffer_attr can replace that target from PULSE_LATENCY_MSEC.
 * If one mix chunk cannot fill prebuffering, waiting can stall until unrelated
 * server events arrive: 2048 samples / 64 ms reproduced 5.1-second callback gaps.
 * Cover the requested target with a power-of-two chunk; 4096 samples at 44.1 kHz
 * covers the 64 ms default. This trades a ~93 ms chunk for reliable prebuffering on
 * this backend only; other drivers retain the ~46 ms base. These are sample budgets,
 * NOT promises about end-to-end hardware latency or arbitrary OS stalls. Check
 * the negotiated rate and reopen once before any Music/Chunk exists; a 96 kHz
 * output needs 8192 samples for that same target. Preserve explicit user values,
 * driver auto-selection, channel count, volumes, playlist, sound events and all
 * visuals. No GPU-vendor assumption, environment mutation in a live frame,
 * real-time file/lock callback, original-engine rendering or second mixer thread.
 */
/// Minimal injectable device boundary; unit tests never open native audio.
trait Device {
    /// Opens one owned native device at the requested rate and frame count.
    fn open(&mut self, frequency: i32, samples: i32) -> Result<(), String>;
    /// Reports the rate actually negotiated by SDL.
    fn frequency(&mut self) -> Result<i32, String>;
    /// Closes only a successfully opened device owned by this adapter.
    fn close(&mut self);
}
/// Actual SDL adapter, used only by production backend construction.
struct Native;
impl Device for Native {
    /// Use the unchanged stereo/default sample-format policy.
    fn open(&mut self, frequency: i32, samples: i32) -> Result<(), String> {
        mixer::open_audio(frequency, DEFAULT_FORMAT, DEFAULT_CHANNELS, samples)
    }
    /// `SDL_mixer` owns the negotiated sample format and rate.
    fn frequency(&mut self) -> Result<i32, String> {
        mixer::query_spec().map(|spec| spec.0)
    }
    /// Called before asset loading or on failed device validation.
    fn close(&mut self) {
        mixer::close_audio();
    }
}
/// Starts the mixer with the driver's fillable target, without writing environment.
pub(super) fn open(driver: &str, latency: Option<&OsStr>) -> Result<(), String> {
    open_using(&mut Native, driver, latency)
}
/// Validates every opened device and closes it on all failing boundaries.
fn open_using(
    device: &mut impl Device,
    driver: &str,
    latency: Option<&OsStr>,
) -> Result<(), String> {
    let mut frequency = super::MIXER_FREQUENCY;
    let mut samples = crate::bootstrap::audio::samples_for_latency(
        driver,
        frequency,
        super::MIXER_CHUNK_SIZE,
        latency,
    )?;
    for _attempt in 0_u8..2_u8 {
        device.open(frequency, samples)?;
        let validation = device.frequency().and_then(|actual| {
            crate::bootstrap::audio::samples_for_latency(
                driver,
                actual,
                super::MIXER_CHUNK_SIZE,
                latency,
            )
            .map(|needed| (actual, needed))
        });
        match validation {
            Ok((_actual, needed)) if needed <= samples => return Ok(()),
            Ok((actual, needed)) => {
                device.close();
                frequency = actual;
                samples = needed;
            }
            Err(error) => {
                device.close();
                return Err(error);
            }
        }
    }
    Err("native audio rate changed repeatedly during buffer negotiation".to_owned())
}

#[cfg(test)]
mod tests {
    use alloc::collections::VecDeque;
    use std::ffi::OsStr;

    /// Fileless mixer fake; no audio device, environment write or server access.
    struct Fake {
        /// Every open attempt's rate and sample count.
        requests: Vec<(i32, i32)>,
        /// Native rate responses, including query failure.
        rates: VecDeque<Result<i32, String>>,
        /// Optional failing open attempt, one-based.
        fail_open: Option<usize>,
        /// Owned-device close calls.
        closes: usize,
    }
    impl Fake {
        /// Queue only the native answers this scenario permits.
        fn new(rates: Vec<Result<i32, String>>) -> Self {
            Self {
                requests: Vec::new(),
                rates: rates.into(),
                fail_open: None,
                closes: 0_usize,
            }
        }
    }
    impl super::Device for Fake {
        fn open(&mut self, frequency: i32, samples: i32) -> Result<(), String> {
            self.requests.push((frequency, samples));
            if self.fail_open == Some(self.requests.len()) {
                Err("injected open failure".to_owned())
            } else {
                Ok(())
            }
        }
        fn frequency(&mut self) -> Result<i32, String> {
            self.rates
                .pop_front()
                .unwrap_or_else(|| Err("unexpected native query".to_owned()))
        }
        fn close(&mut self) {
            self.closes = self.closes.saturating_add(1_usize);
        }
    }

    /// Never start a chunk smaller than Pulse's target; only Pulse gets the
    /// specialized policy, with the ordinary low-latency chunk elsewhere.
    #[test]
    fn pulse_prebuffer_is_fillable_and_other_native_drivers_keep_base_chunk() {
        for (driver, target, samples) in [
            ("pulseaudio", Some(OsStr::new("64")), 4096_i32),
            ("pulseaudio", Some(OsStr::new("128")), 8192_i32),
            ("wasapi", Some(OsStr::new("64")), 2048_i32),
            ("alsa", None, 2048_i32),
        ] {
            let mut fake = Fake::new(vec![Ok(44_100_i32)]);
            assert_eq!(
                super::open_using(&mut fake, driver, target),
                Ok(()),
                "supported backend {driver}"
            );
            assert_eq!(
                fake.requests,
                [(44_100_i32, samples)],
                "correct backend/rate/target chunk"
            );
            assert_eq!(
                fake.closes, 0_usize,
                "the returned successful device remains owned by backend"
            );
        }
    }

    /// A 96,000 Hz device needs 8192 rather than 4096 frames for a 64 ms target;
    /// no music or effects are loaded until negotiation is finished.
    #[test]
    fn higher_negotiated_rate_reopens_once_and_refuses_unstable_renegotiation() {
        let mut fake = Fake::new(vec![Ok(96_000_i32), Ok(96_000_i32)]);
        assert_eq!(
            super::open_using(&mut fake, "pulseaudio", Some(OsStr::new("64"))),
            Ok(()),
            "reopen at actual native rate"
        );
        assert_eq!(
            fake.requests,
            [(44_100_i32, 4096_i32), (96_000_i32, 8192_i32)],
            "one bounded retry"
        );
        assert_eq!(fake.closes, 1_usize, "close superseded device only");
        let mut unstable = Fake::new(vec![Ok(96_000_i32), Ok(192_000_i32)]);
        assert!(
            super::open_using(&mut unstable, "pulseaudio", Some(OsStr::new("64"))).is_err(),
            "do not loop indefinitely on inconsistent native negotiation"
        );
        assert_eq!(unstable.requests.len(), 2_usize, "bounded open attempts");
        assert_eq!(
            unstable.closes, 2_usize,
            "both owned devices closed on negotiation failure"
        );
    }

    /// Every failing boundary must close exactly what was opened, without
    /// closing unrelated ownership or leaving a live native output behind.
    #[test]
    fn open_query_invalid_rate_and_unrepresentable_target_fail_cleanly() {
        let mut first = Fake::new(Vec::new());
        first.fail_open = Some(1_usize);
        assert!(
            super::open_using(&mut first, "pulseaudio", Some(OsStr::new("64"))).is_err(),
            "initial open failure"
        );
        assert_eq!(first.closes, 0_usize, "nothing owned on initial failure");
        let mut second = Fake::new(vec![Ok(96_000_i32)]);
        second.fail_open = Some(2_usize);
        assert!(
            super::open_using(&mut second, "pulseaudio", Some(OsStr::new("64"))).is_err(),
            "retry open failure"
        );
        assert_eq!(second.closes, 1_usize, "first device was already closed");
        for rates in [
            vec![Err("query failed".to_owned())],
            vec![Ok(0_i32)],
            vec![Ok(i32::MAX)],
        ] {
            let mut fake = Fake::new(rates);
            assert!(
                super::open_using(&mut fake, "pulseaudio", Some(OsStr::new("64"))).is_err(),
                "query/invalid/unrepresentable native rate"
            );
            assert_eq!(
                fake.closes, 1_usize,
                "close device after validation failure"
            );
        }
        let mut impossible = Fake::new(Vec::new());
        assert!(
            super::open_using(&mut impossible, "pulseaudio", Some(OsStr::new("5000"))).is_err(),
            "reject impossible explicit target"
        );
        assert!(
            impossible.requests.is_empty(),
            "validate before native allocation"
        );
    }
}
