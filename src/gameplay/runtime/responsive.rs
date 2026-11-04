//! Native resize reflow shared by drawing, source descriptors and pointer input.
use super::{Camera, MovementInputState};
use crate::gameplay::{display, model::GameState, ui_model::InGameUiModel, GameplayError};
use sdl2::{render::Canvas, video::Window};

/* Released ControlPanelWindow::AdjustToScreen, radarwindow_Initialize and
 * ctp2_MenuBar::InitCommon/AddChild read current screen dimensions; installed
 * controlpanel.ldl keeps native control art/fonts. ctp2_Window::DoneInstantiatingThis
 * centers manager windows, MessageBoxDialog.cpp centers cached messagebox.ldl
 * questions. User-authorized gameplay resize reflows those anchors while
 * preserving exact selected IDs, text and captured authorizations. Cancel only
 * coordinate captures/stale actor hits; never rebase an approved command or
 * mutate map facts. UI-only scaling retains the exact native pointer/hotspot
 * (not a stale UI coordinate); physical window resizing still clears it.
 * The menu's independent viewport/resources are untouched.
 */
/// Reflows native UI geometry before translating another window event.
pub(super) fn update(scope: &mut display::Scope, canvas: &Canvas<Window>, state: &GameState, ui: &mut InGameUiModel, camera: &mut Camera, movement: &mut MovementInputState) -> Result<(),GameplayError> {
    let extent=super::viewport::logical_size(canvas)?;
    reflow(scope,extent,state,ui,camera,movement);
    Ok(())
}
/// Pure in-memory resize seam, independent of SDL/window creation.
pub(super) fn reflow(scope: &mut display::Scope, extent:(u32,u32), state:&GameState, ui:&mut InGameUiModel, camera:&mut Camera, movement:&mut MovementInputState) {
    if display::map_size()==extent && display::scale()==ui.management.ui_scale { return; }
    let old=display::signed();let old_map=display::map_signed();
    let pointer=if display::map_size()==extent {ui.pointer.map(|(x,y)|display::map_point(x,y))}else{None};
    scope.resize(extent);scope.set_ui_scale(ui.management.ui_scale);let next=display::signed();let next_map=display::map_signed();
    let (dx,dy)=(next.0.div_euclid(2_i32).saturating_sub(old.0.div_euclid(2_i32)),next.1.div_euclid(2_i32).saturating_sub(old.1.div_euclid(2_i32)));
    if old_map!=next_map {
        camera.pan_pixels(old_map.0.div_euclid(2_i32).saturating_sub(next_map.0.div_euclid(2_i32)),old_map.1.div_euclid(2_i32).saturating_sub(next_map.1.div_euclid(2_i32)));camera.constrain(state);
    }
    if let Some(dialog)=ui.operation.as_mut() {
        for widget in &mut dialog.confirmation {widget.rect.x=widget.rect.x.saturating_add(dx);widget.rect.y=widget.rect.y.saturating_add(dy);}
    }
    ui.pointer=pointer.map(|(x,y)|display::ui_point(x,y)); ui.hovered_tile=None; ui.context=None; ui.open_menu=None; ui.manager_press=None;
    ui.management.scroll_drag=None; ui.management.value_drag=None; ui.management.search_dragging=false; ui.messages.drag=None;
    movement.cancel_drag(); movement.record_presented(state,Vec::new());
}
