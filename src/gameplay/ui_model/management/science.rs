//! Original Science current-state/description callbacks, using received own facts.
use super::{ManagementUi, ManagerIntent, ManagerKind, ManagerView, data};
use crate::gameplay::model::GameState;

/*
 * Original released-source provenance for this Science control group:
 * - ctp2_source/ctp2_code/ui/interface/ScienceManagementDialog.cpp:
 *   constructor wires ChangeResearch, IconButton and RadialButton to
 *   EditResearchButtonActionCallback; UpdateScience/ClearScience own current
 *   title/icon/spent/cost/turn values, while AdvanceListCallback changes only
 *   the selected known advance's description. It must not replace active work.
 * - ctp2_source/ctp2_code/ui/aui_common/aui_region.cpp::aui_Region::Move takes
 *   absolute coordinates: the constructor's Move(-X,-Y) moves unused Advice
 *   outside the window, not by a relative offset.
 * - ctp2/ctp2_data/english/uidata/layouts/science.ldl:
 *   ScienceManagementDialog.{AdvisorButton,ChangeResearch,CurrentResearch};
 *   inherited CTP2_PROGRESS_DISPLAY/CURRENT_PROGRESS_INFORMATION establish
 *   the actual picture, font/art, control paths and positions.
 * Client integration: receive own values/forecasts; never copy engine's +1
 * onto a server estimate or simulate missing/candidate research. Cached article
 * selection is not proof the original dynamically assembled Gives text matches;
 * that visible reference difference remains tracked. Scaling is unchanged.
 */
/// Original constructor uses absolute `Move(-X,-Y)` for the unused advisor,
/// placing its whole control outside the clipped Science window.
pub(super) fn configure(root: &mut crate::gameplay::assets::layout::LayoutNode) {
    if let Some(button) = super::fidelity::node(root, "AdvisorButton") {
        for field in ["xpix", "ypix"] {
            let value = button.integer(field).unwrap_or(0_i32).saturating_neg();
            button.fields.insert(field.to_owned(), value.to_string());
        }
    }
}
/// Outside-parent source controls are absent from native/semantic focus trees.
pub(super) fn hidden(path: &str) -> bool {
    path == "AdvisorButton" || path.starts_with("AdvisorButton.")
}
/*
 * Original released-source provenance for Science entries and headers:
 * - ScienceManagementDialog.cpp::{constructor,EditResearchButtonActionCallback}
 *   (under ctp2_source/ctp2_code/ui/interface/) opens SciAdvanceScreen through
 *   all three research controls; opening is presentation, not an order.
 * - The same file's UpdateAdvanceList/CompareAdvance deliberately sort column0
 *   by advance cost despite its Advance Name caption. Knowledge columns use
 *   actual player/embassy facts; no such foreign sets/slots are projected here.
 * - ctp2_source/ctp2_code/ui/aui_common/aui_header.cpp::
 *   aui_HeaderSwitchAction::Execute maps ON states1/2 to ascending/descending.
 * - ctp2/ctp2_data/english/uidata/layouts/science.ldl:
 *   AdvanceList.header.switch0..switch8 and SCIENCE_ADVANCE_HEADER supply the
 *   original controls, fonts/patterns, 16px header and 214/28px widths.
 * Keep identities stable while sorting. Disabled knowledge headers explain a
 * contract gap; they do not assert nonexistent nations/embassies/knowledge.
 */
/// Original `CompareAdvance` column0 compares costs, not alphabetical names;
/// `aui_HeaderSwitchAction` states1/2 request ascending/descending respectively.
pub(super) fn binding(view: &ManagerView, path: &str) -> Option<(Option<ManagerIntent>, Option<String>)> {
    if view.kind != ManagerKind::Science {
        return None;
    }
    if matches!(path, "ChangeResearch" | "CurrentResearch.AdvanceProgress.IconBorder.IconButton" | "CurrentResearch.AdvanceProgress.IconBorder.IconButton.RadialButton") {
        return Some((Some(ManagerIntent::Open(ManagerKind::Research)), None));
    }
    if path == "AdvanceList.header.switch0" {
        let order = if view.selections.get("science-sort").is_some_and(|order| order == "asc") { "desc" } else { "asc" };
        return Some((Some(ManagerIntent::Select("science-sort".to_owned(), order.to_owned())), None));
    }
    let column = path.strip_prefix("AdvanceList.header.switch")?.parse::<u8>().ok()?;
    (1_u8..=8_u8).contains(&column).then(|| (None, Some("Original nation-slot and embassy research knowledge is not projected for this header".to_owned())))
}
/// The original clears current controls for no target or an already known advance.
/// This is a direct received-set membership check, not a research simulation.
pub(super) fn current_target(state: &GameState) -> Option<&str> {
    let research = state.viewer.as_ref()?.interface.research.as_ref()?;
    (!research.target_id.is_empty() && !research.advances.contains(&research.target_id))
        .then_some(research.target_id.as_str())
}
/// List selection updates the Gives/description box only, never active research.
/// Invalid/available-only selections cannot replace a known discovery selection.
pub(super) fn description_target<'data>(
    view: &'data ManagerView,
    state: &'data GameState,
) -> Option<&'data str> {
    let research = state.viewer.as_ref()?.interface.research.as_ref()?;
    view.selections
        .get("advance")
        .filter(|id| research.advances.contains(id))
        .map(String::as_str)
        .or_else(|| current_target(state))
}
/* Released ctp2_source/ctp2_code/ui/interface/sci_advancescreen.cpp::
 * sci_advancescreen_ListCallback (around 554–604) computes TurnsToNextAdvance
 * for the HIGHLIGHTED item, writing science.ldl::SciAdvanceScreen.Background.
 * TurnsBox without selecting research. ScienceManagementDialog::UpdateScience
 * instead displays active work. Server engine/research_candidate_forecast.go::
 * ResearchCandidate provides adjusted price/progress and the actual pin's switch
 * rule; do not calculate either locally or add the original UI's +1 again.
 * Bind candidate observations to this viewer/revision/turn/rules; ambiguous or
 * malformed candidates remain unavailable, never borrow the active estimate.
 */
/// Returns only a finite received estimate for the exact highlighted advance.
pub(super) fn turns(state: &GameState, id: &str) -> Option<u32> {
    let viewer = state.viewer.as_ref()?;
    let research = viewer.interface.research.as_ref()?;
    if research.available.iter().any(|available| available == id)
        && !research.advances.iter().any(|known| known == id)
    {
        let mut candidates = research.candidate_forecasts.iter().filter(|candidate| candidate.candidate_id == id);
        if let Some(candidate) = candidates.next() {
            if candidates.next().is_some()
                || candidate.version != "ctp2-research-candidate-forecast-v1"
                || candidate.turn != viewer.turn
                || viewer.interface.viewer_player_id.as_ref().and_then(serde_json::Value::as_str) != Some(candidate.player_id.as_str())
                || candidate.player_id.is_empty()
                || candidate.rules_hash.is_empty()
                || viewer.interface.rules.as_ref().and_then(|rules| rules["content_hash"].as_str()) != Some(candidate.rules_hash.as_str())
            { return None; }
            return finite_turns(&candidate.forecast, viewer.revision);
        }
    }
    if current_target(state) != Some(id) { return None; }
    finite_turns(research.forecast.as_ref()?, viewer.revision)
}

/// Unavailable and stalled estimates never become numeric zero.
fn finite_turns(forecast: &crate::gameplay::server::v2::Forecast, revision: i64) -> Option<u32> {
    (forecast.revision == revision && matches!(forecast.status.as_str(), "estimated" | "completed"))
        .then_some(forecast.turns).flatten()
}
/// Shared source labels for both radial and numeric turn controls; no target is
/// blank, unprojected research unavailable, and an active unknown estimate '-'.
pub(super) fn text(ui: &ManagementUi, state: &GameState, path: &str) -> Option<String> {
    if !matches!(
        path,
        "CurrentResearch.AdvanceProgress.Title"
            | "CurrentResearch.Spent.Value"
            | "CurrentResearch.TotalCost.Value"
            | "CurrentResearch.Turn.Value"
            | "CurrentResearch.AdvanceProgress.IconBorder.IconButton.RadialButton"
    ) {
        return None;
    }
    let Some(viewer) = state.viewer.as_ref() else {
        return Some("—".to_owned());
    };
    let Some(research) = viewer.interface.research.as_ref() else {
        return Some("—".to_owned());
    };
    let Some(target) = current_target(state) else {
        return Some(String::new());
    };
    Some(match path {
        "CurrentResearch.AdvanceProgress.Title" => data::label(ui, target),
        "CurrentResearch.Spent.Value" => research.progress.to_string(),
        "CurrentResearch.TotalCost.Value" => viewer
            .interface
            .rules
            .as_ref()
            .and_then(|rules| rules["advances"].as_array())
            .and_then(|advances| {
                advances
                    .iter()
                    .find(|advance| advance["id"].as_str() == Some(target))
            })
            .and_then(|advance| advance["cost"].as_i64())
            .filter(|cost| *cost >= 0_i64)
            .map_or_else(|| "—".to_owned(), |cost| cost.to_string()),
        "CurrentResearch.Turn.Value"
        | "CurrentResearch.AdvanceProgress.IconBorder.IconButton.RadialButton" => turns(state, target)
            .map_or_else(|| "-".to_owned(), |turns| turns.to_string()),
        _ => return None,
    })
}
