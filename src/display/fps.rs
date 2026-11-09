//! Default-off native-window FPS badge; external video playback is unchanged.
use core::{cell::Cell,time::Duration};
use std::{thread_local,time::Instant};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::Canvas,surface::Surface,video::Window};

/// A half-second window is responsive without changing the text/upload every frame.
const SAMPLE_WINDOW:Duration=Duration::from_millis(500_u64);
thread_local! {
    /// Same-thread menu/game preference handoff, not a game/server or video setting.
    static ENABLED:Cell<bool>=const {Cell::new(false)};
}
/// Reads the last native preference when returning from gameplay to the menu.
pub fn enabled()->bool {ENABLED.with(Cell::get)}
/// Initializes/hands off an already-persisted preference without writing configuration.
pub fn set_enabled(value:bool) {ENABLED.with(|enabled|enabled.set(value));}
/// Persists only explicit changes; menu-to-game initialization is never a profile write.
pub fn apply(value:bool) {
    if enabled()!=value {set_enabled(value);persist(value);}
}
/// Saves this local diagnostic only, preserving setup/audio/other graphics preferences.
#[cfg(not(test))]
fn persist(value:bool) {
    match crate::config::AppConfig::load() {
        Ok(mut config)=>{config.ctp2_options.graphics.show_fps=value;if let Err(error)=config.save() {log::warn!("Could not save FPS preference: {error}");}},
        Err(error)=>log::warn!("Could not load FPS preference for saving: {error}"),
    }
}
/// Tests never touch the user's profile.
#[cfg(test)]
const fn persist(_value:bool) {}

/// Pure completed-presentation interval accumulator, driven by fake time in tests.
struct Meter {
    /// Disabled measurements are discarded, not averaged into the next session.
    enabled:bool,
    /// First completed presentation in the current sampling window.
    start:Option<Duration>,
    /// Completed intervals since that presentation, not a target/render-loop count.
    frames:u32,
    /// Last actual scene presentation, not an idle-caption repaint.
    last:Option<Duration>,
    /// One idle caption can be painted without keeping the renderer awake forever.
    idle:bool,
    /// Cached label; startup/reenable/reset never fabricates a numerical FPS.
    label:String,
}
impl Default for Meter {
    fn default()->Self {Self {enabled:false,start:None,frames:0_u32,last:None,idle:false,label:"FPS: --".to_owned()}}
}
impl Meter {
    /// Clears elapsed history without changing the user's selection.
    fn reset(&mut self) {self.start=None;self.frames=0_u32;self.last=None;self.idle=false;"FPS: --".clone_into(&mut self.label);}
    /// Resets on either toggle edge, avoiding disabled/loading/handoff-time dilution.
    fn enable(&mut self,value:bool) {if self.enabled!=value {self.enabled=value;self.reset();}}
    /* User-requested on-demand diagnostic policy, not a released-game control:
     * graphicsscreen.cpp::checkPress/graphics.ldl::GRAPHICS_CHECKBOX still own
     * the toggle. Repaint ONCE as FPS: IDLE after a quiet sample window, then
     * stop waking for this badge. Do not report the badge's own repaint rate as
     * game FPS or keep stale active FPS indefinitely; next real activity starts
     * fresh completed-presentation intervals. Geometry/art/scale stay unchanged.
     */
    /// Remaining one-shot idle deadline; disabled/already-idle badges have none.
    fn idle_delay(&self,now:Duration)->Option<Duration> {
        if !self.enabled||self.idle {return None;}
        self.last.map(|last|SAMPLE_WINDOW.saturating_sub(now.saturating_sub(last)))
    }
    /// Transition to a one-shot truthful idle caption without counting a frame.
    fn idle_at(&mut self,now:Duration)->bool {
        if !self.idle_delay(now).is_some_and(|remaining|remaining.is_zero()) {return false;}
        self.idle=true;self.start=None;self.frames=0_u32;"FPS: IDLE".clone_into(&mut self.label);true
    }
    /// Actual scene activity, unlike an idle-caption repaint, resumes measurement.
    fn resume(&mut self) {if self.idle {self.reset();}}
    /// Samples AFTER native presentation, so drawing, blocking present and pacing count.
    #[expect(clippy::float_arithmetic,reason="Measured FPS divides completed intervals by elapsed wall-clock seconds")]
    fn presented(&mut self,now:Duration) {
        if !self.enabled {return;}
        self.resume();self.last=Some(now);
        let Some(start)=self.start else {self.start=Some(now);return;};
        let Some(elapsed)=now.checked_sub(start) else {self.reset();self.start=Some(now);self.last=Some(now);return;};
        self.frames=self.frames.saturating_add(1_u32);
        if elapsed>=SAMPLE_WINDOW {
            let fps=f64::from(self.frames)/elapsed.as_secs_f64();
            self.label=format!("FPS: {fps:.1}");self.start=Some(now);self.frames=0_u32;
        }
    }
}

/// One counter per native session; no source art/font, server or filesystem dependency.
pub struct Overlay {
    /// Actual presentation timing independent of logical/game animation clocks.
    meter:Meter,
    /// Monotonic native time; initialization/loading is excluded by first-present anchoring.
    origin:Instant,
    /// Rebuild CPU pixels only when the half-second label changes; GPU reuse is shared.
    badge:Option<(String,Surface<'static>)>,
}
impl Default for Overlay {
    fn default()->Self {Self {meter:Meter::default(),origin:Instant::now(),badge:None}}
}
impl Overlay {
    /// Initializes a standalone/native game session without persisting startup state.
    pub fn new(enabled:bool)->Self {set_enabled(enabled);Self::default()}

    /// Starts a fresh interval on return from another blocking native session.
    pub fn reset(&mut self) {self.meter.reset();}
    /// Counts a frame only after SDL actually submitted its presentation.
    pub fn presented(&mut self) {if self.meter.enabled&&!self.meter.idle {self.meter.presented(self.origin.elapsed());}}
    /// Independent service may request one idle-caption paint, never a frame loop.
    pub fn service_idle(&mut self)->bool {self.meter.idle_at(self.origin.elapsed())}
    /// Earliest remaining diagnostic wake, independent of game animation clocks.
    pub fn idle_delay(&self)->Option<Duration> {self.meter.idle_delay(self.origin.elapsed())}
    /// Resume before a real scene draw so it does not display the old idle caption.
    pub fn resume(&mut self) {self.meter.resume();}
    /// Draws last window's measured FPS at the actual upper-right drawable corner.
    pub fn draw(&mut self,canvas:&mut Canvas<Window>,enabled:bool)->Result<(),String> {
        self.meter.enable(enabled);
        if !enabled {return Ok(());}
        if self.badge.as_ref().is_none_or(|badge| badge.0 != self.meter.label) {self.badge=Some((self.meter.label.clone(),badge(&self.meter.label)?));}
        let Some(badge)=self.badge.as_ref() else {return Ok(());};
        let surface=&badge.1;
        /* User-requested diagnostic, NOT a released-game control. Released
         * ctp2_source/ctp2_code/ui/interface/graphicsscreen.cpp::checkPress and
         * ctp2/ctp2_data/english/uidata/layouts/graphics.ldl::GRAPHICS_CHECKBOX
         * govern its separate themed toggle. This badge intentionally uses
         * client-authored bitmap glyphs, black contrast and gold foreground,
         * fixed2px physical glyph samples/8px window margins, outside all menu
         * and gameplay UI transforms. It is painted last above modal/battle
         * windows and cannot intercept input or affect camera/LDL coordinates.
         * Restore every renderer transform/clip/color, including error paths.
         * Source-video FPS would not measure client presentation; the user
         * explicitly excluded external video rather than show a misleading rate.
         */
        let (width,height)=canvas.output_size()?;
        let x=i32::try_from(width).unwrap_or(i32::MAX).saturating_sub(i32::try_from(surface.width()).unwrap_or(i32::MAX)).saturating_sub(8_i32).max(0_i32);
        let logical=canvas.logical_size();let scale=canvas.scale();let viewport=canvas.viewport();let clip=canvas.clip_rect();let color=canvas.draw_color();
        // No visual/projection change is needed on the normal native path.
        // Redundant SDL logical/scale/viewport resets can flush queued scene/UI
        // work before the diagnostic copy. Exceptional transforms still use the
        // unchanged complete save/normalize/restore path below.
        if native_ready(logical,scale,viewport,clip,(width,height)) {return super::text_cache::copy(canvas,surface,Rect::new(x,8_i32,surface.width(),surface.height()),false);}
        let configured=canvas.set_logical_size(0_u32,0_u32).map_err(|error|error.to_string()).and_then(|()|canvas.set_scale(1.0_f32,1.0_f32));
        let drawn=configured.and_then(|()| {canvas.set_viewport(None);canvas.set_clip_rect(None);super::text_cache::copy(canvas,surface,Rect::new(x,8_i32,surface.width(),surface.height()),false)});
        let restored=canvas.set_logical_size(logical.0,logical.1).map_err(|error|error.to_string());
        let restored_scale=canvas.set_scale(scale.0,scale.1);canvas.set_viewport(viewport);canvas.set_clip_rect(clip);canvas.set_draw_color(color);
        drawn.and(restored).and(restored_scale)
    }
}

/// Client-authored 5x7 numeric diagnostic glyphs; no game assets/font initialization.
const fn glyph(character:char)->[u8;7] {
    match character {
        'F'=>[31_u8,16_u8,16_u8,30_u8,16_u8,16_u8,16_u8],
        'P'=>[30_u8,17_u8,17_u8,30_u8,16_u8,16_u8,16_u8],
        'S'=>[15_u8,16_u8,16_u8,14_u8,1_u8,1_u8,30_u8],
        'I'=>[14_u8,4_u8,4_u8,4_u8,4_u8,4_u8,14_u8],
        'D'=>[30_u8,17_u8,17_u8,17_u8,17_u8,17_u8,30_u8],
        'L'=>[16_u8,16_u8,16_u8,16_u8,16_u8,16_u8,31_u8],
        'E'=>[31_u8,16_u8,16_u8,30_u8,16_u8,16_u8,31_u8],
        '0'=>[14_u8,17_u8,19_u8,21_u8,25_u8,17_u8,14_u8],
        '1'=>[4_u8,12_u8,4_u8,4_u8,4_u8,4_u8,14_u8],
        '2'=>[14_u8,17_u8,1_u8,2_u8,4_u8,8_u8,31_u8],
        '3'=>[30_u8,1_u8,1_u8,14_u8,1_u8,1_u8,30_u8],
        '4'=>[2_u8,6_u8,10_u8,18_u8,31_u8,2_u8,2_u8],
        '5'=>[31_u8,16_u8,16_u8,30_u8,1_u8,1_u8,30_u8],
        '6'=>[14_u8,16_u8,16_u8,30_u8,17_u8,17_u8,14_u8],
        '7'=>[31_u8,1_u8,2_u8,4_u8,8_u8,8_u8,8_u8],
        '8'=>[14_u8,17_u8,17_u8,14_u8,17_u8,17_u8,14_u8],
        '9'=>[14_u8,17_u8,17_u8,15_u8,1_u8,1_u8,14_u8],
        ':'=>[0_u8,4_u8,4_u8,0_u8,4_u8,4_u8,0_u8],
        '.'=>[0_u8,0_u8,0_u8,0_u8,0_u8,4_u8,4_u8],
        '-'=>[0_u8,0_u8,0_u8,31_u8,0_u8,0_u8,0_u8],
        _=>[0_u8;7],
    }
}
/// Pure exact physical-state predicate; never approximates DPI/fractional/clip transforms.
fn native_ready(logical:(u32,u32),scale:(f32,f32),viewport:Rect,clip:Option<Rect>,output:(u32,u32))->bool {logical==(0_u32,0_u32)&&scale.0.to_bits()==1.0_f32.to_bits()&&scale.1.to_bits()==1.0_f32.to_bits()&&viewport==Rect::new(0_i32,0_i32,output.0,output.1)&&clip.is_none()}

/// Builds a tiny opaque raster only on caption changes; unchanged GPU uploads are cached.
fn badge(label:&str)->Result<Surface<'static>,String> {
    let width=u32::try_from(label.chars().count()).map_err(|error|error.to_string())?.saturating_mul(12_u32).saturating_add(8_u32);
    let mut surface=Surface::new(width,22_u32,PixelFormatEnum::RGBA32)?;surface.fill_rect(None,Color::BLACK)?;
    for (index,character) in label.chars().enumerate() {
        for (row,mask) in glyph(character).into_iter().enumerate() {
            for column in 0_u32..5_u32 {
                if mask & 1_u8.checked_shl(4_u32.saturating_sub(column)).unwrap_or(0_u8)!=0_u8 {
                    let x=i32::try_from(index).unwrap_or(i32::MAX).saturating_mul(12_i32).saturating_add(4_i32).saturating_add(i32::try_from(column.saturating_mul(2_u32)).unwrap_or(i32::MAX));
                    let y=i32::try_from(row).unwrap_or(i32::MAX).saturating_mul(2_i32).saturating_add(4_i32);
                    surface.fill_rect(Rect::new(x,y,2_u32,2_u32),Color::RGB(255_u8,230_u8,140_u8))?;
                }
            }
        }
    }
    Ok(surface)
}

#[cfg(test)]
mod tests;
