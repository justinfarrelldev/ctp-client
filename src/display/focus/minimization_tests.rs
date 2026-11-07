//! No real SDL hints, environment mutations or desktop interactions.
use sdl2::hint::Hint;

/// Only X11's demonstrated automatic minimization path needs this default.
#[test]
fn x11_disables_automatic_minimization_at_default_priority_only() {
    for driver in ["x11", "wayland", "windows", "cocoa", "dummy", "unknown"] {
        let mut calls = 0_usize;
        let accepted = super::minimization_default(driver, |minimize, priority| {
            calls = calls.saturating_add(1_usize);
            assert!(!minimize, "no auto-iconifying the fullscreen input surface");
            assert!(
                matches!(*priority, Hint::Default),
                "never override explicit user/driver policy"
            );
            true
        });
        assert_eq!(
            calls,
            usize::from(driver == "x11"),
            "only demonstrated X11 path: {driver}"
        );
        assert_eq!(
            accepted,
            driver == "x11",
            "preserve native driver ownership: {driver}"
        );
    }
}
/// SDL can reject a DEFAULT hint because the user explicitly chose another value.
/// Respect it rather than retrying NORMAL/OVERRIDE or pretending it was applied.
#[test]
fn explicit_native_hint_rejection_is_respected_without_priority_escalation() {
    let mut calls = 0_usize;
    let accepted = super::minimization_default("x11", |minimize, priority| {
        calls = calls.saturating_add(1_usize);
        assert!(!minimize, "requested safe default");
        assert!(
            matches!(*priority, Hint::Default),
            "user environment stays higher priority"
        );
        false
    });
    assert!(!accepted, "rejected native default remains rejected");
    assert_eq!(
        calls, 1_usize,
        "never retry, restore, resize or steal focus"
    );
}
