//! User-requested display-mode extension using the installed Graphics switch art.
use super::{ManagementUi, ManagerIntent, ManagerKind, ManagerWidget};
/// Gameplay-only scale row and exact percent presentation.
pub(in crate::gameplay) mod scale;
use crate::config::ctp2_options::Ctp2DisplayMode;
use crate::gameplay::{GameplayError, assets::layout::{LayoutBook, LayoutNode}};

/* Released ctp2_source/ctp2_code/ui/interface/graphicsscreen.cpp::
 * graphicsscreen_Initialize/checkPress/selectResolution/exitPress and
 * graphicsresscreen.cpp::graphicsresscreen_acceptPress wire original Graphics,
 * resolution selection and Close/return. Installed English graphics.ldl::
 * GraphicsWindow/GRAPHICS_CHECKBOX and ResolutionButton establish source fonts,
 *24px upbt11u0/u1 switches and SP_BUTTON_SMALL style. The existing client uses
 * a390px reference-variant dialog; this user-requested extension inserts one
 * three-choice24px row at its old resolution y325, moves resolution down40px,
 * and increases that dialog40px, without changing its existing variant rows.
 * Choices at x30/240/450 use200px widths inside680px. Selection is exclusive,
 * live and retained on Close/ESC, not retail's restart-only resolution behavior.
 * Layout resolution continues to center the enlarged popup; scaling is unchanged.
 */
/// Adds native/source-font controls once during read-only source resolution.
pub(super) fn configure(root: &mut LayoutNode, book: &LayoutBook) -> Result<(), GameplayError> {
    super::fidelity::set(root, "", &[("heightpix", "430")]);
    super::fidelity::set(root, "ResolutionButton", &[("ypix", "365")]);
    for ((_, name), x) in Ctp2DisplayMode::CHOICES.into_iter().zip([30_i32, 240_i32, 450_i32]) {
        let mut control = book.resolve("GRAPHICS_CHECKBOX")?;
        name.clone_into(&mut control.name);
        control.children.clear();
        for (key, value) in [("xpix", x.to_string()), ("ypix", "325".to_owned()),
            ("widthpix", "200".to_owned()), ("heightpix", "24".to_owned()),
            ("text", name.to_owned()), ("objecttype", "aui_Switch".to_owned())] {
            control.fields.insert(key.to_owned(), value);
        }
        root.children.insert(0, control);
    }
    scale::configure(root,book)
}

/// Same intent for accessible activation, pointer release and focused keyboard input.
pub(super) fn binding(ui:&ManagementUi, kind: ManagerKind, path: &str) -> Option<ManagerIntent> {
    if kind != ManagerKind::Graphics { return None; }
    if path==scale::SLIDER {return Some(ManagerIntent::Select("ui-scale".to_owned(),ui.ui_scale.percent().to_string()));}
    Ctp2DisplayMode::from_label(path)?;
    Some(ManagerIntent::Select("display-mode".to_owned(), path.to_owned()))
}

/// Rejects malformed/cross-manager values rather than storing a fake preference.
pub(super) fn apply(mode: &mut Ctp2DisplayMode, scale:&mut crate::config::ctp2_options::ui_scale::UiScale, kind: ManagerKind, key:&str, value: &str) -> bool {
    if kind != ManagerKind::Graphics { return false; }
    if key=="ui-scale" {
        let Some(selected)=value.parse::<u16>().ok().and_then(crate::config::ctp2_options::ui_scale::UiScale::from_percent) else{return false;};
        *scale=selected;return true;
    }
    let Some(selected) = Ctp2DisplayMode::from_label(value) else { return false; };
    *mode = selected;
    true
}

/// Selected art and semantic state always agree, including on authoritative refresh.
pub(super) fn decorate(ui:&ManagementUi, kind: ManagerKind, widgets: &mut [ManagerWidget]) {
    if kind != ManagerKind::Graphics { return; }
    scale::decorate(ui,widgets);
    for widget in widgets {
        if let Some(selected) = Ctp2DisplayMode::from_label(&widget.id) {
            widget.selected = selected == ui.display_mode;
            widget.node.fields.insert("image0".to_owned(), if widget.selected { "upbt11u1.tga" } else { "upbt11u0.tga" }.to_owned());
        }
    }
}
