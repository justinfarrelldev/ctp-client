//! UI-thread gameplay extent shared by native painting and semantic geometry.
use alloc::rc::Rc;
use core::{cell::Cell, marker::PhantomData};
use crate::gameplay::ui_model::MenuRect;

std::thread_local! {
    /// Default keeps isolated native/reference fixtures at their original size.
    static EXTENT: Cell<(u32,u32)> = const { Cell::new((800_u32,600_u32)) };
}
/* Released ui/interface/controlpanelwindow.cpp::AdjustToScreen anchors the
 * unchanged control panel to g_ScreenWidth-Width/g_ScreenHeight-Height;
 * radarwindow.cpp::radarwindow_Initialize anchors RadarWindow bottom-left.
 * ui/aui_ctp2/ctp2_menubar.cpp::{InitCommon,AddChild} spans the screen and packs
 * menus left/resources right. controlpanel.ldl retains all native art/control
 * sizes. User-authorized responsive gameplay restores those anchors instead
 * of scaling an entire 800x600 image. This scoped UI-thread context replaces
 * original mutable screen globals without affecting the main-menu viewport or
 * worker/model authority. Input and cached source descriptors read the SAME
 * extent as painting; nested fixtures restore it and cannot cross threads.
 */
/// Current logical gameplay size (window points, before any high-DPI upload).
pub(in crate::gameplay) fn size() -> (u32,u32) { EXTENT.with(Cell::get) }
/// Saturating signed geometry boundary for SDL/LDL screen coordinates.
pub(in crate::gameplay) fn signed() -> (i32,i32) { let (width,height)=size(); (i32::try_from(width).unwrap_or(i32::MAX),i32::try_from(height).unwrap_or(i32::MAX)) }
/// Scoped presentation extent; never part of a server projection or menu state.
#[must_use]
pub(in crate::gameplay) struct Scope {
    /// Prior UI context restored on every exit, including error unwinding.
    previous: (u32,u32),
    /// This owner's last explicitly selected extent, including native resizes.
    current: (u32,u32),
    /// A TLS owner must never be sent to another thread for destruction.
    thread: PhantomData<Rc<()>>,
}
impl Scope {
    /// Begins a native gameplay or isolated fixture extent, preserving its caller.
    pub(in crate::gameplay) fn new(extent: (u32,u32)) -> Self {
        let previous=EXTENT.with(|current|current.replace(extent));
        Self {previous,current:extent,thread:PhantomData}
    }
    /// Updates one gameplay lifetime after a native window/display-mode change.
    pub(in crate::gameplay) fn resize(&mut self, extent:(u32,u32)) { self.current=extent; EXTENT.with(|current|current.set(self.current)); }
}
impl Drop for Scope { fn drop(&mut self) { EXTENT.with(|current|current.set(self.previous)); } }
/// Translate existing reference coordinates with the bottom-right control panel.
pub(in crate::gameplay) fn anchored(mut rect: MenuRect) -> MenuRect {
    let (width,height)=signed(); rect.x=rect.x.saturating_add(width.saturating_sub(800_i32)); rect.y=rect.y.saturating_add(height.saturating_sub(600_i32)); rect
}
/// Center a native-sized source popup relative to its reference-frame position.
pub(in crate::gameplay) fn centered(mut rect: MenuRect) -> MenuRect {
    let (width,height)=signed(); rect.x=rect.x.saturating_add(width.saturating_sub(800_i32).div_euclid(2_i32)); rect.y=rect.y.saturating_add(height.saturating_sub(600_i32).div_euclid(2_i32)); rect
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gameplay_extent_reanchors_native_controls_and_restores_outer_context() {
        let initial=size();
        {
            let mut scope=Scope::new((1920_u32,1080_u32));
            assert_eq!(signed(),(1920_i32,1080_i32),"native logical gameplay dimensions");
            assert_eq!(crate::gameplay::ui_model::messages::MessageLog::list().x,1517_i32,"semantic message rows move with panel");
            scope.resize((1280_u32,1024_u32));
            assert_eq!(signed(),(1280_i32,1024_i32),"resize shares paint and input extent");
        }
        assert_eq!(size(),initial,"no menu/other fixture geometry leaks");
    }
}
