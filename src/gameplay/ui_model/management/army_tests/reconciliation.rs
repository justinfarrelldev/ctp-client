//! No optimistic membership or stale slot/neighbor reuse across receipts.
use super::{fixture, widget};
use crate::gameplay::{
    model::{GameState, PlayerId},
    server::ServerProjection,
    ui_model::management::ManagerIntent,
};
use serde_json::json;

/// Source switch choices are independent local flags, never grouping/canonical edits.
#[test]
fn army_member_toggles_are_local_and_clear_on_explicit_army_change() {
    let (mut ui, state) = fixture();
    // State is borrowed immutably throughout; the inert runtime tests separately
    // verify the real mutable dispatcher cannot send/mutate canonical facts.
    for path in ["InArmyBox.Unit0", "InArmyBox.Unit1", "OutOfArmyBox.Unit0"] {
        let intent = ui
            .activate_id(path, &state)
            .expect("occupied source switch");
        assert!(ui.apply_local(intent), "local selection");
    }
    let controls = ui.widgets(&state);
    for path in ["InArmyBox.Unit0", "InArmyBox.Unit1", "OutOfArmyBox.Unit0"] {
        assert!(
            widget(&controls, path).selected,
            "independent selected switches"
        );
    }
    assert!(
        ui.apply_local(ui.activate_id("InArmyBox.Unit0", &state).expect("switch")),
        "toggle off"
    );
    assert!(
        !widget(&ui.widgets(&state), "InArmyBox.Unit0").selected,
        "native switch is not a one-way choice"
    );
    assert!(
        ui.apply_local(ManagerIntent::Select("army".to_owned(), "beta".to_owned())),
        "explicit other known local army"
    );
    assert!(
        ui.view
            .as_ref()
            .expect("view")
            .selections
            .keys()
            .all(|key| !key.starts_with("army-in:") && !key.starts_with("army-out:")),
        "changing army clears previous member selections"
    );
}

/// Real receipts may move the selected army, but losing its anchor never selects
/// a neighbor by index. The map/authority data is reconstructed from supplied facts.
#[test]
fn army_receipts_follow_exact_moved_anchor_and_remove_missing_without_neighbor_fallback() {
    let (mut ui, mut state) = fixture();
    reproject(&mut state, |view| {
        view.revision = 8_i64;
        for unit in &mut view.units {
            if unit.facts["army_id"] == "alpha" {
                "there".clone_into(&mut unit.tile_id);
            }
        }
    });
    ui.reconcile(&state);
    assert_eq!(
        ui.view
            .as_ref()
            .expect("view")
            .selections
            .get("army-tile")
            .map(String::as_str),
        Some("there"),
        "NotifySelection follows the actual selected army move"
    );
    let controls = ui.widgets(&state);
    assert_eq!(
        widget(&controls, "InArmyBox.Unit0")
            .node
            .field("army-unit-id"),
        Some("w1"),
        "same exact anchor after move"
    );
    assert!(
        widget(&controls, "OutOfArmyBox.Unit0").intent.is_none(),
        "old-cell singleton is not followed into the new cell"
    );
    reproject(&mut state, |view| {
        view.revision = 9_i64;
        view.units.retain(|unit| unit.id != "w1");
    });
    ui.reconcile(&state);
    assert!(
        !ui.view
            .as_ref()
            .expect("view")
            .selections
            .contains_key("army"),
        "lost anchor doesn't silently pick surviving member/another row"
    );
    assert!(
        widget(&ui.widgets(&state), "InArmyBox.Unit0")
            .intent
            .is_none(),
        "no stale actor slot"
    );
}

/// Duplicate/malformed/current-owner/cargo/cell conflicts cannot become partial
/// known army counts or stale previously selected portraits.
#[test]
fn malformed_army_membership_never_renders_a_partial_group_as_complete() {
    let mut partial = Vec::new();
    for mode in 0_u8..8_u8 {
        let (mut ui, mut state) = fixture();
        reproject(&mut state, |view| match mode {
            0_u8 => "there".clone_into(&mut view.units[1_usize].tile_id),
            1_u8 => view.units.push(view.units[0_usize].clone()),
            2_u8 => view.units[6_usize].facts["army_id"] = json!("alpha"),
            3_u8 => view.units[1_usize].facts["transport_id"] = json!("ship"),
            4_u8 => view.units[1_usize].facts["in_space"] = json!(true),
            5_u8 => view.units[1_usize].facts["army_id"] = serde_json::Value::Null,
            6_u8 => view.tiles[0_usize].stale = true,
            _ => {
                let mut ambiguous = view.tiles[0_usize].clone();
                ambiguous.stale = true;
                view.tiles.push(ambiguous);
            }
        });
        ui.reconcile(&state);
        let controls = ui.widgets(&state);
        if widget(&controls, "InArmyBox.Unit0").intent.is_some()
            || controls
                .iter()
                .any(|widget| widget.id == "ArmiesList/alpha")
        {
            partial.push(mode);
        }
    }
    assert!(
        partial.is_empty(),
        "ambiguous cases cannot show a partial group as complete: {partial:?}"
    );
}

/// Exact/native fractions use the Army screen's pixel thresholds, never a
/// rounded compatibility mirror or the Unit screen's different thirds table.
#[test]
fn army_fractional_health_and_invalid_authority_do_not_use_a_ceiling_mirror() {
    for (field, version) in [
        ("exact_health", "ctp2-legacy-cell-exact-health-v1"),
        ("native_health", "ctp2-source-unit-health-v1"),
    ] {
        let (mut ui, mut state) = fixture();
        reproject(&mut state, |view| {
            view.units[0_usize].facts["health"] = json!(4_u32);
            view.units[0_usize].facts["max_health"] = json!(10_u32);
            view.units[0_usize].facts[field] = json!({"version":version,"current":3.25_f64});
        });
        ui.reconcile(&state);
        let controls = ui.widgets(&state);
        let bar = widget(&controls, "InArmyBox.Unit0.UnitHealth/value");
        assert_eq!(bar.rect.width, 10_u32, "floor32*3.25/10, not ceiling4/10");
        assert_eq!(
            bar.node.integer("fontcolorgreen"),
            Some(255_i32),
            "10>quarter width8 is yellow, not Unit-screen thirds red"
        );
        reproject(&mut state, |view| {
            view.units[0_usize].facts[field]["version"] = json!("unknown");
        });
        ui.reconcile(&state);
        assert!(
            !ui.widgets(&state)
                .iter()
                .any(|widget| widget.id == "InArmyBox.Unit0.UnitHealth/value"),
            "malformed primary authority never falls back to ceiling4"
        );
    }
}

/// Legacy pins can expose independent units without automatic singleton armies.
/// Show their real same-cell portraits as Other Units, never fabricated army IDs.
#[test]
fn legacy_independent_warriors_remain_other_units_without_invented_army_rows() {
    let (mut ui, mut state) = fixture();
    reproject(&mut state, |view| {
        for unit in view.units.iter_mut().take(2_usize) {
            if let Some(fields) = unit.facts.as_object_mut() {
                fields.remove("army_id");
            }
        }
        "there".clone_into(&mut view.units[2_usize].tile_id);
    });
    ui.open(
        crate::gameplay::ui_model::management::ManagerKind::Army,
        &state,
        None,
    );
    let before = state.clone();
    let controls = ui.widgets(&state);
    assert!(
        !controls
            .iter()
            .any(|widget| widget.id.starts_with("ArmiesList/")
                && matches!(widget.intent, Some(ManagerIntent::Select(..)))),
        "no synthetic singleton/aggregate army"
    );
    for (path, id) in [("OutOfArmyBox.Unit0", "w1"), ("OutOfArmyBox.Unit1", "w2")] {
        assert_eq!(
            widget(&controls, path).node.field("army-unit-id"),
            Some(id),
            "actual independent same-cell actor"
        );
        assert_eq!(
            widget(&controls, path).node.field("image0"),
            Some("upup003a.rim"),
            "real original Warrior Icon"
        );
    }
    assert!(
        widget(&controls, "InArmyBox.Unit0").intent.is_none()
            && widget(&controls, "OutOfArmyBox.Unit2").intent.is_none(),
        "neither empty selected army nor extra distant member is invented"
    );
    assert_eq!(state, before, "viewing does not assign army IDs");
}

/// Accurate current projection publication preserves only the prior living own
/// selection, matching runtime authority replacement rather than auto-picking one.
fn reproject(state: &mut GameState, edit: impl FnOnce(&mut ServerProjection)) {
    let selected = state.selected_unit;
    let mut projection = state.viewer.clone().expect("received viewer");
    edit(&mut projection);
    *state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    state.selected_unit = selected.filter(|id| {
        state
            .units
            .iter()
            .any(|unit| unit.id == *id && unit.alive && unit.owner == PlayerId::Human)
    });
    state.popups.clear();
}
