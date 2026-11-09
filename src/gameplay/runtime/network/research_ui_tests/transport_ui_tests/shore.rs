//! Shore-directed carrier input uses current selected/all single-passenger offers.
use super::{loaded_fixture,capture,Harness};
use crate::gameplay::{model::{GameState,MapPoint,UnitId},runtime::{Camera,handle_event,movement::begin_or_activate_unit_drag,network::Outcome,sync,transport_delivery,cursor::{self,CursorKind}},ui_model::transport};
use sdl2::{event::Event,mouse::MouseButton};
use serde_json::json;

/// Same retail Longship source with two received passengers and independent offers.
fn fixture()->Harness {
    let mut harness=loaded_fixture();let mut viewer=harness.state.viewer.as_ref().expect("viewer").clone();
    let mut passenger=viewer.units[1_usize].clone();passenger.id="second".to_owned();viewer.units.push(passenger);
    let mut action=viewer.interface.legal_actions[0_usize].clone();action.entity_id="second".to_owned();action.payload["unit_id"]=json!("second");viewer.interface.legal_actions.push(action);
    viewer.units[0_usize].facts["domain"]=json!("sea");
    harness.state=GameState::from_server_projection(&viewer,1_u8,1_u64);harness.state.popups.clear();harness.authority.session.projection=Some(viewer);
    assert!(harness.state.select_unit(UnitId::from_server_id("carrier")),"selected loaded Longship");harness
}
/// Native pointer event through all cancellation/ownership layers, no real SDL input.
fn click(harness:&mut Harness,camera:&mut Camera,point:MapPoint) {
    let (x,y)=camera.tile_click_center_to_screen(point);
    let event=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x,y};
    handle_event(&event,&mut harness.state,&mut harness.ui,camera,&mut harness.movement,Some(&mut harness.authority));
}

/// Missing/stale/private/exhausted/no-selection/Pending/canceled entry sends nothing.
#[test]
fn shore_gestures_refuse_unoffered_and_changed_context_without_illegal_ship_moves() {
    for mode in 0_u8..8_u8 {
        let mut harness=fixture();
        let viewer=harness.state.viewer.as_mut().expect("viewer");
        viewer.interface.world=Some(serde_json::from_value(json!({"width":4_u16,"height":4_u16})).expect("public world"));
        viewer.interface.contract=Some(serde_json::from_value(json!({"version":2_u32,"features":{"retained_movement_orders":true}})).expect("retained destination input"));
        viewer.interface.action_intents=vec![serde_json::from_value(json!({"route":"set-movement-order","entity_id":"carrier","payload":{"unit_id":"carrier"},"fields":["unit_id","target_x","target_y"]})).expect("ordinary carrier sailing intent is not a landing offer")];
        match mode {
            0=>viewer.interface.legal_actions.clear(),
            1=>{viewer.interface.legal_actions.clear();viewer.units[1_usize].movement=0_i16;viewer.units[1_usize].facts["first_move"]=json!(false);}
            2=>viewer.units[1_usize].owner_id="foreign".to_owned(),
            3=>viewer.tiles[1_usize].stale=true,
            4=>viewer.interface.legal_actions[0_usize].payload["tile_id"]=json!("unknown"),
            _=>{}
        }
        let updated=harness.state.viewer.as_ref().expect("updated").clone();
        harness.state=GameState::from_server_projection(&updated,1_u8,1_u64);harness.state.popups.clear();harness.authority.session.projection=Some(updated);
        assert!(harness.state.select_unit(UnitId::from_server_id("carrier")),"carrier");
        let mut camera=Camera::centered_on_selected(&harness.state);
        assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(1_u16,1_u16)),"source");
        if mode==5_u8 {harness.state.selected_unit=None;}
        if mode==6_u8 {harness.state.network=crate::gameplay::model::NetworkStatus::Pending;}
        if mode==7_u8 {handle_event(&super::key(sdl2::keyboard::Keycode::ESCAPE),&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));}
        let before=harness.state.viewer.clone();click(&mut harness,&mut camera,MapPoint::new(2_u16,1_u16));
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"invalid shore mode{mode} never sends sea move or unload");
        assert_eq!(harness.state.viewer,before,"no speculative landing in mode{mode}");
    }
}

/// Source treaty question and partial receipts use the same bounded transfer queue.
#[test]
fn shore_unload_treaty_no_and_partial_completion_never_retarget_unsent_cargo() {
    for treaty in [false,true] {
        let mut harness=fixture();
        if treaty {
            let mut viewer=harness.state.viewer.as_ref().expect("viewer").clone();
            viewer.cities.push(serde_json::from_value(json!({"id":"foreign-port","owner_id":"other","tile_id":"shore","population":1_u8})).expect("visible foreign port"));
            harness.state=GameState::from_server_projection(&viewer,1_u8,1_u64);harness.state.popups.clear();harness.authority.session.projection=Some(viewer);
            assert!(harness.state.select_unit(UnitId::from_server_id("carrier")),"carrier");
        }
        let mut camera=Camera::centered_on_selected(&harness.state);
        assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(1_u16,1_u16)),"source");
        click(&mut harness,&mut camera,MapPoint::new(2_u16,1_u16));
        if treaty {
            assert!(harness.ui.operation.as_ref().is_some_and(|question|question.transfer_plan.is_some()),"same whole-intent treaty consent required");
            handle_event(&super::key(sdl2::keyboard::Keycode::ESCAPE),&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));
            assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"No/ESC cannot declare war or unload");
        } else {
            capture(&harness,"disembark",7_i64,json!({"unit_id":"cargo","tile_id":"shore"}));
            let mut received=harness.state.viewer.as_ref().expect("viewer").clone();received.revision=8_i64;received.units[1_usize].tile_id="shore".to_owned();received.units[1_usize].facts.as_object_mut().expect("facts").remove("transport_id");received.interface.legal_actions.clear();
            sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(received)));
            transport_delivery::service(Some(&mut harness.authority),&mut harness.state,&mut harness.ui);
            assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"missing second fresh offer stops only unsent cargo");
            let partial=harness.state.viewer.as_ref().expect("actual partial receipt");
            assert_eq!(partial.units[1_usize].tile_id,"shore","actual completed landing retained");
            assert_eq!(partial.units[2_usize].facts["transport_id"],"carrier","unsent passenger remains aboard");
        }
    }
}

/// No local blanket land ban may replace explicit current ship-move/city exceptions.
#[test]
fn landing_disambiguation_preserves_explicit_movement_and_city_entry_exceptions() {
    for city in [false,true] {
        let mut harness=fixture();let viewer=harness.state.viewer.as_mut().expect("viewer");
        viewer.interface.legal_actions.clear();
        if city {viewer.cities.push(serde_json::from_value(json!({"id":"port2","owner_id":"me","tile_id":"shore"})).expect("city entry"));}
        else {viewer.interface.legal_actions.push(serde_json::from_value(json!({"route":"move","entity_id":"carrier","target_id":"shore","payload":{"unit_id":"carrier","tile_id":"shore"}})).expect("explicit exception offer"));}
        assert!(!transport::landing_cell(&harness.state,MapPoint::new(2_u16,1_u16)),"never override current ship-entry permission city={city}");
    }
}

/// A shore gesture is one complete unload intent, never a carrier land move.
#[test]
fn loaded_carrier_shore_click_preserves_selected_or_all_and_serializes_exact_receipts() {
    for (selected,drag) in [(false,false),(true,false),(false,true),(true,true)] {
        let mut harness=fixture();let mut camera=Camera::centered_on_selected(&harness.state);
        assert!(transport::apply(&harness.state,&mut harness.ui,transport::Action::Inspect),"inspect without ordering");
        if selected {assert!(transport::apply(&harness.state,&mut harness.ui,transport::Action::Toggle("second".to_owned())),"exact selected cargo");}
        assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(1_u16,1_u16)),"activate loaded carrier");
        let before=harness.state.viewer.as_ref().expect("viewer").clone();let shore=MapPoint::new(2_u16,1_u16);
        let (x,y)=camera.tile_click_center_to_screen(shore);harness.ui.pointer=Some((x,y));harness.ui.hovered_tile=Some(shore);
        cursor::refresh_map_pointer(&harness.state,&mut harness.ui,&camera,&mut harness.movement);
        assert_eq!(cursor::cursor_for_frame(&harness.state,&harness.ui,&harness.movement),CursorKind::Unload,"shore preview and exact execution must agree");
        assert!(harness.movement.planned_bad_path().is_empty(),"no contradictory red ship-over-land preview");
        if drag {
            let event=Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x,y};
            handle_event(&event,&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));
        }else{click(&mut harness,&mut camera,shore);}
        let first=if selected {"second"}else{"cargo"};
        capture(&harness,"disembark",7_i64,json!({"unit_id":first,"tile_id":"shore"}));
        assert_eq!(harness.state.viewer.as_ref(),Some(&before),"no optimistic landing");
        click(&mut harness,&mut camera,shore);
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"duplicate Pending click sends nothing");
        let mut received=before.clone();received.revision=8_i64;
        let passenger=received.units.iter_mut().find(|unit|unit.id==first).expect("first passenger");passenger.tile_id="shore".to_owned();passenger.facts.as_object_mut().expect("facts").remove("transport_id");
        received.interface.legal_actions.retain(|action|action.entity_id!=first);
        sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(received)));
        transport_delivery::service(Some(&mut harness.authority),&mut harness.state,&mut harness.ui);
        if selected {assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(),"unselected cargo never unloads");}
        else {capture(&harness,"disembark",8_i64,json!({"unit_id":"second","tile_id":"shore"}));}
        assert_eq!(harness.state.viewer.as_ref().expect("received").units[0_usize].tile_id,"port","carrier never moves onto shore");
    }
}
