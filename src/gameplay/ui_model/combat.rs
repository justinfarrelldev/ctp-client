//! Exact received army targets and shared pre-war approval.
use super::management::ManagerCommand;
use crate::gameplay::server::interface::LegalAction;
use crate::gameplay::model::{GameState, MapPoint, UnitId};

/// Exact received battle body, shared by cell validation and immutable enqueue.
fn command(state: &GameState, action: &LegalAction) -> Option<ManagerCommand> {
    let command = ManagerCommand { revision: state.viewer.as_ref()?.revision, route: action.route.clone(), payload: action.payload.clone() };
    command.valid_for(state).then_some(command)
}

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * UpdateOrderButtons/GiveOrder -> controlpanelwindow.cpp::BeginOrderDelivery
 * enters ORDER_PENDING, choosing a MAP CELL for Orders.txt::ORDER_ATTACK
 * (CanAttack/AttackPosition, slot1/upsi27). Context and toolbar share this gate;
 * received capability/input or an exact current quote permits targeting, not
 * execution. Player.cpp::InsertUnitReference assigns the retail singleton;
 * Attack must not add an army-setup wizard to compensate for legacy server state.
 * Existing controlpanel.ldl::UnitOrderButtonGrid.Order1 geometry/art is retained.
 */
/// Whether this exact own unit may enter pending cell targeting, without a dialog.
#[must_use]
pub fn can_target(state: &GameState, unit: UnitId) -> bool {
    if state.network != crate::gameplay::model::NetworkStatus::Ready { return false; }
    if !state.units.iter().any(|local| local.id == unit && local.alive && local.owner == crate::gameplay::model::PlayerId::Human) { return false; }
    let Some(viewer) = state.viewer.as_ref() else { return false; };
    let Some(source) = viewer.units.iter().find(|source| UnitId::from_server_id(&source.id) == unit) else { return false; };
    let Some(army) = source.facts["army_id"].as_str().filter(|army| !army.is_empty()) else { return false; };
    if source.facts["transport_id"].as_str().is_some_and(|transport| !transport.is_empty()) { return false; }
    viewer.interface.legal_actions.iter().any(|action| action.route == "combat" && action.entity_id == army && command(state, action).is_some())
        || (source.facts["attack"].as_i64().is_some_and(|attack| attack > 0_i64)
            && viewer.interface.action_intents.iter().chain(&viewer.interface.legal_actions).any(|action| {
                matches!(action.route.as_str(), "move" | "set-movement-order") && action.entity_id == source.id && action.http_supported()
            }))
}

/// Visible-only safeguard: different/unknown cell armies cannot authorize a pair battle.
fn cell_army<'projection>(viewer: &'projection crate::gameplay::server::ServerProjection, owner: &str, tile: &str) -> Option<&'projection str> {
    let mut defenders = viewer.units.iter().filter(|defender| defender.tile_id == tile && defender.owner_id != owner && defender.facts["transport_id"].as_str().is_none_or(str::is_empty));
    let army = defenders.next()?.facts["army_id"].as_str().filter(|army| !army.is_empty())?;
    (!defenders.any(|defender| defender.facts["army_id"].as_str() != Some(army))).then_some(army)
}

/* Released ctp2_source/ctp2_code/gs/gameobj/ArmyData.cpp::MoveIntoForeigner -> World::GetArmy collects the CELL
 * defenders; VerifyAttack owns treaty approval. Current server combatActions/
 * prepareArmyCombatTarget authorize individual army pairs, not a cell battle.
 * gs/gameobj/armyevent.cpp::BattleEvent -> ArmyData::Fight -> combatevent.cpp::
 * StartCombatEvent -> CTP2Combat.cpp::CTP2Combat fills/sorts the CELL defenders;
 * no player chooses a defender army. Until the server supports that contract,
 * reject known multi-army cells, even if only one pair quote is advertised.
 * Never infer hidden defenders, pick the first/strongest army, or chain battles.
 * One observed army can use the exact current pair quote; identical member
 * quotes coalesce. This visible-only guard is NOT full retail/hidden-cell parity.
 */
/// At most one deduplicated battle for the selected observed cell, never choices.
#[must_use]
pub fn actions(state: &GameState, unit: UnitId, point: MapPoint) -> Vec<LegalAction> {
    let Some(viewer) = state.viewer.as_ref() else { return Vec::new(); };
    let Some(attacker) = viewer.units.iter().find(|source| UnitId::from_server_id(&source.id) == unit) else { return Vec::new(); };
    let Some(tile) = viewer.tiles.iter().find(|tile| tile.x == point.x && tile.y == point.y && !tile.stale) else { return Vec::new(); };
    let target_tile_id = tile.id.as_str();
    let Some(defending) = cell_army(viewer, &attacker.owner_id, target_tile_id) else { return Vec::new(); };
    let Some(army) = attacker.facts["army_id"].as_str().filter(|army| !army.is_empty()) else { return Vec::new(); };
    let mut result: Vec<LegalAction> = Vec::new();
    for action in viewer.interface.legal_actions.iter().filter(|action| {
        action.route == "combat" && action.entity_id == army && action.http_supported()
            && action.target_id == defending
    }) {
        if action.payload["attacker_army_id"].as_str() != Some(army)
            || action.payload["defender_army_id"].as_str() != Some(action.target_id.as_str())
            || command(state, action).is_none() { return Vec::new(); }
        if let Some(existing) = result.iter().find(|existing| existing.target_id == action.target_id) {
            if existing.payload != action.payload { return Vec::new(); }
        } else { result.push(action.clone()); }
    }
    result
}

/// Resolves an exact cell attack only; multiple armies require server cell combat.
#[must_use]
pub fn target(state: &GameState, unit: UnitId, point: MapPoint) -> Option<ManagerCommand> {
    let candidates = actions(state, unit, point);
    let action = candidates.first().filter(|action| candidates.len() == 1_usize && action.route == "combat")?;
    command(state, action)
}

/* Released gs/gameobj/Player.cpp::InsertUnitReference assigns each singleton;
 * combatevent.cpp::StartCombatEvent collects the cell. Current server combat.go::
 * prepareArmyCombatTarget instead requires an existing attacker/defender pair.
 * These client-specific diagnostic strings have no retail LDL/string counterpart:
 * expose that contract gap, never describe the city as inherently illegal or
 * invent a defender/formation dialog to make a partial battle look supported.
 */
/// Explains missing server support without offering a non-retail workaround.
#[must_use]
pub fn unavailable_reason(state: &GameState, unit: UnitId, point: MapPoint) -> &'static str {
    let Some(viewer) = state.viewer.as_ref() else { return "No current server attack for this cell"; };
    let Some(source) = viewer.units.iter().find(|source| UnitId::from_server_id(&source.id) == unit) else { return "No current server attack for this cell"; };
    if source.facts["army_id"].as_str().is_none_or(str::is_empty) { return "Cannot attack: server has not assigned this unit an army"; }
    if let Some(tile) = viewer.tiles.iter().find(|tile| tile.x == point.x && tile.y == point.y && !tile.stale) {
        if cell_army(viewer, &source.owner_id, &tile.id).is_none() {
            return "Cannot attack: server whole-cell combat support is required for this stack";
        }
    }
    "No current server attack for this cell"
}

/// Missing diplomatic knowledge is never permission to skip approval.
#[must_use]
pub fn needs_confirmation(state: &GameState, command: &ManagerCommand) -> bool {
    if command.route != "combat" {
        return false;
    }
    let Some(viewer) = state.viewer.as_ref() else {
        return true;
    };
    let owner = viewer
        .units
        .iter()
        .find(|unit| unit.facts["army_id"].as_str() == command.payload["defender_army_id"].as_str())
        .map(|unit| unit.owner_id.as_str());
    !viewer
        .diplomacy
        .as_ref()
        .and_then(|diplomacy| diplomacy.facts["relations"].as_array())
        .is_some_and(|relations| {
            relations.iter().any(|relation| {
                relation["target_player_id"].as_str() == owner
                    && owner.is_some()
                    && relation["regard"].as_str() == Some("hotwar")
                    && relation["treaty"].as_str().is_none_or(str::is_empty)
            })
        })
}

/* Released ArmyData.cpp::VerifyAttack bypasses warnings only for enemies with
 * no ceasefire/pact violation. The server visibility.go::diplomaticRegard marks
 * actual Policy.Wars as hotwar; neutral/missing does not establish war. Current
 * combat.go starts war atomically; approval never mutates diplomacy locally.
 */
#[cfg(test)]
mod tests {
    use super::{needs_confirmation, target};
    use crate::gameplay::{
        model::{GameState, MapPoint, UnitId},
        server::ServerProjection,
    };
    use serde_json::json;

    /// Accurate viewer combatActions payload; no engine simulation or IO.
    fn state(regard: &str) -> GameState {
        let projection: ServerProjection = serde_json::from_value(json!({"revision":7_i64,"turn":2_u32,
            "tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":2_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],
            "units":[{"id":"warrior","owner_id":"human","tile_id":"a","army_id":"japan","type_id":"UNIT_WARRIOR"},{"id":"archer","owner_id":"america","tile_id":"b","army_id":"usa","type_id":"UNIT_ARCHER"}],
            "diplomacy":{"relations":[{"target_player_id":"america","regard":regard}]},
            "legal_actions":[{"route":"combat","entity_id":"japan","target_id":"usa","payload":{"attacker_army_id":"japan","defender_army_id":"usa"}}]
        })).expect("viewer DTO");
        GameState::from_server_projection(&projection, 2, 7)
    }

    #[test]
    fn dropped_foreign_unit_is_exact_combat_and_peace_requires_approval() {
        let state = state("neutral");
        let command = target(
            &state,
            UnitId::from_server_id("warrior"),
            MapPoint::new(2, 1),
        )
        .expect("combat at foreign unit");
        assert_eq!(
            command.payload,
            json!({"attacker_army_id":"japan","defender_army_id":"usa"}),
            "exact army identities, not unit IDs"
        );
        assert!(
            needs_confirmation(&state, &command),
            "peace requires explicit approval"
        );
    }

    #[test]
    fn identical_army_quotes_are_one_target_but_conflicting_payloads_are_not() {
        let mut state = state("neutral");
        let unit = UnitId::from_server_id("warrior");
        let point = MapPoint::new(2, 1);
        let expected = target(&state, unit, point).expect("single target");
        let viewer = state.viewer.as_mut().expect("viewer");
        let quote = viewer.interface.legal_actions[0].clone();
        viewer.interface.legal_actions.push(quote);
        assert_eq!(target(&state, unit, point), Some(expected), "per-unit duplicate quotes cannot make one defender ambiguous");
        state.viewer.as_mut().expect("viewer").interface.legal_actions[1].payload["defender_army_id"] = json!("different-army");
        assert!(target(&state, unit, point).is_none(), "conflicting quoted bodies are not equivalent commands");
    }

    #[test]
    fn combat_conflicting_bodies_are_rejected_in_either_advertisement_order() {
        for reverse in [false, true] {
            let mut state = state("neutral");
            let viewer = state.viewer.as_mut().expect("viewer");
            let mut bad = viewer.interface.legal_actions[0].clone();
            bad.payload["defender_army_id"] = json!("unobserved-army");
            viewer.interface.legal_actions.push(bad);
            if reverse { viewer.interface.legal_actions.reverse(); }
            assert!(super::actions(&state, UnitId::from_server_id("warrior"), MapPoint::new(2, 1)).is_empty(), "conflicting bodies cannot authorize a partial chooser in reverse={reverse}");
        }
    }

    #[test]
    fn unavailable_and_ambiguous_drop_never_retargets_a_different_army() {
        let mut state = state("neutral");
        let unit = UnitId::from_server_id("warrior");
        let point = MapPoint::new(2, 1);
        state.viewer.as_mut().expect("viewer").tiles[1].stale = true;
        assert!(
            target(&state, unit, point).is_none(),
            "remembered cells cannot authorize attacks"
        );
        state.viewer.as_mut().expect("viewer").tiles[1].stale = false;
        let viewer = state.viewer.as_mut().expect("viewer");
        let mut defender = viewer.units[1].clone();
        defender.id = "other-archer".to_owned();
        defender.facts["army_id"] = json!("other-army");
        viewer.units.push(defender);
        let mut action = viewer.interface.legal_actions[0].clone();
        action.target_id = "other-army".to_owned();
        action.payload["defender_army_id"] = json!("other-army");
        viewer.interface.legal_actions.push(action);
        assert!(
            target(&state, unit, point).is_none(),
            "multiple armies need an explicit target, not first fallback"
        );
        state
            .viewer
            .as_mut()
            .expect("viewer")
            .interface
            .legal_actions
            .clear();
        assert!(
            target(&state, unit, point).is_none(),
            "cannot invent unavailable combat"
        );
    }

    #[test]
    fn war_bypasses_query_but_unknown_and_stale_never_auto_approve() {
        let mut state = state("hotwar");
        let command = target(
            &state,
            UnitId::from_server_id("warrior"),
            MapPoint::new(2, 1),
        )
        .expect("combat target");
        assert!(
            !needs_confirmation(&state, &command),
            "received hotwar permits attack"
        );
        state.viewer.as_mut().expect("viewer").diplomacy = None;
        assert!(
            needs_confirmation(&state, &command),
            "unknown diplomacy requires query"
        );
        state.viewer.as_mut().expect("viewer").revision += 1;
        assert!(
            !command.valid_for(&state),
            "approval cannot rebase captured revision"
        );
        assert!(
            target(
                &state,
                UnitId::from_server_id("archer"),
                MapPoint::new(1, 1)
            )
            .is_none(),
            "foreign attacker cannot be commanded"
        );
        assert!(
            target(
                &state,
                UnitId::from_server_id("warrior"),
                MapPoint::new(3, 1)
            )
            .is_none(),
            "no target inference"
        );
    }
}
