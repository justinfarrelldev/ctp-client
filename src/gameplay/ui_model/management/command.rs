//! Current-revision, phase-aware manager authorization; no presentation mutation.
use super::{ManagerCommand, policy};
use crate::gameplay::{model::GameState, server::interface::LegalAction};

impl ManagerCommand {
    /// Rejects stale confirmations and commands with no current authority.
    #[must_use]
    pub fn valid_for(&self, state: &GameState) -> bool {
        if state.network != crate::gameplay::model::NetworkStatus::Ready {
            return false;
        }
        let Some(viewer) = state
            .viewer
            .as_ref()
            .filter(|viewer| viewer.revision == self.revision)
        else {
            return false;
        };
        /* Released UnitControlPanel::GetSelectedCargo -> ArmyData::FinishUnloadOrder
         * binds the chosen cargo to its current own carrier, including after the
         * source VerifyAttack question. A literal old body alone cannot authorize
         * a foreign/reparented passenger on a same-revision metadata refresh.
         * transport::unload_actions also preserves the exact published body.
         */
        /* The same released whole-army boarding chain is cited beside
         * transport/boarding.rs. Revalidate exposed exact membership/ownership
         * at confirmation, not merely an unchanged revision/body quote.
         */
        if self.route=="embark" && !viewer.interface.legal_actions.iter().filter(|action|action.route=="embark"&&action.payload==self.payload).any(|action|super::super::transport::boarding::actions(state,crate::gameplay::model::UnitId::from_server_id(&action.entity_id),None).iter().any(|current|current.payload==self.payload)) {return false;}
        if self.route=="disembark"&&!super::super::transport::unload_actions(state).iter().any(|action|action.payload==self.payload) {return false;}
        if let Some(valid) = policy::validate(viewer, &self.route, &self.payload) {
            return valid;
        }
        crate::gameplay::server::commands::valid(viewer, &self.route, &self.payload)
    }
    /// Carries through an advertised action without reconstructing its metadata.
    pub(in crate::gameplay::ui_model) fn advertised(
        state: &GameState,
        action: &LegalAction,
    ) -> Option<Self> {
        let command = Self {
            revision: state.viewer.as_ref().map_or(0, |viewer| viewer.revision),
            route: action.route.clone(),
            payload: action.payload.clone(),
        };
        (action.http_supported() && command.valid_for(state)).then_some(command)
    }
}
