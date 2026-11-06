//! RAM-only profile migration; never load/save user configuration files.
use super::Ctp2GraphicsOptions;

/// Legacy/default profiles must not retain the previously unconditional ramp.
#[test]
fn camera_acceleration_is_opt_in_and_old_profiles_migrate_without_other_changes() {
    let original = Ctp2GraphicsOptions::default();
    assert!(
        !original.camera_acceleration,
        "new users get constant full-speed scrolling"
    );
    let mut legacy = serde_json::to_value(&original).expect("in-memory profile");
    legacy
        .as_object_mut()
        .expect("graphics fields")
        .remove("camera_acceleration");
    let migrated: Ctp2GraphicsOptions =
        serde_json::from_value(legacy).expect("old profile remains readable");
    assert_eq!(
        migrated, original,
        "missing camera field means OFF, preserving all other settings"
    );
    let mut opted_in = migrated;
    opted_in.camera_acceleration = true;
    let encoded = toml::to_string(&opted_in).expect("encode in memory");
    assert_eq!(
        toml::from_str::<Ctp2GraphicsOptions>(&encoded).expect("decode in memory"),
        opted_in,
        "explicit opt-in persists exactly"
    );
}
