//! Fileless held-input timing, option and cancellation cases; no native services.
use super::tests::{fixture, key, tick};
use crate::gameplay::runtime::handle_event;
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
};

/// Opt-in ramp is twice its prior speed and releases with only32ms of inertia.
#[test]
fn accelerated_arrows_double_ramp_and_release_with_two_small_decay_ticks() {
    let (mut state,mut ui,mut camera,mut input)=fixture();
    ui.management.camera_acceleration=crate::config::ctp2_options::Ctp2Toggle::new(true);
    let mut expected=camera;
    handle_event(&key(true,Keycode::Right,false),&mut state,&mut ui,&mut camera,&mut input,None);
    for now in [0_u64,16_u64,32_u64,48_u64,64_u64] {
        expected.pan_pixels(if now<50_u64 {2_i32}else{4_i32},0_i32);
        tick(&state,&mut ui,&mut camera,&mut input,now);
        assert_eq!(camera,expected,"twice prior ramp at {now}");
    }
    handle_event(&key(false,Keycode::Right,false),&mut state,&mut ui,&mut camera,&mut input,None);
    for (now,amount) in [(64_u64,0_i32),(80_u64,2_i32),(96_u64,1_i32),(112_u64,0_i32),(1000_u64,0_i32)] {
        expected.pan_pixels(amount,0_i32);
        tick(&state,&mut ui,&mut camera,&mut input,now);
        assert_eq!(camera,expected,"bounded slight deceleration at {now}");
        assert_eq!(input.camera_control.next_tick(now),(now<96_u64).then_some(16_u64),"on-demand loop wakes for tail then becomes idle");
    }
}

/// Focus loss and opposed arrows hard-cancel the tail rather than sticky panning.
#[test]
fn accelerated_coast_cancels_on_focus_or_opposed_keys_without_game_mutation() {
    for focus in [false,true] {
        let (mut state,mut ui,mut camera,mut input)=fixture();
        let original=state.clone();
        ui.management.camera_acceleration=crate::config::ctp2_options::Ctp2Toggle::new(true);
        handle_event(&key(true,Keycode::Left,false),&mut state,&mut ui,&mut camera,&mut input,None);
        for now in [0_u64,50_u64,100_u64] {tick(&state,&mut ui,&mut camera,&mut input,now);}
        if focus {
            handle_event(&key(false,Keycode::Left,false),&mut state,&mut ui,&mut camera,&mut input,None);
            handle_event(&Event::Window {timestamp:0_u32,window_id:0_u32,win_event:WindowEvent::FocusLost},&mut state,&mut ui,&mut camera,&mut input,None);
        } else {
            handle_event(&key(true,Keycode::Right,false),&mut state,&mut ui,&mut camera,&mut input,None);
        }
        let stopped=camera;
        for now in [116_u64,132_u64,1000_u64] {tick(&state,&mut ui,&mut camera,&mut input,now);assert_eq!(camera,stopped,"hard cancel focus={focus}");}
        assert_eq!(state,original,"camera never changes canonical game");
    }
}

/// Retail mouse entry delay is not acceleration: after300ms, default speed is
/// full from the first tick; optional ramp doubles the previous elapsed/50+1.
#[test]
fn default_edges_keep_source_delay_then_full_speed_with_ramp_only_after_opt_in() {
    for accelerated in [false, true] {
        let (state, mut ui, mut camera, mut input) = fixture();
        ui.management.camera_acceleration =
            crate::config::ctp2_options::Ctp2Toggle::new(accelerated);
        ui.pointer = Some((799_i32, 200_i32));
        let mut expected = camera;
        for now in [0_u64, 299_u64] {
            tick(&state, &mut ui, &mut camera, &mut input, now);
            assert_eq!(camera, expected, "source edge entry delay is retained");
        }
        for now in [300_u64, 316_u64, 332_u64, 348_u64, 364_u64] {
            let amount = if accelerated {
                if now < 350_u64 { 2_i32 } else { 4_i32 }
            } else {
                i32::try_from(camera.tile_width()).expect("full zoomed tile step")
            };
            expected.pan_pixels(amount, 0_i32);
            expected.constrain(&state);
            tick(&state, &mut ui, &mut camera, &mut input, now);
            assert_eq!(
                camera, expected,
                "selected acceleration={accelerated} at {now}"
            );
        }
    }
}

/// Keyboard owns the gesture even when arrows oppose, instead of falling back
/// to an unrelated mouse edge. Releasing all keys restarts mouse's own delay.
#[test]
fn diagonal_opposing_and_released_arrows_keep_ownership_over_pointer_edges() {
    let (mut state, mut ui, mut camera, mut input) = fixture();
    ui.pointer = Some((0_i32, 200_i32));
    let horizontal = i32::try_from(camera.tile_width()).expect("tile width");
    let vertical = i32::try_from(camera.tile_height().div_euclid(3_u32)).expect("ground row");
    for code in [Keycode::Down, Keycode::Right] {
        handle_event(
            &key(true, code, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
    }
    let mut expected = camera;
    expected.pan_pixels(horizontal, vertical);
    expected.constrain(&state);
    tick(&state, &mut ui, &mut camera, &mut input, 0_u64);
    assert_eq!(
        camera, expected,
        "held diagonal, not the opposing mouse edge"
    );
    handle_event(
        &key(true, Keycode::Left, false),
        &mut state,
        &mut ui,
        &mut camera,
        &mut input,
        None,
    );
    expected.pan_pixels(0_i32, vertical);
    expected.constrain(&state);
    tick(&state, &mut ui, &mut camera, &mut input, 16_u64);
    assert_eq!(
        camera, expected,
        "opposed horizontal keys cancel only horizontal motion"
    );
    handle_event(
        &key(true, Keycode::Up, false),
        &mut state,
        &mut ui,
        &mut camera,
        &mut input,
        None,
    );
    tick(&state, &mut ui, &mut camera, &mut input, 32_u64);
    assert_eq!(
        camera, expected,
        "all opposing keys cancel without mouse takeover"
    );
    for code in [Keycode::Left, Keycode::Up] {
        handle_event(
            &key(false, code, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
    }
    expected.pan_pixels(horizontal, vertical);
    expected.constrain(&state);
    tick(&state, &mut ui, &mut camera, &mut input, 48_u64);
    assert_eq!(camera, expected, "remaining held keys resume");
    for code in [Keycode::Right, Keycode::Down] {
        handle_event(
            &key(false, code, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
    }
    tick(&state, &mut ui, &mut camera, &mut input, 64_u64);
    assert_eq!(
        camera, expected,
        "mouse ownership starts fresh rather than inheriting keyboard time"
    );
    expected.pan_pixels(horizontal.saturating_neg(), 0_i32);
    expected.constrain(&state);
    tick(&state, &mut ui, &mut camera, &mut input, 364_u64);
    assert_eq!(camera, expected, "source mouse delay expires normally");
}

/// Native shortcut modifiers and invisible/unfocused windows cannot start or
/// continue a held camera gesture; leave alone does not remove keyboard focus.
#[test]
fn invisible_unfocused_modified_and_pointer_leave_input_preserve_camera_ownership() {
    for loss in [
        WindowEvent::FocusLost,
        WindowEvent::Hidden,
        WindowEvent::Minimized,
    ] {
        let (mut state, mut ui, mut camera, mut input) = fixture();
        handle_event(
            &key(true, Keycode::Down, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 0_u64);
        handle_event(
            &Event::Window {
                timestamp: 0_u32,
                window_id: 0_u32,
                win_event: loss,
            },
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        let before = camera;
        handle_event(
            &key(true, Keycode::Down, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 1500_u64);
        assert_eq!(camera, before, "{loss:?} forbids synthetic held navigation");
        handle_event(
            &Event::Window {
                timestamp: 0_u32,
                window_id: 0_u32,
                win_event: WindowEvent::FocusGained,
            },
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        let shortcut = Event::KeyDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            keycode: Some(Keycode::Down),
            scancode: None,
            keymod: Mod::LCTRLMOD,
            repeat: false,
        };
        handle_event(
            &shortcut,
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 1501_u64);
        assert_eq!(camera, before, "modified arrows retain shortcut ownership");
        handle_event(
            &key(true, Keycode::Down, false),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 1502_u64);
        assert_ne!(camera, before, "fresh focused arrow works");
        let outside = camera;
        handle_event(
            &Event::Window {
                timestamp: 0_u32,
                window_id: 0_u32,
                win_event: WindowEvent::Leave,
            },
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        tick(&state, &mut ui, &mut camera, &mut input, 1518_u64);
        assert_ne!(
            camera, outside,
            "mouse leaving does not cancel focused keyboard input"
        );
    }
}

/// Presentation partitions and OS repeat rate cannot alter displacement; long
/// stalls get at most four ticks, never the entire suspended interval.
#[test]
fn held_camera_modes_retain_fractional_ticks_and_bound_suspended_catch_up() {
    for accelerated in [false, true] {
        let (mut fast_state, mut fast_ui, mut fast_camera, mut fast_input) = fixture();
        let (mut slow_state, mut slow_ui, mut slow_camera, mut slow_input) = fixture();
        fast_ui.management.camera_acceleration =
            crate::config::ctp2_options::Ctp2Toggle::new(accelerated);
        slow_ui.management.camera_acceleration =
            crate::config::ctp2_options::Ctp2Toggle::new(accelerated);
        handle_event(
            &key(true, Keycode::Down, false),
            &mut fast_state,
            &mut fast_ui,
            &mut fast_camera,
            &mut fast_input,
            None,
        );
        handle_event(
            &key(true, Keycode::Down, false),
            &mut slow_state,
            &mut slow_ui,
            &mut slow_camera,
            &mut slow_input,
            None,
        );
        for now in (0_u64..=600_u64).step_by(8_usize) {
            tick(
                &fast_state,
                &mut fast_ui,
                &mut fast_camera,
                &mut fast_input,
                now,
            );
        }
        for now in (0_u64..=600_u64).step_by(20_usize) {
            tick(
                &slow_state,
                &mut slow_ui,
                &mut slow_camera,
                &mut slow_input,
                now,
            );
        }
        assert_eq!(
            fast_camera, slow_camera,
            "same elapsed motion with acceleration={accelerated}"
        );
        let before =
            slow_camera.tile_to_screen(crate::gameplay::model::MapPoint::new(48_u16, 40_u16));
        tick(
            &slow_state,
            &mut slow_ui,
            &mut slow_camera,
            &mut slow_input,
            10_000_u64,
        );
        let after =
            slow_camera.tile_to_screen(crate::gameplay::model::MapPoint::new(48_u16, 40_u16));
        let maximum = i32::try_from(slow_camera.tile_height().div_euclid(3_u32))
            .expect("row")
            .saturating_mul(4_i32);
        assert_eq!(before.0, after.0, "vertical camera source stays vertical");
        assert!(
            before.1.saturating_sub(after.1) > 0_i32 && before.1.saturating_sub(after.1) <= maximum,
            "stalled frame is bounded to four source ticks"
        );
    }
}
