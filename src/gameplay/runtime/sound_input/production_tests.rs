//! Fileless current production events/queue observations; no device or service writes.
use super::{received,tests::state};
use crate::gameplay::{audio::SoundRequest,ui_model::InGameUiModel};
use serde_json::json;

/// Count an original symbolic cue without inventing a recording or playing a device.
fn count(ui:&InGameUiModel,key:&str)->usize {
    ui.sound_requests.iter().filter(|request|matches!(request,&&SoundRequest::Game(sound) if sound.database_key()==key)).count()
}

#[test]
fn production_completed_uses_exact_fresh_own_event_once_and_never_queue_shrink_or_rush_payment() {
    for mode in 0_u8..10_u8 {
        let mut before=state(true,false);let mut after=before.clone();
        let viewer=after.viewer.as_mut().expect("viewer");viewer.revision=8_i64;
        let mut notice=json!({"id":"production:exact-event","player_id":"me","kind":"production.completed","turn":1_u32,"city_id":"city","tile_id":"a","content_id":"IMPROVE_GRANARY"});
        match mode {
            1=>notice["player_id"]=json!("foreign"),2=>notice["kind"]=json!("rush.paid"),3=>notice["id"]=json!(""),4=>notice["turn"]=json!(2_u32),5=>notice["content_id"]=json!(""),
            6=>before.viewer.as_mut().expect("old viewer").interface.notifications=vec![serde_json::from_value(notice.clone()).expect("already retained event")],
            8=>{notice["content_id"]=json!("UNIT_WARRIOR");notice["unit_id"]=json!("actual-unit");},9=>viewer.revision=7_i64,_=>{}
        }
        let event:crate::gameplay::server::v2::Notification=serde_json::from_value(notice).expect("authoritative owner event schema");
        viewer.interface.notifications=if mode==7_u8 {vec![event.clone(),event]}else{vec![event]};
        let mut ui=InGameUiModel::default();received(&before,&after,&mut ui);
        assert_eq!(count(&ui,"SOUND_ID_BUILDING_COMPLETE"),usize::from(matches!(mode,0_u8|7_u8|8_u8)),"exact completion mode{mode}");
        let initial=ui.sound_requests.clone();received(&after,&after,&mut ui);
        assert_eq!(ui.sound_requests,initial,"duplicate receipt cannot replay completion");
        let mut later=after.clone();later.viewer.as_mut().expect("later viewer").revision=9_i64;
        received(&after,&later,&mut ui);assert_eq!(ui.sound_requests,initial,"retained event IDs on newer snapshots never replay");
    }
    let mut before=state(true,false);before.viewer.as_mut().expect("viewer").cities[0_usize].facts["queue"]=json!([{"id":"IMPROVE_GRANARY"}]);
    let mut after=before.clone();let viewer=after.viewer.as_mut().expect("viewer");viewer.revision=8_i64;viewer.cities[0_usize].facts["queue"]=json!([]);viewer.cities[0_usize].rush_buy_quote=Some(serde_json::from_value(json!({"revision":8_i64,"status":"paid"})).expect("rush payment is not completion"));
    let mut ui=InGameUiModel::default();received(&before,&after,&mut ui);assert_eq!(count(&ui,"SOUND_ID_BUILDING_COMPLETE"),0_usize,"no event means no inferred completion from rush/queue effects");
}

#[test]
fn construction_started_handles_current_omitempty_empty_queue_and_rejects_unknown_or_unapplied_states() {
    for mode in 0_u8..11_u8 {
        let mut before=state(true,false);let old=before.viewer.as_mut().expect("viewer");
        match mode {
            0=>old.cities[0_usize].facts["queue"]=json!([]),1=>old.cities[0_usize].facts["queue"]=json!(null),
            3=>old.cities[0_usize].facts["queue"]=json!("unknown"),4=>old.cities[0_usize].facts["queue"]=json!([{"id":"UNIT_WARRIOR"}]),5=>old.cities[0_usize].owner_id="foreign".to_owned(),6=>old.cities[0_usize].stale=true,_=>{}
        }
        let mut after=before.clone();let new=after.viewer.as_mut().expect("new viewer");new.revision=8_i64;new.cities[0_usize].owner_id="me".to_owned();new.cities[0_usize].stale=false;new.cities[0_usize].facts["queue"]=json!([{"entry_id":"actual-head","id":"UNIT_WARRIOR","kind":"unit","cost":150_i64}]);
        match mode {7=>new.interface.planning_status="queued".to_owned(),8=>new.cities[0_usize].owner_id="foreign".to_owned(),9=>new.cities[0_usize].stale=true,10=>{new.interface.viewer_player_id=Some(json!("foreign"));},_=>{}}
        let mut ui=InGameUiModel::default();received(&before,&after,&mut ui);
        assert_eq!(count(&ui,"SOUND_ID_BUILDING_STARTED"),usize::from(mode<=2_u8),"start only at exact empty-to-active boundary mode{mode}");
        let initial=ui.sound_requests.clone();received(&after,&after,&mut ui);assert_eq!(ui.sound_requests,initial,"same received queue cannot start twice");
    }
}
