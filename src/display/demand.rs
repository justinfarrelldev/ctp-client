//! Presentation demand is separate from audio/network/input service cadence.
use sdl2::{EventPump,event::{Event,WindowEvent}};
use std::time::Instant;

/// Native event-loop seam; fake implementations never sleep or touch real input.
pub trait LoopControl {
    /// Start after asset loading and bind the current native window identity.
    fn start(&mut self,_window:u32) {}
    /// Monotonic session time, not server/simulation time.
    fn now_ms(&self)->u64;
    /// Preserve the event that interrupts an input/service/deadline wait.
    fn wait(&mut self,events:&mut EventPump,milliseconds:u32)->Option<Event>;
    /// Observe only successfully completed native presentation transactions.
    fn presented(&mut self) {}
}
/// Production SDL wait is interruptible by input and payload-free worker wakes.
pub struct NativeLoop {
    /// Owner-thread clock, reset after startup or an explicit new session.
    clock:Instant,
}
impl Default for NativeLoop {
    fn default()->Self {Self {clock:Instant::now()}}
}
impl LoopControl for NativeLoop {
    fn start(&mut self,_window:u32) {self.clock=Instant::now();}
    fn now_ms(&self)->u64 {u64::try_from(self.clock.elapsed().as_millis()).unwrap_or(u64::MAX)}
    fn wait(&mut self,events:&mut EventPump,milliseconds:u32)->Option<Event> {events.wait_event_timeout(milliseconds)}
}
/// Last successfully presented exact visual key, not a server revision or pointer.
pub struct Demand<Key> {
    /// No key is published before the complete draw/hit/present transaction succeeds.
    last: Option<Key>,
    /// Window exposure requires a complete output even if semantic inputs match.
    exposed: bool,
    /// Hidden/minimized output retains pending damage without drawing background frames.
    visible: bool,
}
impl<Key: PartialEq> Demand<Key> {
    /// The first actual frame always needs presentation.
    pub(crate) const fn new() -> Self {Self {last:None,exposed:true,visible:true}}
    /// Preserve an expose/resize request until an actual successful presentation.
    pub(crate) const fn invalidate(&mut self) {self.exposed=true;}
    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::UpdateMixFromMap
     * and ui/aui_common/aui_ui.cpp::Draw retain dirty work separately from input
     * service. Modern SDL cannot rely on its window backbuffer after Present;
     * this gate skips the WHOLE draw/present only while actual visual inputs are
     * unchanged and no native exposure requires repaint. It does not reduce
     * source geometry/animation or gate audio/network/input servicing.
     */
    /// Native lifecycle events affect only their actual owner window.
    pub(crate) const fn event(&mut self,event:&Event,window:u32) {
        match *event {
            Event::Window {window_id,win_event,..} if window_id==window=>match win_event {
                WindowEvent::Hidden|WindowEvent::Minimized=>self.visible=false,
                WindowEvent::Shown|WindowEvent::Restored|WindowEvent::Maximized=>{self.visible=true;self.invalidate();},
                WindowEvent::Exposed|WindowEvent::Resized(..)|WindowEvent::SizeChanged(..)|WindowEvent::DisplayChanged(_)|WindowEvent::FocusGained=>self.invalidate(),
                _=>{}
            },
            Event::RenderTargetsReset {..}|Event::RenderDeviceReset {..}=>self.invalidate(),
            _=>{}
        }
    }
    /// Independent services continue while native output is unavailable.
    pub(crate) const fn visible(&self)->bool {self.visible}
    /// Compare complete visual values; time advancing alone is not presentation demand.
    pub(crate) fn needs(&self,key:&Key) -> bool {self.visible && (self.exposed || self.last.as_ref()!=Some(key))}
    /// Last immutable successful input owner, available only for value-proven reuse.
    pub(crate) const fn last(&self)->Option<&Key> {self.last.as_ref()}
    /// Adopt equivalent current proof ownership without acknowledging a draw/exposure.
    /// Exact visual equality must already describe every painted dependency; this
    /// never admits a new value, initializes a frame or clears native invalidation.
    pub(crate) fn refresh_matching(&mut self,key:Key)->bool {
        if self.exposed||self.last.as_ref()!=Some(&key) {return false;}
        self.last=Some(key);true
    }
    /// Successful native paint and picking descriptors publish atomically here.
    pub(crate) fn presented(&mut self,key:Key) {self.last=Some(key);self.exposed=false;}
}

/* Released ctp2_source/ctp2_code/sound/soundmanager.cpp::SoundManager::
 * Process/ProcessRedbook is serviced
 * independently of retained map/UI paint. Keep enabled playlist completion checks
 * within16ms, shorter than the portable2048-sample native mixer chunk, without
 * adding realtime callback locks/allocations or forcing any render. With music
 * absent/disabled, input/worker events still wake immediately and housekeeping
 * uses a50ms safety bound. These are service deadlines, NOT an FPS cap.
 */
/// Independent playlist/housekeeping budget, never presentation permission.
pub const fn service_ms(music:bool)->u32 {if music {16_u32}else{50_u32}}

/// Bounded wait for the earliest visual deadline or independent service check.
pub fn wait_ms(now:u64,deadline:Option<u64>,service_ms:u32)->u32 {
    deadline.map_or(service_ms,|deadline|u32::try_from(deadline.saturating_sub(now)).unwrap_or(u32::MAX).min(service_ms))
}

/// Interruptible shared service wait; charge completed work before sleeping.
pub fn wait(control:&mut impl LoopControl,events:&mut EventPump,started:u64,deadline:Option<u64>,fps_idle:Option<std::time::Duration>,visible:bool,music:bool)->Option<Event> {
    let now=control.now_ms();
    let idle=visible.then_some(fps_idle).flatten().map(|delay|now.saturating_add(u64::try_from(delay.as_nanos().div_ceil(1_000_000_u128)).unwrap_or(u64::MAX)));
    let budget=service_ms(music);
    let next=deadline.into_iter().chain(idle).chain(Some(started.saturating_add(u64::from(budget)))).min();
    let delay=wait_ms(now,next,budget);
    (delay>0_u32).then(||control.wait(events,delay)).flatten()
}

#[cfg(test)]
mod tests {
    use super::{Demand,wait_ms};
    /// Explicitly ignored ownership metadata is not another visual dependency.
    struct Owned {
        /// Exact visible value used by this inert generic-gate test.
        visual:u8,
        /// Nonvisual current immutable allocation, not a presentation counter.
        owner:alloc::sync::Arc<str>,
    }
    impl PartialEq for Owned {fn eq(&self,other:&Self)->bool {self.visual==other.visual}}
    impl Eq for Owned {}
    /// Equivalent new input owners may refresh proof without granting/clearing presentation.
    #[test]
    fn equivalent_input_refresh_never_admits_unpainted_values_or_clears_exposure() {
        let mut demand=Demand::new();let first=alloc::sync::Arc::<str>::from("first");let second=alloc::sync::Arc::<str>::from("second");
        assert!(!demand.refresh_matching(Owned {visual:7_u8,owner:alloc::sync::Arc::clone(&first)}),"nothing is reusable before an actual successful presentation");
        demand.presented(Owned {visual:7_u8,owner:first});
        assert!(demand.refresh_matching(Owned {visual:7_u8,owner:alloc::sync::Arc::clone(&second)}),"new input owner represents exactly the already presented pixels");
        assert!(alloc::sync::Arc::ptr_eq(&demand.last().expect("successful frame").owner,&second),"proof adopts current immutable metadata instead of repeatedly rescanning old ownership");
        assert!(!demand.refresh_matching(Owned {visual:8_u8,owner:alloc::sync::Arc::clone(&second)}),"unpainted different pixels cannot become a successful key");
        demand.invalidate();assert!(!demand.refresh_matching(Owned {visual:7_u8,owner:second}),"exposure must wait for actual output restoration");
        assert!(demand.needs(&Owned {visual:7_u8,owner:alloc::sync::Arc::from("probe")}),"metadata refresh never acknowledges native repaint work");
    }

    /// A thousand service ticks must not silently remain a thousand presentations.
    #[test]
    fn unchanged_service_ticks_present_once_and_never_publish_failed_frames() {
        let mut demand=Demand::new();let mut presentations=0_u16;
        for _tick in 0_u16..1000_u16 {
            if demand.needs(&7_u8) {presentations=presentations.saturating_add(1_u16);demand.presented(7_u8);}
        }
        assert_eq!(presentations,1_u16,"independent services do not redraw unchanged pixels");
        assert!(demand.needs(&8_u8),"changed visual input needs drawing");
        assert!(demand.needs(&8_u8),"without successful publication a failed frame must retry");
        demand.presented(8_u8);
        assert!(!demand.needs(&8_u8),"only complete presentation becomes reusable");
    }
    /// Window damage is an explicit exception to unchanged semantic pixels.
    #[test]
    fn native_exposure_is_retained_until_success_and_coalesces_duplicate_events() {
        let mut demand=Demand::new();demand.presented("source-frame");
        demand.invalidate();demand.invalidate();
        assert!(demand.needs(&"source-frame"),"exposure must restore native output");
        assert!(demand.needs(&"source-frame"),"an unpainted exposure cannot disappear");
        demand.presented("source-frame");
        assert!(!demand.needs(&"source-frame"),"duplicate exposure requests need only one successful repaint");
    }
    /// A deadline wakes inspection, never grants a blanket redraw or extra sleep.
    #[test]
    fn waits_charge_elapsed_work_and_keep_services_bounded_without_busy_polling() {
        for (now,deadline,expected) in [(0_u64,None,50_u32),(0_u64,Some(1000_u64),50_u32),(100_u64,Some(125_u64),25_u32),(125_u64,Some(125_u64),0_u32),(126_u64,Some(125_u64),0_u32),(u64::MAX,Some(u64::MAX),0_u32)] {
            assert_eq!(wait_ms(now,deadline,50_u32),expected,"exact service/animation wait at{now}");
        }
        let mut demand=Demand::new();demand.presented(3_u8);
        assert!(!demand.needs(&3_u8),"a wake without changed sampled pixels must not redraw");
    }
}
