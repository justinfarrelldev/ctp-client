//! Local Graphics UI-scale slider; drag previews apply on release, not mid-gesture.
use sdl2::{event::Event,keyboard::Keycode,mouse::MouseButton};
use crate::gameplay::{model::GameState,ui_model::{InGameUiModel,management::{ManagerIntent,ManagerKind,display_options::scale}}};

/* Released graphicsscreen.cpp constructs C3Slider from graphics.ldl and applies
 * its local preference callbacks. UI scale is a user-requested extension using
 * that original art, not a server operation. Freeze the overlay while dragging:
 * update only the thumb/caption preview, then commit on release. Otherwise the
 * slider would resize/move under its own pointer and become impossible to use.
 * Focused arrows/Home/End and semantic Select share the same eight25..200 quarter-step stops.
 */
/// Owns only the new source-derived Graphics slider, including while Pending.
pub(super) fn consume(event:&Event,ui:&mut InGameUiModel,state:&GameState)->bool {
    if ui.management.view.as_ref().is_none_or(|view|view.kind!=ManagerKind::Graphics) {return false;}
    if ui.management.scroll_drag.as_ref().is_some_and(|capture|capture.0=="ui-scale") {
        match *event {
            Event::MouseMotion {x,..}=>seek(ui,state,x),
            Event::MouseButtonUp {mouse_btn:MouseButton::Left,x,..}=>{
                seek(ui,state,x);let value=scale::value(&ui.management).percent();ui.management.scroll_drag=None;
                ui.management.apply_local(ManagerIntent::Select("ui-scale".to_owned(),value.to_string()));
                ui.sound_requests.push(crate::gameplay::audio::SoundRequest::SliderDown);
            },
            Event::KeyDown {keycode:Some(Keycode::ESCAPE),..}|Event::Window {win_event:sdl2::event::WindowEvent::FocusLost,..}=>ui.management.scroll_drag=None,
            _=>{},
        }
        return true;
    }
    match *event {
        Event::MouseButtonDown {mouse_btn:MouseButton::Left,x,y,..}=>{
            if !ui.management.widgets(state).iter().any(|widget|widget.id==scale::SLIDER&&widget.rect.contains(x,y)) {return false;}
            ui.management.focused=Some(scale::SLIDER.to_owned());
            ui.management.scroll_drag=Some(("ui-scale".to_owned(),i32::from(ui.management.ui_scale.percent())));seek(ui,state,x);true
        },
        Event::KeyDown {keycode:Some(code),..} if ui.management.focused.as_deref()==Some(scale::SLIDER)=>{
            let current=i32::from(ui.management.ui_scale.percent());
            let value=match code {Keycode::LEFT|Keycode::DOWN=>current.saturating_sub(25_i32),Keycode::RIGHT|Keycode::UP=>current.saturating_add(25_i32),Keycode::HOME=>25_i32,Keycode::END=>200_i32,_=>return false}.clamp(25_i32,200_i32);
            ui.management.apply_local(ManagerIntent::Select("ui-scale".to_owned(),value.to_string()));true
        },
        _=>false,
    }
}
/// Inverts the same nine-pixel source thumb travel used by descriptor decoration.
fn seek(ui:&mut InGameUiModel,state:&GameState,x:i32) {
    let Some(rect)=ui.management.widgets(state).iter().find(|widget|widget.id==scale::SLIDER).map(|widget|widget.rect) else{return;};
    let travel=i32::try_from(rect.width.saturating_sub(9_u32)).unwrap_or(1_i32).max(1_i32);
    let offset=x.saturating_sub(rect.x).saturating_sub(4_i32).clamp(0_i32,travel);
    let stop=offset.saturating_mul(7_i32).saturating_add(travel.div_euclid(2_i32)).div_euclid(travel);
    let value=25_i32.saturating_add(stop.saturating_mul(25_i32));
    ui.management.scroll_drag=Some(("ui-scale".to_owned(),value));
}
