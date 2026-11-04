//! Released SLIC attack warning, not MessageBoxDialog's OK/Cancel Query.
use super::super::{ManagementUi, ManagerCommand, ManagerIntent, ManagerWidget, tree};
use crate::gameplay::{
    assets::layout::LayoutNode,
    model::GameState,
    ui_model::{MenuRect, operations::OperationDialog},
};

/* Released ctp2_source/ctp2_code/gs/gameobj/ArmyData.cpp::VerifyAttack selects
 * script.slc::110CantAttackAllies/110bCantAttackHaveTreaty. No clears orders;
 * Yes breaks alliance and re-adds the captured order. Here only server combat
 * does diplomacy/combat; no local treaty edits or separate declare-war request.
 * ui/interface/messagemodal.cpp::{messagemodal_CreateModalMessage,InitCommon,
 * CreateStandardTextBox,CreateResponses} uses messagebox.ldl::ModalWindow,
 * MessageTextBox and ModalResponseButton -> CTP2_BUTTON_SMALL. Source buttons
 * are right-to-left No then Yes, measured text+15, gap4, right inset15+4.
 * c3_PopupWindow.cpp::InitCommon supplies c3_Popup{UL,UR,LL,LR,Left,Top,Right,Bottom}
 * from fancy.ldl (uptg03a..i). Keep logical800x600 source anchors (380x184
 * at366,83), no scaling changes. >=768-height source repositioning is deferred
 * with scaling. Server lacks expulsion/team contracts: no invented Expel/team.
 */
/// Captures source art, inherited fonts and explicit Yes/No without submitting.
pub(in crate::gameplay) fn dialog(
    ui: &ManagementUi,
    state: &GameState,
    command: ManagerCommand,
) -> Option<OperationDialog> {
    let root = ui.book.resolve("ModalWindow").ok()?;
    let bounds = tree::child_rect(
        &root,
        MenuRect {
            x: 0,
            y: 0,
            width: crate::gameplay::display::size().0,
            height: crate::gameplay::display::size().1,
        },
    );
    let message = message(ui, state, &command)?;
    let mut widgets = vec![widget(
        root.clone(),
        "ModalWindow",
        bounds,
        String::new(),
        None,
    )];
    borders(ui, bounds, &mut widgets)?;
    let mut text = root
        .children
        .iter()
        .find(|node| node.name == "MessageTextBox")?
        .clone();
    text.fields.insert("wordwrap".to_owned(), "true".to_owned());
    widgets.push(widget(
        text.clone(),
        "ModalWindow.MessageTextBox",
        tree::child_rect(&text, bounds),
        message.clone(),
        None,
    ));
    let button = root
        .children
        .iter()
        .find(|node| node.name == "ModalResponseButton")?;
    for (name, label, intent) in [
        ("RightButton", "BUTTON_NO", ManagerIntent::Close),
        (
            "LeftButton",
            "BUTTON_YES",
            ManagerIntent::Submit(command.clone()),
        ),
    ] {
        let mut node = button.clone();
        name.clone_into(&mut node.name);
        widgets.push(widget(
            node,
            &format!("MessageBoxDialog.DialogBackground.{name}"),
            tree::child_rect(button, bounds),
            ui.book.label(label).to_owned(),
            Some(intent),
        ));
    }
    let mut question = OperationDialog::confirmation(state, &message, widgets, command)?;
    measure(&mut question, |_, label| {
        u32::try_from(label.chars().count())
            .unwrap_or(0_u32)
            .saturating_mul(6_u32)
    });
    Some(question)
}
/* Source SlicBuiltin.cpp::PlayerSymbol_CivNamePlural substitutes CIV_PLURAL,
 * not country/singular/opaque player ID. Use only the received public identity
 * and original localized record mapping. Missing identity has a labelled generic
 * fallback, never a guessed neighboring civilization. Versioned cell quotes
 * identify the tile, not an army: shared defending_owner reads public visible
 * occupants only (server cell-combat-contract.md); no hidden roster enumeration.
 * Server union is alliance;
 * neutral/unknown also asks by user request, even without a projected treaty.
 */
/// Original alert wording with a viewer-known civilization substitution.
fn message(ui: &ManagementUi, state: &GameState, command: &ManagerCommand) -> Option<String> {
    let viewer = state.viewer.as_ref()?;
    let owner = crate::gameplay::ui_model::combat::defending_owner(state,command);
    let civilization = viewer
        .interface
        .players
        .as_ref()
        .and_then(serde_json::Value::as_array)
        .and_then(|players| {
            players
                .iter()
                .find(|player| owner.is_some() && player["id"].as_str() == owner)
        })
        .and_then(|player| player["civilization_id"].as_str());
    let plural_key = civilization.map(|id| format!("civilization/{id}/plural"));
    let plural = plural_key
        .as_deref()
        .map(|key| ui.book.label(key))
        .filter(|label| Some(*label) != plural_key.as_deref())
        .unwrap_or("other civilization");
    let allied = viewer
        .diplomacy
        .as_ref()
        .and_then(|diplomacy| diplomacy.facts["relations"].as_array())
        .is_some_and(|relations| {
            relations.iter().any(|relation| {
                owner.is_some()
                    && relation["target_player_id"].as_str() == owner
                    && relation["treaty"].as_str() == Some("union")
            })
        });
    Some(
        ui.book
            .label(if allied {
                "CANT_ATTACK_ALLIES"
            } else {
                "CANT_ATTACK_HAVE_TREATY"
            })
            .replace("[player.1.civ_name_plural]", plural),
    )
}
/// Original popup corners/edge tiling from their actual inherited dimensions.
fn borders(ui: &ManagementUi, bounds: MenuRect, widgets: &mut Vec<ManagerWidget>) -> Option<()> {
    let corner = ui.book.resolve("c3_PopupUL").ok()?;
    let cw = dimension(&corner, "widthpix")?;
    let ch = dimension(&corner, "heightpix")?;
    for name in ["UL", "UR", "LL", "LR", "Left", "Top", "Right", "Bottom"] {
        let node = ui.book.resolve(&format!("c3_Popup{name}")).ok()?;
        let width = if matches!(name, "Top" | "Bottom") {
            bounds.width.checked_sub(cw.checked_mul(2_u32)?)?
        } else {
            dimension(&node, "widthpix")?
        };
        let height = if matches!(name, "Left" | "Right") {
            bounds.height.checked_sub(ch.checked_mul(2_u32)?)?
        } else {
            dimension(&node, "heightpix")?
        };
        let x = if matches!(name, "UR" | "LR" | "Right") {
            bounds.width.checked_sub(width)?
        } else if matches!(name, "Top" | "Bottom") {
            cw
        } else {
            0_u32
        };
        let y = if matches!(name, "LL" | "LR" | "Bottom") {
            bounds.height.checked_sub(height)?
        } else if matches!(name, "Left" | "Right") {
            ch
        } else {
            0_u32
        };
        let rect = MenuRect {
            x: bounds.x.checked_add(i32::try_from(x).ok()?)?,
            y: bounds.y.checked_add(i32::try_from(y).ok()?)?,
            width,
            height,
        };
        widgets.push(widget(
            node,
            &format!("ModalWindow.Border{name}"),
            rect,
            String::new(),
            None,
        ));
    }
    Some(())
}
/// Source dimensions, rejecting unavailable templates rather than guessed art.
fn dimension(node: &LayoutNode, key: &str) -> Option<u32> {
    u32::try_from(node.integer(key)?).ok()
}
/// Flat descriptors share the same source controls with native and semantic input.
fn widget(
    mut node: LayoutNode,
    id: &str,
    rect: MenuRect,
    label: String,
    intent: Option<ManagerIntent>,
) -> ManagerWidget {
    node.children.clear();
    ManagerWidget {
        id: id.to_owned(),
        label,
        rect,
        node,
        intent,
        unavailable: None,
        selected: false,
    }
}
/// Native font measurement reproduces `CreateResponses` text-sized button placement.
pub(in crate::gameplay) fn measure(
    dialog: &mut OperationDialog,
    width: impl Fn(&LayoutNode, &str) -> u32,
) {
    let Some(root) = dialog
        .confirmation
        .first()
        .filter(|widget| widget.id == "ModalWindow")
    else {
        return;
    };
    let mut right = root
        .rect
        .x
        .saturating_add(i32::try_from(root.rect.width).unwrap_or(0_i32))
        .saturating_sub(19_i32);
    for widget in dialog
        .confirmation
        .iter_mut()
        .filter(|widget| matches!(widget.node.name.as_str(), "RightButton" | "LeftButton"))
    {
        widget.rect.width = width(&widget.node, &widget.label).saturating_add(15_u32);
        widget.rect.x = right.saturating_sub(i32::try_from(widget.rect.width).unwrap_or(0_i32));
        right = widget.rect.x.saturating_sub(4_i32);
    }
}
