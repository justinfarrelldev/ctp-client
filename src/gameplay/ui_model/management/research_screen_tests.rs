//! Research reference geometry, source-generated Gives and goal ancestry (fileless writes).
use super::{ManagementUi, ManagerIntent, ManagerKind};
use crate::gameplay::{assets::layout::LayoutBook, model::GameState, server::ServerProjection};
use serde_json::json;
use std::path::Path;

/// Installed source data are read only; all authority is synthetic and in memory.
fn fixture() -> (ManagementUi, GameState) {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"contract":{"version":2_u32},
        "research":{"target_id":"ADVANCE_SHIP_BUILDING","goal_id":"ADVANCE_GOAL","advances":["ADVANCE_AGRICULTURE"],"available":["ADVANCE_SHIP_BUILDING","ADVANCE_WRITING","ADVANCE_STONE_WORKING","ADVANCE_SLAVE_LABOR"]},
        "rules":{"advances":[{"id":"ADVANCE_SHIP_BUILDING","cost":3_i64},{"id":"ADVANCE_WRITING","cost":2_i64},{"id":"ADVANCE_STONE_WORKING","cost":1_i64},{"id":"ADVANCE_SLAVE_LABOR","cost":4_i64},{"id":"ADVANCE_GOAL","prerequisites":["ADVANCE_MIDDLE","ADVANCE_WRITING"]},{"id":"ADVANCE_MIDDLE","prerequisites":["ADVANCE_SHIP_BUILDING","ADVANCE_GOAL"]}]},
        "legal_actions":[{"route":"pass","payload":{}}]
    })).expect("projected graph including adversarial cycle");
    let book = LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only source");
    let mut ui = ManagementUi::new(book).expect("cached source trees");
    let state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    ui.open(ManagerKind::Research, &state, None);
    (ui, state)
}

#[test]
fn research_reference_uses_retail_default_tall_dialog_not_obsolete_localized_short_layout() {
    let (ui, state) = fixture();
    let fields = ui.widgets(&state);
    let root = fields.iter().find(|widget| widget.id.is_empty()).expect("root");
    assert_eq!((root.rect.x, root.rect.y, root.rect.width, root.rect.height), (175_i32,24_i32,449_u32,552_u32), "original default science.ldl tall reference geometry, not rescaling");
    for (id, y) in [("Background.GoalButton",532_i32),("Background.BackButton",532_i32),("Background.TurnsBox",506_i32)] {
        assert_eq!(fields.iter().find(|widget| widget.id == id).expect("source control").rect.y,y,"source bottom strip {id}");
    }
    let rows: Vec<_> = fields.iter().filter(|widget| widget.id.starts_with("Background.SciAdvanceList/") && matches!(widget.intent,Some(ManagerIntent::Select(..)))).collect();
    assert_eq!(rows.len(),4_usize,"four received offers, not four rows per scroll page");
    assert_eq!(rows[0_usize].label,"Stone Working","cost order, not alphabetic order");
}

#[test]
fn research_geometry_keeps_zero_size_change_box_unpainted_and_expands_original_hypertext_frame_only() {
    let (ui,state)=fixture();
    let fields=ui.widgets(&state);
    let change=fields.iter().find(|widget|widget.id=="Background.ChangeBox").expect("source logical name box");
    assert_eq!((change.rect.width,change.rect.height),(0_u32,0_u32),"unsized original aui_Region is zero, not the entire parent window");
    let pane=fields.iter().find(|widget|widget.id=="Background.GlStats").expect("Gives pane");
    assert_eq!((pane.rect.x,pane.rect.y,pane.rect.width,pane.rect.height),(380_i32,189_i32,191_u32,314_u32),"ctp2_HyperTextBox::DrawThis expands left/top/bottom by5; right stays fixed");
    let first=fields.iter().find(|widget|widget.id=="Background.GlStats/word-0").expect("first source word");
    assert_eq!((first.rect.x,first.rect.y),(385_i32,194_i32),"hypertext contents stay at LDL origin, no invented3px inset");
}

#[test]
fn research_goal_marks_all_recursive_prerequisites_and_goal_itself_without_changing_identity_or_order() {
    let (ui, mut state) = fixture();
    let before = state.clone();
    let fields = ui.widgets(&state);
    for (id, marked) in [("ADVANCE_SHIP_BUILDING",true),("ADVANCE_WRITING",true),("ADVANCE_STONE_WORKING",false),("ADVANCE_SLAVE_LABOR",false)] {
        let row = fields.iter().find(|widget| widget.id == format!("Background.SciAdvanceList/{id}")).expect("exact offer");
        assert_eq!(row.label.ends_with('*'),marked,"cycle-safe goal ancestry for {id}");
        assert_eq!(row.intent,Some(ManagerIntent::Select("advance".to_owned(),id.to_owned())),"decoration never contaminates command identity");
    }
    assert_eq!(state,before,"graph traversal never executes goal routing");
    state.viewer.as_mut().expect("viewer").interface.research.as_mut().expect("research").goal_id="ADVANCE_WRITING".to_owned();
    assert!(ui.widgets(&state).iter().find(|widget|widget.id=="Background.SciAdvanceList/ADVANCE_WRITING").expect("goal row").label.ends_with('*'),"goal itself is marked");
    state.viewer.as_mut().expect("viewer").interface.research.as_mut().expect("research").goal_id.clear();
    assert!(ui.widgets(&state).iter().filter(|widget|widget.id.starts_with("Background.SciAdvanceList/")).all(|widget|!widget.label.ends_with('*')),"received clear removes markers");
}

#[test]
fn research_gives_groups_source_links_into_units_and_terrain_improvements_not_library_gives_heading() {
    let (ui, state) = fixture();
    let words:Vec<_>=ui.widgets(&state).into_iter().filter(|widget|widget.id.starts_with("Background.GlStats/word-")).map(|widget|widget.label).collect();
    let text=words.join(" ");
    assert!(text.contains("Units:") && text.contains("Terrain Improvements:"),"original generated section headings, got {text}");
    assert!(!text.contains("Gives:"),"Research uses setStatsInfo, not Library STATISTICS verbatim");
    assert!(text.contains("Coracle") && text.contains("Net"),"source linked unlocks remain present");
}
