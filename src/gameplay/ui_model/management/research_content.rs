//! Original Research message/Gives presentation; never executes installed text.
use super::{ManagementUi, ManagerView, data, research};
use crate::gameplay::{assets::library::{LibraryDocument, LibrarySection, LibrarySpan}, model::GameState};
use alloc::collections::{BTreeMap, BTreeSet};

/* Released ui/interface/sci_advancescreen.cpp::sci_advancescreen_loadList and
 * sci_advancescreen_fillgoalarray mark the goal AND all recursive prerequisites.
 * science.ldl::SciListItem.Name establishes the row face; only the name gains '*'.
 * Use the received public rules graph, not installed game rules to invent offers
 * or a research route. A visited set fixes the original recursion's cycle risk;
 * missing branches remain unknown. No command ID, ordering key or state changes.
 */
/// Cycle-safe display ancestry, separate from authoritative goal routing/offers.
pub(super) fn goal_tree(state: &GameState) -> BTreeSet<&str> {
    let Some(viewer)=state.viewer.as_ref() else {return BTreeSet::new();};
    let Some(goal)=viewer.interface.research.as_ref().map(|research|research.goal_id.as_str()).filter(|goal|!goal.is_empty()) else {return BTreeSet::new();};
    let records: BTreeMap<_,_>=viewer.interface.rules.as_ref().and_then(|rules|rules["advances"].as_array()).into_iter().flatten().filter_map(|record|Some((record["id"].as_str()?,record))).collect();
    let mut visited=BTreeSet::new();
    let mut pending=vec![goal];
    while let Some(id)=pending.pop() {
        if !visited.insert(id) {continue;}
        if let Some(prerequisites)=records.get(id).and_then(|record|record["prerequisites"].as_array()) {
            pending.extend(prerequisites.iter().filter_map(serde_json::Value::as_str).filter(|prerequisite|!prerequisite.is_empty()));
        }
    }
    visited
}

/* Released gs/gameobj/Player.cpp::BuildResearchDialog interprets
 * info_str.txt::PICK_NEW_DISCOVERY with the completed advance then
 * gfx/spritesys/director.cpp::dh_invokeResearchAdvance opens the chooser.
 * sci_advancescreen_updateData retains that message while list selection changes;
 * StatsCallback opens Library without removing Research. science.ldl::
 * Background.Message supplies its original font/bounds; SciAdvanceString.string0
 * is the manual-entry instruction. Substitute data into a safe document, never
 * execute SLIC or preserve the original fixed-size buffer/index patching.
 */
/// Rich-text instructions/completion links and original grouped unlock headings.
pub(super) fn document(ui: &ManagementUi, state: &GameState, view: &ManagerView, path: &str) -> Option<LibraryDocument> {
    match path {
        "Background.Message" => {
            let text=if let Some(id)=view.selections.get("research-completed") {
                ui.book.label("PICK_NEW_DISCOVERY").replace("<l:4,000>{advance[0].name}<e>",&format!("<L:DATABASE_ADVANCES,{id}>{}<e>",data::label(ui,id)))
            } else {
                let node=ui.layouts.get(&view.kind)?.child("Background")?.child("Message")?;
                ui.book.label(node.field("text")?).to_owned()
            };
            Some(LibraryDocument::parse(&text))
        }
        "Background.GlStats" => gives(ui,research::selected(view,state)?),
        _ => None,
    }
}

/* Released ui/interface/sci_advancescreen.cpp::sci_advancescreen_setStatsInfo
 * builds Units/Buildings/Wonders/Terrain Improvements/Governments, not Library's
 * literal 'Gives:' section. science.ldl::Background.GlStats is the destination;
 * ldl_str.txt::ADVANCE_GIVES_* supplies localized headings and uniticon/Great_
 * Library.txt supplies installed topic labels/links. Re-group the installed
 * advance Statistics unlock links for this description only, without changing
 * pinned server availability/effects. This is not execution or eligibility.
 * Per-player terrain enablement variations not present in these article links
 * remain a server/catalog projection gap, rather than guessed private facts.
 */
/// Preserve canonical installed unlock links under source-localized type headings.
#[expect(clippy::pattern_type_mismatch, reason = "Borrow canonical installed link targets without cloning every span just to classify its category")]
fn gives(ui: &ManagementUi, id: &str) -> Option<LibraryDocument> {
    let article=ui.library.catalog.article(id)?;
    let source=article.sections.get(&LibrarySection::Statistics)?;
    let mut result=LibraryDocument::default();
    for (prefix,key) in [("UNIT_","ADVANCE_GIVES_UNITS"),("IMPROVE_","ADVANCE_GIVES_BUILDINGS"),("WONDER_","ADVANCE_GIVES_WONDERS"),("TILEIMP_","ADVANCE_GIVES_TILE_IMPROVEMENTS"),("GOVERNMENT_","ADVANCE_GIVES_GOVS")] {
        let links:Vec<_>=source.spans.iter().filter(|span|matches!(*span,LibrarySpan::Link {target,..} if target.starts_with(prefix))).collect();
        if links.is_empty() {continue;}
        result.spans.push(LibrarySpan::Text(format!("{}\n",ui.book.label(key))));
        for link in links {
            result.spans.push(LibrarySpan::Text("  ".to_owned()));
            result.spans.push(link.clone());
            result.spans.push(LibrarySpan::Text("\n".to_owned()));
        }
    }
    if result.spans.is_empty() {result.spans.push(LibrarySpan::Text(ui.book.label("ADVANCE_NO_SPECIFIC_ADVANCES").to_owned()));}
    Some(result)
}
