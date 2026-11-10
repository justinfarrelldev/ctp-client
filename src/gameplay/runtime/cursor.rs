//! CTP2 software cursors and focus-safe, clock-driven screen-edge scrolling.
//!
//! Artwork/hotspots: `civ3.ldl:CivMouse`. Thresholds and vertical corner
//! priority: `civ3_main.cpp:ui_CheckForScroll`. Software composition keeps the
//! cursor at the same scale as the game and makes F12/pixel tests inspect it.

use super::{Camera, MovementInputState, click_in_non_map_ui};
use crate::gameplay::model::GameState;
use crate::gameplay::ui_model::InGameUiModel;

/// Original cursor variants supported by current gameplay orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CursorKind {
    /// Retail pointing hand, including over controls (never the OS arrow).
    Hand,
    /// Legal movement destination.
    Move,
    /// Unreachable destination.
    NoMove,
    /// Currently authorized unique army attack, independent of movement pathing.
    Assault,
    /// Exact selected cargo has a current unload offer at this map cell.
    Unload,
    /// Pending unload has no exact current offer at this map cell.
    NoUnload,
    /// Scroll toward the top edge.
    ScrollUp,
    /// Scroll toward the bottom edge.
    ScrollDown,
    /// Scroll toward the left edge.
    ScrollLeft,
    /// Scroll toward the right edge.
    ScrollRight,
}

impl CursorKind {
    /// Installed art number and exact original hotspot, not a guessed center.
    pub(super) const fn art(self) -> (u16, (i32, i32)) {
        match self {
            Self::Hand => (1, (0, 0)),
            Self::Move => (2, (21, 21)),
            Self::NoMove => (3, (21, 21)),
            Self::Assault => (4, (21, 21)),
            /* Orders.txt::ORDER_UNLOAD cursor68/invalid69;
             * english/uidata/layouts/civ3.ldl::CivMouse names UC066/UC067,
             * both hotspot13/13. art() uses actual file numbers, not LDL index.
             */
            Self::Unload => (66,(13,13)),
            Self::NoUnload => (67,(13,13)),
            Self::ScrollUp => (10, (23, 0)),
            Self::ScrollDown => (11, (23, 45)),
            Self::ScrollLeft => (12, (0, 23)),
            Self::ScrollRight => (13, (45, 22)),
        }
    }

    /// Camera direction; moving the viewport right translates world pixels left.
    const fn scroll_delta(self) -> (i32, i32) {
        match self {
            Self::ScrollUp => (0, -1),
            Self::ScrollDown => (0, 1),
            Self::ScrollLeft => (-1, 0),
            Self::ScrollRight => (1, 0),
            Self::Hand | Self::Move | Self::NoMove | Self::Assault | Self::Unload | Self::NoUnload => (0, 0),
        }
    }
}

/// Tracks pointer/focus events without changing authoritative world state.
pub(super) fn track_pointer(
    event: &sdl2::event::Event,
    ui: &mut InGameUiModel,
    movement: &mut MovementInputState,
) {
    use sdl2::event::{Event, WindowEvent};
    match *event {
        Event::MouseMotion { x, y, .. }
        | Event::MouseButtonDown { x, y, .. }
        | Event::MouseButtonUp { x, y, .. } => {
            ui.pointer = Some((x, y));
            ui.keyboard_status = false;
        }
        Event::Window {
            win_event: WindowEvent::Leave | WindowEvent::FocusLost,
            ..
        } => {
            ui.pointer = None;
            ui.keyboard_status = false;
            ui.hovered_tile = None;
            movement.cancel_drag();
        }
        _ => {}
    }
}

/// Returns the original edge cursor, with vertical edges taking corner priority.
pub(super) fn edge_direction(pointer: Option<(i32, i32)>) -> Option<CursorKind> {
    let (x, y) = pointer?;
    let (width,height)=crate::gameplay::display::signed();
    if !(0_i32..width).contains(&x) || !(0_i32..height).contains(&y) {
        return None;
    }
    if y <= 2 {
        Some(CursorKind::ScrollUp)
    } else if y >= height.saturating_sub(2_i32) {
        Some(CursorKind::ScrollDown)
    } else if x < 4 {
        Some(CursorKind::ScrollLeft)
    } else if x > width.saturating_sub(4_i32) {
        Some(CursorKind::ScrollRight)
    } else {
        None
    }
}

/// Whether a modal UI owns pointer input and prevents edge scrolling/path cursors.
pub(super) fn pointer_blocked(state: &GameState, ui: &InGameUiModel) -> bool {
    !state.popups.is_empty()
        || ui.battle.as_ref().is_some_and(|view|!view.closed())
        || ui.open_menu.is_some()
        || ui.great_library.is_some()
        || ui.context.is_some()
        || ui.map_info.is_some()
        || ui.operation.is_some()
        || ui.messages.current().is_some()
        || ui.management.view.is_some()
}

/// Resolves feedback using the same legal/illegal preview that will be submitted.
pub(super) fn cursor_for_frame(
    state: &GameState,
    ui: &InGameUiModel,
    input: &MovementInputState,
) -> CursorKind {
    /* ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::MouseLGrabInside owns
     * RadarWindow.RadarMap pointer input. Keep civ3.ldl::CivMouse's hand during
     * the user's extended drag, rather than promising a competing edge pan.
     */
    if pointer_blocked(state, ui) || input.radar_drag {
        return CursorKind::Hand;
    }
    if let Some(edge) = edge_direction(ui.pointer) {
        return edge;
    }
    let Some((x, y)) = ui.pointer else {
        return CursorKind::Hand;
    };
    if click_in_non_map_ui(state,x, y) {return CursorKind::Hand;}
    if ui.management.transport.targeting() {
        return if ui.hovered_tile.is_some_and(|point|crate::gameplay::ui_model::transport::accepts(state,ui,point)) {CursorKind::Unload}else{CursorKind::NoUnload};
    }
    if input.active_unit().is_none() {return CursorKind::Hand;}
    /* ExecuteUnloadOrder/FinishUnloadOrder and MOVE_THEN_UNLOAD are cited
     * beside transport::targeting::plan_at. One current selected/all offer
     * supplies both cursor/path and single-passenger receipt delivery; no offer
     * means NoUnload at known shore, not permission for a ship-over-land move.
     */
    if !input.presentation_stale(state) && !input.attack_targeting() {
        if let Some(point)=ui.hovered_tile {
            if crate::gameplay::ui_model::transport::landing_plan(state,ui,point).is_some() {return CursorKind::Unload;}
            if crate::gameplay::ui_model::transport::landing_cell(state,point) {return CursorKind::NoUnload;}
        }
    }
    /* Released ArmyData::FinishMove/MoveIntoTransport and Orders.txt::
     * ORDER_BOARD_TRANSPORT accept an offered carrier cell, not ordinary land
     * passability. Use the SAME complete manifest as click/drag delivery;
     * civ3.ldl::CivMouse Move art/hotspot/scale remains unchanged.
     */
    if !input.presentation_stale(state) && !input.attack_targeting()
        && ui.hovered_tile.is_some_and(|point|input.active_unit().is_some_and(|unit|!crate::gameplay::ui_model::transport::boarding::actions(state,unit,Some(point)).is_empty()))
    {return CursorKind::Move;}
    if input.presentation_stale(state)
        || (!input.has_drag() && input.presented_unit_at(state, x, y).is_some())
    {
        return CursorKind::Hand;
    }
    /* Released ui/interface/controlpanelwindow.cpp::OrderDeliveryUpdate uses
     * Order::GetCursor after target testing; default/gamedata/Orders.txt::
     * ORDER_ATTACK uses AttackPosition/CanAttack and cursor3 (C_ASSAULT).
     * english/uidata/layouts/civ3.ldl::CivMouse.cursor3 supplies uc004.tga,
     * hotspot21/21, retained here via Assault.art(). ArmyData.cpp::
     * MoveIntoForeigner/VerifyAttack separates combat from ordinary movement.
     * Authoritative adaptation/bug fix: visible occupancy and a move preview
     * are not permission to attack. Share exact target validation with both
     * click and drag before empty-cell path rejection. Server cell-combat-v1
     * quotes authorize the tile, regardless of visible/hidden army count, for
     * an own army or admitted independent. Released armyevent.cpp::BattleEvent/
     * combatevent.cpp::StartCombatEvent likewise collect the whole cell.
     * Old pair quotes retain their partial-cell guard; unavailable/conflicting
     * quotes retain NoMove. No art/scaling changes.
     */
    if let Some(point) = ui.hovered_tile.filter(|point| super::combat::foreign_at(state, *point)) {
        return if input.active_unit().is_some_and(|unit| !crate::gameplay::ui_model::combat::actions(state, unit, point).is_empty()) {
            CursorKind::Assault
        } else {
            CursorKind::NoMove
        };
    }
    if input.attack_targeting() { return CursorKind::NoMove; }
    /* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::
     * SelectedItem::SetDrawablePathDest and gfx/tilesys/TileHighlight.cpp::
     * TiledMap::DrawLegalMove use engine paths, not destination vectors.
     * The modern viewer-route-preview-v1 result is a forecast: complete can
     * look valid, explicit blocked is NoMove, unknown/partial/unavailable is
     * neutral unless an independently current adjacent execution quote exists.
     * Native CivMouse art/geometry are unchanged; no new LDL control or scale.
     */
    if super::route_preview::target::supported(state) {
        if let Some((unit,target))=input.active_unit().zip(ui.hovered_tile).filter(|&(_,target)|super::route_preview::target::ordinary(state,input,target)) {
            if let Some(forecast)=input.route.forecast(state,unit,target) {
                match forecast.status() {crate::gameplay::server::route_preview::Status::Complete=>return CursorKind::Move,crate::gameplay::server::route_preview::Status::Blocked=>return CursorKind::NoMove,crate::gameplay::server::route_preview::Status::Partial|crate::gameplay::server::route_preview::Status::Unknown|crate::gameplay::server::route_preview::Status::Unavailable=>{}}
            }
            return if super::movement::offers::current_move(state,unit,target) {CursorKind::Move}else{CursorKind::Hand};
        }
    }
    if !input.planned_bad_path().is_empty() {
        return CursorKind::NoMove;
    }
    if input.planned_path().is_empty() {
        return CursorKind::Hand;
    }
    /* Released SelItem.cpp::SetDrawablePathDest/OrderDeliveryUpdate use engine
     * path admission (full source/LDL chain in movement/offers.rs). A retained
     * destination intent is NOT such admission. Preserve transport/combat cues
     * above, but use the normal civ3.ldl hand for an unquoted forecast rather
     * than falsely paint legal UC002 or call an unknown route unreachable.
     * One exact current adjacent move quote may still show the original Move
     * cursor, including source city/road/wonder exceptions. No art/UI scale edits.
     */
    if state.authoritative&&!input.active_unit().is_some_and(|id|ui.hovered_tile.is_some_and(|target|super::movement::offers::current_move(state,id,target))) {CursorKind::Hand}else{CursorKind::Move}
}

/// `profileDB.cpp` initializes ScrollDelay=3; `ui_CheckForScroll` uses 100ms units.
const SCROLL_DELAY_MS: u64 = 300;
/// Presentation ticks retain fractional time at varying rendering frame rates.
const SCROLL_TICK_MS: u64 = 16;

/// Re-evaluates the tile under a stationary pointer after a camera pan. Otherwise
/// edge scrolling would keep ordering toward the stale, pre-scroll destination.
pub(super) fn refresh_map_pointer(
    state: &GameState,
    ui: &mut InGameUiModel,
    camera: &Camera,
    input: &mut MovementInputState,
) {
    ui.hovered_tile = ui
        .pointer
        .filter(|&(x, y)| !click_in_non_map_ui(state,x, y))
        .and_then(|(x, y)| camera.screen_to_tile(x, y))
        .filter(|point| state.in_bounds(*point));
    if let Some(point) = ui.hovered_tile {
        input.preview_path_to(state, point);
        input.preview_landing_to(state,ui,point);
    } else {
        input.cancel_drag();
    }
}

/// Edge-scroll timing is independent of mouse-event frequency and render FPS.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct EdgeScroll {
    /// Direction, keyboard ownership and uninterrupted entry timestamp.
    active: Option<((i32, i32), bool, u64)>,
    /// Last simulated scroll tick, in milliseconds.
    last_tick: u64,
    /// Whether the initial activation tick still needs to be applied.
    first_tick: bool,
    /// Current explicitly selected mode; changing mode restarts its clock.
    accelerated: bool,
    /// Last delivered signed pixel step, not a gameplay movement velocity.
    last_step: (i32,i32),
    /// At most two half/quarter-speed release ticks; hard cancellation discards it.
    coast: u8,
}

impl EdgeScroll {
    /// Release ordinary input with a brief opt-in tail, never suspended catch-up.
    pub(super) const fn release(&mut self,now:u64) {
        if self.active.take().is_some() {
            self.coast=if self.accelerated {2_u8}else{0_u8};
            self.last_tick=now;
        }
    }
    /// Apply half then quarter of the last step, bounded to32ms after release.
    fn decelerate(&mut self,camera:&mut Camera,now:u64) {
        while self.coast>0_u8 && now>=self.last_tick.saturating_add(SCROLL_TICK_MS) {
            self.last_tick=self.last_tick.saturating_add(SCROLL_TICK_MS);
            let divisor=if self.coast==2_u8 {2_i32}else{4_i32};
            camera.pan_pixels(self.last_step.0.checked_div(divisor).unwrap_or(0_i32),self.last_step.1.checked_div(divisor).unwrap_or(0_i32));
            self.coast=self.coast.saturating_sub(1_u8);
        }
    }
    /// Exact next source activation/scroll tick; service wakes need not render.
    pub(super) fn next_tick(&self,now:u64)->Option<u64> {
        if self.coast>0_u8 {return Some(self.last_tick.saturating_add(SCROLL_TICK_MS).saturating_sub(now));}
        let (_,keyboard,entered)=self.active?;
        let next=if self.first_tick {entered.saturating_add(if keyboard {0_u64}else{SCROLL_DELAY_MS})}
            else {self.last_tick.saturating_add(SCROLL_TICK_MS)};
        Some(next.saturating_sub(now))
    }
    /* Released ctp2_source/ctp2_code/ctp/civ3_main.cpp::ui_CheckForScroll
     * gives keyboard arrows immediate ScrollMap and mouse edges profileDB's
     * ScrollDelay*100ms. g_smoothScroll defaults FALSE: ScrollMap uses a full
     * zoomed tile-width/ground-row step, NOT the smooth acceleration amount.
     * TRUE uses ScrollMapSmooth with elapsed/50+1, capped at source tile steps.
     * User explicitly requests a persisted opt-in to that ramp. Keep source
     * mouse delay/vertical-corner priority, full-speed default and immediate
     * arrow activation; optional ramp applies to either held input. The existing
     * Cartesian painter uses94px width/24px ground row (72px image includes
     * headroom), not new LDL/scaling. Fixed16ms ticks retain frame independence;
     * Requested follow-up doubles ramp steps (2*(elapsed/50+1)), still capped
     * at source full-speed tile steps, and adds only two16ms release ticks at
     * half/quarter final velocity. This is a client QoL policy, not source smooth
     * scrolling. Focus/modal/opposed-key/mode-change cancellation has NO tail.
     * cap catch-up at4 ticks so focus/stalls cannot fling the camera. Keyboard
     * owns the gesture before mouse edges, including opposed-key cancellation.
     */
    /// Applies source activation timing and selected speed with bounded catch-up.
    pub(super) fn update(
        &mut self,
        camera: &mut Camera,
        pointer: Option<(i32, i32)>,
        keyboard: Option<(i32, i32)>,
        blocked: bool,
        accelerated: bool,
        now: u64,
    ) {
        let is_keyboard=keyboard.is_some();
        let direction=keyboard.or_else(||edge_direction(pointer).map(CursorKind::scroll_delta));
        if blocked || self.accelerated!=accelerated || direction==Some((0_i32,0_i32)) {
            *self=Self::default();
        }
        if blocked || direction==Some((0_i32,0_i32)) {return;}
        let Some((dx,dy))=direction else {
            self.release(now);
            if accelerated {self.decelerate(camera,now);}
            return;
        };
        self.coast=0_u8;
        if self.active.is_none_or(|(active_direction,source,_)|active_direction!=(dx,dy)||source!=is_keyboard) || self.accelerated!=accelerated {
            self.active=Some(((dx,dy),is_keyboard,now));self.accelerated=accelerated;self.first_tick=true;
        }
        let Some((_,_,entered))=self.active else {return;};
        let started=entered.saturating_add(if is_keyboard {0_u64}else{SCROLL_DELAY_MS});
        if now<started {return;}
        let first=self.first_tick;
        let available=if first {self.last_tick=started;now.saturating_sub(started).div_euclid(SCROLL_TICK_MS).saturating_add(1_u64)}else{now.saturating_sub(self.last_tick).div_euclid(SCROLL_TICK_MS)};
        for tick in 0_u64..available.min(4_u64) {
            if !first||tick!=0_u64 {self.last_tick=self.last_tick.saturating_add(SCROLL_TICK_MS);}
            let limit_x=u64::from(camera.tile_width());let limit_y=u64::from(camera.tile_height().div_euclid(3_u32));
            let acceleration=self.last_tick.saturating_sub(started).div_euclid(50_u64).saturating_add(1_u64).saturating_mul(2_u64);
            let amount_x=i32::try_from(if accelerated {acceleration.min(limit_x)}else{limit_x}).unwrap_or(i32::MAX);
            let amount_y=i32::try_from(if accelerated {acceleration.min(limit_y)}else{limit_y}).unwrap_or(i32::MAX);
            self.last_step=(dx.saturating_mul(amount_x),dy.saturating_mul(amount_y));
            camera.pan_pixels(self.last_step.0,self.last_step.1);
        }
        self.first_tick=false;
        if available>4_u64 {self.last_tick=now;}
    }
}

/// Restores the caller's OS-cursor visibility on every exit path, including errors.
pub(super) struct SoftwareCursorGuard {
    /// SDL mouse handle retained until gameplay releases the window.
    mouse: sdl2::mouse::MouseUtil,
    /// Visibility state inherited from the menu/window owner.
    was_visible: bool,
}

impl SoftwareCursorGuard {
    /// Hides the OS cursor while the original cursor is composed in the framebuffer.
    pub(super) fn new() -> Result<Self, crate::gameplay::GameplayError> {
        let sdl = sdl2::init().map_err(crate::gameplay::runtime_error)?;
        let mouse = sdl.mouse();
        let was_visible = mouse.is_cursor_showing();
        mouse.show_cursor(false);
        Ok(Self { mouse, was_visible })
    }

    /// Focus/window handoffs may restore SDL's native visibility; keep the OS
    /// arrow hidden on every presented gameplay frame, not only at loop entry.
    pub(super) fn refresh(&self) {
        self.mouse.show_cursor(false);
    }
}

impl Drop for SoftwareCursorGuard {
    fn drop(&mut self) {
        self.mouse.show_cursor(self.was_visible);
    }
}

#[cfg(test)]
mod tests;
