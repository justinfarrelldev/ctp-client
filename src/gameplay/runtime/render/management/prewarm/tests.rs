//! Memory-only original LDL scope/inheritance/alias preparation inventory.
use super::names;
use crate::gameplay::{
    assets::layout::{LayoutBook, LayoutNode},
    ui_model::management::{ManagementUi, ManagerKind},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Only first-production/panel/row image/pattern references are admitted. Use
/// the exact existing renderer alias mapping, never guessed portraits/styles.
#[test]
fn initial_inventory_uses_inherited_build_panel_and_runtime_row_references_only() {
    let book=LayoutBook::parse(&[r#"
 Base { string image00 "UPBT01.TGA" int imagesperlayer 9 }
 BuildEditorWindow:Base { string pattern "UPTG04E.TGA" Child { string image10 "upbt01.rim" string imageblttype00 "tile" string imageBogus "unrelated.rim" string image23 "ERROR.TGA" } }
 ControlPanelWindow { string image0 "UPFG01.TGA" }
 eq_UnitItem { string pattern "uptg04e.rim" string image40 "UPIC40.TGA" }
 CityWindow { string image00 "not-first-production.rim" }
 "#]).expect("in-memory source inventory");
    let ui = ManagementUi {
        layouts: Arc::new(BTreeMap::from([
            (
                ManagerKind::Build,
                book.resolve("BuildEditorWindow").expect("build"),
            ),
            (
                ManagerKind::City,
                book.resolve("CityWindow").expect("unrelated city"),
            ),
        ])),
        panel: Arc::new(book.resolve("ControlPanelWindow").expect("panel")),
        row_templates: Arc::new(BTreeMap::from([(
            "eq_UnitItem",
            book.resolve("eq_UnitItem").expect("runtime row"),
        )])),
        ..ManagementUi::default()
    };
    assert_eq!(
        names(&ui),
        BTreeSet::from([
            "upbt01.rim".to_owned(),
            "uptg04e.rim".to_owned(),
            "upfg01.rim".to_owned(),
            "upic40.rim".to_owned()
        ]),
        "canonical unique source references, not unrelated managers/portraits/numeric/style fields"
    );
    assert!(
        ui.view.is_none(),
        "inventory cannot open a window or invent a selected city"
    );
}
/// Even a modified installed tree cannot expand optional reference metadata
/// beyond the exact startup request budget; no game/revision history is kept.
#[test]
fn source_reference_inventory_is_bounded_and_does_not_mutate_layouts() {
    let children = (0_usize..1024_usize)
        .map(|index| LayoutNode {
            fields: BTreeMap::from([("image00".to_owned(), format!("synthetic-{index}.rim"))]),
            ..LayoutNode::default()
        })
        .collect();
    let root = LayoutNode {
        children,
        ..LayoutNode::default()
    };
    let ui = ManagementUi {
        layouts: Arc::new(BTreeMap::from([(ManagerKind::Build, root)])),
        ..ManagementUi::default()
    };
    let collected = names(&ui);
    assert_eq!(
        collected.len(),
        256_usize,
        "fixed reference metadata budget"
    );
    assert_eq!(
        ui.layouts
            .get(&ManagerKind::Build)
            .expect("source root")
            .children
            .len(),
        1024_usize,
        "optional preparation leaves original source/control tree intact"
    );
}
