//! Whole-army boarding uses one advertised atomic payload, never land-on-water moves.
use super::{loaded_fixture,capture};
use crate::gameplay::{model::{GameState,MapPoint,UnitId},runtime::{Camera,controls::{self,ControlIntent},cursor::{self,CursorKind},movement::begin_or_activate_unit_drag,network::Outcome,sync},server::ServerUnitProjection,ui_model::ControlPanelTab,audio::{SoundRequest,UnitSound}};
use serde_json::json;

/// Literal new `visibility.go::embarkActions` offer, adjacent own full army/Longship.
fn fixture()->super::Harness {
    let mut harness=loaded_fixture();
    let mut viewer=harness.state.viewer.as_ref().expect("viewer").clone();
    viewer.cities.clear();
    viewer.units[0_usize].tile_id="shore".to_owned();
    viewer.units[1_usize].tile_id="port".to_owned();
    viewer.units[1_usize].facts=json!({"army_id":"troops","domain":"land"});
    let second:ServerUnitProjection=serde_json::from_value(json!({"id":"cargo2","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"port","army_id":"troops","domain":"land","health":10_i16,"max_health":10_i16,"movement":100_i16})).expect("second exact army member");
    viewer.units.push(second);
    viewer.interface.legal_actions=vec![serde_json::from_value(json!({"command":"embark-unit","route":"embark","entity_id":"cargo","target_id":"carrier","payload":{"boarding_version":"ctp2-army-boarding-v1","army_id":"troops","passenger_unit_ids":["cargo","cargo2"],"transport_ids":["carrier"]},"fields":["boarding_version","army_id","unit_id","passenger_unit_ids","transport_ids"]})).expect("new whole-army offer")];
    harness.state=GameState::from_server_projection(&viewer,1_u8,1_u64);harness.state.popups.clear();
    harness.authority.session.projection=Some(viewer);
    assert!(harness.state.select_unit(UnitId::from_server_id("cargo")),"exact army representative");
    harness
}

/// An exact old offer cannot revive changed ownership/membership/capacity/identity.
#[test]
fn versioned_boarding_refuses_stale_foreign_partial_duplicate_full_and_unknown_manifests() {
    for mode in 0_u8..15_u8 {
        let mut harness=fixture();
        let mut viewer=harness.state.viewer.as_ref().expect("viewer").clone();
        let payload=viewer.interface.legal_actions[0_usize].payload.clone();
        match mode {
            0=>viewer.units[1_usize].owner_id="foreign".to_owned(),
            1=>viewer.units[0_usize].owner_id="foreign".to_owned(),
            2=>viewer.units[2_usize].facts["stale"]=json!(true),
            3=>viewer.units[2_usize].facts["army_id"]=json!("other"),
            4=>viewer.units[0_usize].facts["cargo_capacity"]=json!(0_u8),
            5=>viewer.interface.legal_actions[0_usize].payload["passenger_unit_ids"]=json!(["cargo","cargo"]),
            6=>viewer.interface.legal_actions[0_usize].payload["transport_ids"]=json!(["carrier","carrier"]),
            7=>viewer.interface.legal_actions[0_usize].payload["boarding_version"]=json!("future"),
            8=>viewer.interface.legal_actions[0_usize].payload["unit_id"]=json!("cargo"),
            9=>viewer.units.push(viewer.units[2_usize].clone()),
            10=>viewer.tiles[1_usize].stale=true,
            11=>viewer.units[0_usize].facts["transport_id"]=json!("other"),
            12=>viewer.units[2_usize].tile_id="shore".to_owned(),
            13=>{let mut extra=viewer.units[2_usize].clone();extra.id="missing-member".to_owned();viewer.units.push(extra);}
            _=>{let mut cargo=viewer.units[2_usize].clone();cargo.id="already-loaded".to_owned();cargo.tile_id.clear();cargo.facts=json!({"transport_id":"carrier"});viewer.units.push(cargo);viewer.units[0_usize].facts["cargo_capacity"]=json!(1_u8);}
        }
        harness.state=GameState::from_server_projection(&viewer,1_u8,1_u64);harness.state.popups.clear();
        assert!(crate::gameplay::ui_model::transport::boarding::actions(&harness.state,UnitId::from_server_id("cargo"),None).is_empty(),"invalid manifest mode {mode}");
        let command=crate::gameplay::ui_model::management::ManagerCommand {revision:7_i64,route:"embark".to_owned(),payload};
        assert!(!command.valid_for(&harness.state),"same-revision approval cannot revive invalid mode {mode}");
    }
}

/// Map move-to-carrier shares semantic Board's exact command and receipt-only audio.
#[test]
fn adjacent_whole_army_boarding_is_valid_cursor_one_envelope_and_receipt_only_cargo() {
    for mode in 0_u8..3_u8 {
        let mut harness=fixture();let mut camera=Camera::centered_on_selected(&harness.state);
        let before=harness.state.viewer.as_ref().expect("viewer").clone();
        let payload=before.interface.legal_actions[0_usize].payload.clone();
        assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(1_u16,1_u16)),"activate passenger");
        let target=MapPoint::new(2_u16,1_u16);let (x,y)=camera.tile_click_center_to_screen(target);
        harness.ui.pointer=Some((x,y));harness.ui.hovered_tile=Some(target);
        harness.movement.preview_path_to(&harness.state,target);
        assert_eq!(harness.movement.planned_path(),&[target],"offered boarding is a valid one-cell target, not a simulated water move");
        assert!(harness.movement.planned_bad_path().is_empty(),"no contradictory red invalid path");
        if mode>0_u8 {
            assert_eq!(cursor::cursor_for_frame(&harness.state,&harness.ui,&harness.movement),CursorKind::Move,"legal adjacent boarding must not look like land-over-water rejection");
            if mode==1_u8 {
                super::super::super::super::handle_left_click(x,y,&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));
            } else {
                super::super::super::super::handle_left_release(x,y,&mut harness.state,&mut harness.ui,&camera,&mut harness.movement,Some(&mut harness.authority));
            }
        } else {
            assert_eq!(controls::intent_for_label(&harness.state,ControlPanelTab::Unit,"Board Transport"),Some(ControlIntent::SelectedOrder("embark")),"whole-army Board enabled");
            controls::apply_intent(ControlIntent::SelectedOrder("embark"),&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));
        }
        capture(&harness,"embark",7_i64,payload);
        assert_eq!(harness.state.viewer.as_ref(),Some(&before),"no partial boarding before receipt");
        assert!(!harness.ui.sound_requests.iter().any(|cue|matches!(*cue,SoundRequest::Unit(_,UnitSound::Load))),"enqueue alone is silent");
        let mut received=before.clone();received.revision=8_i64;received.interface.legal_actions.clear();
        for passenger in received.units.iter_mut().skip(1_usize) {passenger.tile_id.clear();passenger.facts=json!({"transport_id":"carrier","domain":"land"});}
        sync::apply(&mut harness.authority,&mut harness.state,&mut harness.ui,&mut harness.movement,Outcome::Receipt(Box::new(received)));
        assert_eq!(harness.state.units.len(),1_usize,"both passengers leave map only through received state");
        assert_eq!(harness.ui.sound_requests.iter().filter(|cue|**cue==SoundRequest::Unit("UNIT_LONGSHIP".to_owned(),UnitSound::Load)).count(),1_usize,"one real carrier load cue for whole receipt");
    }
}
