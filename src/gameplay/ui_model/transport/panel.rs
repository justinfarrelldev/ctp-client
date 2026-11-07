//! Installed UnitSelectionDisplay transport body, source icons and live own bars.
use super::{Action, InGameUiModel, ManagerWidget, SLOTS, carrier, manifest, visible};
use crate::gameplay::{
    assets::layout::LayoutNode,
    model::GameState,
    server::ServerUnitProjection,
    ui_model::{
        MenuRect,
        management::{ManagerIntent, tree},
    },
};

/* Released UnitControlPanel.cpp::{constructor,UpdateTransportSelectionDisplay,
 * UpdateSingleSelectionDisplay,DrawCargoCallback,HealthBarActionCallback}
 * uses IconRecord.Icon (not DefaultIcon) for TransportSelect.Icon/Cargo0..4;
 * single portrait retains the existing96x72 DefaultIcon. Installed
 * controlpanel.ldl::UnitTab.TabPanel.UnitSelectionDisplay starts at(189,45)
 * within ControlPanelWindow (601x184, lower right). TransportSelect uses upfg53,
 * Icon(18,33), Cargo0..4(79,33),(114,33),(79,58),(114,58),(79,83),
 * inherited UNIT_BUTTON_MEDIUM_SIZE/UNIT_TOGGLE_MEDIUM_SIZE32x24 and
 * UnitHealth(2,22,28,1). cpp k_MAX_CP_CARGO=5,k_CP_CARGO_HEIGHT=4:
 * ticks span portrait.width-4 from left+2, bottom-2; gap2, green occupied,
 * black empty. No invented sixth slot, dimensions/resampling or unknown counts.
 * ctp2_Switch.cpp::{InitCommonLdl,DrawThis}/ctp2_Switch.h defaultbevel2 and
 * IsOn own cargo-switch bevel direction. Empty capacity slots remain OFF.
 */
/// Source800x600 logical lower-right anchor; current user scaling is unchanged.
const BODY: MenuRect = MenuRect {
    x: 388_i32,
    y: 461_i32,
    width: 175_u32,
    height: 117_u32,
};
/// Build only the selected carrier's public own panel, not global unit inventory.
pub(super) fn widgets(state: &GameState, ui: &InGameUiModel) -> Vec<ManagerWidget> {
    let Some(transport) = carrier(state) else {
        return Vec::new();
    };
    let Some(carried) = manifest(state, &transport.id) else {
        return Vec::new();
    };
    let Some(source) = source(ui) else {
        return Vec::new();
    };
    let bounds = crate::gameplay::display::anchored(BODY);
    if visible(state, ui) {
        cargo_widgets(ui, transport, &carried, source, bounds)
    } else if !ui.stack_expanded {
        single_widgets(source, bounds, transport, carried.len())
    } else {
        Vec::new()
    }
}
/// Original cargo body and its independently selected source medium switches.
fn cargo_widgets(
    ui: &InGameUiModel,
    transport: &ServerUnitProjection,
    carried: &[&ServerUnitProjection],
    source: &LayoutNode,
    bounds: MenuRect,
) -> Vec<ManagerWidget> {
    let mut output = Vec::new();
    let Some(body) = source.child("TransportSelect") else {
        return output;
    };
    output.push(widget(body, "UnitSelectionDisplay.TransportSelect", bounds));
    if let Some(icon) = body.child("Icon") {
        let mut picture = widget(
            icon,
            "UnitSelectionDisplay.TransportSelect.Icon",
            tree::child_rect(icon, bounds),
        );
        set_icon(ui, &mut picture, Some(transport));
        output.push(picture);
    }
    let capacity = transport.facts["cargo_capacity"]
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0_usize)
        .min(SLOTS);
    for index in 0_usize..capacity {
        let name = format!("Cargo{index}");
        let Some(node) = body.child(&name) else {
            continue;
        };
        let id = format!("UnitSelectionDisplay.TransportSelect.{name}");
        let rect = tree::child_rect(node, bounds);
        let mut slot = widget(node, &id, rect);
        // Patternless ctp2_Switch shades the background+Icon AFTER image copy.
        // These crop coordinates are inherited source CargoN xpix/ypix.
        slot.node.fields.insert(
            "source-switch-background".to_owned(),
            "upfg53.rim".to_owned(),
        );
        slot.node.fields.insert(
            "source-switch-x".to_owned(),
            node.integer("xpix").unwrap_or(0_i32).to_string(),
        );
        slot.node.fields.insert(
            "source-switch-y".to_owned(),
            node.integer("ypix").unwrap_or(0_i32).to_string(),
        );
        let unit = carried.get(index).copied();
        set_icon(ui, &mut slot, unit);
        slot.node.fields.insert(
            "bevelwidth".to_owned(),
            node.integer("bevelwidth").unwrap_or(2_i32).to_string(),
        );
        slot.selected =
            unit.is_some_and(|unit| ui.management.transport.selected.contains(&unit.id));
        slot.node.fields.insert(
            "beveltype".to_owned(),
            if slot.selected { "1" } else { "0" }.to_owned(),
        );
        slot.intent = unit.map(|unit| ManagerIntent::Transport(Action::Toggle(unit.id.clone())));
        if unit.is_none() {
            slot.unavailable = Some("Empty cargo slot".to_owned());
        }
        output.push(slot);
        if let Some(health) = node.child("UnitHealth") {
            let rect = tree::child_rect(health, rect);
            let health_id = format!("{id}.UnitHealth");
            output.push(fill(&health_id, rect, (0_u8, 0_u8, 0_u8)));
            if let Some((filled, color)) =
                crate::gameplay::ui_model::stack::health_bar(unit, rect.width)
            {
                if filled > 0_u32 {
                    output.push(fill(
                        &format!("{health_id}/value"),
                        MenuRect {
                            width: filled,
                            ..rect
                        },
                        color,
                    ));
                }
            }
        }
    }
    output
}
/// Original carrier portrait activation and five-way capacity tick subdivision.
fn single_widgets(
    source: &LayoutNode,
    bounds: MenuRect,
    transport: &ServerUnitProjection,
    count: usize,
) -> Vec<ManagerWidget> {
    let mut output = Vec::new();
    let Some(icon) = source
        .child("SingleSelect")
        .and_then(|single| single.child("Icon"))
    else {
        return output;
    };
    let rect = tree::child_rect(icon, bounds);
    if count > 0_usize {
        // Existing specialized painter owns the portrait pixels. This exact
        // original static hit area only adds its TransportImageCallback.
        let mut activation = widget(icon, "UnitSelectionDisplay.SingleSelect.Icon", rect);
        activation.node.fields.clear();
        activation.intent = Some(ManagerIntent::Transport(Action::Inspect));
        output.push(activation);
    }
    let capacity = transport.facts["cargo_capacity"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0_u32)
        .min(5_u32);
    let span = rect.width.saturating_sub(4_u32);
    let tick = span.div_euclid(5_u32);
    let width = tick.saturating_sub(2_u32);
    for index in 0_u32..capacity {
        let offset = index.saturating_mul(tick).saturating_add(2_u32);
        let x = rect
            .x
            .saturating_add(i32::try_from(offset).unwrap_or(i32::MAX));
        let y = rect
            .y
            .saturating_add(i32::try_from(rect.height).unwrap_or(i32::MAX))
            .saturating_sub(6_i32);
        let color = if usize::try_from(index).is_ok_and(|index| index < count) {
            (0_u8, 255_u8, 0_u8)
        } else {
            (0_u8, 0_u8, 0_u8)
        };
        output.push(fill(
            &format!("UnitSelectionDisplay.SingleSelect.Icon.CargoTick{index}"),
            MenuRect {
                x,
                y,
                width,
                height: 4_u32,
            },
            color,
        ));
    }
    output
}
/// Resolve once-loaded inherited LDL nodes; never read files on input/render paths.
fn source(ui: &InGameUiModel) -> Option<&LayoutNode> {
    ui.management
        .panel
        .child("ControlPanel")?
        .child("ControlTabPanel")?
        .child("UnitTab")?
        .child("TabPanel")?
        .child("UnitSelectionDisplay")
}
/// Flatten source controls with no accidental inherited/child placeholder icons.
fn widget(node: &LayoutNode, id: &str, rect: MenuRect) -> ManagerWidget {
    let mut node = node.clone();
    node.children.clear();
    ManagerWidget {
        id: id.to_owned(),
        node,
        rect,
        label: String::new(),
        intent: None,
        unavailable: None,
        selected: false,
    }
}
/// Each occupied original medium button gets both OFF/ON Icon images, no arrow.
fn set_icon(ui: &InGameUiModel, widget: &mut ManagerWidget, unit: Option<&ServerUnitProjection>) {
    for field in [
        "image0", "image1", "image00", "image10", "image20", "image30", "image40",
    ] {
        widget.node.fields.remove(field);
    }
    widget
        .node
        .fields
        .insert("centerimage".to_owned(), "true".to_owned());
    if let Some(unit) = unit {
        if let Some(icon) = ui
            .management
            .library
            .catalog
            .art
            .get(&unit.type_id)
            .and_then(|art| art.icon.as_ref())
        {
            widget.node.fields.insert("image0".to_owned(), icon.clone());
            widget.node.fields.insert("image1".to_owned(), icon.clone());
        }
        widget
            .node
            .fields
            .insert("transport-unit-id".to_owned(), unit.id.clone());
        widget.node.fields.insert(
            "transport-unit-name".to_owned(),
            ui.management.book.label(&unit.type_id).to_owned(),
        );
    }
}
/// Exact source RGB callbacks; black full bar then positive fractional colored fill.
fn fill(id: &str, rect: MenuRect, color: (u8, u8, u8)) -> ManagerWidget {
    let mut node = LayoutNode::default();
    for (key, value) in [
        ("primitive", "fill".to_owned()),
        ("fontcolorred", color.0.to_string()),
        ("fontcolorgreen", color.1.to_string()),
        ("fontcolorblue", color.2.to_string()),
    ] {
        node.fields.insert(key.to_owned(), value);
    }
    widget(&node, id, rect)
}
