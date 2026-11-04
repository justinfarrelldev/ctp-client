//! Separate UI-layout and landscape extents; scaling never changes map geometry.
use alloc::rc::Rc;
use core::{cell::Cell,marker::PhantomData};
use crate::{config::ctp2_options::ui_scale::UiScale,gameplay::ui_model::MenuRect};
/// Exact most-recent pointer pair avoids quantizing map clicks at large UI scales.
type PointerPair=Option<((i32,i32),(i32,i32))>;
std::thread_local! {
    /// Current UI-space extent, independent of the landscape target.
    static EXTENT: Cell<(u32,u32)> = const {Cell::new((800_u32,600_u32))};
    /// Landscape extent in original window logical pixels.
    static MAP: Cell<(u32,u32)> = const {Cell::new((800_u32,600_u32))};
    /// Presentation-only HUD multiplier.
    static SCALE: Cell<UiScale> = Cell::new(UiScale::default());
    /// Last original physical/logical-window mouse point and its UI counterpart.
    static POINTER: Cell<PointerPair> = const {Cell::new(None)};
}
/* Released ControlPanelWindow::AdjustToScreen/radarwindow_Initialize and
 * ctp2_MenuBar::InitCommon/AddChild use native controlpanel.ldl anchors.
 * User-requested UI scale is NEW: divide only the overlay's available extent,
 * then scale that overlay in SDL. MAP remains unchanged for TiledMap-equivalent
 * rendering, sprites, camera, map captions and radar view bounds. No simulation,
 * main-menu layout or global terrain zoom is affected. Scoped TLS is UI-thread
 * owned and restores the caller on exit; no worker or server uses these values.
 */
/// Current virtual extent used by UI descriptors and native hit rectangles.
pub(in crate::gameplay) fn size()->(u32,u32) {EXTENT.with(Cell::get)}
/// Unchanged landscape/framebuffer extent in window logical pixels.
pub(in crate::gameplay) fn map_size()->(u32,u32) {MAP.with(Cell::get)}
/// Active overlay multiplier.
pub(in crate::gameplay) fn scale()->UiScale {SCALE.with(Cell::get)}
/// Saturating signed SDL/LDL geometry boundary.
fn signed_pair(pair:(u32,u32))->(i32,i32) {(i32::try_from(pair.0).unwrap_or(i32::MAX),i32::try_from(pair.1).unwrap_or(i32::MAX))}
/// UI-space signed extent.
pub(in crate::gameplay) fn signed()->(i32,i32) {signed_pair(size())}
/// Landscape-space signed extent, deliberately independent of UI scale.
pub(in crate::gameplay) fn map_signed()->(i32,i32) {signed_pair(map_size())}
/// Computes overlay space without allocating a giant render texture at0.25x.
fn ui_extent(extent:(u32,u32),scale:UiScale)->(u32,u32) {
    let axis=|value:u32|u32::try_from(u64::from(value).saturating_mul(100_u64).div_ceil(u64::from(scale.percent()))).unwrap_or(u32::MAX);
    (axis(extent.0),axis(extent.1))
}
/// Whole-game presentation lifetime; never sent to another thread.
#[must_use]
pub(in crate::gameplay) struct Scope {
    /// Caller UI extent, map extent, scale and pointer mapping.
    previous:((u32,u32),(u32,u32),UiScale,PointerPair),
    /// This owner's current physical landscape extent.
    current:(u32,u32),
    /// This owner's selected HUD scale, retained independently of temporary overlays.
    selected:UiScale,
    /// TLS must be restored on the owning thread only.
    thread:PhantomData<Rc<()>>,
}
impl Scope {
    /// Begins a gameplay/fixture lifetime at native UI scale.
    pub(in crate::gameplay) fn new(extent:(u32,u32))->Self {
        let previous=(size(),map_size(),scale(),POINTER.with(Cell::get));
        MAP.with(|value|value.set(extent));EXTENT.with(|value|value.set(extent));SCALE.with(|value|value.set(UiScale::default()));POINTER.with(|value|value.set(None));
        Self {previous,current:extent,selected:UiScale::default(),thread:PhantomData}
    }
    /// Resizes the landscape without changing its zoom or the selected UI multiplier.
    pub(in crate::gameplay) fn resize(&mut self,extent:(u32,u32)) {
        if self.current==extent{return;}
        self.current=extent;MAP.with(|value|value.set(self.current));SCALE.with(|value|value.set(self.selected));EXTENT.with(|value|value.set(ui_extent(self.current,self.selected)));POINTER.with(|value|value.set(None));
    }
    /// Applies only overlay scale; does not resize the landscape/framebuffer.
    pub(in crate::gameplay) fn set_ui_scale(&mut self,selected:UiScale) {
        if self.selected==selected{return;}
        self.selected=selected;SCALE.with(|value|value.set(self.selected));EXTENT.with(|value|value.set(ui_extent(self.current,self.selected)));POINTER.with(|value|value.set(None));
    }
}
impl Drop for Scope {fn drop(&mut self) {EXTENT.with(|value|value.set(self.previous.0));MAP.with(|value|value.set(self.previous.1));SCALE.with(|value|value.set(self.previous.2));POINTER.with(|value|value.set(self.previous.3));}}
/// Temporary matching scale for standalone UI painting or semantic input.
#[must_use]
pub(in crate::gameplay) struct UiScope {
    /// Prior overlay-only context; map geometry is never replaced.
    previous:((u32,u32),UiScale),
    /// Guard is UI-thread-only.
    thread:PhantomData<Rc<()>>,
}
impl UiScope {
    /// Selects the model's current overlay preference, including isolated fixtures.
    pub(in crate::gameplay) fn new(selected:UiScale)->Self {
        let previous=(size(),scale());SCALE.with(|value|value.set(selected));EXTENT.with(|value|value.set(ui_extent(map_size(),selected)));Self {previous,thread:PhantomData}
    }
}
impl Drop for UiScope {fn drop(&mut self) {EXTENT.with(|value|value.set(self.previous.0));SCALE.with(|value|value.set(self.previous.1));}}
/// Round once at the UI/window coordinate boundary using exact integer percent.
fn coordinate(value:i32,numerator:u16,denominator:u16)->i32 {
    let scaled=i128::from(value).saturating_mul(i128::from(numerator));
    i32::try_from(scaled.saturating_add(i128::from(denominator).div_euclid(2_i128)).div_euclid(i128::from(denominator))).unwrap_or(if value<0_i32{i32::MIN}else{i32::MAX})
}
/// Converts and remembers a native pointer without losing its exact map position.
pub(in crate::gameplay) fn ui_point(x:i32,y:i32)->(i32,i32) {
    let point=(coordinate(x,100_u16,scale().percent()),coordinate(y,100_u16,scale().percent()));POINTER.with(|value|value.set(Some((point,(x,y)))));point
}
/// Exact original pointer when available; scaled conversion for semantic coordinates.
pub(in crate::gameplay) fn map_point(x:i32,y:i32)->(i32,i32) {
    POINTER.with(Cell::get).filter(|pair|pair.0==(x,y)).map_or_else(||pixel_point(x,y),|pair|pair.1)
}
/// Scale a UI-space distance without treating it as the cached pointer position.
pub(in crate::gameplay) fn pixel_point(x:i32,y:i32)->(i32,i32) {(coordinate(x,scale().percent(),100_u16),coordinate(y,scale().percent(),100_u16))}
/// Bottom-right translation of unchanged native reference coordinates.
pub(in crate::gameplay) fn anchored(mut rect:MenuRect)->MenuRect {let (width,height)=signed();rect.x=rect.x.saturating_add(width.saturating_sub(800_i32));rect.y=rect.y.saturating_add(height.saturating_sub(600_i32));rect}
/// Centers a native-sized popup in the virtual overlay extent.
pub(in crate::gameplay) fn centered(mut rect:MenuRect)->MenuRect {let (width,height)=signed();rect.x=rect.x.saturating_add(width.saturating_sub(800_i32).div_euclid(2_i32));rect.y=rect.y.saturating_add(height.saturating_sub(600_i32).div_euclid(2_i32));rect}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gameplay_extent_reanchors_native_controls_and_restores_outer_context() {
        let initial=size(); {let mut scope=Scope::new((1920_u32,1080_u32));assert_eq!(signed(),(1920_i32,1080_i32),"native dimensions");assert_eq!(crate::gameplay::ui_model::messages::MessageLog::list().x,1517_i32,"semantic rows follow HUD");scope.resize((1280_u32,1024_u32));assert_eq!(signed(),(1280_i32,1024_i32),"resize shared by input and drawing");} assert_eq!(size(),initial,"caller/menu restored");
    }
    #[test]
    fn ui_scale_changes_only_overlay_extent_and_preserves_exact_map_pointer() {
        let mut scope=Scope::new((1920_u32,1080_u32));
        for percent in [25_u16,100_u16,175_u16,400_u16] {
            scope.set_ui_scale(UiScale::from_percent(percent).expect("range"));
            assert_eq!(map_size(),(1920_u32,1080_u32),"terrain framebuffer never shrinks/grows with HUD");
            let point=ui_point(957_i32,513_i32);assert_eq!(map_point(point.0,point.1),(957_i32,513_i32),"large HUD must not quantize a map pick");
        }
    }
}
