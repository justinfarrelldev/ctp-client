//! Fake-time measurement, in-memory profile migration and native pixel/state tests.
use super::{Meter,Overlay};
use core::time::Duration;
use crate::{config::ctp2_options::{Ctp2GraphicsOptions,Ctp2Options},gameplay::runtime::test_support::with_canvas};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect};

#[test]
fn already_native_badge_coordinates_require_no_renderer_state_reset_or_flush() {
    let output=(1920_u32,1080_u32);let viewport=Rect::new(0_i32,0_i32,output.0,output.1);
    assert!(super::native_ready((0_u32,0_u32),(1.0_f32,1.0_f32),viewport,None,output),"unchanged physical coordinates must not flush native frame geometry again");
    assert!(!super::native_ready((800_u32,600_u32),(1.0_f32,1.0_f32),viewport,None,output),"logical projection still requires scoped normalization");assert!(!super::native_ready((0_u32,0_u32),(1.75_f32,1.0_f32),viewport,None,output),"fractional scale is not physical identity");assert!(!super::native_ready((0_u32,0_u32),(1.0_f32,1.0_f32),viewport,Some(viewport),output),"clip must preserve old scoped path");assert!(!super::native_ready((0_u32,0_u32),(1.0_f32,1.0_f32),Rect::new(3_i32,5_i32,output.0,output.1),None,output),"shifted viewport is not physical identity");
}

/// The diagnostic may repaint once for idle, never sustain its own frame loop.
#[test]
fn fps_idle_caption_changes_once_and_next_real_activity_restarts_measurement() {
    let mut meter=Meter::default();meter.enable(true);meter.presented(Duration::ZERO);
    assert!(!meter.idle_at(Duration::from_millis(499_u64)),"active sample window has not expired");
    assert!(meter.idle_at(Duration::from_millis(500_u64)),"one idle caption update replaces an indefinitely stale FPS number");
    assert_eq!(meter.label,"FPS: IDLE","idle is not a fabricated target rate or self-refresh FPS");
    assert!(!meter.idle_at(Duration::from_secs(60_u64)),"idle caption never requests another redraw");
    meter.presented(Duration::from_secs(61_u64));
    assert_eq!(meter.label,"FPS: --","real activity starts a fresh interval, excluding idle time");
    assert!(!meter.idle_at(Duration::from_millis(61_499_u64)),"fresh presentation owns a new idle deadline");
    assert!(meter.idle_at(Duration::from_millis(61_500_u64)),"one-shot idle can recur after actual activity");
    meter.enable(false);
    assert!(!meter.idle_at(Duration::MAX),"disabled badge cannot force idle rendering");
}

#[test]
fn fps_counts_completed_intervals_including_presentation_and_frame_wait() {
    let mut meter=Meter::default();
    meter.enable(true);
    assert_eq!(meter.label,"FPS: --","no invented startup number");
    for frame in 0_u64..=32_u64 {meter.presented(Duration::from_millis(frame*16_u64));}
    assert_eq!(meter.label,"FPS: 62.5","completed frame timestamps include all work and waiting");
    meter.enable(false);meter.presented(Duration::from_secs(30_u64));
    assert_eq!(meter.label,"FPS: --","disabled sampling/reset");
    meter.enable(true);meter.presented(Duration::from_secs(100_u64));meter.presented(Duration::from_secs(102_u64));
    assert_eq!(meter.label,"FPS: 0.5","slow frames remain truthful rather than reporting the target FPS");
    meter.presented(Duration::from_secs(1_u64));
    assert_eq!(meter.label,"FPS: --","regressing fake clocks reset safely");
}

#[test]
fn fps_window_boundaries_reset_and_numeric_raster_are_bounded() {
    let mut meter=Meter::default();meter.enable(true);
    meter.presented(Duration::ZERO);meter.presented(Duration::ZERO);
    assert_eq!(meter.label,"FPS: --","zero elapsed time must not divide");
    meter.presented(Duration::from_millis(500_u64));
    assert_eq!(meter.label,"FPS: 4.0","exact window boundary counts completed intervals");
    meter.reset();meter.presented(Duration::from_secs(99_u64));
    assert_eq!(meter.label,"FPS: --","blocking menu/game handoff restarts the window");
    meter.presented(Duration::MAX);
    assert_eq!(meter.label,"FPS: 0.0","extreme elapsed time stays finite");
    let result=with_canvas((320_u32,80_u32),|_canvas| {
        let badge=super::badge("FPS: 0123456789.-")?;
        assert_eq!((badge.width(),badge.height()),(212_u32,22_u32),"fixed physical numeric glyph metrics");
        for digit in '0'..='9' {assert!(super::glyph(digit).iter().any(|row|*row!=0_u8),"every diagnostic digit has ink");}
        Ok(())
    });
    assert!(result.is_ok(),"numeric FPS raster: {result:?}");
}

#[test]
fn fps_preference_defaults_off_and_migrates_without_changing_other_options() {
    assert!(!Ctp2GraphicsOptions::default().show_fps,"new profiles opt out");
    let mut old=toml::Value::try_from(Ctp2Options::default()).expect("in-memory profile");
    old.get_mut("graphics").and_then(toml::Value::as_table_mut).expect("graphics").remove("show_fps");
    let migrated:Ctp2Options=old.try_into().expect("old profile");
    assert!(!migrated.graphics.show_fps,"missing setting defaults off");
    let mut enabled=migrated;enabled.graphics.show_fps=true;
    let text=toml::to_string(&enabled).expect("serialize in memory");
    assert_eq!(toml::from_str::<Ctp2Options>(&text).expect("roundtrip"),enabled,"only explicit preference changes");
}

#[test]
fn fps_badge_is_upper_right_restores_state_and_is_pixel_inert_when_disabled() {
    let result=with_canvas((240_u32,100_u32),|canvas| {
        canvas.set_draw_color(Color::BLUE);canvas.clear();
        let original=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        let mut overlay=Overlay::default();
        overlay.draw(canvas,false)?;
        assert_eq!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,original,"off has no drawing side effects");
        canvas.set_scale(2.0_f32,2.0_f32)?;canvas.set_viewport(Rect::new(3_i32,4_i32,60_u32,30_u32));canvas.set_clip_rect(Rect::new(1_i32,2_i32,20_u32,10_u32));
        let scale=canvas.scale();let viewport=canvas.viewport();let clip=canvas.clip_rect();let logical=canvas.logical_size();let color=canvas.draw_color();
        overlay.draw(canvas,true)?;
        assert_eq!((canvas.scale(),canvas.viewport(),canvas.clip_rect(),canvas.logical_size(),canvas.draw_color()),(scale,viewport,clip,logical,color),"FPS cannot alter subsequent layout, clipping or input transforms");
        canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_viewport(None);canvas.set_clip_rect(None);
        let painted=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        assert_ne!(painted,original,"enabled placeholder visible immediately");
        for y in 0_usize..100_usize {for x in 0_usize..240_usize {
            let offset=(y*240_usize+x)*4_usize;
            if x<120_usize || y>=32_usize {assert_eq!(&painted[offset..offset+4_usize],&original[offset..offset+4_usize],"only upper-right badge may paint");}
        }}
        Ok(())
    });
    assert!(result.is_ok(),"native FPS badge: {result:?}");
}
