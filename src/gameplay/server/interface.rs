//! Viewer-safe management contracts from server `visibility.go`.
//!
//! Unknown rule/report fields are preserved as JSON rather than reinterpreted as
//! local game rules. Commands use the server's legal-action payloads verbatim.

use serde::Deserialize;
use serde_json::Value;

use super::projection::deserialize_nullable_vec;

/// Exact received rule JSON with immutable/COW snapshot ownership.
pub mod shared_json;

/// Viewer-specific movement facts; hidden cells do not acquire invented costs.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct TilePlanning {
    /// Cost after visible terrain, city, improvement and river effects.
    pub cost: i64,
    /// Allowed movement domains.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub domains: Vec<String>,
    /// Whether the viewer may enter under ownership/treaty rules.
    #[serde(default)]
    pub accessible: bool,
    /// Whether enemy control stops continued travel.
    #[serde(default)]
    pub enemy_zoc: bool,
    /* Current server internal/gameplay/visibility/visibility.go::TilePlanning/
     * planningTiles publishes rules.SourceMovementCell from the same owned
     * ephemeral reader used by immediate/retained execution. Preserve complete
     * source_movement and unknown extensions, including absent/null/zero; do
     * not discard these into the older lossy domains or run a client kernel.
     */
    /// Full current viewer-safe source cell permissions/unknown extensions, not local rules.
    #[serde(flatten)]
    pub facts:Value,
}

/// A command explicitly authorized for this viewer and revision.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct LegalAction {
    /// Canonical engine command identifier.
    #[serde(default)]
    pub command: String,
    /// HTTP command route relative to the gameplay endpoint.
    #[serde(default)]
    pub route: String,
    /// Exact server entity identity; never resolved from tile position.
    #[serde(default)]
    pub entity_id: String,
    /// Exact destination/entity target, if applicable.
    #[serde(default)]
    pub target_id: String,
    /// Payload field names accepted by this action.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub fields: Vec<String>,
    /// Viewer-safe server-selected payload, including production metadata.
    #[serde(default)]
    pub payload: Value,
}

impl LegalAction {
    /// Explicit gateway manifest, reconciled with server contract v2.
    /// A registered route alone never grants current entity/phase permission.
    #[must_use]
    pub fn http_supported(&self) -> bool {
        matches!(
            self.route.as_str(),
            "pass"
                | "set-war"
                | "establish-contact"
                | "propose-agreement"
                | "respond-agreement"
                | "set-government"
                | "set-science-rate"
                | "set-public-works-rate"
                | "set-social-policy"
                | "set-readiness"
                | "round-complete"
                | "set-research"
                | "move"
                | "disband"
                | "embark"
                | "disembark"
                | "gift-unit"
                | "pirate-trade"
                | "space-launch"
                | "fortify"
                | "found-city"
                | "army-create"
                | "army-join"
                | "army-leave"
                | "combat"
                | "nuclear-attack"
                | "establish-embassy"
                | "soothsaying"
                | "cause-unhappiness"
                | "advertise"
                | "incite-revolution"
                | "indulgence-sales"
                | "slave-uprising"
                | "throw-party"
                | "steal-technology"
                | "terraform"
                | "build-improvement"
                | "cancel-terraform"
                | "queue-production"
                | "cancel-production"
                | "rush-buy"
                | "set-specialists"
                | "create-trade-route"
                | "leave"
                | "end-early"
                | "assassinate-ruler"
                | "bio-terror"
                | "bombard"
                | "convert-city"
                | "create-franchise"
                | "create-park"
                | "expel"
                | "injoin"
                | "investigate-city"
                | "nano-terror"
                | "plague"
                | "plant-nuke"
                | "reform"
                | "settler-slave-raid"
                | "slave-raid"
                | "sue"
                | "underground-railway"
                | "upgrade-unit"
                | "pillage"
                | "edit-production"
                | "sleep"
                | "wake"
                | "rename-city"
                | "disband-city"
                | "set-governor"
                | "set-research-goal"
                | "set-movement-order"
                | "cancel-movement-order"
        )
    }
}

/// Research facts belonging to the authenticated player's nation.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Research {
    /// Already discovered canonical advances.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub advances: Vec<String>,
    /// Current canonical research goal, empty if none.
    #[serde(default)]
    pub target_id: String,
    /// Persistent future goal, distinct from the current target.
    #[serde(default)]
    pub goal_id: String,
    /// Effective current research estimate.
    #[serde(default)]
    pub forecast: Option<super::v2::Forecast>,
    /// Snapshot-owned estimates for each offered candidate, never command tokens.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub candidate_forecasts: Vec<super::v2::ResearchCandidateForecast>,
    /// Authoritative accumulated research.
    #[serde(default)]
    pub progress: i64,
    /// Currently available canonical goals.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub available: Vec<String>,
}

/// Management data flattened into the viewer snapshot, not another envelope.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct ServerInterface {
    /// Explicit authenticated player identity; presence/null must not become legacy guessing.
    #[serde(default,deserialize_with="super::roster::present")]
    pub viewer_player_id:Option<Value>,
    /// Public persisted participant identities/palette indices; never foreign intelligence.
    #[serde(default,deserialize_with="super::roster::present")]
    pub players:Option<Value>,
    /// Bound own native roster observation; never executable source authority.
    #[serde(default)]
    pub native_physical_order:Option<Value>,
    /// Actions authorized by the engine for this exact revision/viewer.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub legal_actions: Vec<LegalAction>,
    /// Current research and available goals.
    #[serde(default)]
    pub research: Option<Research>,
    /// Runtime content definitions; optional for older servers.
    #[serde(default)]
    pub rules: Option<shared_json::SharedJson>,
    /// Authoritative city accounting reports; never locally simulated.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub city_reports: Vec<Value>,
    /// Viewer-exposed route accounting.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub trade_routes: Vec<Value>,
    /// Players whose embassy information is available.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub embassy_player_ids: Vec<String>,
    /// Authoritative open/queued/closed planning state.
    #[serde(default)]
    pub planning_status: String,
    /// Revision-bound committed public scheduler context, not live resolution.
    #[serde(default)]
    pub turn_context: Option<super::observations::TurnContext>,
    /// Explicit protocol version and capability decisions.
    #[serde(default)]
    pub contract: Option<super::v2::Contract>,
    /// Public extents independent of discovered cells.
    #[serde(default)]
    pub world: Option<super::v2::World>,
    /// Public global history/trigger pair, scoped to this snapshot only.
    #[serde(default)]
    pub global_pollution: Option<super::v2::GlobalPollution>,
    /// Pinned authoritative date, if available.
    #[serde(default)]
    pub calendar: Option<super::v2::Calendar>,
    /// Shape authorization, never a hidden outcome prediction.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub action_intents: Vec<LegalAction>,
    /// Owner-private retained journeys.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub movement_orders: Vec<super::v2::MovementOrder>,
    /// Private semantic results with stable IDs.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub notifications: Vec<super::v2::Notification>,
    /// Actual own-nation completed-turn samples.
    #[serde(default, deserialize_with = "deserialize_nullable_vec")]
    pub statistics: Vec<super::v2::Statistics>,
}

impl ServerInterface {
    /// Capabilities are opt-in and do not replace per-entity authorization.
    #[must_use]
    pub fn supports(&self, feature: &str) -> bool {
        self.contract.as_ref().is_some_and(|contract| {
            contract.version == 2 && contract.features.get(feature) == Some(&true)
        })
    }

    /// Exact currently authorized closeout; waiting and terminal snapshots have none.
    #[must_use]
    pub fn end_turn(&self) -> Option<&LegalAction> {
        self.legal_actions.iter().find(|action| {
            matches!(action.route.as_str(), "round-complete" | "pass")
                && action
                    .payload
                    .as_object()
                    .is_some_and(serde_json::Map::is_empty)
        })
    }

    /// Resolves a legal action without substituting another entity or target.
    #[must_use]
    pub fn action(&self, route: &str, entity: &str, target: Option<&str>) -> Option<&LegalAction> {
        self.legal_actions.iter().find(|action| {
            action.route == route
                && action.entity_id == entity
                && target.is_none_or(|id| action.target_id == id)
        })
    }
}
