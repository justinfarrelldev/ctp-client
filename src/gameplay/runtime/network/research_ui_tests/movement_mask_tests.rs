//! Current source-mask observations/offers, never a client movement-rules kernel.
use super::{Harness,fixture};
use crate::gameplay::{model::{MapPoint,UnitId},runtime::{Camera,cursor::{CursorKind,cursor_for_frame},movement::begin_or_activate_unit_drag,selection::apply_finalized_move_path,authority::state_from_authority_projection},server::ServerProjection};
use serde_json::{Value,json};

/// Actual source permissions supplied independently of deliberately lossy sea/land domains.
pub(super) fn fixture_for(kind:&str,movement:u32,terrain:&str,cell:u32,exception:&str,quoted:bool)->Harness {
    let mut harness=fixture();let longship=kind=="UNIT_LONGSHIP";let ship=kind!="UNIT_NATIVE_LAND_ONLY";
    let mut source=json!({"movement":cell});if !exception.is_empty() {source[exception]=json!(true);}
    let mut viewer=json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"account-7","players":[{"id":"account-7","nation_id":"ROMAN","color_index":0_u8}],"contract":{"version":2_u32,"features":{"retained_movement_orders":true,"unit_route_preview":false}},"world":{"min_x":0_u16,"min_y":0_u16,"width":24_u16,"height":18_u16,"wrap_x":false,"wrap_y":false},"tiles":[{"id":"origin","x":5_u16,"y":5_u16,"terrain":if ship {"TERRAIN_WATER_SHALLOW"}else{"TERRAIN_PLAINS"}},{"id":"target","x":6_u16,"y":5_u16,"terrain":terrain,"stale":false,"planning":{"cost":100_i64,"domains":[if ship {"sea"}else{"land"}],"accessible":true,"source_movement":source}}],"units":[{"id":"mover","type_id":kind,"owner_id":"account-7","tile_id":"origin","domain":if ship {"sea"}else{"land"},"movement":if longship {300_i16}else{200_i16},"max_movement":if longship {300_i16}else{200_i16},"first_move":true,"cargo_capacity":if longship {2_u8}else{u8::from(ship)},"cargo_count":0_u8,"cargo_unit_ids":[]}],"rules":{"units":[{"id":kind,"mobility":{"version":"ctp2-2003-unit-mobility-v1","movement":movement,"sizes":if ship {4_u8}else{1_u8},"carry":if ship {3_u8}else{0_u8}}}]},"action_intents":[{"command":"set-movement-order","route":"set-movement-order","entity_id":"mover","payload":{"unit_id":"mover"},"fields":["unit_id","target_x","target_y"]}],"legal_actions":[]});
    if quoted {viewer["legal_actions"]=json!([{"command":"move-unit","route":"move","entity_id":"mover","target_id":"target","payload":{"unit_id":"mover","path":["target"]},"fields":["unit_id","path"]}]);}
    if exception=="own_city" {viewer["cities"]=json!([{"id":"port","owner_id":"account-7","tile_id":"target","name":"Port"}]);viewer["tiles"][1_usize]["planning"]["domains"]=json!(["land"]);}
    let viewer:ServerProjection=serde_json::from_value(viewer).expect("accurate current source-mask/offer projection");harness.state=state_from_authority_projection(&harness.authority,&viewer);harness.authority.session.projection=Some(viewer);harness.state.popups.clear();assert!(harness.state.select_unit(UnitId::from_server_id("mover")),"exact own mover");harness
}
#[test]
fn current_move_quote_removal_repaints_the_same_hover_without_claiming_a_route() {
    let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true);let (_camera,_cursor)=point(&mut harness);let quoted=crate::gameplay::runtime::render::movement::scene::Scene::capture(&harness.state,&harness.movement);let actions=core::mem::take(&mut harness.state.viewer.as_mut().expect("viewer").interface.legal_actions);let unavailable=crate::gameplay::runtime::render::movement::scene::Scene::capture(&harness.state,&harness.movement);assert!(quoted!=unavailable,"exact current immediate quote controls both path color/label and cursor, not a cached offer or destination intent");harness.state.viewer.as_mut().expect("viewer").interface.legal_actions=actions;assert!(crate::gameplay::runtime::render::movement::scene::Scene::capture(&harness.state,&harness.movement)==quoted,"same exact current permission restores identical paint facts");
}

#[test]
fn native_current_move_quote_changes_green_leg_pixels_without_inventing_turn_boxes() {
    let result=crate::gameplay::runtime::test_support::with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true);let (camera,_cursor)=point(&mut harness);let pointer=harness.ui.pointer.take();let creator=canvas.texture_creator();let mut textures=crate::gameplay::runtime::textures::GameplayTextures::with_creator_for_test(&creator);
        crate::gameplay::runtime::render::draw_frame(canvas,&mut textures,&harness.state,&harness.ui,&camera,&harness.movement,None).map_err(|error|error.to_string())?;let quoted=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
        harness.state.viewer.as_mut().ok_or("viewer")?.interface.legal_actions.clear();crate::gameplay::runtime::render::draw_frame(canvas,&mut textures,&harness.state,&harness.ui,&camera,&harness.movement,None).map_err(|error|error.to_string())?;let unavailable=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
        let green=|pixels:&[u8]|pixels.chunks_exact(4_usize).filter(|pixel|pixel[..3_usize]==[0_u8,255_u8,0_u8]).count();assert!(green(&quoted)>green(&unavailable),"literal green legal-step pixels disappear on quote removal while unit reticles/other drawing stay identical");harness.ui.pointer=pointer;assert_eq!(cursor_for_frame(&harness.state,&harness.ui,&harness.movement),CursorKind::Hand,"paint and actual cursor both return to unquoted/unknown, not false legal/blocked");Ok(())
    });assert!(result.is_ok(),"native current-quote leg feedback: {result:?}");
}

#[test]
fn movement_dispatch_does_not_rebase_a_rendered_quote_onto_a_different_authority_snapshot() {
    let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true);let (_camera,_cursor)=point(&mut harness);harness.authority.session.projection.as_mut().expect("authority snapshot").revision=8_i64;let id=UnitId::from_server_id("mover");apply_finalized_move_path(&mut harness.state,&mut harness.movement,Some(&mut harness.authority),id,&[MapPoint::new(6_u16,5_u16)]);assert_eq!(harness.jobs.as_ref().expect("inert worker").try_recv(),Err(std::sync::mpsc::TryRecvError::Empty),"old rendered admission must not silently acquire the authority's newer revision/context");assert_eq!(harness.movement.active_unit(),Some(id),"failed admission does not falsely retire manual targeting");
}

#[test]
fn malformed_duplicate_foreign_stale_pending_and_intent_only_move_offers_never_grant_green() {
    for mode in 0_u8..14_u8 {
        let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true);let (_camera,_cursor)=point(&mut harness);
        match mode {
            0_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions.clear(),
            1_u8=>{let viewer=harness.state.viewer.as_mut().expect("viewer");viewer.interface.legal_actions.push(viewer.interface.legal_actions[0_usize].clone());},
            2_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize].payload["unit_id"]=json!("foreign"),
            3_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize].payload["path"]=json!(["origin","target"]),
            4_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize].payload["unadvertised"]=json!(true),
            5_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize].entity_id="foreign".to_owned(),
            6_u8=>harness.state.viewer.as_mut().expect("viewer").interface.legal_actions[0_usize].target_id="other".to_owned(),
            7_u8=>harness.state.viewer.as_mut().expect("viewer").tiles[1_usize].stale=true,
            8_u8=>harness.state.viewer.as_mut().expect("viewer").units[0_usize].owner_id="foreign".to_owned(),
            9_u8=>harness.state.viewer.as_mut().expect("viewer").units[0_usize].facts["transport_id"]=json!("carrier"),
            10_u8=>harness.state.viewer.as_mut().expect("viewer").units[0_usize].facts["stale"]=json!(true),
            11_u8=>harness.state.network=crate::gameplay::model::NetworkStatus::Pending,
            12_u8=>{let viewer=harness.state.viewer.as_mut().expect("viewer");let duplicate=viewer.tiles[1_usize].clone();viewer.tiles.push(duplicate);},
            _=>harness.state.selected_unit=None,
        }
        assert_eq!(cursor_for_frame(&harness.state,&harness.ui,&harness.movement),CursorKind::Hand,"mode{mode}: no cached green or inferred blocked route from invalid current admission");
    }
}

#[test]
fn quoted_one_step_can_preview_but_an_unquoted_long_route_cannot_borrow_its_first_offer() {
    for long in [false,true] {
        let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true);let (camera,_cursor)=point(&mut harness);let id=UnitId::from_server_id("mover");let path=if long {vec![MapPoint::new(6_u16,5_u16),MapPoint::new(7_u16,5_u16)]}else{vec![MapPoint::new(6_u16,5_u16)]};apply_finalized_move_path(&mut harness.state,&mut harness.movement,Some(&mut harness.authority),id,&path);let request=harness.jobs.as_ref().expect("inert worker").try_recv().expect("one destination");assert_eq!(request.body["target_x"],if long {7_u16}else{6_u16},"still the exact requested destination, not first-offer auto execution");let unit=harness.state.units.iter().find(|unit|unit.id==id).expect("canonical mover");assert_eq!(harness.movement.actors.pose(unit,&camera,1000_u64).moving,!long,"only one current quoted step may preserve provisional responsiveness; a route forecast is still absent");assert_eq!(unit.position,MapPoint::new(5_u16,5_u16),"neither presentation case changes canonical position");
    }
}

/// All installed carrier names/capacities share the same literal offer path; no family allowlist.
#[test]
fn every_installed_carrier_uses_received_move_quotes_without_guessing_missing_mobility() {
    let bytes=std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2/ctp2_data/default/gamedata/Units.txt")).expect("read-only installed carrier metadata");let text=crate::gameplay::assets::text::decode(&bytes);let mut carriers=0_usize;
    for (kind,fields) in crate::gameplay::assets::database::scoped_records(&text) {
        let Some(capacity)=fields.child_field("CargoData","MaxCargo").and_then(|value|value.parse::<u8>().ok()).filter(|capacity|*capacity>0_u8) else {continue;};carriers=carriers.saturating_add(1_usize);let mut harness=fixture_for("UNIT_LONGSHIP",34_u32,"TERRAIN_PLAINS",1_u32,"own_city",true);let mut viewer=harness.authority.session.projection.take().expect("literal projection");kind.clone_into(&mut viewer.units[0_usize].type_id);viewer.units[0_usize].facts["cargo_capacity"]=json!(capacity);
        // An unavailable public mobility catalog is NOT a fabricated zero mask.
        // Literal adjacent execution authority still does not require local type rules.
        viewer.interface.rules=None;harness.state=state_from_authority_projection(&harness.authority,&viewer);harness.authority.session.projection=Some(viewer);harness.state.popups.clear();assert!(harness.state.select_unit(UnitId::from_server_id("mover")),"exact own carrier");let (_camera,cursor)=point(&mut harness);assert_eq!(cursor,CursorKind::Move,"{kind}: exact received own-city quote, not a client carrier/domain allowlist");assert_eq!(harness.state.viewer.as_ref().expect("viewer").units[0_usize].facts["cargo_capacity"],capacity,"{kind}: preserve exact observed capacity, no generic2 substitution");
    }assert_eq!(carriers,11_usize,"complete installed carrier inventory, including land/air/sea/space families");
}

/// Same real production gesture/cursor as native play, with no transport worker or service.
fn point(harness:&mut Harness)->(Camera,CursorKind) {
    let camera=Camera::centered_on_selected(&harness.state);assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(5_u16,5_u16)),"activate actual mover");let target=MapPoint::new(6_u16,5_u16);harness.movement.preview_path_to(&harness.state,target);harness.ui.hovered_tile=Some(target);harness.ui.pointer=Some(camera.tile_click_center_to_screen(target));let cursor=cursor_for_frame(&harness.state,&harness.ui,&harness.movement);(camera,cursor)
}
#[test]
fn source_mask_offers_not_lossy_domains_determine_current_movement_cursor() {
    for (kind,movement,terrain,cell,exception,quoted) in [
        ("UNIT_CATAMARAN",32_u32,"TERRAIN_WATER_SHALLOW",32_u32,"",true),
        ("UNIT_CATAMARAN",32_u32,"TERRAIN_WATER_DEEP",2_u32,"",false),
        ("UNIT_LONGSHIP",34_u32,"TERRAIN_WATER_DEEP",2_u32,"",true),
        ("UNIT_CATAMARAN",32_u32,"TERRAIN_WATER_DEEP",2_u32,"all_boats_deep_water",true),
        ("UNIT_CATAMARAN",32_u32,"TERRAIN_PLAINS",1_u32,"own_city",true),
        ("UNIT_NATIVE_LAND_ONLY",1_u32,"TERRAIN_MOUNTAIN",8_u32,"road",true),
    ] {
        let mut harness=fixture_for(kind,movement,terrain,cell,exception,quoted);let (_camera,cursor)=point(&mut harness);assert_eq!(cursor,if quoted {CursorKind::Move}else{CursorKind::Hand},"{kind}/{terrain}/{exception}: exact current quote or neutral unavailable forecast, never domain-derived permission/blanket ocean ban");
        let viewer=harness.state.viewer.as_ref().expect("viewer");assert_eq!(viewer.interface.rules.as_ref().expect("public rules")["units"][0_usize]["mobility"]["movement"],movement,"complete public masks preserved, not collapsed to sea");assert_eq!(viewer.units[0_usize].facts["cargo_capacity"],if kind=="UNIT_LONGSHIP" {2_u8}else{u8::from(kind=="UNIT_CATAMARAN")},"actual stock capacities remain distinct");
    }
}
#[test]
fn unquoted_retained_destination_enqueues_only_coordinates_without_predicting_a_route_step() {
    let mut harness=fixture_for("UNIT_CATAMARAN",32_u32,"TERRAIN_WATER_DEEP",2_u32,"",false);let (camera,_cursor)=point(&mut harness);let id=UnitId::from_server_id("mover");
    apply_finalized_move_path(&mut harness.state,&mut harness.movement,Some(&mut harness.authority),id,&[MapPoint::new(6_u16,5_u16)]);
    let request=harness.jobs.as_ref().expect("inert worker").try_recv().expect("one retained destination intent");assert_eq!(request.path,"/game/44/set-movement-order","not an invented immediate move or local path");let mut body=request.body;let object=body.as_object_mut().expect("envelope");let key=object.remove("idempotency_key").expect("retry identity");let command=object.remove("command_id").expect("command identity");let key=key.as_str().expect("opaque key");assert!(key.starts_with("set-movement-order-"),"actual producer namespace");assert_eq!(command,format!("ctp-client-{key}"),"command and idempotency identities stay coupled");assert_eq!(body,json!({"unit_id":"mover","target_x":6_u16,"target_y":5_u16,"expected_revision":7_i64,"session_id":71_i64}),"exact current retained input envelope, no locally computed route/cost/mask");
    let unit=harness.state.units.iter().find(|unit|unit.id==id).expect("canonical own unit");assert_eq!(unit.position,MapPoint::new(5_u16,5_u16),"pending destination does not move canonical ship");assert!(!harness.movement.actors.pose(unit,&camera,1000_u64).moving,"an unquoted straight destination is not permission to animate a ship through ocean before receipt");assert!(harness.movement.active_unit().is_none(),"one-intent selector still retires immediately");assert_eq!(harness.jobs.as_ref().expect("worker").try_recv(),Err(std::sync::mpsc::TryRecvError::Empty),"no guessed immediate move/follow-up");
}
#[test]
fn source_movement_observations_survive_typed_planning_without_becoming_local_rules() {
    let harness=fixture_for("UNIT_CATAMARAN",32_u32,"TERRAIN_WATER_DEEP",2_u32,"all_boats_deep_water",true);let viewer=harness.state.viewer.as_ref().expect("viewer");let planning=viewer.tiles[1_usize].planning.as_ref().expect("current public planning");
    assert_eq!(planning.facts["source_movement"],json!({"movement":2_u32,"all_boats_deep_water":true}),"complete current source observations survive typed planning with exact values, not lossy sea/land conversion");
    assert_eq!(viewer.interface.rules.as_ref().expect("public rules")["units"][0_usize]["mobility"]["version"],Value::String("ctp2-2003-unit-mobility-v1".to_owned()),"actual public version remains intact");
    for observation in [None,Some(Value::Null),Some(json!({"movement":0_u32})),Some(json!({"movement":127_u32,"own_city":true,"road":true,"all_boats_deep_water":true}))] {let mut raw=json!({"cost":100_i64,"domains":["sea"],"accessible":true,"future_observation":{"unknown":"retained"}});if let Some(value)=observation.as_ref() {raw["source_movement"]=value.clone();}let extension:crate::gameplay::server::interface::TilePlanning=serde_json::from_value(raw).expect("current extensible planning");assert_eq!(extension.facts.get("source_movement"),observation.as_ref(),"absent/null/known zero/complete flags never collapse into an invented permission");assert_eq!(extension.facts["future_observation"],json!({"unknown":"retained"}),"new viewer-safe extensions remain lossless, not executable client rules");}
}
