//! One source geometry/intent table for native radar art and accessible input.
use crate::gameplay::{model::{GameState,radar::RadarOption},ui_model::MenuRect,runtime::{controls::{ControlIntent,GameplayControl},layout}};
use sdl2::{rect::Rect,event::Event,mouse::MouseButton};

/// Source window position; minimizing moves it rather than changing world/map scale.
pub(in crate::gameplay::runtime) fn window(state:&GameState)->Rect {
    let normal=layout::radar_rect();if state.filters.radar_options.minimized {Rect::new(normal.x(),crate::gameplay::display::signed().1.saturating_sub(i32::try_from(layout::RADAR_TOOLBAR_HEIGHT).unwrap_or(36_i32)),normal.width(),normal.height())}else{normal}
}

/// Apply the same local preference through pointer or accessible activation.
pub(in crate::gameplay::runtime) fn activate(option:RadarOption,state:&mut GameState,ui:&mut crate::gameplay::ui_model::InGameUiModel) {
    /* Released ctp2_source/ctp2_code/ui/interface/radarwindow.cpp::TradeToggleButtonActionCallback sets the flag
     * then RadarMap::UpdateMap. controlpanel.ldl::RadarWindow.TopBorder.Button5
     * is the source switch; RadarMap::RenderTrade consumes real route CELLS.
     * Current server visibility.go::{TradeRouteProjection,tradeRouteProjection}
     * publishes endpoints/public facts, not cells. Preserve the local flag,
     * explicitly report unavailable geometry and never invent private trade
     * membership or straight endpoint lines. Other flags need no server order.
     */
    state.filters.radar_options.toggle(option);
    if option==RadarOption::Trade&&state.filters.radar_options.trade {"Radar trade routes: route-cell geometry unavailable from server".clone_into(&mut ui.status_text);}
}

/// Release-owned source switches cannot fall through into world/radar dragging.
pub(in crate::gameplay::runtime) fn consume(event:&Event,state:&mut GameState,ui:&mut crate::gameplay::ui_model::InGameUiModel,input:&mut super::super::MovementInputState)->bool {
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_switch.cpp::{MouseLGrabInside,
     * MouseLDropInside,MouseLDragAway,SetState} captures on press and emits
     * ON/OFF on a matching release. ctp2_Switch.cpp::DrawThis shows the ON
     * image/bevel while grabbed; radarwindow.cpp::*ToggleButtonActionCallback
     * ignores PRESS/DOUBLECLICK. The same original TopBorder.Button1..7
     * rectangles/styles are shared above/below. Bind source option AND shown
     * rectangle so resizing/hiding/moved windows cannot retarget a late release.
     * Native capture cancels on outside/focus/modal/hidden ownership loss;
     * accessible activation uses the same activate() without fake coordinates.
     */
    if super::super::cursor::pointer_blocked(state,ui)||!state.filters.radar {input.radar_switch=None;ui.radar_pressed=None;return false;}
    match *event {
        Event::MouseButtonDown {mouse_btn:MouseButton::Left,x,y,clicks,..}=>{
            if let Some((control,_,_))=switches(state).into_iter().find(|&(control,_,_)|control.rect.contains(x,y)) {
                input.cancel_drag();input.radar_drag=false;
                let ControlIntent::Radar(option)=control.intent else {return true;};
                if clicks>1_u8 {input.radar_switch=None;ui.radar_pressed=None;}else if input.radar_switch.is_none() {input.radar_switch=Some((option,control.rect));ui.radar_pressed=Some(option);}
                return true;
            }
            input.radar_switch=None;ui.radar_pressed=None;false
        }
        Event::MouseMotion {x,y,mousestate,..} if input.radar_switch.is_some()=>{
            if mousestate.left() {ui.radar_pressed=input.radar_switch.filter(|&(_,rect)|rect.contains(x,y)).map(|(option,_)|option);}else{input.radar_switch=None;ui.radar_pressed=None;}true
        }
        Event::MouseButtonUp {mouse_btn:MouseButton::Left,x,y,..}=>{
            ui.radar_pressed=None;
            let Some((option,rect))=input.radar_switch.take() else {return false;};
            if switches(state).into_iter().any(|(control,_,_)|control.intent==ControlIntent::Radar(option)&&control.rect==rect&&rect.contains(x,y)) {super::super::sound_input::click(ui);activate(option,state,ui);}true
        }
        _=>false,
    }
}

/// Original off/on switch art with shared exact native/accessibility rectangles.
pub(in crate::gameplay::runtime) fn switches(state:&GameState)->Vec<(GameplayControl,&'static str,&'static str)> {
    /* Released ctp2_source/ctp2_code/ui/interface/radarwindow.cpp::
     * radarwindow_Initialize resizes each TopBorder child to radarSize/7=24
     * at the retained174px reference size, positions six at12+24*index,
     * then right-aligns Minimize at198-24-15=159 (not its LDL X).
     * Units/Cities/Borders/Filter/Trade/TerrainToggleButtonActionCallback set
     * RadarMap display flags and rerender; MinimizeCallback moves the window
     * down Height-TopBorder.Height. Installed controlpanel.ldl::RadarWindow.
     * TopBorder.Button1..7 preserves y14,height20, upcb20..27 images and
     * STATUSBAR/TOOLTIP_MINIMAP_* IDs. UI scaling is unchanged. The modern
     * client shares this table with native/accessibility dispatch; no local
     * preference manufactures a contact, route, owner or server command.
     */
    if !state.filters.radar {return Vec::new();}let origin=window(state);
    [
        (RadarOption::Units,"radar-units","Radar Units","upcb20u.rim","upcb20.rim"),
        (RadarOption::Cities,"radar-cities","Radar Cities","upcb21u.rim","upcb21.rim"),
        (RadarOption::Borders,"radar-borders","Radar Borders","upcb22u.rim","upcb22.rim"),
        (RadarOption::Filter,"radar-filter","Radar Filter","upcb23u.rim","upcb23.rim"),
        (RadarOption::Trade,"radar-trade","Radar Trade","upcb24u.rim","upcb24.rim"),
        (RadarOption::Terrain,"radar-terrain","Radar Terrain","upcb25u.rim","upcb25.rim"),
        (RadarOption::Minimize,"radar-minimize","Radar Minimize","upcb26.rim","upcb27.rim"),
    ].into_iter().enumerate().map(|(index,(option,id,label,off,on))| {
        let x=if option==RadarOption::Minimize {origin.right().saturating_sub(39_i32)}else{origin.x().saturating_add(12_i32).saturating_add(i32::try_from(index).unwrap_or(0_i32).saturating_mul(24_i32))};
        (GameplayControl {id,label,rect:MenuRect{x,y:origin.y().saturating_add(14_i32),width:24_u32,height:20_u32},intent:ControlIntent::Radar(option),enabled:true},off,on)
    }).collect()
}
