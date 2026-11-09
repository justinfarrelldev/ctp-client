//! Exact installed references for the first receipt-opened production UI.
use super::art_name;
use crate::gameplay::{
    assets::layout::LayoutNode,
    runtime::textures::GameplayTextures,
    ui_model::management::{ManagementUi, ManagerKind},
};
use alloc::collections::BTreeSet;
use std::path::Path;

/* Released ctp2_source/ctp2_code/ui/interface/EditQueue.cpp::EditQueue,
 * Initialize/Display build editqueue.ldl::BuildEditorWindow through aui_Ldl::
 * BuildHierarchyFromRoot; the same file creates eq_UnitItem,
 * eq_BuildingWonderItem/eq_QueueListItem. aui_common/aui_imagebase.cpp::
 * aui_ImageBase::{InitCommonLdl,SetImage} binds numbered image states;
 * ui/aui_ctp2/patternbase.cpp::PatternBase::{InitCommonLdl,InitCommon} binds
 * patterns. controlpanel.ldl::ControlPanelWindow supplies the lower tabs.
 * Existing management_input::open_pending_build opens Build only after an own
 * city receipt. Preserve every callback, server target and source pixel; this
 * modern optimization prepares only installed static references before the
 * first interactive frame, not a fabricated city or an offscreen dialog.
 * Profiling found descriptor construction~0.6ms versus~107ms first Build paint.
 * Raw artwork preparation moves work/memory to loading, not a steady-FPS gain.
 * Generic texture owner bounds this to256 attempts/4MiB new RGBA bytes and
 * keeps ordinary lazy errors/fallback. No all-manager/portrait sweep, scaling,
 * source dimensions/colors, visibility, style, control or driver changes.
 */
/// Prepare only first-production chrome and shared lower-panel/runtime rows.
pub(in crate::gameplay::runtime) fn prepare(textures: &mut GameplayTextures<'_>, ui: &ManagementUi, flags: u32) {
    let names = names(ui);
    let report = textures.prepare_ui_images(flags, names.iter().map(String::as_str));
    log::debug!("Initial production UI source-art preparation: {report:?}");
}
/// Canonical original image/pattern references, deduplicated across inheritance
/// and runtime row templates. Unrelated manager/portrait data never enters it.
fn names(ui: &ManagementUi) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if let Some(root) = ui.layouts.get(&ManagerKind::Build) {
        collect(root, &mut names);
    }
    collect(&ui.panel, &mut names);
    for root in ui.row_templates.values() {
        collect(root, &mut names);
    }
    names
}
/// Use the renderer's exact TGA/RIM normalization; numeric/boolean/style fields
/// are not image names. Keep optional placeholder handling out of actual draws.
fn collect(node: &LayoutNode, names: &mut BTreeSet<String>) {
    for (key, value) in &node.fields {
        let image = key
            .strip_prefix("image")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit()));
        if image || key == "pattern" {
            let name = art_name(value);
            if Path::new(&name).extension().is_some_and(|extension|extension.eq_ignore_ascii_case("rim"))
                && !name.eq_ignore_ascii_case("error.rim")
                && names.len() < 256_usize
            {
                names.insert(name);
            }
        }
    }
    for child in &node.children {
        collect(child, names);
    }
}
/// Fileless original-reference scope/normalization regressions.
#[cfg(test)]
mod tests;
