//! Fileless mixer double exercises the production lifecycle and live preferences.
use super::{MusicOutput, Playback};
use crate::gameplay::audio::options::AudioOptions;

/// No SDL device, music files, sleeps or filesystem effects.
#[derive(Default)]
struct Output {
    /// Exact one-shot track requests.
    tracks: Vec<usize>,
    /// Simulated mixer status.
    playing: bool,
    /// Deliberate pause status.
    paused: bool,
    /// Observed actual levels.
    volumes: Vec<AudioOptions>,
    /// Injected decoder failure.
    fail: bool,
}
impl MusicOutput for Output {
    fn playing(&self) -> bool { self.playing }
    fn paused(&self) -> bool { self.paused }
    fn play(&mut self, track: usize) -> Result<(), String> {
        self.tracks.push(track);
        if self.fail { return Err("mock decoder failure".to_owned()); }
        self.playing = true;
        self.paused = false;
        Ok(())
    }
    fn enable(&mut self, enabled: bool) { self.paused = !enabled; }
    fn volumes(&mut self, options: &AudioOptions) { self.volumes.push(options.clone()); }
}
/// Natural completion, as observed between game frames.
fn finish(player: &mut Playback, output: &mut Output) {
    output.playing = false;
    player.tick(output, 3_u64);
}

#[test]
fn in_game_music_completion_obeys_playlist_random_and_exhaustion() {
    let mut options = AudioOptions::default();
    options.music.selected_track = 9_usize;
    options.music.random_order = false;
    options.music.auto_repeat = false;
    let mut player = Playback::new(options.clone());
    let mut output = Output::default();
    player.start(&mut output, 0_u64);
    player.tick(&mut output, 0_u64);
    assert_eq!(output.tracks, [9_usize], "active song is not restarted by frames");
    finish(&mut player, &mut output);
    finish(&mut player, &mut output);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks, [9_usize, 10_usize], "nonrepeating playlist exhausts exactly once");
    options.music.auto_repeat = true;
    player.apply(&options, None, &mut output, 0_u64);
    finish(&mut player, &mut output);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks, [9_usize, 10_usize, 9_usize, 10_usize, 1_usize], "live repeat reopens and wraps the playlist");
    options.music.random_order = true;
    options.music.auto_repeat = false;
    player.apply(&options, None, &mut output, 0_u64);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks.last(), Some(&4_usize), "random mode continues independently of repeat");
}

#[test]
fn in_game_music_live_user_repeat_pause_order_and_volume_changes() {
    let mut options = AudioOptions::default();
    options.music.random_order = false;
    options.music.auto_repeat = true;
    let mut player = Playback::new(options.clone());
    let mut output = Output::default();
    player.start(&mut output, 0_u64);
    player.apply(&options, Some(6_usize), &mut output, 0_u64);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks, [1_usize, 6_usize, 6_usize], "explicit track repeats once per finish");
    options.music.auto_repeat = false;
    options.sound.music_volume = 2_i32;
    player.apply(&options, None, &mut output, 0_u64);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks.len(), 3_usize, "turning repeat off affects the current user song");
    assert_eq!(output.volumes.last(), Some(&options), "volume changes reach the mixer immediately");
    options.music.music_enabled = false;
    player.apply(&options, Some(8_usize), &mut output, 0_u64);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks.len(), 3_usize, "disabled user selection must not start even a brief audible stream");
    assert!(output.paused, "selecting a track never bypasses Music Off");
    options.music.music_enabled = true;
    player.apply(&options, None, &mut output, 0_u64);
    assert!(!output.paused, "resume current stream");
    player.tick(&mut output, 0_u64);
    options.music.random_order = true;
    player.apply(&options, None, &mut output, 0_u64);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks.last(), Some(&4_usize), "order change leaves single-user mode");
}

#[test]
fn in_game_music_disabled_start_enable_and_load_failure_are_bounded() {
    let mut options = AudioOptions::default();
    options.music.music_enabled = false;
    let mut player = Playback::new(options.clone());
    let mut output = Output::default();
    player.start(&mut output, 0_u64);
    finish(&mut player, &mut output);
    assert!(output.tracks.is_empty(), "disabled startup loads no music");
    options.music.music_enabled = true;
    player.apply(&options, None, &mut output, 0_u64);
    assert_eq!(output.tracks.len(), 1_usize, "enabling an initially disabled player starts music");
    output.paused = true;
    output.playing = false;
    player.tick(&mut output, 0_u64);
    assert_eq!(output.tracks.len(), 1_usize, "paused status alone suppresses advancement");
    output.paused = false;
    output.fail = true;
    finish(&mut player, &mut output);
    finish(&mut player, &mut output);
    assert_eq!(output.tracks.len(), 2_usize, "failed decode is not retried on every frame");
}
