//! Real semantic Graphics activation must toggle overlays, never send a game order.
use super::super::{Camera,MovementInputState,handle_event};
use crate::gameplay::{model::GameState,ui_model::management::ManagerKind};
use super::tests::{key,ui};
use sdl2::keyboard::Keycode;
/// Native focused Space and source-widget mouse release share the same local
/// camera toggle even while the authoritative command gate is Pending.
#[test]
fn camera_acceleration_native_keyboard_and_pointer_toggle_without_acknowledging_pending() {
    let mut state=GameState::new(96_u16,80_u16,1_u8,1_u64);state.popups.clear();state.network=crate::gameplay::model::NetworkStatus::Pending;
    let before=state.clone();let mut ui=ui();let mut camera=Camera::centered_on_selected(&state);let mut movement=MovementInputState::default();
    ui.management.open(ManagerKind::Graphics,&state,None);
    let intent=ui.management.activate("Accelerated Camera",&state).expect("accessible camera toggle");
    assert!(intent.into_command().is_none(),"never creates a server order");
    ui.management.focused=Some("CameraAccelerationButton".to_owned());
    handle_event(&key(Keycode::SPACE),&mut state,&mut ui,&mut camera,&mut movement,None);
    assert!(ui.management.camera_acceleration.enabled(),"actual focused native activation opts in");
    let control=ui.management.widgets(&state).into_iter().find(|widget|widget.id=="CameraAccelerationButton").expect("same descriptor");
    let x=control.rect.x.saturating_add(5_i32);let y=control.rect.y.saturating_add(5_i32);
    for event in [
        sdl2::event::Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y},
        sdl2::event::Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y},
    ] {handle_event(&event,&mut state,&mut ui,&mut camera,&mut movement,None);}
    assert!(!ui.management.camera_acceleration.enabled(),"actual native mouse release opts back out");
    assert_eq!(state,before,"world, units, turn, revision and Pending remain exact");
    handle_event(&key(Keycode::ESCAPE),&mut state,&mut ui,&mut camera,&mut movement,None);
    assert!(ui.management.view.is_none(),"native Close/ESC exits normally");
    ui.management.open(ManagerKind::Graphics,&state,None);
    assert!(!ui.management.camera_acceleration.enabled(),"reopening preserves selected normal speed");
}

#[test]
fn display_mode_keyboard_activation_is_local_even_while_server_order_is_pending() {
    let mut state = GameState::new(8_u16, 8_u16, 2_u8, 1_u64);
    state.popups.clear(); state.network = crate::gameplay::model::NetworkStatus::Pending;
    let before = state.clone();
    let mut ui = ui(); let mut camera = Camera::for_test_identity();
    let mut movement = MovementInputState::default();
    ui.management.open(ManagerKind::Graphics, &state, None);
    for (mode, label) in crate::config::ctp2_options::Ctp2DisplayMode::CHOICES {
        assert!(ui.management.activate(label, &state).expect("semantic choice").into_command().is_none(), "never a server command");
        ui.management.focused = Some(label.to_owned());
        handle_event(&key(Keycode::SPACE), &mut state, &mut ui, &mut camera, &mut movement, None);
        assert_eq!(ui.management.display_mode, mode, "actual native focused activation");
        assert_eq!(state, before, "no world, Pending, turn or authoritative mutations");
    }
    handle_event(&key(Keycode::ESCAPE), &mut state, &mut ui, &mut camera, &mut movement, None);
    assert!(ui.management.view.is_none(), "ESC closes without resetting window preference");
    assert_eq!(ui.management.display_mode, crate::config::ctp2_options::Ctp2DisplayMode::Windowed, "retained on dismissal");
}

#[test]
fn nation_borders_graphics_source_controls_are_real_local_toggles_not_disabled_art() {
    let mut state=GameState::new(8_u16,8_u16,2_u8,1_u64);state.popups.clear();state.network=crate::gameplay::model::NetworkStatus::Pending;let units=state.units.clone();let mut ui=ui();let mut camera=Camera::for_test_identity();let mut movement=MovementInputState::default();ui.management.open(ManagerKind::Graphics,&state,None);
    for id in ["PoliticalBordersButton","CityInflenceButton"] {
        let widget=ui.management.widgets(&state).into_iter().find(|widget|widget.id==id).expect("source Graphics switch");assert!(widget.intent.is_some(),"{id} must use the original local display callback, not a fake server operation");assert!(widget.selected,"initial ON check state");assert_eq!(widget.node.field("image0"),Some("upbt11u1.tga"),"actual source checked artwork");assert!(widget.intent.expect("display intent").into_command().is_none(),"never a canonical order");ui.management.focused=Some(id.to_owned());handle_event(&key(Keycode::SPACE),&mut state,&mut ui,&mut camera,&mut movement,None);
        let off=ui.management.widgets(&state).into_iter().find(|candidate|candidate.id==id).expect("same source switch");assert!(!off.selected,"actual descriptor reflects OFF");assert_eq!(off.node.field("image0"),Some("upbt11u0.tga"),"unchecked source art");assert!(!off.label.contains("str_ldl_"),"source caption is localized");
    }
    assert!(!state.filters.political_borders&&!state.filters.city_influence,"actual semantic activation changes both independently");assert_eq!(state.units,units,"no gameplay execution");assert_eq!(state.network,crate::gameplay::model::NetworkStatus::Pending,"local display never acknowledges an outstanding order");
    handle_event(&key(Keycode::ESCAPE),&mut state,&mut ui,&mut camera,&mut movement,None);ui.management.open(ManagerKind::Graphics,&state,None);assert!(ui.management.widgets(&state).into_iter().filter(|widget|matches!(widget.id.as_str(),"PoliticalBordersButton"|"CityInflenceButton")).all(|widget|!widget.selected),"Close/reopen preserves actual session settings");
}
