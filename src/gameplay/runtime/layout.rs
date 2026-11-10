//! Shared original-game geometry for drawing and accessible hit testing.
//!
//! UI art remains at native LDL size; source anchors follow the gameplay extent.

use sdl2::rect::Rect;

use crate::gameplay::display;
use crate::gameplay::ui_model::{
    CONTROL_PANEL_HEIGHT, CONTROL_PANEL_WIDTH, END_TURN_BUTTON_HEIGHT, END_TURN_BUTTON_WIDTH,
    END_TURN_BUTTON_X, END_TURN_BUTTON_Y, InGameAction, InGameUiModel, MENU_BAR_HEIGHT, MenuRect,
};

/// Radar width in the original low-resolution layout.
pub(super) const RADAR_WIDTH: u32 = 198;
/* Released radarwindow.cpp::radarwindow_Initialize and installed
 * controlpanel.ldl::RadarWindow.TopBorder(height36)/BottomBorder(uprb33,12)
 * enclose the174px RadarMap. Seven source switches occupy ONE row. The previous
 * fabricated second Trade/Terrain row added18px above the unchanged plot.
 * Restore source198x222 outer geometry; keep174x174 map and current UI scale.
 */
/// Source single toolbar, square map and bottom frame:36+174+12.
pub(super) const RADAR_HEIGHT: u32 = 222;
/// Installed source `TopBorder` height, with one seven-switch row.
pub(super) const RADAR_TOOLBAR_HEIGHT: u32 = 36;

/// Original `ControlPanelWindow::AdjustToScreen` bottom-right anchoring.
pub(super) fn panel_origin() -> (i32, i32) {
    (
        display::signed().0.saturating_sub(i32::try_from(CONTROL_PANEL_WIDTH).unwrap_or(601_i32)),
        display::signed().1.saturating_sub(i32::try_from(CONTROL_PANEL_HEIGHT).unwrap_or(184_i32)),
    )
}

/// Translates one panel-relative art/control rectangle into frame coordinates.
pub(super) fn panel_rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    let origin = panel_origin();
    Rect::new(
        origin.0.saturating_add(x),
        origin.1.saturating_add(y),
        width,
        height,
    )
}

/// Screen-space end-turn control, shared with event dispatch.
pub(super) fn end_turn_button_rect() -> MenuRect {
    let rect = panel_rect(
        END_TURN_BUTTON_X,
        END_TURN_BUTTON_Y,
        END_TURN_BUTTON_WIDTH,
        END_TURN_BUTTON_HEIGHT,
    );
    MenuRect {
        x: rect.x(),
        y: rect.y(),
        width: rect.width(),
        height: rect.height(),
    }
}

/// Bottom-left radar, not a full-height right-side debug panel.
pub(super) fn radar_rect() -> Rect {
    Rect::new(
        0_i32,
        display::signed().1.saturating_sub(i32::try_from(RADAR_HEIGHT).unwrap_or(222_i32)),
        RADAR_WIDTH,
        RADAR_HEIGHT,
    )
}

/// Source map interior below the single toolbar, excluding all frame artwork.
pub(super) fn radar_map_rect() -> Rect {
    /* ui/interface/radarwindow.cpp::radarwindow_Initialize resizes RadarMap
     * between Left/Right/Top/BottomBorder; controlpanel.ldl::RadarWindow uses
     * uprb* art. Restore source36px TopBorder/one row and keep the existing
     *12px borders/174px square/global UI scale. At800x600 plot stays(12,414).
     */
    Rect::new(
        12_i32,
        radar_rect().y().saturating_add(i32::try_from(RADAR_TOOLBAR_HEIGHT).unwrap_or(36_i32)),
        174_u32,
        174_u32,
    )
}

/// Returns whether a top-menu/dropdown click was consumed and any selected action.
pub(super) fn top_menu_click_action(
    x: i32,
    y: i32,
    ui: &mut InGameUiModel,
) -> (bool, Option<InGameAction>) {
    if let Some(category) = ui.menu_button_at(x, y) {
        super::sound_input::click(ui);
        ui.open_menu = (ui.open_menu != Some(category)).then_some(category);
        return (true, None);
    }
    let Some(category) = ui.open_menu else {
        return (false, None);
    };
    let action = ui
        .dropdown_item_at(category, x, y)
        .and_then(|item| item.enabled.then_some(item.action));
    ui.open_menu = None;
    (true, action)
}

/// Tests actual chrome regions; unused upper-right space remains interactive map.
pub(super) fn click_in_non_map_ui(state:&crate::gameplay::model::GameState,x: i32, y: i32) -> bool {
    /* Released ctp2_source/ctp2_code/ui/interface/radarwindow.cpp::{MinimizeCallback,
     * radarwindow_Display,radarwindow_Hide} moves/hides the actual window;
     * controlpanel.ldl::RadarWindow.TopBorder remains the only exposed36px
     * while minimized. Its old map rectangle must not shield the world from
     * selection, hover, zoom anchors, context menus or transport gestures.
     * Use the exact shared displayed window, not its default source position.
     */
    y < i32::try_from(MENU_BAR_HEIGHT).map_or(0_i32, |v| v)
        || panel_rect(0_i32, 0_i32, CONTROL_PANEL_WIDTH, CONTROL_PANEL_HEIGHT)
            .contains_point((x, y))
        || (state.filters.radar&&super::radar::options::window(state).contains_point((x,y)))
}
