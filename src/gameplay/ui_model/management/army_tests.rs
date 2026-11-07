//! Screenshot-led army membership/art regressions with fileless received facts.
/// Receipt reconciliation and ownership/ambiguity negative cases.
mod reconciliation;
use super::{ManagementUi, ManagerIntent, ManagerKind, ManagerWidget};
use crate::gameplay::{
    assets::layout::LayoutBook,
    model::{GameState, UnitId},
    server::ServerProjection,
};
use serde_json::json;
use std::path::Path;

/// Own selected two-member army, same-cell singleton, distant army, cargo and foe.
pub(in crate::gameplay) fn fixture() -> (ManagementUi, GameState) {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"me","players":[{"id":"me","color_index":0_u8},{"id":"foe","color_index":1_u8}],"contract":{"version":2_u32},
        "tiles":[{"id":"here","x":1_i32,"y":1_i32,"terrain":"TERRAIN_PLAINS"},{"id":"there","x":4_i32,"y":4_i32,"terrain":"TERRAIN_PLAINS"}],
        "units":[
            {"id":"w1","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"here","army_id":"alpha","health":2_i16,"max_health":8_i16},
            {"id":"w2","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"here","army_id":"alpha","health":4_i16,"max_health":8_i16},
            {"id":"solo","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"here","army_id":"beta","health":6_i16,"max_health":8_i16},
            {"id":"far1","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"there","army_id":"gamma","health":8_i16,"max_health":8_i16},
            {"id":"far2","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"there","army_id":"gamma","health":8_i16,"max_health":8_i16},
            {"id":"cargo","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"","transport_id":"received-ship","health":8_i16,"max_health":8_i16},
            {"id":"foreign","owner_id":"foe","type_id":"UNIT_WARRIOR","tile_id":"here","army_id":"enemy","health":8_i16,"max_health":8_i16}
        ]
    })).expect("current owned/observed server unit schema");
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    assert!(
        state.select_unit(UnitId::from_server_id("w1")),
        "explicit selected own actor"
    );
    state.popups.clear();
    let book = LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"))
        .expect("read-only original LDL/icon metadata");
    let mut ui = ManagementUi::new(book).expect("cached source roots");
    ui.open(ManagerKind::Army, &state, None);
    (ui, state)
}

/// Source row counts come from armies at the selected cell, not all owned units
/// named Warrior with opaque IDs overflowing the original narrow list.
#[test]
fn army_list_is_selected_cell_composition_not_a_global_unit_name_list() {
    let (ui, state) = fixture();
    let widgets = ui.widgets(&state);
    let rows: Vec<_> = widgets
        .iter()
        .filter(|widget| {
            widget.id.starts_with("ArmiesList/")
                && matches!(widget.intent, Some(ManagerIntent::Select(..)))
        })
        .collect();
    assert_eq!(
        rows.len(),
        1_usize,
        "one selected two-unit army; same-cell singleton belongs in Other Units, distant/cargo/foe aren't rows"
    );
    assert_eq!(
        rows[0_usize].id, "ArmiesList/alpha",
        "exact army identity, not first unit"
    );
    assert_eq!(
        rows[0_usize].label, "2",
        "source row shows count, not Warrior [opaque-id]"
    );
    assert_eq!(
        rows[0_usize].intent,
        Some(ManagerIntent::Select("army".to_owned(), "alpha".to_owned())),
        "native and accessible army selection"
    );
    assert!(
        widgets
            .iter()
            .any(|widget| widget.id == "ArmiesList/alpha/cell/box.icon"
                && widget.node.field("image0") == Some("upic21.tga")),
        "UpdateArmyItem's original runtime army icon"
    );
}

/// Original Update replaces stock switch triangles with `DefaultIcon::Icon` and
/// clears unoccupied slots; health uses this screen's half/quarter thresholds.
#[test]
fn army_slots_use_received_members_original_unit_icons_and_clear_empty_arrows() {
    let (ui, state) = fixture();
    let widgets = ui.widgets(&state);
    for path in ["InArmyBox.Unit0", "InArmyBox.Unit1", "OutOfArmyBox.Unit0"] {
        let slot = widget(&widgets, path);
        assert_eq!(
            slot.node.field("image0"),
            Some("upup003a.rim"),
            "Units.txt -> ICON_UNIT_WARRIOR.Icon, not a still/small icon or upic15 triangle"
        );
        assert!(
            slot.intent.is_some(),
            "occupied source switch has local selection"
        );
    }
    for path in [
        "InArmyBox.Unit2",
        "OutOfArmyBox.Unit1",
        "OutOfArmyBox.Unit11",
    ] {
        let slot = widget(&widgets, path);
        assert!(
            slot.node.field("image0").is_none() && slot.node.field("image1").is_none(),
            "empty source slots explicitly clear placeholder images"
        );
        assert!(
            slot.intent.is_none(),
            "empty slot cannot select/command an inferred unit"
        );
    }
    for (path, width, color) in [
        ("InArmyBox.Unit0", 8_u32, (255_i32, 0_i32, 0_i32)),
        ("InArmyBox.Unit1", 16_u32, (255_i32, 255_i32, 0_i32)),
        ("OutOfArmyBox.Unit0", 24_u32, (0_i32, 255_i32, 0_i32)),
    ] {
        let bar = widget(&widgets, &format!("{path}.UnitHealth/value"));
        assert_eq!(
            (bar.rect.width, bar.rect.height),
            (width, 2_u32),
            "source two-line callback, exact received max/current ratio"
        );
        assert_eq!(
            (
                bar.node.integer("fontcolorred"),
                bar.node.integer("fontcolorgreen"),
                bar.node.integer("fontcolorblue")
            ),
            (Some(color.0), Some(color.1), Some(color.2)),
            "Army Manager is >half green, >quarter yellow, not Unit panel thirds"
        );
    }
}

/// Semantic widget lookup has no coordinate clicks or native/global mutations.
fn widget<'widgets>(widgets: &'widgets [ManagerWidget], id: &str) -> &'widgets ManagerWidget {
    widgets
        .iter()
        .find(|widget| widget.id == id)
        .expect("source army widget")
}
