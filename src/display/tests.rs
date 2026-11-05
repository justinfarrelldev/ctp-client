//! Fileless native-window contract, rollback and backward-compatible profiles.
use super::{Ctp2DisplayMode, DisplayWindow, FullscreenType, transition};
use crate::config::ctp2_options::{Ctp2GraphicsOptions, Ctp2Options};

/// Native calls are recorded in memory, never sent to a desktop/window manager.
struct FakeWindow {
    /// Current simulated SDL flag.
    mode: FullscreenType,
    /// Exact operation trace.
    calls: Vec<String>,
    /// Modes rejected by the simulated platform.
    reject: Vec<FullscreenType>,
}
impl DisplayWindow for FakeWindow {
    fn mode(&self) -> FullscreenType { self.mode }
    fn fullscreen(&mut self, mode: FullscreenType) -> Result<(), String> {
        self.calls.push(format!("{mode:?}"));
        if self.reject.contains(&mode) { return Err("unsupported display mode".to_owned()); }
        self.mode = mode; Ok(())
    }
    fn restore(&mut self) { self.calls.push("restore".to_owned()); }
    fn decorate(&mut self) { self.calls.push("decorate".to_owned()); }
    fn center(&mut self) { self.calls.push("center".to_owned()); }
    fn maximize(&mut self) { self.calls.push("maximize".to_owned()); }
}

#[test]
fn display_mode_native_transitions_are_distinct_and_windowed_is_maximized() {
    let mut window = FakeWindow { mode: FullscreenType::Off, calls: Vec::new(), reject: Vec::new() };
    for (mode, expected, calls) in [
        (Ctp2DisplayMode::Windowed, FullscreenType::Off, vec!["Off", "restore", "decorate", "center", "maximize"]),
        (Ctp2DisplayMode::Fullscreen, FullscreenType::True, vec!["True"]),
        (Ctp2DisplayMode::Borderless, FullscreenType::Desktop, vec!["Off", "Desktop"]),
        (Ctp2DisplayMode::Windowed, FullscreenType::Off, vec!["Off", "restore", "decorate", "center", "maximize"]),
        (Ctp2DisplayMode::Fullscreen, FullscreenType::True, vec!["True"]),
    ] {
        transition(&mut window, mode).expect("supported transition");
        assert_eq!(window.mode, expected, "actual SDL flag, not a persisted-only choice");
        assert_eq!(window.calls, calls, "exact ordered native operations");
        window.calls.clear();
    }
    transition(&mut window, Ctp2DisplayMode::Fullscreen).expect("reselect");
    assert_eq!(window.calls, ["True"], "fullscreen reselect never restores or maximizes a window");
}

#[test]
fn display_mode_failure_rolls_back_and_never_maximizes() {
    let mut window = FakeWindow { mode: FullscreenType::True, calls: Vec::new(), reject: vec![FullscreenType::Desktop] };
    assert!(transition(&mut window, Ctp2DisplayMode::Borderless).is_err(), "surface platform failure");
    assert_eq!(window.mode, FullscreenType::True, "restore previous fullscreen");
    assert_eq!(window.calls, ["Off", "Desktop", "True"], "rollback must not decorate/maximize");
    window.calls.clear(); window.reject = vec![FullscreenType::Off];
    assert!(transition(&mut window, Ctp2DisplayMode::Windowed).is_err(), "cannot leave fullscreen");
    assert_eq!(window.calls, ["Off", "True"], "failed leave still restores the prior flag, never decorates/maximizes");
    window.calls.clear(); window.reject = vec![FullscreenType::Desktop, FullscreenType::True];
    let error = transition(&mut window, Ctp2DisplayMode::Borderless).expect_err("rollback can also fail");
    assert!(error.contains("restoring previous display mode failed"), "both errors remain explicit");
    assert_eq!(window.calls, ["Off", "Desktop", "True"], "rollback attempted exactly once");
}

#[test]
fn renderer_handoff_releases_foreign_context_before_creation_and_keeps_errors() {
    for fails in [false,true] {
        let bound=std::cell::Cell::new(true);
        let releases=std::cell::Cell::new(0_u8);
        let result=super::after_context_release(|| {bound.set(false);releases.set(releases.get()+1_u8);},|| {
            assert!(!bound.get(),"SDL must not initialize an accelerated renderer while a foreign GTK GL context remains current");
            if fails {Err("injected renderer failure".to_owned())}else{Ok(42_u8)}
        });
        assert_eq!(releases.get(),1_u8,"release exactly once before either success or failure");
        assert!(!bound.get(),"never rebind the GTK context over a live SDL renderer or failed handoff");
        assert_eq!(result,if fails {Err("injected renderer failure".to_owned())}else{Ok(42_u8)},"preserve the actual renderer result, no forced software retry");
    }
}

#[test]
fn display_mode_defaults_migrate_and_roundtrip_without_files() {
    assert_eq!(Ctp2GraphicsOptions::default().display_mode, Ctp2DisplayMode::Fullscreen, "new profiles default to fullscreen");
    let mut old = toml::Value::try_from(Ctp2Options::default()).expect("profile serialization");
    old.get_mut("graphics").and_then(toml::Value::as_table_mut).expect("graphics table").remove("display_mode");
    let migrated: Ctp2Options = old.try_into().expect("old profile migration");
    assert_eq!(migrated.graphics.display_mode, Ctp2DisplayMode::Fullscreen, "missing setting is backward compatible");
    for (mode, label) in Ctp2DisplayMode::CHOICES {
        let mut profile = migrated.clone(); profile.graphics.display_mode = mode;
        let serialized = toml::to_string(&profile).expect("serialize in memory");
        assert_eq!(toml::from_str::<Ctp2Options>(&serialized).expect("deserialize in memory"), profile, "all modes roundtrip");
        assert_eq!(Ctp2DisplayMode::from_label(label), Some(mode), "exact shared identity");
    }
    assert!(Ctp2DisplayMode::from_label("not-a-mode").is_none(), "reject invented choices");
}
