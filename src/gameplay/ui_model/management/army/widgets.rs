//! Original runtime army icon/count and unit-switch/health decoration.
use super::{Composition, ManagementUi, ManagerView, data};
use crate::gameplay::{
    assets::layout::LayoutNode,
    server::ServerUnitProjection,
    ui_model::{
        MenuRect,
        management::{ManagerIntent, ManagerWidget, tree},
    },
};

/* Released ctp2_source/ctp2_code/ui/interface/armymanagerwindow.cpp::
 * ArmyManagerWindow::{UpdateArmyItem,AddArmyItem,Update,UpdateArmyName,
 * DrawHealthCallbackInArmy,DrawHealthCallbackOutOfArmy} replaces runtime images,
 * not labels containing unit IDs. armymanager.ldl::ArmyManagerItem.box supplies
 * upic21/count positions; AM_UNIT_ICON is36x28 with inherited bevel2/pattern
 * uptg20e and UnitHealth(2,25,32,1). Update replaces BOTH switch image states
 * with Units.txt::DefaultIcon -> uniticon.txt::IconRecord.Icon and explicitly
 * clears both for unused slots. This is the Icon field (Warrior UPUP003A), not
 * LargeIcon/SmallIcon. Keep native source positions/styles and received ordering.
 *
 * Source health draws top/bottom lines (two raster rows), green only >half,
 * yellow only >quarter. Use received canonical exact/max health, not DB max or
 * rounded legacy mirrors. Correct original inclusive-line endpoint bug: known
 * zero draws NO pixel, full health cannot overrun its32px field into bevels.
 * Own unit-id/name metadata supports semantic targeting without painting names
 * over icons; unsupported names/rename/group mutations stay explicitly disabled.
 */
/// One roster computation decorates all source slots and visible list rows.
pub(super) fn decorate(
    ui: &ManagementUi,
    view: &ManagerView,
    current: &Composition<'_>,
    widgets: &mut Vec<ManagerWidget>,
) {
    let mut extra = Vec::new();
    for widget in widgets.iter_mut() {
        if let Some(slot) = slot(&widget.id) {
            let members = if slot.0 {
                &current.members
            } else {
                &current.others
            };
            unit_slot(ui, view, widget, members.get(slot.1).copied(), slot.0);
        } else if widget.id == "ArmyName" {
            widget.label = if current.selected.is_some() {
                "---".to_owned()
            } else {
                String::new()
            };
            widget.intent = None;
            widget.unavailable =
                Some("The server does not expose army names or renaming".to_owned());
        } else if let Some(id) = widget.id.strip_prefix("ArmiesList/") {
            if let Some(army) = current.armies.iter().find(|army| army.id == id) {
                widget
                    .node
                    .fields
                    .insert("row-container".to_owned(), "true".to_owned());
                row(ui, widget, army.members.len(), &mut extra);
            }
        }
    }
    for (prefix, members) in [
        ("InArmyBox", &current.members),
        ("OutOfArmyBox", &current.others),
    ] {
        for (index, unit) in members.iter().enumerate() {
            let path = format!("{prefix}.Unit{index}.UnitHealth");
            if let Some(health) = widgets.iter().find(|widget| widget.id == path) {
                health_bar(unit, health, &mut extra);
            }
        }
    }
    widgets.extend(extra);
}
/// Only the twelve actual parent switches own actors, not their health children.
fn slot(path: &str) -> Option<(bool, usize)> {
    let (inside, index) = if let Some(index) = path.strip_prefix("InArmyBox.Unit") {
        (true, index)
    } else {
        (false, path.strip_prefix("OutOfArmyBox.Unit")?)
    };
    let index = index.parse::<usize>().ok()?;
    (index < super::CAPACITY).then_some((inside, index))
}
/// Source SetImage(NULL,0/1) also clears inherited generic fallback image layers.
fn unit_slot(
    ui: &ManagementUi,
    view: &ManagerView,
    widget: &mut ManagerWidget,
    unit: Option<&ServerUnitProjection>,
    inside: bool,
) {
    for image in [
        "image0", "image1", "image00", "image10", "image20", "image30", "image40",
    ] {
        widget.node.fields.remove(image);
    }
    /* Released ui/aui_ctp2/ctp2_Switch.cpp::DrawThis centers a smaller Icon
     * inside AM_UNIT_ICON and derives bevel direction from IsOn, ignoring the
     * LDL beveltype for this control. Keep36x28/bevel2; empty switches are OFF.
     */
    widget
        .node
        .fields
        .insert("centerimage".to_owned(), "true".to_owned());
    widget
        .node
        .fields
        .insert("beveltype".to_owned(), "0".to_owned());
    widget.label.clear();
    widget.intent = None;
    widget.unavailable = None;
    widget.selected = false;
    let Some(unit) = unit else {
        return;
    };
    if let Some(icon) = ui
        .library
        .catalog
        .art
        .get(&unit.type_id)
        .and_then(|art| art.icon.as_ref())
    {
        widget.node.fields.insert("image0".to_owned(), icon.clone());
        widget.node.fields.insert("image1".to_owned(), icon.clone());
    }
    let role = if inside { "army-in" } else { "army-out" };
    widget.intent = Some(ManagerIntent::Select(role.to_owned(), unit.id.clone()));
    widget.selected = view.selections.contains_key(&format!("{role}:{}", unit.id));
    if widget.selected {
        widget
            .node
            .fields
            .insert("beveltype".to_owned(), "1".to_owned());
    }
    widget
        .node
        .fields
        .insert("army-unit-id".to_owned(), unit.id.clone());
    widget
        .node
        .fields
        .insert("army-unit-name".to_owned(), data::label(ui, &unit.type_id));
}
/// Runtime-created `ArmyManagerItem` hierarchy, clipped to the original list row.
fn row(ui: &ManagementUi, parent: &ManagerWidget, count: usize, output: &mut Vec<ManagerWidget>) {
    let Some(template) = ui.row_templates.get("ArmyManagerItem") else {
        return;
    };
    let Some(box_node) = template.child("box") else {
        return;
    };
    let bounds = tree::child_rect(box_node, parent.rect);
    output.push(child(
        box_node,
        format!("{}/cell/box", parent.id),
        bounds,
        String::new(),
        parent.rect,
    ));
    for node in box_node.children.iter().rev() {
        let rect = tree::child_rect(node, bounds);
        let label = if node.name == "count" {
            count.to_string()
        } else {
            String::new()
        };
        let mut widget = child(
            node,
            format!("{}/cell/box.{}", parent.id, node.name),
            rect,
            label,
            parent.rect,
        );
        if node.name == "icon" {
            widget
                .node
                .fields
                .insert("image0".to_owned(), "upic21.tga".to_owned());
        }
        output.push(widget);
    }
}
/// AUI static children are flattened once; source bounds/font/art stay intact.
fn child(
    node: &LayoutNode,
    id: String,
    rect: MenuRect,
    label: String,
    clip: MenuRect,
) -> ManagerWidget {
    let mut node = node.clone();
    node.children.clear();
    stamp(&mut node, clip);
    ManagerWidget {
        id,
        label,
        rect,
        node,
        intent: None,
        unavailable: None,
        selected: false,
    }
}
/// Source callback color thresholds depend on this screen's filled pixel count.
fn health_bar(
    unit: &ServerUnitProjection,
    source: &ManagerWidget,
    output: &mut Vec<ManagerWidget>,
) {
    if unit.facts.get("health").is_none()
        && unit.facts.get("exact_health").is_none()
        && unit.facts.get("native_health").is_none()
    {
        return;
    }
    let width = source.rect.width;
    let Some((filled, _)) = crate::gameplay::ui_model::stack::health_bar(Some(unit), width) else {
        return;
    };
    if filled == 0_u32 {
        return;
    }
    let color = if filled > width.div_euclid(2_u32) {
        (0_u8, 255_u8, 0_u8)
    } else if filled > width.div_euclid(4_u32) {
        (255, 255, 0)
    } else {
        (255, 0, 0)
    };
    let mut node = LayoutNode::default();
    for (key, value) in [
        ("primitive", "fill".to_owned()),
        ("fontcolorred", color.0.to_string()),
        ("fontcolorgreen", color.1.to_string()),
        ("fontcolorblue", color.2.to_string()),
    ] {
        node.fields.insert(key.to_owned(), value);
    }
    let rect = MenuRect {
        width: filled,
        height: source.rect.height.saturating_add(1_u32),
        ..source.rect
    };
    stamp(
        &mut node,
        MenuRect {
            width,
            height: rect.height,
            ..rect
        },
    );
    output.push(ManagerWidget {
        id: format!("{}/value", source.id),
        label: String::new(),
        rect,
        node,
        intent: None,
        unavailable: None,
        selected: false,
    });
}

/// Per-row/bar clips prevent callback art from spilling into adjacent source UI.
fn stamp(node: &mut LayoutNode, rect: MenuRect) {
    for (key, value) in [
        ("clip-x", rect.x.to_string()),
        ("clip-y", rect.y.to_string()),
        ("clip-width", rect.width.to_string()),
        ("clip-height", rect.height.to_string()),
    ] {
        node.fields.insert(key.to_owned(), value);
    }
}
/// Known zero must not become a one-pixel SDL rectangle/inclusive C++ line.
#[cfg(test)]
mod tests {
    use super::{LayoutNode, ManagerWidget, MenuRect, health_bar};
    use crate::gameplay::server::ServerUnitProjection;
    use serde_json::json;

    /// Original inclusive line endpoint painted zero HP and overflowed full HP.
    #[test]
    fn army_health_zero_draws_nothing_and_full_health_stays_inside_declared_width() {
        let source = ManagerWidget {
            id: "InArmyBox.Unit0.UnitHealth".to_owned(),
            label: String::new(),
            rect: MenuRect {
                x: 10_i32,
                y: 20_i32,
                width: 32_u32,
                height: 1_u32,
            },
            node: LayoutNode::default(),
            intent: None,
            unavailable: None,
            selected: false,
        };
        for health in [0_u32, 10_u32] {
            let unit = ServerUnitProjection {
                facts: json!({"health":health,"max_health":10_u32}),
                ..ServerUnitProjection::default()
            };
            let mut output = Vec::new();
            health_bar(&unit, &source, &mut output);
            if health == 0_u32 {
                assert!(
                    output.is_empty(),
                    "no zero-width SDL coercion or inclusive endpoint pixel"
                );
            } else {
                assert_eq!(
                    output
                        .first()
                        .map(|widget| (widget.rect.width, widget.rect.height)),
                    Some((32_u32, 2_u32)),
                    "source two-line height, no33rd pixel into bevel"
                );
            }
        }
    }
}
