//! Actual gameplay loop with fake monotonic time/waits and inert audio services.
use super::LoopControl;
use crate::{config::ctp2_options::{Ctp2GraphicsOptions,Ctp2DisplayMode,Ctp2Toggle,ui_scale::UiScale},gameplay::{SinglePlayerLaunchConfig,GameplayOutcome,server::ServerConfig,runtime::test_support::with_canvas,audio::options::{AudioOptions,AudioRuntime}}};
use alloc::collections::VecDeque;
use sdl2::{EventPump,event::{Event,WindowEvent},mouse::MouseState};
use std::path::PathBuf;

/// Deterministic SDL wait replacement; no real time, thread or filesystem effects.
struct Clock {
    /// Monotonic injected session milliseconds.
    now:u64,
    /// Independent service waits, not rendered frames.
    waits:u32,
    /// Completed native presentations, observed at the production commit point.
    frames:u32,
    /// Wait that returns a real handled Quit event.
    exit:u32,
    /// Exact source-shaped native events returned in order by injected waits.
    events:VecDeque<(u32,Event)>,
}
impl LoopControl for Clock {
    fn now_ms(&self)->u64 {self.now}
    fn wait(&mut self,_events:&mut EventPump,milliseconds:u32)->Option<Event> {
        assert!(milliseconds>0_u32&&milliseconds<=50_u32,"independent service waits stay bounded and never busy-poll");
        self.now=self.now.saturating_add(u64::from(milliseconds));
        self.waits=self.waits.saturating_add(1_u32);
        if self.waits==self.exit {return Some(Event::Quit {timestamp:0_u32});}
        if self.events.front().is_some_and(|&(when,_)|when==self.waits) {self.events.pop_front().map(|(_,event)|event)}else{None}
    }
    fn presented(&mut self) {self.frames=self.frames.saturating_add(1_u32);}
}
/// Native mixer is deliberately absent; its real frame-service interface is observed.
struct Audio {
    /// Live configured options, never a profile load/save.
    options:AudioOptions,
    /// Audio/playlist service invocations independent of rendering.
    frames:u32,
}
impl Default for Audio {
    fn default()->Self {let mut options=AudioOptions::default();options.music.music_enabled=false;Self {options,frames:0_u32}}
}
impl AudioRuntime for Audio {
    fn options(&self)->AudioOptions {self.options.clone()}
    fn effects(&mut self,_options:&AudioOptions,_requests:&[crate::gameplay::audio::SoundRequest]) {}
    fn frame(&mut self,options:&AudioOptions,_selected:Option<usize>) {self.options=options.clone();self.frames=self.frames.saturating_add(1_u32);}
}
/// Read-only original art, explicit disabled-server fixture and frozen animation option.
fn config()->SinglePlayerLaunchConfig {
    SinglePlayerLaunchConfig {installation_root:PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2"),setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,server:ServerConfig::disabled_for_test(),graphics:Ctp2GraphicsOptions {display_mode:Ctp2DisplayMode::Windowed,unit_animation:Ctp2Toggle::new(false),..Ctp2GraphicsOptions::default()}}
}
/// Bounded native service ticks cannot silently remain bounded render ticks.
#[test]
fn actual_loop_skips_unchanged_frames_but_services_audio_and_waits_for_native_input() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let mut events=canvas.window().subsystem().sdl().event_pump()?;
        for music in [false,true] {
            let mut clock=Clock {now:0_u64,waits:0_u32,frames:0_u32,exit:1000_u32,events:VecDeque::new()};
            let mut audio=Audio::default();audio.options.music.music_enabled=music;
            let outcome=super::run_controlled(&config(),canvas,&mut events,None,Some(&mut audio),&mut Ctp2DisplayMode::Windowed,&mut UiScale::default(),&mut false,None,&mut clock).map_err(|error|error.to_string())?;
            assert_eq!(outcome,GameplayOutcome::Closed,"wait-returned Quit reaches actual input dispatch");
            assert_eq!(clock.frames,1_u32,"1000 unchanged service wakes draw/present only the initial scene");
            assert_eq!(audio.frames,1000_u32,"audio/playlist services run until the terminal Quit, without depending on presentation");
            assert_eq!(clock.now,if music {16_000_u64}else{50_000_u64},"enabled playlist service stays responsive without forcing render or real waits");
        }
        Ok(())
    });
    assert!(result.is_ok(),"actual independent service/on-demand loop: {result:?}");
}
/// Native shutdown cannot service more queued commands/audio or render after Exit.
#[test]
fn actual_gameplay_quit_stops_before_independent_service_dispatch() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        canvas.window().subsystem().sdl().event()?.push_event(Event::Quit {timestamp:0_u32})?;
        let mut events=canvas.window().subsystem().sdl().event_pump()?;
        let mut clock=Clock {now:0_u64,waits:0_u32,frames:0_u32,exit:1_u32,events:VecDeque::new()};let mut audio=Audio::default();
        let outcome=super::run_controlled(&config(),canvas,&mut events,None,Some(&mut audio),&mut Ctp2DisplayMode::Windowed,&mut UiScale::default(),&mut false,None,&mut clock).map_err(|error|error.to_string())?;
        assert_eq!(outcome,GameplayOutcome::Closed,"initial native Exit is terminal");
        assert_eq!(audio.frames,0_u32,"do not run the command/audio service phase after Exit");
        assert_eq!((clock.frames,clock.waits),(0_u32,0_u32),"no renderer or service wait after shutdown");
        Ok(())
    });
    assert!(result.is_ok(),"terminal gameplay service lifecycle: {result:?}");
}

/// The event ending a wait must be handled, not swallowed before polling resumes.
#[test]
fn actual_loop_handles_waited_pointer_exposure_and_visibility_without_redundant_frames() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let window=canvas.window().id();
        let motion=|x|Event::MouseMotion {timestamp:0_u32,window_id:window,which:0_u32,mousestate:MouseState::from_sdl_state(0_u32),x,y:300_i32,xrel:0_i32,yrel:0_i32};
        let native=|window_id,win_event|Event::Window {timestamp:0_u32,window_id,win_event};
        let mut events=canvas.window().subsystem().sdl().event_pump()?;
        let mut clock=Clock {now:0_u64,waits:0_u32,frames:0_u32,exit:9_u32,events:VecDeque::from([
            (1_u32,motion(400_i32)),(2_u32,native(window.saturating_add(1_u32),WindowEvent::Hidden)),
            (3_u32,motion(400_i32)),(4_u32,native(window,WindowEvent::Exposed)),
            (5_u32,native(window,WindowEvent::Hidden)),(6_u32,motion(420_i32)),
            (7_u32,native(window,WindowEvent::Shown)),(8_u32,Event::RenderTargetsReset {timestamp:0_u32}),
        ])};
        let mut audio=Audio::default();
        let outcome=super::run_controlled(&config(),canvas,&mut events,None,Some(&mut audio),&mut Ctp2DisplayMode::Windowed,&mut UiScale::default(),&mut false,None,&mut clock).map_err(|error|error.to_string())?;
        assert_eq!(outcome,GameplayOutcome::Closed,"wait-returned input reaches unchanged production loop");
        assert_eq!(clock.frames,5_u32,"initial, changed pointer, own exposure, restored visibility and resource reset only");
        assert_eq!(audio.frames,9_u32,"hidden/unchanged/reset output services continue until terminal Quit");
        Ok(())
    });
    assert!(result.is_ok(),"actual event-preserving on-demand lifecycle: {result:?}");
}
