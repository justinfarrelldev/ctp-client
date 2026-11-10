//! Complete own observation binding, never canonical command/source authority.
use super::{BTreeSet,ServerProjection};
use serde_json::Value;

/// Mirror the actual observation completeness contract, not movement mask/budget rules.
pub(super) fn known(viewer:&ServerProjection,game:i64,player:&str,army:&str,members:&[String])->bool {
    let Some(rules)=viewer.interface.rules.as_ref() else {return false;};
    let version=rules["native_army_roster_version"].as_str().unwrap_or_default();if version.is_empty() {return true;}
    /* visibility/route_preview.go::snapshotRoutePreviewRoster binds an OWN
     * observation, not executable native source work. Source actor-armies and
     * physical-rosters versions plus complete member IDs prevent a copied
     * Unit.ArmyID mirror from certifying an incomplete native forecast cohort.
     */
    if version!="ctp2-source-actor-armies-v1" {return false;}
    let Some(observation)=viewer.interface.native_physical_order.as_ref() else {return false;};
    if observation["game_id"].as_i64()!=Some(game)||observation["version"]!="ctp2-source-physical-rosters-v1"||observation["revision"].as_i64()!=Some(viewer.revision)||observation["turn"].as_u64()!=Some(u64::from(viewer.turn))||observation["player_id"].as_str()!=Some(player)||observation["rules_hash"]!=rules["content_hash"] {return false;}
    let Some(unit_ids)=ids(&observation["unit_ids"]) else {return false;};let own:BTreeSet<_>=viewer.units.iter().filter(|unit|unit.owner_id==player).map(|unit|unit.id.as_str()).collect();if own.len()!=viewer.units.iter().filter(|unit|unit.owner_id==player).count()||unit_ids!=own {return false;}
    let Some(armies)=observation["armies"].as_array() else {return false;};let mut names=BTreeSet::new();let mut grouped=BTreeSet::new();let mut selected=None;
    for row in armies {
        let Some(name)=row["army_id"].as_str().filter(|id|!id.is_empty()&&names.insert(*id)) else {return false;};
        if row["member_order_version"]!="ctp2-2003-army-member-order-v1" {return false;}
        let Some(member_ids)=ids(&row["unit_ids"]).filter(|ids|!ids.is_empty()&&ids.len()<=12_usize) else {return false;};
        if member_ids.iter().any(|id|!own.contains(id)||!grouped.insert(*id)) {return false;}
        if name==army {selected=Some(member_ids);}
    }
    selected.is_some_and(|ids|ids.into_iter().eq(members.iter().map(String::as_str)))
}
/// Unique exact nonempty opaque IDs; explicit missing/null is not an empty complete roster.
fn ids(value:&Value)->Option<BTreeSet<&str>> {
    let values=value.as_array()?;let mut ids=BTreeSet::new();for item in values {let id=item.as_str().filter(|id|!id.is_empty())?;if !ids.insert(id) {return None;}}Some(ids)
}
