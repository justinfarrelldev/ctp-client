//! Original 24px menu bar and right-to-left resource layout.

use super::chrome::{draw_art, draw_dropdown_chrome, tiled_ui};
use super::text::{draw_centered_text, draw_text};
use super::{DROPDOWN_DISABLED_TEXT_COLOR, DROPDOWN_ENABLED_TEXT_COLOR, TOP_MENU_TEXT_COLOR};
use crate::gameplay::model::GameState;
use crate::gameplay::display;
use crate::gameplay::runtime::textures::GameplayTextures;
use crate::gameplay::ui_model::{InGameUiModel, MENU_BAR_HEIGHT};
use crate::gameplay::{GameplayError, runtime_error};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use crate::gameplay::runtime::fonts::Font;
use sdl2::video::Window;
/// Fileless native balance/availability pixels and actual retained receipt updates.
#[cfg(test)]
mod tests;

/* Released ui/aui_ctp2/ctp2_menubar.cpp::{InitCommon,AddChild,DrawThis}
 * spans g_ScreenWidth, packs menu buttons from x0 and non-menu counters from
 * the right. Installed controlpanel.ldl::MainMenu uses UPTB00.TGA for the grey
 * uncovered gap, MENU_BUTTON for Civ/City/Units/Diplomacy/Stats/Options and
 * PollutionBar/HappinessBar/PWStatic/GoldStatic with upic36/35/33/34 icons.
 * Preserve native widths/fonts/art and draw the original background across
 * the newly exposed gap; no stretching individual controls or menu changes.
 */
/// Draws source menu art at native size; no stretched font or pale bitmap fallback.
pub(super) fn draw_top_menu(
    canvas: &mut Canvas<Window>,
    textures: &GameplayTextures<'_>,
    state: &GameState,
    ui: &InGameUiModel,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    tiled_ui(canvas,textures,"uptb00.rim",Rect::new(0_i32,0_i32,display::size().0,MENU_BAR_HEIGHT))?;
    for button in &ui.menu_buttons {
        let rect = Rect::new(button.x, 0, button.width, MENU_BAR_HEIGHT);
        tiled_ui(canvas,textures,"uptbtest.rim",rect)?;
        draw_centered_text(canvas, font, button.label, rect, TOP_MENU_TEXT_COLOR, true)?;
    }
    draw_resources(canvas, textures, state, font)?;
    if let Some(category) = ui.open_menu {
        if let Some(rect) = ui.dropdown_rect(category) {
            draw_dropdown_chrome(canvas, textures, rect.x, rect.y, rect.width, rect.height)?;
            let shortcut_right = rect
                .x
                .saturating_add(i32::try_from(rect.width).map_or(0_i32, |v| v))
                .saturating_sub(7_i32);
            for (index, item) in ui.items_for(category).iter().enumerate() {
                if let Some(row) = ui.dropdown_row_rect(category, index) {
                    let color = if item.enabled {
                        DROPDOWN_ENABLED_TEXT_COLOR
                    } else {
                        DROPDOWN_DISABLED_TEXT_COLOR
                    };
                    draw_text(
                        canvas,
                        font,
                        item.label,
                        row.x.saturating_add(7_i32),
                        row.y.saturating_add(1_i32),
                        color,
                    )?;
                    let shortcut_width = font
                        .and_then(|font| font.size_of(item.shortcut).ok())
                        .map_or_else(
                            || {
                                u32::try_from(item.shortcut.len())
                                    .map_or(0_u32, |v| v.saturating_mul(6_u32))
                            },
                            |size| size.0,
                        );
                    let shortcut_x = shortcut_right
                        .saturating_sub(i32::try_from(shortcut_width).map_or(0_i32, |v| v));
                    draw_text(
                        canvas,
                        font,
                        item.shortcut,
                        shortcut_x,
                        row.y.saturating_add(1_i32),
                        color,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/* Released ctp2_source/ctp2_code/ui/interface/DomesticControlPanel.cpp::
 * DomesticControlPanel constructor/Update/UpdateGoldPW binds static (not clickable)
 * MainMenu.GoldStatic/PWStatic to Player::GetGold/GetMaterialsStored. Installed
 * english/uidata/layouts/controlpanel.ldl::MainMenu keeps82px numeric fields,
 *36px meters and upic34/33/36 icons. Server visibility.go::diplomacyProjection
 * emits the SAME own Nation.Gold/PublicWorks balances; omitted omitempty zeros
 * inside a PRESENT diplomacy object are valid zeros. An absent object establishes
 * no known balance; never fall back to scores, city income or hidden data.
 * Retain literal server balance, native source style and ordinary receipt-cache
 * invalidation; unknown uses source-style ASCII--- as a modern protocol fallback.
 *
 * domesticcontrolpanel_PollutionDrawCallback uses GLOBAL current pollution /
 * GetNextTrigger, not local visible tile pollution or own city output. Server
 * engine/global_pollution_observation.go::Inspector.GlobalPollution now supplies
 * the retained public aggregate. Bind its version/revision/turn/pin to the SAME
 * snapshot. Callback inset is left+4/right-6/top+5/bottom-5, black then red.
 * Clamp red to that interior (original could overpaint its frame), handle zero
 * threshold without original division-by-zero, and use integer wide arithmetic.
 * White--- (unavailable) and OFF (disabled) are explicit protocol additions,
 * never a claimed retail value; signed negative known levels paint empty.
 */
/// Explicit kind prevents absent monetary data being confused with a zero meter.
enum Readout {
    /// Current known balance, or no admitted own-nation envelope.
    Balance(Option<i32>),
    /// Existing source-color meter, independent of numeric monetary labels.
    Meter(Color),
    /// Public pollution uses original insets and an explicit availability state.
    Pollution(PollutionMeter),
}

/// Exact drawable pollution state, also included in retained HUD dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gameplay::runtime) enum PollutionMeter {
    /// Admitted ratio converted to the original26px interior.
    Available(u32),
    /// Explicitly disabled by the pinned game rules.
    Disabled,
    /// Missing, unsupported, stale or incomplete observation.
    Unavailable,
}

/// Admit only this snapshot's public aggregate, never tile/city approximations.
pub(in crate::gameplay::runtime) fn pollution(state: &GameState) -> PollutionMeter {
    let Some(viewer) = state.viewer.as_ref() else { return PollutionMeter::Unavailable; };
    let Some(observation) = viewer.interface.global_pollution.as_ref() else { return PollutionMeter::Unavailable; };
    if observation.version != "ctp2-public-global-pollution-v1"
        || observation.revision != viewer.revision || observation.turn != viewer.turn
        || observation.rules_hash.is_empty()
        || viewer.interface.rules.as_ref().and_then(|rules| rules["content_hash"].as_str()) != Some(observation.rules_hash.as_str())
    { return PollutionMeter::Unavailable; }
    match observation.status.as_str() {
        "disabled" => PollutionMeter::Disabled,
        "available" => {
            let (Some(level), Some(trigger)) = (observation.level, observation.next_trigger) else { return PollutionMeter::Unavailable; };
            if trigger <= 0_i64 { return PollutionMeter::Unavailable; }
            let width = i128::from(level.max(0_i64)).saturating_mul(26_i128).checked_div(i128::from(trigger)).unwrap_or(0_i128).clamp(0_i128,26_i128);
            PollutionMeter::Available(u32::try_from(width).unwrap_or(0_u32))
        }
        _ => PollutionMeter::Unavailable,
    }
}

/// Exact drawable balances shared by painting and scoped HUD invalidation.
pub(super) fn balances(state:&GameState)->(Option<i32>,Option<i32>) {
    let known=!state.authoritative||state.viewer.as_ref().is_some_and(|viewer|viewer.diplomacy.is_some());
    (known.then_some(state.public_works),known.then_some(state.gold))
}

/// Paint original pollution interior; availability markers are protocol additions.
fn draw_pollution(canvas: &mut Canvas<Window>, font: Option<&Font<'_, '_>>, right: i32, value: PollutionMeter) -> Result<(),GameplayError> {
    canvas.set_draw_color(Color::BLACK);
    canvas.fill_rect(Rect::new(right.saturating_add(4_i32),5_i32,26_u32,14_u32)).map_err(runtime_error)?;
    match value {
        PollutionMeter::Available(width) => {
            if width > 0_u32 {
                canvas.set_draw_color(Color::RGB(255_u8,0_u8,0_u8));
                canvas.fill_rect(Rect::new(right.saturating_add(4_i32),5_i32,width,14_u32)).map_err(runtime_error)?;
            }
        }
        PollutionMeter::Disabled | PollutionMeter::Unavailable => draw_centered_text(canvas,font,if value == PollutionMeter::Disabled {"OFF"} else {"---"},Rect::new(right,0_i32,36_u32,24_u32),Color::WHITE,false)?,
    }
    Ok(())
}

/// Mirrors `ctp2_MenuBar::AddChild`: counters and icons fill from the right.
fn draw_resources(
    canvas: &mut Canvas<Window>,
    textures: &GameplayTextures<'_>,
    state: &GameState,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    let mut right = display::signed().0;
    let (public_works,gold)=balances(state);
    for (icon, width, readout) in [
        ("upic36.rim", 36_u32, Readout::Pollution(pollution(state))),
        ("upic35.rim", 36_u32, Readout::Meter(Color::RGB(255, 255, 0))),
        ("upic33.rim", 82_u32, Readout::Balance(public_works)),
        ("upic34.rim", 82_u32, Readout::Balance(gold)),
    ] {
        right = right.saturating_sub(i32::try_from(width).map_or(0_i32, |v| v));
        tiled_ui(canvas,textures,"uptb02.rim",Rect::new(right,0_i32,width,24_u32))?;
        if let Some(cap) = textures.ui_texture("uptb03.rim") {
            let size = cap.query();
            let cap_x = right.saturating_add(
                i32::try_from(width.saturating_sub(size.width)).map_or(0_i32, |v| v),
            );
            draw_art(canvas, textures, "uptb03.rim", cap_x, 0)?;
        }
        let meter=match readout {Readout::Meter(color)=>Some(color),Readout::Pollution(_) | Readout::Balance(_)=>None};
        if let Some(color) = meter {
            canvas.set_draw_color(color);
            canvas
                .fill_rect(Rect::new(
                    right.saturating_add(3_i32),
                    7,
                    width.saturating_sub(8_u32),
                    14,
                ))
                .map_err(runtime_error)?;
        }
        match readout {
            Readout::Balance(value)=>draw_centered_text(canvas,font,&value.map_or_else(||"---".to_owned(),|amount|amount.to_string()),Rect::new(right,0_i32,width,24_u32),Color::RGB(50_u8,50_u8,50_u8),false)?,
            Readout::Pollution(value)=>draw_pollution(canvas,font,right,value)?,
            Readout::Meter(_)=>{},
        }
        if let Some(texture) = textures.ui_texture(icon) {
            let size = texture.query();
            right = right.saturating_sub(i32::try_from(size.width).map_or(0_i32, |v| v));
            let y = i32::try_from(
                MENU_BAR_HEIGHT
                    .saturating_sub(size.height)
                    .div_euclid(2_u32),
            )
            .map_or(0_i32, |v| v);
            draw_art(canvas, textures, icon, right, y)?;
        }
    }
    Ok(())
}
