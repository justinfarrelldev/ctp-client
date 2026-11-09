//! Pure JSON ownership/schema checks; never files, sockets, clocks or globals.
use super::{Arc, SharedJson};
use crate::gameplay::server::interface::ServerInterface;
use serde_json::{Value, json};

/// Shared owners compare by content even when independently parsed. No global
/// intern pool or pointer-only equality may hide changed data/array ordering.
#[test]
fn independent_parses_are_content_equal_and_serialize_identical_json() {
    let source = r#"{"pin":"retail","unknown":{"enabled":true,"null":null},"units":[{"id":"UNIT_WARRIOR","movement":100}],"numbers":[-7,0,1.25]}"#;
    let first: SharedJson = serde_json::from_str(source).expect("exact JSON");
    let second: SharedJson = serde_json::from_str(source).expect("independent exact JSON");
    assert!(
        !Arc::ptr_eq(&first.value, &second.value),
        "independent parses do not use a global cache"
    );
    assert_eq!(
        first, second,
        "equal actual content cannot depend on pointer identity"
    );
    let plain: Value = serde_json::from_str(source).expect("unwrapped JSON");
    assert_eq!(
        serde_json::to_value(&first).expect("exact serialization"),
        plain,
        "no ownership wrapper/metadata on wire"
    );
    let mut different = second;
    different["numbers"] = json!([0_i64, -7_i64, 1.25_f64]);
    assert_ne!(first, different, "array order remains exact data");
}
/// Every mutating entry point detaches shared definitions before exposing a
/// mutable Value, including methods that return interior mutable references.
#[test]
fn indexed_and_method_mutation_detach_without_changing_old_received_values() {
    let original = SharedJson::from(json!({"units":[{"id":"UNIT_WARRIOR"}],"unknown":"preserved"}));
    let mut cloned = original.clone();
    assert!(
        Arc::ptr_eq(&original.value, &cloned.value),
        "clones share exact original allocation"
    );
    cloned
        .as_object_mut()
        .expect("explicit object")
        .insert("pin".to_owned(), json!("new"));
    cloned["units"]
        .as_array_mut()
        .expect("explicit units")
        .push(json!({"id":"UNIT_HOPLITE"}));
    assert!(
        !Arc::ptr_eq(&original.value, &cloned.value),
        "mutation uses independent allocation"
    );
    assert!(
        original.get("pin").is_none(),
        "old snapshot does not gain mutated pin"
    );
    assert_eq!(
        original["units"].as_array().expect("old units").len(),
        1_usize,
        "old rules retain original array"
    );
    assert_eq!(
        cloned["units"].as_array().expect("new units").len(),
        2_usize,
        "new snapshot receives only its own edit"
    );
    assert_eq!(
        cloned["unknown"], original["unknown"],
        "unknown fields survive detach"
    );
    let taken = cloned.take();
    assert_eq!(
        cloned.value.as_ref(),
        &Value::Null,
        "mutable Value method retains original semantics"
    );
    assert_eq!(taken["pin"], "new", "taken contents unchanged");
    assert_eq!(
        original["unknown"], "preserved",
        "old rules survive all method mutation"
    );
}
/// Preserve Option<Value>'s existing missing/null availability and acceptance
/// of all JSON shapes. Validation/authority remains with the existing callers.
#[test]
fn optional_rules_keep_missing_null_scalars_unknown_fields_and_parse_errors() {
    for source in ["{}", r#"{"rules":null}"#] {
        let interface: ServerInterface = serde_json::from_str(source).expect("optional rules");
        assert!(
            interface.rules.is_none(),
            "same missing/null availability for {source}"
        );
    }
    for value in [
        json!([]),
        json!("opaque"),
        json!(47_i64),
        json!(false),
        json!({"unknown":[null,true,"x"]}),
    ] {
        let interface: ServerInterface =
            serde_json::from_value(json!({"rules":value})).expect("exact optional JSON rules");
        let rules = interface.rules.as_ref().expect("present non-null rules");
        assert_eq!(
            serde_json::to_value(rules).expect("exact roundtrip"),
            value,
            "raw rules shape is not filtered/reinterpreted"
        );
    }
    assert!(
        serde_json::from_str::<SharedJson>("{").is_err(),
        "malformed JSON is never replaced by an empty rules object"
    );
    assert_eq!(
        serde_json::to_value(SharedJson::default()).expect("default exact null"),
        Value::Null,
        "default retains Value default semantics"
    );
}
