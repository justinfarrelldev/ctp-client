//! Repaired server append contract; public content existence is not city eligibility.
use super::{ServerCityProjection, ServerProjection, commands};
use alloc::collections::BTreeSet;
use serde_json::Value;

/// Complete atomic-append choices bound to the same current city/rules snapshot.
/// Absence, partial/unavailable, malformed rows and mismatches fail closed as a whole.
#[must_use]
pub(in crate::gameplay) fn items<'view>(viewer:&'view ServerProjection,city:&'view ServerCityProjection)->Option<&'view Vec<Value>> {
    if !viewer.interface.supports("production_options") || city.stale || !viewer.interface.legal_actions.iter().any(|action|action.route=="edit-production"&&action.entity_id==city.id) { return None; }
    let query=&city.facts["production_options"];
    let hash=viewer.interface.rules.as_ref()?["content_hash"].as_str().filter(|hash|!hash.is_empty())?;
    if query["revision"].as_i64()!=Some(viewer.revision)||query["city_id"].as_str()!=Some(city.id.as_str())||query["content_hash"].as_str()!=Some(hash)||query["operation"].as_str()!=Some("append")||query["status"].as_str()!=Some("complete") {return None;}
    let items=query["items"].as_array()?;
    let mut ids=BTreeSet::new();
    for item in items {
        let id=item["id"].as_str().filter(|id|!id.is_empty())?;
        if !ids.insert(id)||!commands::known_content(viewer,id)||!matches!(item["kind"].as_str(),Some("unit"|"building"|"wonder"|"capitalization"|"infrastructure"))||item["cost"].as_i64().is_none_or(|cost|cost<1_i64)||item.get("entry_id").is_some(){return None;}
    }
    Some(items)
}

/* Released ctp2_source/ctp2_code/ui/interface/EditQueue.cpp::UpdateChoiceLists
 * passes each candidate's full price to CityData.cpp::HowMuchLonger(cost),
 * independently of queue occupancy. Installed editqueue.ldl::eq_UnitItem.box.
 * Time/eq_BuildingWonderItem.box.Time keep their current style/geometry.
 * Server docs/production-candidate-forecasts.md and engine/
 * production_candidate_forecast.go provide exact adjusted cost/turns, inheriting
 * revision/city/content hash/operation from the COMPLETE authorized parent.
 * Never subtract head stock/rush funding or reconstruct difficulty/economy.
 */
/// Finite full-cost candidate estimate, bound to this viewer/city/turn/rules snapshot.
pub(in crate::gameplay) fn candidate_turns(viewer:&ServerProjection,city:&ServerCityProjection,id:&str)->Option<i64> {
    if !viewer.interface.supports("production_candidate_forecasts")||viewer.interface.viewer_player_id.as_ref().and_then(Value::as_str)!=Some(city.owner_id.as_str()) {return None;}
    let offered=items(viewer,city)?.iter().find(|item|item["id"].as_str()==Some(id))?;
    if !matches!(offered["kind"].as_str(),Some("unit"|"building"|"wonder")) {return None;}
    let forecast=&city.facts["production_options"]["candidate_forecasts"];
    if forecast["version"].as_str()!=Some("ctp2-production-candidate-forecasts-v1")
        || forecast["player_id"].as_str()!=Some(city.owner_id.as_str())||forecast["turn"].as_u64()!=Some(u64::from(viewer.turn))
        ||forecast["assumption"].as_str()!=Some("full-cost-at-current-effective-rate")
    {return None;}
    let rate=forecast["rate"].as_i64().filter(|rate|*rate>=0_i64)?;
    let mut rows=forecast["estimates"].as_array()?.iter().filter(|row|row["item_id"].as_str()==Some(id));
    let row=rows.next()?;
    if rows.next().is_some() {return None;}
    let cost=row["adjusted_cost"].as_i64().filter(|cost|*cost>=0_i64)?;
    let turns=row["turns"].as_i64().filter(|turns|*turns>=0_i64)?;
    match (forecast["status"].as_str()?,row["status"].as_str()?) {
        ("available","estimated") if rate>0_i64&&cost>0_i64&&turns>0_i64=>Some(turns),
        ("available"|"stalled","completed") if cost==0_i64&&turns==0_i64=>Some(0_i64),
        _=>None,
    }
}

/// New city candidate at this revision; legacy servers authorize only explicit actions.
#[must_use]
pub(in crate::gameplay) fn permits(viewer:&ServerProjection,city:&ServerCityProjection,id:&str)->bool {
    if viewer.interface.supports("production_options") {
        items(viewer,city).is_some_and(|items|items.iter().any(|item|item["id"].as_str()==Some(id)))
    }else{
        !city.stale&&viewer.interface.legal_actions.iter().any(|action|action.route=="queue-production"&&action.entity_id==city.id&&action.target_id==id&&action.payload["city_id"].as_str()==Some(city.id.as_str())&&action.payload["item"]["id"].as_str()==Some(id))
    }
}
