//! Modal Battle View input, sharing source descriptors with accessible activation.
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::{event::{Event,WindowEvent},keyboard::Keycode,mouse::MouseButton};

/* battleviewwindow.cpp wires ExitButton to window/presentation cleanup, not a
 * canonical combat undo. Original Retreat needs CTP2Combat::Retreat and is not
 * enabled here without a server action. Tab/focused Enter/Space/Escape are the
 * portable accessible dismissal adaptation; focus loss cancels native capture.
 * No event handled here can submit gameplay orders or mutate an outcome.
 */
/// Owns UI input while an explicitly supplied battle presentation is visible.
pub(super) fn consume(event:&Event,ui:&mut InGameUiModel)->bool {
    let Some(view)=ui.battle.as_mut().filter(|view|!view.closed()) else{return false;};
    match *event {
        Event::Quit {..}|Event::Window {win_event:WindowEvent::Close,..}=>return false,
        Event::MouseButtonDown {mouse_btn:MouseButton::Left,x,y,..}=>{view.press((x,y),crate::gameplay::display::size());},
        Event::MouseButtonUp {mouse_btn:MouseButton::Left,x,y,..}=>{view.release((x,y),crate::gameplay::display::size());},
        Event::KeyDown {keycode:Some(Keycode::ESCAPE),repeat:false,..}=>{view.activate("BattleViewWindow.ExitButton");},
        Event::KeyDown {keycode:Some(Keycode::TAB),repeat:false,..}=>view.focus_close(),
        Event::KeyDown {keycode:Some(Keycode::RETURN|Keycode::SPACE),repeat:false,..}=>{view.activate_focused();},
        Event::Window {win_event:WindowEvent::FocusLost|WindowEvent::Leave|WindowEvent::Hidden,..}=>view.cancel_press(),
        _=>{},
    }true
}
