//! Shared same-window SDL presentation transitions; no rendering-scale changes.

/// Window-manager-authorized focus offers shared by menu and gameplay.
pub mod focus;

/// Exact-input render demand and bounded service/event wait policy.
pub mod demand;
/// Payload-free coalesced native wakeups for independent worker delivery.
pub mod wake;
/// Default-off presentation-rate badge and shared native preference handoff.
pub mod fps;

/// Session-local immutable decoded/uploaded asset memoization.
pub mod asset_memo;

/// Bounded exact-pixel text textures shared by menu and gameplay on one renderer.
pub mod text_cache;
/// Shared checked atlas geometry and exact clamp-edge replication, without native state.
pub mod regions;

use crate::config::ctp2_options::Ctp2DisplayMode;
use sdl2::video::{FullscreenType, Window, WindowPos};

/* Released ctp2_source/ctp2_code/ui/interface/graphicsscreen.cpp::
 * graphicsscreen_Initialize/selectResolution/exitPress and graphicsresscreen.cpp::
 * ScreenResListCallback/graphicsresscreen_acceptPress own the Graphics ->
 * Screen Size -> Graphics lifecycle; English graphics.ldl::GraphicsWindow/
 * ResolutionButton and ScreenResScreen specify the original resolution UI.
 * Retail saves a resolution for restart, not this three-way live selector.
 * Fullscreen/Borderless/Windowed, immediate same-window changes and maximization
 * are explicit user-requested extensions. SDL True is exclusive fullscreen;
 * Desktop is borderless desktop fullscreen. Neither changes our logical frame
 * or scaling policy. Windowed restores decorations/resizing, centers the restored
 * window, then asks the platform to maximize (platform support is best-effort).
 */
/// Injectable native operations, so regressions never alter the real desktop.
trait DisplayWindow {
    /// Reads the last native fullscreen flag for rollback.
    fn mode(&self) -> FullscreenType;
    /// Changes the native fullscreen state, reporting unsupported transitions.
    fn fullscreen(&mut self, mode: FullscreenType) -> Result<(), String>;
    /// Restores a previously maximized/minimized decorated window.
    fn restore(&mut self);
    /// Enables ordinary window decorations and user resizing.
    fn decorate(&mut self);
    /// Centers a restored window before the maximization request.
    fn center(&mut self);
    /// Requests platform-supported maximization.
    fn maximize(&mut self);
}

impl DisplayWindow for Window {
    fn mode(&self) -> FullscreenType { self.fullscreen_state() }
    fn fullscreen(&mut self, mode: FullscreenType) -> Result<(), String> { self.set_fullscreen(mode) }
    fn restore(&mut self) { Self::restore(self); }
    fn decorate(&mut self) { self.set_bordered(true); self.set_resizable(true); }
    fn center(&mut self) { self.set_position(WindowPos::Centered, WindowPos::Centered); }
    fn maximize(&mut self) { Self::maximize(self); }
}

/// Converts the preference to its distinct SDL presentation flag.
const fn native_mode(mode: Ctp2DisplayMode) -> FullscreenType {
    match mode {
        Ctp2DisplayMode::Fullscreen => FullscreenType::True,
        Ctp2DisplayMode::Borderless => FullscreenType::Desktop,
        Ctp2DisplayMode::Windowed => FullscreenType::Off,
    }
}

/// Performs a transition, restoring the prior native mode on failure.
fn transition(window: &mut impl DisplayWindow, mode: Ctp2DisplayMode) -> Result<(), String> {
    let previous = window.mode();
    let next = native_mode(mode);
    // Leave desktop/exclusive fullscreen explicitly before switching between them.
    if previous != FullscreenType::Off && next != FullscreenType::Off && previous != next {
        window.fullscreen(FullscreenType::Off)?;
    }
    if let Err(error) = window.fullscreen(next) {
        return match window.fullscreen(previous) {
            Ok(()) => Err(error),
            Err(rollback) => Err(format!("{error}; restoring previous display mode failed: {rollback}")),
        };
    }
    if mode == Ctp2DisplayMode::Windowed {
        window.restore();
        window.decorate();
        window.center();
        window.maximize();
    }
    Ok(())
}

/// Uses SDL driver priority (accelerated when available, software fallback otherwise).
pub fn canvas(window:Window)->Result<sdl2::render::Canvas<Window>,String> {
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_ui.cpp owns UI drawing
     * resources; this client uses SDL rather than that original DirectX path.
     * Renderer choice is a platform implementation detail, not an LDL/style or
     * scaling change. Zero requested flags let SDL_CreateRenderer try drivers
     * in priority order, including software on headless/unsupported machines.
     * Do not force SOFTWARE, ACCELERATED-only or vsync; retain existing pacing,
     * logical targets, art sampling and deterministic software test/snapshots.
     */
    after_context_release(release_gtk_context,|| {
        let canvas=window.into_canvas().build().map_err(|error|error.to_string())?;
        log::info!("SDL renderer selected: {}",canvas.info().name);
        Ok(canvas)
    })
}

/// Ends GTK's thread-local GL ownership before SDL probes/creates its own context.
fn release_gtk_context() {
    /* Released ctp2_source/ctp2_code/ctp/civapp.cpp::InitializeAppUI and
     * ui/interface/IntroMovieWin.cpp::DisplayIntroMovie -> IntroMovieWindow.cpp::
     * CloseIntroMovieAction::Execute hand off to the landing menu. Our GTK
     * installation picker/external movie -> SDL window is a modern adapter,
     * not a change to intromovie.ldl::IntroMovieWindow.MovieButton or menu art.
     * GTK can leave its GDK GL context current inside the Play callback. SDL2
     * X11_GL_InitExtensions temporarily binds a probe context and restores the
     * previously current native GLX context; handing it a foreign toolkit's
     * binding risks fatal X_GLXMakeCurrent BadAccess rather than a Rust Result.
     * Release through the owning toolkit BEFORE SDL backend construction; do
     * not restore that binding over SDL or change renderer priority/features.
     * GDK will make its own context current on its next draw after menu return.
     * GTK-rs requires the GTK owner thread: standalone/headless/non-owner paths
     * must not call its GL APIs. No foreign context is moved between threads.
     */
    if gtk4::is_initialized_main_thread() && gtk4::gdk::GLContext::current().is_some() {
        gtk4::gdk::GLContext::clear_current();
        log::info!("Released GTK OpenGL context before SDL renderer initialization");
    }
}

/// Ownership handoff seam shared by native construction and fileless regressions.
fn after_context_release<T>(release:impl FnOnce(),create:impl FnOnce()->Result<T,String>)->Result<T,String> {
    release();
    create()
}

/// Applies presentation without replacing the canvas, textures, audio or session.
pub fn apply(window: &mut Window, mode: Ctp2DisplayMode) -> Result<(), String> {
    focus::configure(window.subsystem().current_video_driver());
    transition(window, mode)
}

/// Saves only the successful live preference, never stale gameplay/settings data.
#[cfg(not(test))]
pub fn persist(mode: Ctp2DisplayMode) {
    match crate::config::AppConfig::load() {
        Ok(mut config) => {
            config.ctp2_options.graphics.display_mode = mode;
            if let Err(error) = config.save() { log::warn!("Could not save display mode: {error}"); }
        }
        Err(error) => log::warn!("Could not load display-mode settings: {error}"),
    }
}

/// Prevents profile writes from every gameplay/native unit test.
#[cfg(test)]
pub const fn persist(_mode: Ctp2DisplayMode) {}

/// Mocked native transitions and in-memory profile migration.
#[cfg(test)]
mod tests;
