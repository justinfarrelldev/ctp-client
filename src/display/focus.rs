//! Acknowledge only explicit current-window focus offers; never poll/steal focus.
use sdl2::{
    event::{Event, WindowEvent},
    video::Window,
};

/* Released ctp2_source/ctp2_code/ui/aui_common/aui_ui.cpp::
 * aui_UI::{HandleWindowsMessage,AltTabIn,AltTabOut} responds to WM_ACTIVATE
 * rather than repeatedly stealing foreground ownership. This SDL adapter does
 * not change graphicsscreen.cpp's resolution lifecycle or installed
 * english/uidata/layouts/{graphics.ldl::GraphicsWindow,messagebox.ldl::
 * MessageBoxDialog} controls, geometry, style or modal ownership.
 *
 * SDL2 release-2.26.5 src/video/x11/SDL_x11events.c forwards WM_TAKE_FOCUS as
 * SDL_WINDOWEVENT_TAKE_FOCUS without acknowledging it. SDL_video.h's event
 * contract explicitly asks the client to SetWindowInputFocus on itself (or a
 * child). Both loops previously ignored it, including when a modal was open.
 * SDL_SetWindowInputFocus is NOT a general focus-loss/hover workaround: it can
 * focus obscured windows. Invoke once ONLY for our window's explicit WM offer;
 * never raise, restore, resize, change fullscreen, fake FocusGained or retry.
 * Real FocusGained still owns camera/input reactivation. A compositor can reject
 * or override the request; log rejection and leave its ownership authoritative.
 */
/// Services the native protocol before menu/game modal consumers see the event.
pub fn handle(window: &Window, event: &Event) {
    if let Err(error) = accept_offer(window.id(), event, || {
        // SAFETY: the live borrowed SDL Window owns this pointer for the entire
        // call on its video-owner thread. SDL changes input focus only; it does
        // not destroy/move the window. rust-sdl2 0.37 has no safe wrapper for this
        // protocol operation; no foreign toolkit pointer or cross-thread use.
        let result = unsafe { sdl2::sys::SDL_SetWindowInputFocus(window.raw()) };
        if result == 0_i32 {
            Ok(())
        } else {
            Err(sdl2::get_error())
        }
    }) {
        log::warn!("Could not accept window-manager focus offer: {error}");
    }
}

/// Injectable desktop boundary: unrelated events never invoke a native operation.
fn accept_offer(
    id: u32,
    event: &Event,
    request: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    if matches!(*event, Event::Window {window_id, win_event:WindowEvent::TakeFocus, ..} if window_id == id)
    {
        request().map(|()| true)
    } else {
        Ok(false)
    }
}

/* SDL2 release-2.26.5 src/video/SDL_video.c::{ShouldMinimizeOnFocusLoss,
 * SDL_OnWindowFocusLost} defaults AUTO to minimize exclusive fullscreen when
 * display-mode switching is enabled, despite SDL_hints.h's shortened description.
 * Actual GTK -> menu-owned SDL -> gameplay X11 diagnostic loses native host
 * visibility on switch-away: offscreen iconic rectangle and no hit/keyboard on
 * return, although SDL may report FocusGained. Explicit false keeps the same
 * native window accessible; it does not raise/focus or fabricate input events.
 * Released ctp2_source/ctp2_code/ui/aui_common/aui_ui.cpp::aui_UI::{AltTabIn,AltTabOut} is behavioral reference, not the
 * implementation of this modern SDL/X11 policy. graphics.ldl::GraphicsWindow
 * controls, requested True/Desktop/Windowed mode, resolution and scaling stay.
 * Other video drivers retain native defaults. DEFAULT priority preserves every
 * explicit SDL environment/normal/override hint, including opted-in minimization.
 */
/// Configure the native X11 focus-loss default before entering fullscreen.
#[cfg(not(test))]
pub fn configure(driver: &str) {
    if minimization_default(
        driver,
        sdl2::hint::set_video_minimize_on_focus_loss_with_priority,
    ) {
        log::debug!("X11 fullscreen focus-loss minimization default disabled");
    }
}
/// Tests must never mutate SDL's process-global hint table or real desktop.
#[cfg(test)]
pub const fn configure(_driver: &str) {}

/// Injectable priority-sensitive boundary; rejection never escalates or retries.
fn minimization_default(driver: &str, set: impl FnOnce(bool, &sdl2::hint::Hint) -> bool) -> bool {
    driver == "x11" && set(false, &sdl2::hint::Hint::Default)
}
/// Fileless driver/priority/rejection checks for focus-loss window lifetime.
#[cfg(test)]
mod minimization_tests;

#[cfg(test)]
mod tests {
    use sdl2::event::{Event, WindowEvent};

    /// Explicit offers alone authorize exactly one input-focus request. Loss,
    /// gain, mouse entry/expose and foreign-window offers must never raise/focus.
    #[test]
    fn only_current_window_take_focus_is_acknowledged_once() {
        let mut requests = 0_u32;
        for (window_id, kind, expected) in [
            (17_u32, WindowEvent::FocusLost, false),
            (17_u32, WindowEvent::FocusGained, false),
            (17_u32, WindowEvent::Enter, false),
            (17_u32, WindowEvent::Shown, false),
            (17_u32, WindowEvent::Restored, false),
            (17_u32, WindowEvent::Exposed, false),
            (18_u32, WindowEvent::TakeFocus, false),
            (17_u32, WindowEvent::TakeFocus, true),
        ] {
            let event = Event::Window {
                timestamp: 0_u32,
                window_id,
                win_event: kind,
            };
            let accepted = super::accept_offer(17_u32, &event, || {
                requests = requests.saturating_add(1_u32);
                Ok(())
            })
            .expect("supported explicit offer");
            assert_eq!(
                accepted, expected,
                "only WM offer to owned window: {kind:?}"
            );
        }
        assert!(
            !super::accept_offer(17_u32, &Event::Quit { timestamp: 0_u32 }, || {
                requests = requests.saturating_add(1_u32);
                Ok(())
            })
            .expect("quit is not activation"),
            "ordinary events remain untouched"
        );
        assert_eq!(
            requests, 1_u32,
            "never focus on loss, hover, unrelated offer or each frame"
        );
    }

    /// A rejected native request stays a rejection, with no mode changes, raise,
    /// retry or assumed `FocusGained` that could restart held camera input.
    #[test]
    fn failed_focus_offer_is_reported_without_retry_or_fabricated_success() {
        let mut attempts = 0_u32;
        let event = Event::Window {
            timestamp: 0_u32,
            window_id: 17_u32,
            win_event: WindowEvent::TakeFocus,
        };
        let result = super::accept_offer(17_u32, &event, || {
            attempts = attempts.saturating_add(1_u32);
            Err("platform refused".to_owned())
        });
        assert_eq!(
            result,
            Err("platform refused".to_owned()),
            "platform result remains explicit"
        );
        assert_eq!(attempts, 1_u32, "no unsolicited retry/focus theft");
    }
}
