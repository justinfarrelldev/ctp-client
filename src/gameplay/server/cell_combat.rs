//! Versioned whole-cell quote binding; never a second combat engine.
use super::{ServerProjection,ServerUnitProjection,interface::LegalAction};

/// Exact server-owned cell/admission contracts, not client-selected rules pins.
const VERSION:&str="ctp2-cell-combat-v1";
/// Explicit legacy admission is forwarded only when present in the quote.
const ADMISSION:&str="ctp2-legacy-cell-admission-v1";

/// New-shape detection also quarantines malformed or unknown versioned quotes.
pub(in crate::gameplay) fn versioned(action:&LegalAction)->bool {
    ["combat_version","target_tile_id","attacker_unit_id","admission_version"].iter().any(|field|action.payload.get(*field).is_some())
}
/// Binds actor metadata to the selected own physical subject, without forming it.
pub(in crate::gameplay) fn subject(action:&LegalAction,unit:&ServerUnitProjection)->bool {
    action.payload["attacker_army_id"].as_str().filter(|id|!id.is_empty()).map_or_else(||action.payload["attacker_unit_id"].as_str()==Some(unit.id.as_str())&&action.entity_id==unit.id,|army|action.entity_id==army&&unit.facts["army_id"].as_str()==Some(army))
}
/* Read-only server docs/cell-combat-contract.md and visibility.go::combatActions
 * /engine/cell_combat_command.go::prepareCellCombatTarget bind ONE actor to a
 * target TILE and preflight the complete private battlefield. Do not inspect
 * defender memberships, invent admission/legacy-cell-army IDs, or reimplement
 * armor/HP/rules/RNG eligibility. Metadata/shape/current viewer checks only.
 */
/// Central guard also binds old pair payloads to their advertised metadata.
pub(in crate::gameplay) fn permitted(viewer:&ServerProjection,action:&LegalAction)->bool {
    if versioned(action) {return valid(viewer,action);}
    action.route=="combat"&&super::commands::shape(&action.payload,&["attacker_army_id","defender_army_id"],&[])&&!action.entity_id.is_empty()&&!action.target_id.is_empty()&&action.payload["attacker_army_id"].as_str()==Some(action.entity_id.as_str())&&action.payload["defender_army_id"].as_str()==Some(action.target_id.as_str())
}
/// Rejects malformed advertisements before they can authorize any client origin.
pub(in crate::gameplay) fn valid(viewer:&ServerProjection,action:&LegalAction)->bool {
    if action.route!="combat"||action.command!="combat"||action.payload["combat_version"].as_str()!=Some(VERSION) {return false;}
    let army=action.payload["attacker_army_id"].as_str().filter(|id|!id.is_empty());let unit=action.payload["attacker_unit_id"].as_str().filter(|id|!id.is_empty());
    if army.is_some()==unit.is_some() {return false;}
    let actor=if army.is_some() {"attacker_army_id"}else{"attacker_unit_id"};
    if !super::commands::shape(&action.payload,&["combat_version",actor,"target_tile_id"],&["admission_version"]) {return false;}
    if action.payload.get("admission_version").is_some_and(|value|value.as_str()!=Some(ADMISSION)) {return false;}
    if action.target_id.is_empty()||action.payload["target_tile_id"].as_str()!=Some(action.target_id.as_str())||!viewer.tiles.iter().any(|tile|tile.id==action.target_id&&!tile.stale) {return false;}
    let Some(owner)=viewer.interface.viewer_player_id.as_ref().and_then(serde_json::Value::as_str).filter(|id|!id.is_empty()) else{return false;};
    viewer.units.iter().any(|source|source.owner_id==owner&&subject(action,source)&&source.facts["transport_id"].as_str().is_none_or(str::is_empty)&&source.facts["in_space"].as_bool()!=Some(true)&&viewer.tiles.iter().any(|tile|tile.id==source.tile_id&&!tile.stale))
}
