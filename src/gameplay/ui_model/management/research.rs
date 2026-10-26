//! Original SciAdvanceScreen callbacks, never local research/goal simulation.
use super::{ManagementUi, ManagerCommand, ManagerIntent, ManagerKind, ManagerView, data};
use crate::gameplay::{
    GameplayError,
    assets::layout::{LayoutBook, LayoutNode},
    model::GameState,
};
use serde_json::json;

/* Released ui/interface/sci_advancescreen.cpp::sci_advancescreen_Initialize
 * creates the strongly modal C3Window and all Background controls from LDL.
 * The installed retail GOG default/uidata/layouts/science.ldl::SciAdvanceScreen
 * has the 449x552 variant shown in research.png; english/uidata/layouts/science.ldl
 * still contains the obsolete 352-high version. Restore the default variant's
 * exact logical dimensions/bottom strip, not a screen-fitting scale adjustment.
 * CTP2_STANDARD_DIALOG_PATTERN/CTP2_LISTBOX/CTP2_HYPER_TEXT_BOX (ctp_template.ldl)
 * continue to own art, bevels, fonts and list border expansion. No assets copied.
 */
/// Restore the reference's retail-default geometry and cache its instruction.
pub(super) fn configure(root: &mut LayoutNode, book: &LayoutBook) -> Result<(), GameplayError> {
    root.fields.insert("heightpix".to_owned(), "552".to_owned());
    for (path, properties) in [
        ("Background", vec![("heightpix", 552_i32)]),
        ("Background.SciAdvanceList", vec![("xpix",40_i32),("ypix",173_i32),("widthpix",149_i32),("heightpix",300_i32)]),
        ("Background.GlStats", vec![("heightpix",304_i32)]),
        ("Background.GoalButton", vec![("ypix",508_i32)]),
        ("Background.BackButton", vec![("ypix",508_i32)]),
        ("Background.CancelButton", vec![("ypix",508_i32)]),
        ("Background.TurnsLabel", vec![("ypix",482_i32)]),
        ("Background.TurnsBox", vec![("ypix",482_i32)]),
        ("Background.ResearchGoal", vec![("ypix",480_i32)]),
    ] {
        if let Some(node) = super::fidelity::node(root, path) {
            for (key, value) in properties { node.fields.insert(key.to_owned(),value.to_string()); }
        }
    }
    /* aui_common/aui_region.cpp::InitCommonLdl starts at0x0; science.ldl::
     * Background.ChangeBox has no size. Keep its logical selected-name value
     * without painting a stray parent-sized caption over the lower HUD.
     */
    if let Some(change) = super::fidelity::node(root,"Background.ChangeBox") {
        change.fields.insert("widthpix".to_owned(),"0".to_owned());
        change.fields.insert("heightpix".to_owned(),"0".to_owned());
    }
    for path in ["Background.Message","Background.GlStats"] {
        if let Some(node)=super::fidelity::node(root,path) {
            node.fields.insert("research-hypertext".to_owned(),"true".to_owned());
            node.fields.insert("beveltype".to_owned(),"1".to_owned());
            if path=="Background.GlStats" {node.fields.insert("bevelwidth".to_owned(),"2".to_owned());}
        }
    }
    let Some(message) = super::fidelity::node(root, "Background.Message") else {
        return Ok(());
    };
    let table = book.resolve("SciAdvanceString")?;
    if let Some(key) = table.field("string0") {
        message.fields.insert("text".to_owned(), key.to_owned());
    }
    Ok(())
}

/* Released ui/aui_ctp2/ctp2_hypertextbox.cpp::{InitCommonLdl,DrawThis}
 * defaults bevel2, expands the painted rectangle5px left/top/bottom (not right),
 * then restores the LDL origin for DrawThisHyperText. science.ldl::Background.
 * Message overrides bevel1; GlStats inherits the default. Preserve content bounds
 * separately for scrolling/accessibility; this is source geometry, not scaling.
 */
/// Apply only the original Research hypertext outside frame, not its content bounds.
pub(super) fn frame(widget: &mut super::ManagerWidget) {
    if widget.node.field("research-hypertext") != Some("true") {return;}
    let content=widget.rect;
    super::lists::stamp(&mut widget.node,content);
    widget.rect.x=content.x.saturating_sub(5_i32);
    widget.rect.y=content.y.saturating_sub(5_i32);
    widget.rect.width=content.width.saturating_add(5_u32);
    widget.rect.height=content.height.saturating_add(10_u32);
}

/// Source loadList selects the exact researching identity after populating options.
/// Unlike its force-select fallback, no absent current target becomes a first row.
pub(super) fn initial(state: &GameState) -> Option<&str> {
    super::science::current_target(state).filter(|id| available(state, id))
}

/// Contradictory known-only/empty candidates are not valid chooser identities.
fn available(state: &GameState, id: &str) -> bool {
    !id.is_empty()
        && state
            .viewer
            .as_ref()
            .and_then(|viewer| viewer.interface.research.as_ref())
            .is_some_and(|research| {
                research.available.iter().any(|candidate| candidate == id)
                    && !research.advances.iter().any(|known| known == id)
            })
}

/// Validate even before receipt reconciliation; installed art isn't authorization.
pub(super) fn selected<'view>(view: &'view ManagerView, state: &GameState) -> Option<&'view str> {
    view.selections
        .get("advance")
        .map(String::as_str)
        .filter(|id| available(state, id))
}

/// Source change/turn/goal boxes are distinct from active Science-manager fields.
pub(super) fn text(
    ui: &ManagementUi,
    state: &GameState,
    view: &ManagerView,
    path: &str,
) -> Option<String> {
    match path {
        "Background.ChangeBox" => {
            Some(selected(view, state).map_or_else(String::new, |id| data::label(ui, id)))
        }
        "Background.TurnsBox" => Some(
            selected(view, state)
                .and_then(|id| super::science::turns(state, id))
                .map_or_else(|| "-".to_owned(), |turns| turns.to_string()),
        ),
        "Background.ResearchGoal" => {
            let prefix = ui.book.label("str_ldl_ResearchGoal");
            Some(
                state
                    .viewer
                    .as_ref()
                    .and_then(|viewer| viewer.interface.research.as_ref())
                    .map_or_else(
                        || format!("{prefix} —"),
                        |research| {
                            if research.goal_id.is_empty() {
                                prefix.to_owned()
                            } else {
                                format!("{prefix} {}", data::label(ui, &research.goal_id))
                            }
                        },
                    ),
            )
        }
        _ => None,
    }
}

/// Original `GoalCallback` only opens Library; OK confirms one exact current choice.
pub(super) fn binding(
    state: &GameState,
    view: &ManagerView,
    path: &str,
) -> Option<(Option<ManagerIntent>, Option<String>)> {
    if view.kind != ManagerKind::Research {
        return None;
    }
    Some(match path {
        "Background.GoalButton" => (Some(ManagerIntent::Open(ManagerKind::Library)), None),
        "Background.BackButton" => {
            let Some(advance) = selected(view, state) else {
                return Some((
                    None,
                    Some("Select a currently available advance first".to_owned()),
                ));
            };
            let Some(viewer) = state.viewer.as_ref() else {
                return Some((
                    None,
                    Some("No current authoritative research snapshot".to_owned()),
                ));
            };
            let command = ManagerCommand {
                revision: viewer.revision,
                route: "set-research".to_owned(),
                payload: json!({"advance_id":advance}),
            };
            if command.valid_for(state) {
                (Some(ManagerIntent::Submit(command)), None)
            } else {
                (
                    None,
                    Some(
                        "The selected advance is not authorized in this viewer revision/phase"
                            .to_owned(),
                    ),
                )
            }
        }
        _ => return None,
    })
}

/// Drop removed identities in active and parent views, never select a new neighbor.
pub(super) fn reconcile(view: &mut ManagerView, state: &GameState) {
    let valid = match view.kind {
        ManagerKind::Research => selected(view, state).is_some(),
        ManagerKind::Science => view.selections.get("advance").is_some_and(|id| {
            state
                .viewer
                .as_ref()
                .and_then(|viewer| viewer.interface.research.as_ref())
                .is_some_and(|research| research.advances.contains(id))
        }),
        _ => return,
    };
    if !valid && view.selections.remove("advance").is_some() {
        clear_description_scroll(view);
    }
}

/* Source audit: aui_HyperTextBox::SetHyperText/RepositionRanger and
 * aui_Ranger::SetMaximum (original ui/aui_common/) only clamp existing scroll.
 * This earlier client Research navigation reset is a presentation difference,
 * not an original-source rule; Science/Research full-frame acceptance stays open.
 */
/// Clears client Research navigation scroll, without claiming a source reset.
pub(super) fn clear_description_scroll(view: &mut ManagerView) {
    let path = match view.kind {
        ManagerKind::Science => "CurrentResearch.Description",
        ManagerKind::Research => "Background.GlStats",
        _ => return,
    };
    view.scroll.remove(path);
}
