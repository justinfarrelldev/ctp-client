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
    scale::configure(root,book)?;
    /* New user-requested Show FPS preference, not retail behavior. Released
     * graphicsscreen.cpp::graphicsscreen_Initialize/checkPress and installed
     * ctp2/ctp2_data/english/uidata/layouts/graphics.ldl::GRAPHICS_CHECKBOX supply
     * the same upbt11u0/u1 artwork, source font and24px checkbox as other rows.
     * This existing six-row client variant has no vacant slot: insert a30px
     * row below its last source switch (y340 after the retained UI-scale row),
     * move only display-mode/resolution/Close down30px and grow490->520px.
     * Counter itself stays at the physical window corner, not inside this UI scale.
     */
    for child in &mut root.children {
        if let Some(y)=child.integer("ypix").filter(|y|*y>=385_i32) {child.fields.insert("ypix".to_owned(),y.saturating_add(30_i32).to_string());}
    }
    root.fields.insert("heightpix".to_owned(),"520".to_owned());
    let mut fps=book.resolve("GRAPHICS_CHECKBOX")?;"ShowFpsButton".clone_into(&mut fps.name);fps.children.clear();
    for (key,value) in [("xpix","30"),("ypix","365"),("widthpix","300"),("heightpix","24"),("text","Show FPS"),("objecttype","aui_Switch")] {fps.fields.insert(key.to_owned(),value.to_owned());}
    root.children.insert(0_usize,fps);
    /* New user-requested camera option, NOT an original Graphics preference.
     * Released ctp2_source/ctp2_code/ctp/civ3_main.cpp::ui_CheckForScroll:
     * g_smoothScroll=false selects full-speed ScrollMap;
     * true selects accelerated ScrollMapSmooth. graphicsscreen.cpp::
     * graphicsscreen_Initialize/checkPress/exitPress and installed graphics.ldl::
     * GRAPHICS_CHECKBOX/GraphicsWindow establish upbt11u0/u1, original font,
     * 24px switch, modal ownership and Close navigation. Reuse the existing FPS
     * row's x30/300px width and30px pitch: camera y395, mode/resolution down30,
     * root520->550, bottom-anchored Close follows its existing margin. This is
     * an explicit additive user option, not ad-hoc scaling or a retail LDL node.
     * binding/apply/decorate below share exact local boolean intent for pointer,
     * keyboard and accessibility; the session clock reads it without game orders.
     */
    for child in &mut root.children {
        if let Some(y)=child.integer("ypix").filter(|y|*y>=415_i32) {child.fields.insert("ypix".to_owned(),y.saturating_add(30_i32).to_string());}
    }
    root.fields.insert("heightpix".to_owned(),"550".to_owned());
    let mut camera=book.resolve("GRAPHICS_CHECKBOX")?;
    "CameraAccelerationButton".clone_into(&mut camera.name);camera.children.clear();
    for (key,value) in [("xpix","30"),("ypix","395"),("widthpix","300"),("heightpix","24"),("text","Accelerated Camera"),("objecttype","aui_Switch")] {camera.fields.insert(key.to_owned(),value.to_owned());}
    root.children.insert(0_usize,camera);Ok(())
}

/// Same intent for accessible activation, pointer release and focused keyboard input.
pub(super) fn binding(ui:&ManagementUi, kind: ManagerKind, path: &str) -> Option<ManagerIntent> {
    if kind != ManagerKind::Graphics { return None; }
    if path=="CameraAccelerationButton" {return Some(ManagerIntent::Select("camera-acceleration".to_owned(),(!ui.camera_acceleration.enabled()).to_string()));}
    if path=="ShowFpsButton" {return Some(ManagerIntent::Select("show-fps".to_owned(),(!ui.show_fps).to_string()));}
    if path==scale::SLIDER {return Some(ManagerIntent::Select("ui-scale".to_owned(),ui.ui_scale.percent().to_string()));}
    Ctp2DisplayMode::from_label(path)?;
    Some(ManagerIntent::Select("display-mode".to_owned(), path.to_owned()))
}

/// Rejects malformed/cross-manager values rather than storing a fake preference.
pub(super) fn apply(mode: &mut Ctp2DisplayMode, scale:&mut crate::config::ctp2_options::ui_scale::UiScale, show_fps:&mut bool, camera_acceleration:&mut crate::config::ctp2_options::Ctp2Toggle, kind: ManagerKind, key:&str, value: &str) -> bool {
    if kind != ManagerKind::Graphics { return false; }
    if key=="camera-acceleration" {let Ok(selected)=value.parse::<bool>() else {return false;};*camera_acceleration=crate::config::ctp2_options::Ctp2Toggle::new(selected);return true;}
    if key=="show-fps" {let Ok(selected)=value.parse::<bool>() else {return false;};*show_fps=selected;return true;}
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
        if widget.id=="CameraAccelerationButton" {widget.selected=ui.camera_acceleration.enabled();widget.node.fields.insert("image0".to_owned(),if widget.selected {"upbt11u1.tga"}else{"upbt11u0.tga"}.to_owned());}
        if widget.id=="ShowFpsButton" {widget.selected=ui.show_fps;widget.node.fields.insert("image0".to_owned(),if widget.selected {"upbt11u1.tga"}else{"upbt11u0.tga"}.to_owned());}
        if let Some(selected) = Ctp2DisplayMode::from_label(&widget.id) {
            widget.selected = selected == ui.display_mode;
            widget.node.fields.insert("image0".to_owned(), if widget.selected { "upbt11u1.tga" } else { "upbt11u0.tga" }.to_owned());
        }
    }
}
