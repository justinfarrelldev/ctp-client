//! One exact pointer transform for scaled UI; landscape keeps original coordinates.
#[cfg(test)]
mod tests;
use sdl2::event::Event;

/// Translate only pointer positions; retain original map points in display context.
pub(super) fn event(event:&Event)->Event {
    match event.clone() {
        Event::MouseMotion {timestamp,window_id,which,mousestate,x,y,xrel,yrel}=>{let (x,y)=crate::gameplay::display::ui_point(x,y);Event::MouseMotion {timestamp,window_id,which,mousestate,x,y,xrel,yrel}},
        Event::MouseButtonDown {timestamp,window_id,which,mouse_btn,clicks,x,y}=>{let (x,y)=crate::gameplay::display::ui_point(x,y);Event::MouseButtonDown {timestamp,window_id,which,mouse_btn,clicks,x,y}},
        Event::MouseButtonUp {timestamp,window_id,which,mouse_btn,clicks,x,y}=>{let (x,y)=crate::gameplay::display::ui_point(x,y);Event::MouseButtonUp {timestamp,window_id,which,mouse_btn,clicks,x,y}},
        other=>other,
    }
}
