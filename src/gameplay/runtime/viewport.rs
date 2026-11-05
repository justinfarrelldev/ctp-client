//! One full-window transform for native-sized gameplay and window mouse input.
//!
//! SDL's floating logical-event filter can truncate exact positions (450 became
//! 449 at 1.2x). Keep SDL in physical coordinates and round once, explicitly.

use crate::gameplay::{GameplayError, runtime_error};
use sdl2::{event::Event, rect::Rect, render::Canvas, video::Window};

/// Honors the same saved resolution as the shell; malformed zero extents use retail minimum.
pub(super) const fn requested_window_size(config:&crate::gameplay::SinglePlayerLaunchConfig)->(u32,u32) {
    /* Released ui/interface/graphicsresscreen.cpp::graphicsresscreen_acceptPress
     * saves ScreenResScreen's selected screen dimensions. The client applies
     * them immediately: standalone gameplay must not silently start at 800x600
     * while the shared menu/game window honors the saved Graphics resolution.
     */
    let resolution=config.graphics.resolution;
    if resolution.width==0_u32 || resolution.height==0_u32 {(super::DEFAULT_WINDOW_WIDTH,super::DEFAULT_WINDOW_HEIGHT)} else {(resolution.width,resolution.height)}
}

/// Full-window gameplay transform; high DPI does not enlarge logical UI controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Viewport {
    /// Entire drawable output, with no gameplay pillar/letterboxing.
    destination: Rect,
    /// Logical window extent, expanded uniformly only below the native minimum.
    logical: (u32,u32),
    /// Window-coordinate dimensions, which may differ on high-DPI displays.
    window: (u32, u32),
    /// Renderer drawable-pixel dimensions.
    output: (u32, u32),
}

impl Viewport {
    /// Native window-point layout; small windows use a uniform minimum-size fallback.
    fn new(window: (u32, u32), output: (u32, u32)) -> Option<Self> {
        if window.0 == 0_u32 || window.1 == 0_u32 || output.0 == 0_u32 || output.1 == 0_u32 {
            return None;
        }
        /* Released ctp2_MenuBar::InitCommon/ControlPanelWindow::AdjustToScreen
         * use the actual screen extent, not a fitted 4:3 game image. This
         * user-authorized gameplay-only change preserves native LDL dimensions;
         * the menu's independent presentation fit is intentionally untouched.
         * Below800x600, expand the logical surface proportionally so controls
         * still fit, then map the WHOLE surface to the whole drawable output.
         */
        let logical = if window.0 >= 800_u32 && window.1 >= 600_u32 { window }
        else if 800_u64.saturating_mul(u64::from(window.1)) >= 600_u64.saturating_mul(u64::from(window.0)) {
            (800_u32,u32::try_from(u64::from(window.1).saturating_mul(800_u64).div_ceil(u64::from(window.0))).ok()?)
        } else {
            (u32::try_from(u64::from(window.0).saturating_mul(600_u64).div_ceil(u64::from(window.1))).ok()?,600_u32)
        };
        Some(Self {
            destination: Rect::new(0_i32,0_i32,output.0,output.1),
            logical,
            window,
            output,
        })
    }

    /// Round window points exactly once, including high DPI and viewport borders.
    fn point(self, x: i32, y: i32) -> Option<(i32, i32)> {
        let axis =
            |position: i32, window: u32, output: u32, offset: i32, extent: u32, native: i128| {
                let local = i128::from(position)
                    .saturating_mul(i128::from(output))
                    .saturating_sub(i128::from(offset).saturating_mul(i128::from(window)));
                let denominator = i128::from(window).saturating_mul(i128::from(extent));
                if local < 0_i128 || local >= denominator {
                    return None;
                }
                i32::try_from(
                    local
                        .saturating_mul(native)
                        .saturating_add(denominator.div_euclid(2_i128))
                        .checked_div(denominator)?
                        .min(native.saturating_sub(1_i128)),
                )
                .ok()
            };
        Some((
            axis(
                x,
                self.window.0,
                self.output.0,
                self.destination.x(),
                self.destination.width(),
                i128::from(self.logical.0),
            )?,
            axis(
                y,
                self.window.1,
                self.output.1,
                self.destination.y(),
                self.destination.height(),
                i128::from(self.logical.1),
            )?,
        ))
    }
}

/// Uses the actual renderer drawable size rather than assuming window pixels.
fn current(canvas: &Canvas<Window>) -> Result<Viewport, GameplayError> {
    Viewport::new(
        canvas.window().size(),
        canvas.output_size().map_err(runtime_error)?,
    )
    .ok_or_else(|| runtime_error("gameplay viewport has no drawable area".to_owned()))
}

/// Logical extent shared by the SDL target, source controls and accessible input.
pub(super) fn logical_size(canvas: &Canvas<Window>) -> Result<(u32,u32),GameplayError> { Ok(current(canvas)?.logical) }

/// Destination shared with mouse translation; no screenshot-crop compensation.
pub(super) fn destination(canvas: &Canvas<Window>) -> Result<Rect, GameplayError> {
    Ok(current(canvas)?.destination)
}

/// Translate pointer events exactly once; border clicks do not target the map.
pub(super) fn map_event(
    canvas: &Canvas<Window>,
    event: &Event,
) -> Result<Option<Event>, GameplayError> {
    let point = |x, y| current(canvas).map(|viewport| viewport.point(x, y));
    Ok(match event.clone() {
        Event::MouseMotion {
            timestamp,
            window_id,
            which,
            mousestate,
            x,
            y,
            xrel,
            yrel,
        } => point(x, y)?.map(|(x, y)| Event::MouseMotion {
            timestamp,
            window_id,
            which,
            mousestate,
            x,
            y,
            xrel,
            yrel,
        }),
        Event::MouseButtonDown {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        } => point(x, y)?.map(|(x, y)| Event::MouseButtonDown {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        }),
        Event::MouseButtonUp {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        } => point(x, y)?.map(|(x, y)| Event::MouseButtonUp {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        }),
        other => Some(other),
    })
}

#[cfg(test)]
mod tests {
    use super::Viewport;
    #[test]
    fn gameplay_widescreen_fills_output_and_keeps_native_window_points_without_side_bars() {
        let view = Viewport::new((1920_u32,1080_u32),(1920_u32,1080_u32)).expect("wide game");
        assert_eq!(view.destination,sdl2::rect::Rect::new(0_i32,0_i32,1920_u32,1080_u32),"gameplay occupies entire window, unlike unchanged menu fit");
        assert_eq!(view.point(1919_i32,1079_i32),Some((1919_i32,1079_i32)),"bottom-right UI and accessible geometry share real window coordinates");
    }
    #[test]
    fn logical_pointer_fit_is_exact_for_full_window_native_and_high_dpi_outputs() {
        for (window, output, point, expected) in [
            (
                (1280_u32, 720_u32),
                (1280_u32, 720_u32),
                (700_i32, 420_i32),
                (700_i32, 420_i32),
            ),
            (
                (800_u32, 600_u32),
                (1600_u32, 1200_u32),
                (450_i32, 350_i32),
                (450_i32, 350_i32),
            ),
            (
                (640_u32, 480_u32),
                (640_u32, 480_u32),
                (320_i32, 240_i32),
                (400_i32, 300_i32),
            ),
            (
                (800_u32, 1000_u32),
                (800_u32, 1000_u32),
                (400_i32, 500_i32),
                (400_i32, 500_i32),
            ),
        ] {
            let view = Viewport::new(window, output).expect("valid viewport");
            assert_eq!(
                view.point(point.0, point.1),
                Some(expected),
                "one transform for output {output:?}"
            );
        }
        let view = Viewport::new((1280_u32, 720_u32), (1280_u32, 720_u32)).expect("widescreen");
        assert_eq!(
            view.point(0_i32, 300_i32),
            Some((0_i32,300_i32)),
            "left window edge is no longer an invented border"
        );
        assert_eq!(
            view.point(1280_i32, 300_i32),
            None,
            "outside actual window cannot activate UI"
        );
        assert!(
            Viewport::new((0_u32, 0_u32), (1280_u32, 720_u32)).is_none(),
            "minimized viewport is not divided by zero"
        );
    }
}
