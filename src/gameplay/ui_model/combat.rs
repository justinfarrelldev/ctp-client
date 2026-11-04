//! Exact received army targets and shared pre-war approval.
use super::management::ManagerCommand;
use crate::gameplay::server::interface::LegalAction;
use crate::gameplay::model::{GameState, MapPoint, UnitId};

/// Exact current command body, shared by validation and immutable dialog choices.
fn command(state: &GameState, action: &LegalAction) -> Option<ManagerCommand> {
    let command = ManagerCommand { revision: state.viewer.as_ref()?.revision, route: action.route.clone(), payload: action.payload.clone() };
    command.valid_for(state).then_some(command)
}

/* Released ctp2_source/ctp2_code/gs/gameobj/Player.cpp::CreateUnit ->
 * InsertUnitReference creates GetNewArmy/GEV_AddUnitToArmy for a bare unit.
 * Legacy server games can instead expose an independent unit. visibility.go::
 * unitActions/projectedIndependentUnit advertises its exact army-create body;
 * engine/units.go::createArmy owns creation. Offer that explicit prerequisite,
 * never synthesize its ID or treat enqueue as an assigned army/combat quote.
 */
/// Received singleton preparation for this capable independent own unit only.
#[must_use]
pub fn formation(state: &GameState, unit: UnitId) -> Option<LegalAction> {
    let local = state.units.iter().find(|local| local.id == unit)?;
    let viewer = state.viewer.as_ref()?;
    let source = viewer.units.iter().find(|source| UnitId::from_server_id(&source.id) == unit)?;
    if !local.alive || local.owner != crate::gameplay::model::PlayerId::Human
        || source.facts["army_id"].as_str().is_some_and(|army| !army.is_empty())
        || source.facts["attack"].as_i64().is_none_or(|attack| attack <= 0_i64)
        || source.facts["transport_id"].as_str().is_some_and(|transport| !transport.is_empty()) { return None; }
    let mut candidates = viewer.interface.legal_actions.iter().filter(|action| {
        action.route == "army-create" && action.entity_id == source.id && action.http_supported()
            && action.payload["army_id"].as_str().is_some_and(|army| !army.is_empty())
            && action.payload["unit_ids"].as_array().is_some_and(|ids| ids.len() == 1_usize && ids[0].as_str() == Some(source.id.as_str()))
            && command(state, action).is_some()
    });
    let action = candidates.next()?;
    (!candidates.any(|other| other.payload != action.payload)).then(|| action.clone())
}

/* Released ArmyData.cpp::MoveIntoForeigner -> World::GetArmy collects the CELL
 * defenders; VerifyAttack owns treaty approval. Current server combatActions/
 * prepareArmyCombatTarget authorize individual army pairs, not a cell battle.
 * Distinct received defenders therefore require explicit choice, not NoMove or
 * a first-army guess. This adaptation does NOT certify retail full-garrison
 * resolution/capture. Identical member quotes coalesce; conflicting bodies
 * fail closed. Only fresh observed foreign occupants authorize these choices.
 */
/// Deduplicated received defender choices, or one explicit formation prerequisite.
#[must_use]
pub fn actions(state: &GameState, unit: UnitId, point: MapPoint) -> Vec<LegalAction> {
    let Some(viewer) = state.viewer.as_ref() else { return Vec::new(); };
    let Some(attacker) = viewer.units.iter().find(|source| UnitId::from_server_id(&source.id) == unit) else { return Vec::new(); };
    let Some(tile) = viewer.tiles.iter().find(|tile| tile.x == point.x && tile.y == point.y && !tile.stale) else { return Vec::new(); };
    let target_tile_id = tile.id.as_str();
    if let Some(action) = formation(state, unit) {
        let adjacent = crate::gameplay::model::topology::Topology::from_state(state).is_some_and(|topology| {
            state.units.iter().find(|source| source.id == unit).is_some_and(|source| topology.distance(source.position, point) == 1_u16)
        });
        return if adjacent && viewer.units.iter().any(|defender| defender.tile_id == target_tile_id && defender.owner_id != attacker.owner_id) { vec![action] } else { Vec::new() };
    }
    let Some(army) = attacker.facts["army_id"].as_str().filter(|army| !army.is_empty()) else { return Vec::new(); };
    let mut result: Vec<LegalAction> = Vec::new();
    for action in viewer.interface.legal_actions.iter().filter(|action| {
        action.route == "combat" && action.entity_id == army && action.http_supported()
            && viewer.units.iter().any(|defender| defender.tile_id == target_tile_id && defender.owner_id != attacker.owner_id && defender.facts["army_id"].as_str() == Some(action.target_id.as_str()))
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

/// Resolves a unique battle only; preparation/multiple armies require a chooser.
#[must_use]
pub fn target(state: &GameState, unit: UnitId, point: MapPoint) -> Option<ManagerCommand> {
    let candidates = actions(state, unit, point);
    let action = candidates.first().filter(|action| candidates.len() == 1_usize && action.route == "combat")?;
    command(state, action)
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
