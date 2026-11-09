//! Original owner-only production voices, after authoritative publication only.
use crate::gameplay::{audio::{GameplaySound,SoundRequest},server::{ServerProjection,ServerCityProjection},ui_model::InGameUiModel};
use alloc::collections::{BTreeMap,BTreeSet};

/* Released ctp2_source/ctp2_code/gs/gameobj/bldque.cpp::BuildQueue::BuildFront
 * (around558–590) plays GAMESOUNDS_BUILDING_COMPLETE after successful unit,
 * building, wonder or endgame construction; continuous conversion is not built.
 * InsertTail/InsertBefore (around1020/1120) play BUILDING_STARTED only when
 * inserting into an EMPTY queue. Both are SOUNDTYPE_VOICE for visible owner.
 * sound/gamesounds.cpp and installed default/gamedata/sounds.txt map these to
 * SOUND_ID_BUILDING_COMPLETE/GUSV00A.WAV and BUILDING_STARTED/GUSV00-1A.WAV.
 * editqueue.ldl::EditQueue.ItemsBox.AddButton -> EditQueue::AddItem owns input;
 * no sound on speculative clicks/rush payment. Preserve original voice-volume
 * classification and existing source UI/scale. Server presentation.go::
 * productionNotification emits stable own production.completed identities;
 * visibility.go::CityProjection queue,omitempty omits known empty own queues.
 */
/// Emit only newer own observations; duplicate receipt/SSE event IDs stay silent.
pub(super) fn received(old:&ServerProjection,new:&ServerProjection,ui:&mut InGameUiModel) {
    let Some(owner)=new.interface.viewer_player_id.as_ref().and_then(serde_json::Value::as_str).filter(|owner|!owner.is_empty()) else {return;};
    if new.revision<=old.revision||old.interface.viewer_player_id.as_ref().and_then(serde_json::Value::as_str)!=Some(owner) {return;}
    if new.interface.planning_status!="queued" {
        let previous_cities=index(&old.cities);let current=index(&new.cities);
        for (id,candidate) in current {
            let Some(city)=candidate.filter(|city|city.owner_id==owner&&!city.stale) else {continue;};
            let Some(previous)=previous_cities.get(id).copied().flatten().filter(|prior|prior.owner_id==owner&&!prior.stale) else {continue;};
            let empty=previous.facts.get("queue").is_none_or(|queue|queue.is_null()||queue.as_array().is_some_and(Vec::is_empty));
            if empty&&city.facts["queue"].as_array().is_some_and(|queue|!queue.is_empty()) {
                ui.sound_requests.push(SoundRequest::Game(GameplaySound::ProductionStarted));
            }
        }
    }
    let prior:BTreeSet<_>=old.interface.notifications.iter().map(|notice|notice.id.as_str()).collect();
    let mut emitted=BTreeSet::new();
    for notice in &new.interface.notifications {
        if notice.kind=="production.completed"&&notice.player_id==owner&&!notice.id.is_empty()&&!notice.city_id.is_empty()&&!notice.content_id.is_empty()
            && notice.turn>=old.turn&&notice.turn<=new.turn&&notice.turn>0_u32&&!prior.contains(notice.id.as_str())&&emitted.insert(notice.id.as_str())
        {ui.sound_requests.push(SoundRequest::Game(GameplaySound::ProductionComplete));}
    }
}
/// Duplicate city identities are unavailable, never last-record-wins sound events.
fn index(cities:&[ServerCityProjection])->BTreeMap<&str,Option<&ServerCityProjection>> {
    let mut result=BTreeMap::new();
    for city in cities {result.entry(city.id.as_str()).and_modify(|entry|*entry=None).or_insert(Some(city));}
    result
}
