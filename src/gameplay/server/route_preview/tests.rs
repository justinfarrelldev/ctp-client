//! Exact current read schema and binding/privacy/status regression matrix, no IO.
use super::{ASSUMPTION,Forecast,Response,Scope,Status,VERSION};
use crate::gameplay::{model::MapPoint,server::ServerProjection};
use core::sync::atomic::AtomicBool;
use serde_json::{Value,json};

/// Public five-by-three detour, source grammar only; no copied planner implementation.
fn viewer()->ServerProjection {
    let tiles:Vec<_>=(0_u16..5_u16).flat_map(|x|(0_u16..3_u16).map(move|y|json!({"id":format!("t{x}-{y}"),"x":x,"y":y,"terrain":"TERRAIN_PLAINS","stale":false,"planning":{"cost":100_i64,"domains":["land"],"accessible":true}}))).collect();
    serde_json::from_value(json!({"revision":7_i64,"turn":2_u32,"viewer_player_id":"account-7","contract":{"version":2_u32,"features":{"unit_route_preview":true}},"world":{"min_x":0_u16,"min_y":0_u16,"width":5_u16,"height":3_u16,"wrap_x":false,"wrap_y":false},"rules":{"content_hash":"pin","movement":{"retail_movement_version":1_u8}},"tiles":tiles,"units":[{"id":"mover","owner_id":"account-7","type_id":"UNIT_WARRIOR","tile_id":"t0-1","movement":200_i16,"max_movement":300_i16,"first_move":true}]})).expect("literal current authorized route input")
}
/// Actual versioned result body returned directly by serveRoutePreview, no receipt wrapper.
fn response()->Value {json!({"version":VERSION,"player_id":"account-7","unit_id":"mover","member_ids":["mover"],"revision":7_i64,"content_hash":"pin","turn":2_u32,"origin_tile_id":"t0-1","target_x":4_u16,"target_y":1_u16,"status":"complete","assumption":ASSUMPTION,"legs":[{"tile_id":"t1-0","x":1_u16,"y":0_u16,"owner_turn_offset":0_u32},{"tile_id":"t2-0","x":2_u16,"y":0_u16,"owner_turn_offset":0_u32},{"tile_id":"t3-0","x":3_u16,"y":0_u16,"owner_turn_offset":1_u32},{"tile_id":"t4-1","x":4_u16,"y":1_u16,"owner_turn_offset":1_u32}]})}
/// Real decoder/validator, never a service or local movement-rule oracle.
fn validate(viewer:&ServerProjection,body:Value)->Result<Forecast,crate::gameplay::GameplayError> {serde_json::from_value::<Response>(body).map_err(|error|crate::gameplay::runtime_error(error.to_string()))?.validate(Scope::capture(44_i64,71_i64,viewer,"mover",MapPoint::new(4_u16,1_u16))?,&AtomicBool::new(false))}
#[test]
fn route_read_request_is_exact_six_fields_and_complete_reply_keeps_every_known_leg_and_offset() {
    let viewer=viewer();let scope=Scope::capture(44_i64,71_i64,&viewer,"mover",MapPoint::new(4_u16,1_u16)).expect("exact read context");assert_eq!(scope.path(),"/game/44/route-preview","read endpoint, never command route");assert_eq!(serde_json::from_str::<Value>(&scope.query().encoded().expect("bounded query")).expect("JSON"),json!({"session_id":71_i64,"expected_revision":7_i64,"content_hash":"pin","unit_id":"mover","target_x":4_u16,"target_y":1_u16}),"no client actor/controller/army/source/command/idempotency/RNG metadata");
    let forecast=validate(&viewer,response()).expect("actual known detour");assert_eq!(forecast.status(),Status::Complete,"explicit status");assert_eq!(forecast.steps().iter().map(|step|(step.point,step.owner_turn_offset)).collect::<Vec<_>>(),vec![(MapPoint::new(1_u16,0_u16),0_u32),(MapPoint::new(2_u16,0_u16),0_u32),(MapPoint::new(3_u16,0_u16),1_u32),(MapPoint::new(4_u16,1_u16),1_u32)],"do not discard intermediate route points or infer turns from local costs");assert_eq!(forecast.scope(),&scope,"exact originating data binding");
}
#[test]
fn partial_unknown_blocked_and_early_unavailable_remain_distinct_without_invented_legs() {
    let mut viewer=viewer();viewer.tiles.iter_mut().find(|tile|tile.id=="t4-1").expect("target").stale=true;
    let mut partial=response();partial["status"]=json!("partial");partial["legs"].as_array_mut().expect("legs").pop();assert_eq!(validate(&viewer,partial).expect("known frontier").status(),Status::Partial,"known prefix only");
    let mut unknown=response();unknown["status"]=json!("unknown");unknown["legs"]=json!([]);assert_eq!(validate(&viewer,unknown.clone()).expect("unknown").status(),Status::Unknown,"missing route is not blocked");viewer.tiles.iter_mut().find(|tile|tile.id=="t4-1").expect("target").stale=false;unknown["status"]=json!("blocked");assert_eq!(validate(&viewer,unknown.clone()).expect("known blocked").status(),Status::Blocked,"explicit known planner result");
    unknown["status"]=json!("unavailable");unknown["origin_tile_id"]=json!("");unknown["member_ids"]=json!([]);assert_eq!(validate(&viewer,unknown).expect("early ended/resolving/unsupported dependency result").status(),Status::Unavailable,"early placeholders are not a route or a false zero-turn forecast");
}
#[test]
fn route_forecasts_reject_stale_foreign_scope_hidden_hops_bad_turns_and_conflicting_statuses() {
    for mode in 0_u8..23_u8 {
        let mut viewer=viewer();let mut body=response();
        match mode {
            0_u8=>body["version"]=json!("future"),1_u8=>body["assumption"]=json!("promised-execution"),2_u8=>body["revision"]=json!(8_i64),3_u8=>body["content_hash"]=json!("other-pin"),4_u8=>body["turn"]=json!(3_u32),5_u8=>body["player_id"]=json!("foreign"),6_u8=>body["unit_id"]=json!("other"),7_u8=>body["army_id"]=json!("other-army"),8_u8=>body["member_ids"]=json!(["mover","mover"]),9_u8=>body["member_ids"]=json!(["foreign"]),10_u8=>body["origin_tile_id"]=json!("t1-1"),11_u8=>body["target_x"]=json!(3_u16),12_u8=>body["legs"][0_usize]["tile_id"]=json!("hidden"),13_u8=>body["legs"][0_usize]["x"]=json!(2_u16),14_u8=>body["legs"][0_usize]["owner_turn_offset"]=json!(2_u32),15_u8=>body["legs"][3_usize]["owner_turn_offset"]=json!(0_u32),16_u8=>{let last=body["legs"][0_usize].clone();body["legs"][3_usize]=last;},17_u8=>viewer.tiles.iter_mut().find(|tile|tile.id=="t2-0").expect("known cell").stale=true,18_u8=>viewer.tiles.iter_mut().find(|tile|tile.id=="t2-0").expect("known cell").planning=None,19_u8=>body["status"]=json!("partial"),20_u8=>body["status"]=json!("unavailable"),21_u8=>body["status"]=json!("blocked"),_=>body["legs"]=json!([]),
        }
        assert!(validate(&viewer,body).is_err(),"mode{mode}: no scope/geometry/privacy/status/turn substitution");
    }
}
#[test]
fn route_query_accepts_zero_revision_coordinates_but_never_disabled_or_foreign_read_contexts() {
    let mut viewer=viewer();viewer.revision=0_i64;let scope=Scope::capture(44_i64,71_i64,&viewer,"mover",MapPoint::new(0_u16,0_u16)).expect("zero is a real revision/coordinate");assert_eq!(serde_json::from_str::<Value>(&scope.query().encoded().expect("query")).expect("JSON")["expected_revision"],0_i64,"do not turn zero into unavailable/default epoch");
    viewer.interface.contract.as_mut().expect("contract").features.insert("unit_route_preview".to_owned(),false);assert!(Scope::capture(44_i64,71_i64,&viewer,"mover",MapPoint::new(0_u16,0_u16)).is_err(),"do not flip working/unadvertised server capability locally");viewer.interface.contract.as_mut().expect("contract").features.insert("unit_route_preview".to_owned(),true);viewer.units[0_usize].owner_id="foreign".to_owned();assert!(Scope::capture(44_i64,71_i64,&viewer,"mover",MapPoint::new(0_u16,0_u16)).is_err(),"no foreign read subject");
}
#[test]
fn native_route_membership_requires_bound_complete_own_physical_observation_not_army_mirrors() {
    let mut viewer=viewer();viewer.units[0_usize].facts["army_id"]=json!("army");let mut second=viewer.units[0_usize].clone();second.id="p2".to_owned();viewer.units.push(second);viewer.interface.rules.as_mut().expect("rules")["native_army_roster_version"]=json!("ctp2-source-actor-armies-v1");
    let observation=json!({"game_id":44_i64,"revision":7_i64,"sequence":0_i64,"turn":2_u32,"version":"ctp2-source-physical-rosters-v1","player_id":"account-7","rules_hash":"pin","catalog_hash":"catalog","unit_ids":["p2","mover"],"armies":[{"army_id":"army","member_order_version":"ctp2-2003-army-member-order-v1","unit_ids":["p2","mover"]}],"cells":[],"cargo":[]});viewer.interface.native_physical_order=Some(observation.clone());let mut body=response();body["army_id"]=json!("army");body["member_ids"]=json!(["mover","p2"]);assert_eq!(validate(&viewer,body.clone()).expect("complete own observed cohort").steps().len(),4_usize,"known complete native group can forecast without claiming source/command authority");
    for mode in 0_u8..7_u8 {
        viewer.interface.native_physical_order=Some(observation.clone());let record=viewer.interface.native_physical_order.as_mut().expect("observation");match mode {0_u8=>record["revision"]=json!(8_i64),1_u8=>record["rules_hash"]=json!("other"),2_u8=>record["unit_ids"]=json!(["mover"]),3_u8=>record["armies"][0_usize]["unit_ids"]=json!(["mover"]),4_u8=>record["armies"][0_usize]["member_order_version"]=json!("unknown"),5_u8=>record["game_id"]=json!(45_i64),_=>viewer.interface.native_physical_order=None}assert!(validate(&viewer,body.clone()).is_err(),"mode{mode}: mirrors or stale/incomplete observation cannot certify complete forecast");
    }
    let mut unavailable=body;unavailable["status"]=json!("unavailable");unavailable["member_ids"]=json!([]);unavailable["legs"]=json!([]);assert_eq!(validate(&viewer,unavailable).expect("explicit missing-roster result").status(),Status::Unavailable,"no fake blocked route or empty complete roster");
}

#[test]
fn route_decoder_rejects_missing_null_duplicate_and_negative_required_observations() {
    let baseline=response();let text=serde_json::to_string(&baseline).expect("wire");
    for malformed_text in [text.replacen("\"version\":", "\"version\":\"duplicate\",\"version\":",1_usize),text.replacen("\"owner_turn_offset\":0","\"owner_turn_offset\":-1",1_usize),text.replacen("\"legs\":[","\"legs\":null,\"ignored\":[",1_usize)] {assert!(serde_json::from_str::<Response>(&malformed_text).is_err(),"required route observations never default malformed values");}
    let mut absent=baseline;absent.as_object_mut().expect("body").remove("revision");assert!(serde_json::from_value::<Response>(absent).is_err(),"revision is required, not zero-defaulted");
    assert!(serde_json::from_value::<Response>(response()).expect("response").validate(Scope::capture(44_i64,71_i64,&viewer(),"mover",MapPoint::new(4_u16,1_u16)).expect("scope"),&AtomicBool::new(true)).is_err(),"cancelled observation cannot publish a path");
}
