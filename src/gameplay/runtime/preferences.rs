//! Presentation-only choices returned to the existing menu/window owner.
use crate::config::ctp2_options::{Ctp2DisplayMode, Ctp2GraphicsOptions, ui_scale::UiScale};

/* Released ctp2_source/ctp2_code/ui/interface/graphicsscreen.cpp::exitPress
 * and gameplay return keep profile/UI
 * choices distinct from game rules. This client's existing live display-mode,
 * UI-scale and new user-requested camera-ramp choices follow that ownership,
 * not retail's restart-only graphics behavior. Group only accepted presentation
 * values across the native handoff; never reload/replace the owner's setup,
 * audio or server identity and never introduce a mutable process-global camera.
 * Source-style controls/provenance live at management/display_options.rs.
 */
/// Successfully applied presentation preferences, not an authoritative projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPreferences {
    /// Existing native window mode, updated only after successful SDL application.
    pub display_mode: Ctp2DisplayMode,
    /// Existing gameplay-only HUD scale.
    pub ui_scale: UiScale,
    /// Explicit opt-in to the elapsed camera ramp.
    pub camera_acceleration: bool,
}
impl WindowPreferences {
    /// Copies a launch snapshot without configuration I/O or affecting its owner.
    #[must_use]
    pub const fn from_graphics(graphics: &Ctp2GraphicsOptions) -> Self {
        Self {
            display_mode: graphics.display_mode,
            ui_scale: graphics.ui_scale,
            camera_acceleration: graphics.camera_acceleration,
        }
    }
}
