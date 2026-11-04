//! Native/semantic UI-scale input and unmodified map picking; no stores or server.
use crate::{config::ctp2_options::ui_scale::UiScale,gameplay::{display,assets::layout::LayoutBook,model::{GameState,NetworkStatus,MapPoint},runtime::{Camera,MovementInputState,management_input,responsive,sound_input},ui_model::{InGameUiModel,management::{ManagementUi,ManagerKind,ManagerIntent}}}};
use sdl2::{event::Event,keyboard::{Keycode,Mod},mouse::{MouseButton,MouseState}};
use std::path::Path;
/// Cached original source controls and pure canonical facts.
fn fixture()->(GameState,InGameUiModel) {
    let mut state=GameState::new(100_u16,100_u16,1_u8,42_u64);state.popups.clear();
    let mut ui=InGameUiModel {management:ManagementUi::new(LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("read-only source layouts")).expect("cached Graphics"),..InGameUiModel::default()};
    ui.management.open(ManagerKind::Graphics,&state,None);(state,ui)
}
/// Source focused keyboard event, not a hidden setter.
fn key(code:Keycode)->Event {Event::KeyDown {timestamp:0_u32,window_id:0_u32,keycode:Some(code),scancode:None,keymod:Mod::NOMOD,repeat:false}}
#[test]
fn ui_scale_graphics_semantics_validate_range_and_native_keys_work_while_pending() {
    let (mut state,mut ui)=fixture();state.network=NetworkStatus::Pending;let before=state.clone();
    assert!(ui.management.activate_id("UiScaleSlider",&state).is_some(),"real source-derived slider is enabled");
    for value in ["24","26","137","201","400","NaN","1.5"] {assert!(!ui.management.apply_local(ManagerIntent::Select("ui-scale".to_owned(),value.to_owned())),"invalid scale cannot escape bounds");}
    ui.management.focused=Some("UiScaleSlider".to_owned());
    for (code,expected) in [(Keycode::HOME,25_u16),(Keycode::END,200_u16),(Keycode::LEFT,175_u16)] {
        assert!(management_input::consume(&key(code),&mut state,&mut ui,&mut MovementInputState::default(),None),"native local slider input");
        assert_eq!(ui.management.ui_scale.percent(),expected,"bounded local percentage");
    }
    assert_eq!(state,before,"UI scale cannot move units, execute orders or acknowledge Pending");
}
#[test]
fn ui_scale_pointer_snaps_to_each_of_eight_visible_stops() {
    let _screen=display::Scope::new((1920_u32,1080_u32));let (mut state,mut ui)=fixture();
    let widgets=ui.management.widgets(&state);let rect=widgets.iter().find(|widget|widget.id=="UiScaleSlider").expect("slider").rect;
    let track=widgets.iter().find(|widget|widget.id=="UiScaleSlider/track").expect("track");assert_eq!(track.node.integer("ticks"),Some(1_i32),"original-style visible tick marks");assert_eq!(track.node.integer("maxxval"),Some(7_i32),"eight discrete stops");
    let travel=i32::try_from(rect.width.saturating_sub(9_u32)).expect("travel");
    for stop in 0_i32..8_i32 {
        let x=rect.x.saturating_add(4_i32).saturating_add(travel.saturating_mul(stop).saturating_add(3_i32).div_euclid(7_i32));
        let down=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x,y:rect.y};
        let up=Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x,y:rect.y};
        management_input::consume(&down,&mut state,&mut ui,&mut MovementInputState::default(),None);management_input::consume(&up,&mut state,&mut ui,&mut MovementInputState::default(),None);
        assert_eq!(i32::from(ui.management.ui_scale.percent()),stop.saturating_add(1_i32).saturating_mul(25_i32),"pointer snaps to this stop");
    }
}
#[test]
fn ui_scale_drag_preview_does_not_move_its_own_geometry_and_commits_on_release() {
    let mut scope=display::Scope::new((1920_u32,1080_u32));let (mut state,mut ui)=fixture();
    let rect=ui.management.widgets(&state).iter().find(|widget|widget.id=="UiScaleSlider").expect("slider").rect;
    let mut movement=MovementInputState::default();let mut camera=Camera::centered_on_selected(&state);let stable=camera;
    for event in [Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x:rect.x.saturating_add(4_i32),y:rect.y.saturating_add(4_i32)},Event::MouseMotion {timestamp:0_u32,window_id:0_u32,which:0_u32,mousestate:MouseState::from_sdl_state(1_u32),x:rect.x.saturating_add(i32::try_from(rect.width).expect("width")),y:rect.y,xrel:0_i32,yrel:0_i32}] {
        assert!(management_input::consume(&event,&mut state,&mut ui,&mut movement,None),"drag belongs to new local slider");
        assert_eq!(ui.management.ui_scale,UiScale::default(),"drag preview does not resize its own track");
    }
    let release=Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x:rect.x.saturating_add(i32::try_from(rect.width).expect("width")),y:rect.y};
    management_input::consume(&release,&mut state,&mut ui,&mut movement,None);
    assert_eq!(ui.management.ui_scale.percent(),200_u16,"release applies maximum2x");
    responsive::reflow(&mut scope,(1920_u32,1080_u32),&state,&mut ui,&mut camera,&mut movement);
    assert_eq!(camera,stable,"UI scale must not zoom/recenter the landscape");
    let recovery=ui.management.widgets(&state).iter().find(|widget|widget.id=="UiScaleSlider").expect("recoverable scale slider").rect;
    assert!(recovery.x>=0_i32&&recovery.x.saturating_add(i32::try_from(recovery.width).expect("width"))<=display::signed().0,"2x control remains horizontally reachable");
    management_input::consume(&key(Keycode::HOME),&mut state,&mut ui,&mut movement,None);
    assert_eq!(ui.management.ui_scale.percent(),25_u16,"focused Home can always recover minimum scale");
}
#[test]
fn ui_scale_reflow_preserves_exact_pointer_and_never_pans_the_landscape() {
    let mut scope=display::Scope::new((1920_u32,1080_u32));let (state,mut ui)=fixture();let mut camera=Camera::centered_on_selected(&state);let original=camera;
    ui.pointer=Some(display::ui_point(1001_i32,201_i32));ui.management.ui_scale=UiScale::from_percent(200_u16).expect("scale");
    for _ in 0_u8..2_u8 {
        crate::gameplay::runtime::responsive::reflow(&mut scope,(1920_u32,1080_u32),&state,&mut ui,&mut camera,&mut MovementInputState::default());
        assert_eq!(camera,original,"scale-only reflow leaves camera/zoom unchanged");
        let point=ui.pointer.expect("cursor stays visible without requiring mouse motion");assert_eq!(display::map_point(point.0,point.1),(1001_i32,201_i32),"reflow and subsequent idle frames retain sub-UI-pixel precision");
    }
}

#[test]
fn ui_scale_cancelled_drag_never_changes_saved_preference() {
    for cancel in [key(Keycode::ESCAPE),Event::Window {timestamp:0_u32,window_id:0_u32,win_event:sdl2::event::WindowEvent::FocusLost}] {
        let _screen=display::Scope::new((1920_u32,1080_u32));let (mut state,mut ui)=fixture();
        let rect=ui.management.widgets(&state).iter().find(|widget|widget.id=="UiScaleSlider").expect("slider").rect;
        let down=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x:rect.x.saturating_add(i32::try_from(rect.width).expect("width")).saturating_sub(1_i32),y:rect.y};
        management_input::consume(&down,&mut state,&mut ui,&mut MovementInputState::default(),None);
        management_input::consume(&cancel,&mut state,&mut ui,&mut MovementInputState::default(),None);
        assert_eq!(ui.management.ui_scale,UiScale::default(),"cancel/focus loss discards only the drag preview");assert!(ui.management.scroll_drag.is_none(),"no stuck scale capture");
    }
}
#[test]
fn ui_scale_minimap_navigation_uses_scaled_plot_without_changing_landscape_zoom() {
    let mut scope=display::Scope::new((1920_u32,1080_u32));let (mut state,mut ui)=fixture();ui.management.view=None;let before=state.clone();
    for percent in [25_u16,100_u16,175_u16,200_u16] {
        ui.management.ui_scale=UiScale::from_percent(percent).expect("scale");scope.set_ui_scale(ui.management.ui_scale);
        let plot=crate::gameplay::runtime::layout::radar_map_rect();
        let physical=|value:i32|i32::try_from(i64::from(value).saturating_mul(i64::from(percent)).div_euclid(100_i64)).expect("scaled radar point");
        let (x,y)=(physical(plot.x().saturating_add(70_i32)),physical(plot.y().saturating_add(60_i32)));
        let logical=display::ui_point(x,y);let target=crate::gameplay::runtime::radar::Projection::new(&state).and_then(|projection|projection.tile_at(logical.0,logical.1)).expect("canonical radar target");
        let mut camera=Camera::centered_on_selected(&state);let mut expected=camera;expected.center_on(target);expected.constrain(&state);
        let event=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:MouseButton::Left,clicks:1_u8,x,y};
        assert!(sound_input::handle_event(&event,&mut state,&mut ui,&mut camera,&mut MovementInputState::default(),None).is_none(),"native radar owns this click");
        assert_eq!(camera,expected,"scaled UI radar navigates only to its canonical target, without terrain zoom changes");
    }
    assert_eq!(state,before,"minimap navigation does not execute orders");
}

#[test]
fn ui_scale_native_map_hover_keeps_exact_landscape_coordinates_at_every_multiplier() {
    let mut scope=display::Scope::new((1920_u32,1080_u32));let (mut state,mut ui)=fixture();ui.management.view=None;
    let mut camera=Camera::for_test_identity();camera.center_on(MapPoint::new(50_u16,50_u16));let stable=camera;
    let expected=camera.screen_to_tile(1001_i32,201_i32).expect("known map point");let before=state.clone();
    for percent in [25_u16,100_u16,175_u16,200_u16] {
        ui.management.ui_scale=UiScale::from_percent(percent).expect("scale");scope.set_ui_scale(ui.management.ui_scale);
        let event=Event::MouseMotion {timestamp:0_u32,window_id:0_u32,which:0_u32,mousestate:MouseState::from_sdl_state(0_u32),x:1001_i32,y:201_i32,xrel:0_i32,yrel:0_i32};
        assert!(sound_input::handle_event(&event,&mut state,&mut ui,&mut camera,&mut MovementInputState::default(),None).is_none(),"native pointer stays in game");
        assert_eq!(ui.hovered_tile,Some(expected),"UI scale cannot shift a native map pick, even at fractional rounding boundaries");assert_eq!(camera,stable,"camera zoom/offset unchanged");
    }
    assert_eq!(state,before,"hover never executes gameplay");
}
