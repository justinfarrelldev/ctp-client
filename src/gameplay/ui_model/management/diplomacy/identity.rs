//! Public received player names are presentation, never canonical command IDs.
use super::super::ManagementUi;
use crate::gameplay::model::GameState;
use serde_json::Value;

/* Released ctp2_source/ctp2_code/ui/interface/diplomacywindow.cpp::Update ->
 * intelligencewindow.cpp::IntelligenceWindow::Update populates only contacts:
 * IntelligenceListItem.Nation uses Civilisation::GetCountryName. SelectItem,
 * DisplayDetailsOfSelected and SendMessageToSelected keep player IDs as cookies.
 * intelligence.ldl::IntelligenceListItem and diplomacywindow.ldl::DiplomacyTabs.
 * Intelligence.TabPanel.List define the unchanged columns/row/font. Country
 * names come from default/gamedata/civilisation.txt::CIV_COUNTRY -> localized
 * english/gamedata/civ_str.txt, not CIV_SINGULAR/PLURAL or an account suffix.
 * DiplomacyDetails.cpp::Display supplies a selected player to SLIC: installed
 * DiplomacyDetails.ldl::{IntelReportLabel,LeaderNameLabel,TabGroup.Tab3.TabPanel.
 * KnownToGovLabel} and ldl_str.txt::str_ldl_DipDetails_* require respectively
 * singular civilization, received leader and country. We substitute only those
 * public fields, never execute SLIC or read private foreign empire/advance data.
 * Server internal/gameplay/visibility/player_identity.go::playerIdentities
 * exposes exact id/civilization_id/leader_name. Resolve one unique current
 * identity for an actual contact; malformed/absent/duplicate metadata stays
 * explicitly unknown, never borrowed from a neighbor or local setup order.
 * DipWizard review and the existing server trade/union option adapter share
 * this display name without replacing target IDs or changing authorization.
 */
/// Current unique public identity for a received diplomatic contact only.
fn player<'state>(state: &'state GameState, id: &str) -> Option<&'state Value> {
    if !super::details::known(state, id) { return None; }
    let players = state.viewer.as_ref()?.interface.players.as_ref()?.as_array()?;
    let mut matches = players.iter().filter(|player| player["id"].as_str() == Some(id));
    let found = matches.next()?;
    matches.next().is_none().then_some(found)
}

/// Exact localized requested form, with an honestly labelled opaque-ID fallback.
pub(in crate::gameplay::ui_model::management) fn label(ui: &ManagementUi, state: &GameState, id: &str, form: &str) -> String {
    let localized = player(state, id)
        .and_then(|player| player["civilization_id"].as_str())
        .filter(|civilization| !civilization.is_empty())
        .and_then(|civilization| {
            let key = format!("civilization/{civilization}/{form}");
            let text = ui.book.label(&key);
            (text != key && !text.trim().is_empty()).then(|| text.to_owned())
        });
    localized.unwrap_or_else(|| format!("ID {id}"))
}

/// Labels the existing exact-contact server option adapter, not its payloads.
pub(in crate::gameplay::ui_model::management) fn choices(ui: &ManagementUi, state: &GameState, id: &str, workspace: &mut crate::gameplay::ui_model::operations::OperationDialog) {
    let name = label(ui, state, id, "country");
    for choice in &mut workspace.choices {
        match choice.command.route.as_str() {
            "propose-agreement" => {
                if let Some(kind) = choice.command.payload["kind"].as_str() {
                    choice.label = format!("Propose {kind} to {name}");
                }
            }
            "respond-agreement" => {
                if let Some(accept) = choice.command.payload["accept"].as_bool() {
                    choice.label = format!("{} proposal from {name}", if accept { "Accept" } else { "Reject" });
                }
            }
            _ => {}
        }
    }
}

/// Never substitute a stock leader for an unprojected/customized leader name.
pub(super) fn leader<'state>(state: &'state GameState, id: &str) -> Option<&'state str> {
    player(state, id)?["leader_name"].as_str().filter(|name| !name.trim().is_empty())
}
