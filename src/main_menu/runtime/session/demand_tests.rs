//! Actual menu wait/render loop with deterministic time and no real native waits.
use crate::display::demand::LoopControl;
use crate::main_menu::{MainMenuAction,MainMenuModel};
use crate::gameplay::GameplayOutcome;
use sdl2::{EventPump,event::{Event,WindowEvent},pixels::Color};
use alloc::collections::VecDeque;
use std::path::PathBuf;

/// Scripted owner lifecycle and elapsed time; no threads or real desktop input.
struct Clock {
    /// Native window identity supplied after actual dummy-window construction.
    window:u32,
    /// Independent service milliseconds.
    now:u64,
    /// Number of bounded event/service waits.
    waits:u32,
    /// Actual completed source-menu presentations.
    frames:u32,
    /// Service wait that yields a native Quit.
    exit:u32,
    /// Whether to exercise own/foreign exposure and hidden/restored lifecycle.
    lifecycle:bool,
    /// Accessible source-control activations delivered through exact native waits.
    script:VecDeque<(u32,Event)>,
}
impl LoopControl for Clock {
    fn start(&mut self,window:u32) {self.window=window;}
    fn now_ms(&self)->u64 {self.now}
    fn presented(&mut self) {self.frames=self.frames.saturating_add(1_u32);}
    fn wait(&mut self,_events:&mut EventPump,milliseconds:u32)->Option<Event> {
        assert!(milliseconds>0_u32&&milliseconds<=50_u32,"no busy wait or hidden unbounded service delay");
        self.now=self.now.saturating_add(u64::from(milliseconds));self.waits=self.waits.saturating_add(1_u32);
        if self.waits==self.exit {return Some(Event::Quit {timestamp:0_u32});}
        if self.script.front().is_some_and(|&(when,_)|when==self.waits) {return self.script.pop_front().map(|(_,event)|event);}
        if !self.lifecycle {return None;}
        let (window_id,win_event)=match self.waits {
            1_u32=>(self.window.saturating_add(1_u32),WindowEvent::Exposed),
            2_u32=>(self.window,WindowEvent::Exposed),
            3_u32=>(self.window,WindowEvent::Hidden),
            4_u32=>(self.window,WindowEvent::Shown),
            _=>return None,
        };
        Some(Event::Window {timestamp:0_u32,window_id,win_event})
    }
}

/// Source menu pixels can remain still while independent services continue indefinitely.
#[test]
fn actual_menu_loop_does_not_present_unchanged_frames_between_native_events() {
    let result=super::super::with_sdl_test_lock(|| {
        let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let model=MainMenuModel::ctp2_landing(root);
        let mut clock=Clock {window:0_u32,now:0_u64,waits:0_u32,frames:0_u32,exit:1000_u32,lifecycle:false,script:VecDeque::new()};
        let options=super::RuntimeLoopOptions::interactive((800_u32,600_u32),crate::config::ctp2_options::Ctp2DisplayMode::Windowed);
        let action=super::run_controlled(&model,options,None,None,|_,_,_,_,_,_|Ok(GameplayOutcome::Closed),&mut clock)?;
        assert_eq!(action,MainMenuAction::Quit,"event returned by the wait is dispatched, not lost");
        assert_eq!(clock.frames,1_u32,"1000 unchanged service wakes must not keep copying/presenting the menu");
        assert_eq!(clock.now,50_000_u64,"no real timing/sleeps or artificial FPS cap");
        Ok(())
    });
    assert!(result.is_ok(),"actual unchanged source menu demand: {result:?}");
}

/// A native quit is terminal, not permission to process queued navigation/Start.
#[test]
fn actual_menu_quit_stops_later_source_actions_in_the_same_event_batch() {
    let result=super::super::with_sdl_test_lock(|| {
        use crate::main_menu::shell::{ShellAction,ShellScreenId};
        let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2");let model=MainMenuModel::ctp2_landing(root.clone());
        let landing=model.buttons.iter().find(|button|button.action==MainMenuAction::SinglePlayer).expect("accessible Single Player");
        let options=super::RuntimeLoopOptions {initial_events:vec![Event::Quit {timestamp:0_u32},super::tests::click(landing.rect),super::tests::shell_click(ShellScreenId::SinglePlayerHub,ShellAction::Navigate(ShellScreenId::NewGame)),super::tests::shell_click(ShellScreenId::NewGame,ShellAction::LaunchGame)],initial_window_size:(800_u32,600_u32),initial_display_mode:None,frame_limit:None};
        let config=crate::gameplay::SinglePlayerLaunchConfig {installation_root:root,setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,server:crate::gameplay::server::ServerConfig::disabled_for_test(),graphics:crate::config::ctp2_options::Ctp2GraphicsOptions::default()};
        let mut clock=Clock {window:0_u32,now:0_u64,waits:0_u32,frames:0_u32,exit:1_u32,lifecycle:false,script:VecDeque::new()};let mut calls=0_u8;
        let action=super::run_controlled(&model,options,None,Some(&config),|_,_,_,_,_,_|{calls=calls.saturating_add(1_u8);Ok(GameplayOutcome::NewGame)},&mut clock)?;
        assert_eq!(action,MainMenuAction::Quit,"native terminal intent survives trailing queued inputs");
        assert_eq!(calls,0_u8,"queued Start cannot launch after native Quit");
        assert_eq!(clock.frames,0_u32,"closed output does not paint a final unnecessary frame");
        assert_eq!(clock.waits,0_u32,"terminal input requires no wait or more services");
        Ok(())
    });
    assert!(result.is_ok(),"terminal owner lifecycle: {result:?}");
}

/// Returning gameplay overwrites the window even when the source menu key is identical.
#[test]
fn actual_menu_restores_unchanged_source_controls_after_gameplay_and_native_reset() {
    let result=super::super::with_sdl_test_lock(|| {
        use crate::main_menu::shell::{ShellAction,ShellScreenId};
        for reset in [false,true] {
            let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2");
            let model=MainMenuModel::ctp2_landing(root.clone());
            let landing=model.buttons.iter().find(|button|button.action==MainMenuAction::SinglePlayer).expect("accessible Single Player");
            let mut clock=Clock {window:0_u32,now:0_u64,waits:0_u32,frames:0_u32,exit:4_u32,lifecycle:false,script:VecDeque::from([
                (1_u32,super::tests::click(landing.rect)),
                (2_u32,super::tests::shell_click(ShellScreenId::SinglePlayerHub,ShellAction::Navigate(ShellScreenId::NewGame))),
                (3_u32,super::tests::shell_click(ShellScreenId::NewGame,ShellAction::LaunchGame)),
            ])};
            let options=super::RuntimeLoopOptions::interactive((800_u32,600_u32),crate::config::ctp2_options::Ctp2DisplayMode::Windowed);
            let config=crate::gameplay::SinglePlayerLaunchConfig {installation_root:root,setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,server:crate::gameplay::server::ServerConfig::disabled_for_test(),graphics:crate::config::ctp2_options::Ctp2GraphicsOptions::default()};
            let mut calls=0_u8;
            let action=super::run_controlled(&model,options,None,Some(&config),|_,canvas,_,_,_,_| {
                calls=calls.saturating_add(1_u8);
                canvas.set_draw_color(Color::RED);canvas.clear();canvas.present();
                if reset {crate::display::text_cache::invalidate().map_err(crate::gameplay::runtime_error)?;}
                Ok(GameplayOutcome::NewGame)
            },&mut clock)?;
            assert_eq!(action,MainMenuAction::Quit,"wait-returned native Quit closes the restored menu");
            assert_eq!(calls,1_u8,"one explicit source Start, no automatic replay or server call");
            assert_eq!(clock.frames,4_u32,"Landing, Hub, New Game, then actual output restoration after gameplay at reset={reset}");
        }
        Ok(())
    });
    assert!(result.is_ok(),"same-window retained menu restoration: {result:?}");
}

/// The menu must restore actual window damage without redrawing foreign/hidden output.
#[test]
fn actual_menu_loop_preserves_waited_owner_exposure_and_visibility_events() {
    let result=super::super::with_sdl_test_lock(|| {
        let root=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let model=MainMenuModel::ctp2_landing(root);
        let mut clock=Clock {window:0_u32,now:0_u64,waits:0_u32,frames:0_u32,exit:5_u32,lifecycle:true,script:VecDeque::new()};
        let options=super::RuntimeLoopOptions::interactive((800_u32,600_u32),crate::config::ctp2_options::Ctp2DisplayMode::Windowed);
        let action=super::run_controlled(&model,options,None,None,|_,_,_,_,_,_|Ok(GameplayOutcome::Closed),&mut clock)?;
        assert_eq!(action,MainMenuAction::Quit,"all waited lifecycle and final native quit are serviced");
        assert_eq!(clock.frames,3_u32,"initial source frame, own exposure, restored visibility only");
        Ok(())
    });
    assert!(result.is_ok(),"actual source menu window lifecycle demand: {result:?}");
}
