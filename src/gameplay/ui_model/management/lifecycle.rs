//! Shared manager return cancels transient input without replacing local preferences.
use super::{ManagementUi, ManagerKind, saved};

/// Restores a parent while cancelling native capture, composition and deferred I/O.
pub(super) fn close(ui: &mut ManagementUi) {
        /* Released ui/interface/EditQueue.cpp::{CustomButton,SetMode} and
         * editqueue.ldl::CustomModeButtons.CancelButton restore old mode;
         * client ESC shares this non-executing local cancellation path.
         * musictrackscreen.cpp::musictrackscreen_acceptPress returns to Music;
         * musicscreen.cpp::musicscreen_acceptPress returns to its caller. Live
         * audio preferences are not rolled back by this presentation-only return.
         */
    if saved::custom::cancel(ui) { return; }
    if ui.view.as_ref().is_some_and(|view| view.kind == ManagerKind::DiplomacyReview) {
        ui.diplomatic_review = None;
    }
    ui.search_dragging = false;
    ui.scroll_drag = None;
    ui.value_drag = None;
    ui.clipboard_request = None;
    ui.editor.clear_composition();
    ui.view = ui.parents.pop();
    ui.focused = None;
}
