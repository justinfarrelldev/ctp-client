//! User-requested UI-only scale row; retail Graphics has no such preference.
use super::super::{ManagementUi,ManagerWidget};
use crate::{config::ctp2_options::ui_scale::UiScale,gameplay::{GameplayError,assets::layout::{LayoutBook,LayoutNode}}};
/// Stable slider identity shared by native and accessible input.
pub(in crate::gameplay) const SLIDER:&str="UiScaleSlider";
/* Released ui/interface/graphicsscreen.cpp::graphicsscreen_Initialize and
 * graphics.ldl::GraphicsWindow.UnitSpeedSlider/UnitSpeedName construct C3Slider
 * using uptg20e/upba2513 and CTP2_STANDARD_FONT. UI scale is explicitly NEW,
 * requested by the user, not a claimed retail option. Insert a60px row above
 * existing controls, preserve their source art/fonts, and move existing rows
 * down60px. Keep the new scale row near the top and its track within the visible
 * width even at2x so keyboard/Home and pointer can recover oversized HUDs.
 * New24px track uses the source thumb resampled to24px; a20px caption and
 * spacing fit the60px insertion. Recovery clamps use30px source side padding
 * and55px top (24px menu +20px caption +11px new spacing), not retail scaling.
 * Oversized existing dialogs/HUDs may still clip; this is not automatic fitting.
 * Follow-up request caps at2x, with eight quarter-step stops and source-style
 * ticks: ui/interface/soundscreen.cpp::soundscreen_Initialize constructs
 * SFXSlider/MusicSlider from english/uidata/layouts/sound.ldl (ticks1).
 * These new scale stops are not retail volume values. Only overlays scale.
 */
/// Adds the new row while retaining the already configured Graphics variant.
pub(super) fn configure(root:&mut LayoutNode,book:&LayoutBook)->Result<(),GameplayError> {
    for child in &mut root.children {
        if let Some(y)=child.integer("ypix").filter(|y|*y>=45_i32) {child.fields.insert("ypix".to_owned(),y.saturating_add(60_i32).to_string());}
    }
    root.fields.insert("heightpix".to_owned(),"490".to_owned());
    let mut slider=root.child("UnitSpeedSlider").cloned().ok_or_else(||crate::gameplay::asset_error("missing source Graphics slider".to_owned()))?;
    SLIDER.clone_into(&mut slider.name);slider.fields.remove("xanchor");
    for (key,value) in [("xpix","30"),("ypix","65"),("widthpix","500"),("heightpix","24"),("maxxval","7"),("xval","3"),("ticks","1")] {slider.fields.insert(key.to_owned(),value.to_owned());}
    let mut label=book.resolve("CTP2_STANDARD_FONT")?; "UiScaleValue".clone_into(&mut label.name);label.children.clear();
    for (key,value) in [("objecttype","c3_Static"),("xpix","30"),("ypix","45"),("widthpix","220"),("heightpix","20"),("text","UI Scale: 1.00×"),("just","left")] {label.fields.insert(key.to_owned(),value.to_owned());}
    root.children.insert(0_usize,slider);root.children.insert(0_usize,label);Ok(())
}
/// Actual or captured drag-preview percent; previews never move the slider itself.
pub(in crate::gameplay) fn value(ui:&ManagementUi)->UiScale {
    ui.scroll_drag.as_ref().filter(|capture|capture.0=="ui-scale").and_then(|capture|u16::try_from(capture.1).ok()).and_then(UiScale::from_percent).unwrap_or(ui.ui_scale)
}
/// Matches the source track/thumb to the exact live or preview preference.
pub(super) fn decorate(ui:&ManagementUi,widgets:&mut [ManagerWidget]) {
    let scale=value(ui);
    let Some(rect)=widgets.iter().find(|widget|widget.id==SLIDER).map(|widget|widget.rect) else{return;};
    let left=rect.x.max(30_i32);let top=rect.y.max(55_i32);
    let available=crate::gameplay::display::signed().0.saturating_sub(left).saturating_sub(30_i32);
    if let Some(label)=widgets.iter_mut().find(|widget|widget.id=="UiScaleValue") {label.label=format!("UI Scale: {} (0.25×–2×)",scale.label());label.rect.x=left;label.rect.y=top.saturating_sub(20_i32);label.rect.width=label.rect.width.min(u32::try_from(available.max(9_i32)).unwrap_or(9_u32));}
    let width=rect.width.min(u32::try_from(available.max(9_i32)).unwrap_or(9_u32));
    for widget in widgets {
        if widget.id==SLIDER||widget.id==format!("{SLIDER}/track") {widget.rect.x=left;widget.rect.y=top;widget.rect.width=width;}
        if widget.id==format!("{SLIDER}/thumb") {
            widget.rect.y=top;widget.rect.x=left.saturating_add(i32::try_from(width.saturating_sub(widget.rect.width).saturating_mul(u32::from(scale.percent().saturating_sub(25_u16))).div_euclid(175_u32)).unwrap_or(0_i32));
        }
    }
}
