//! Exact installed topic database -> uniticon.txt associations, never game rules.
use super::{BTreeMap, LibraryArt, field, records};

/* Released ctp2_source/ctp2_code/ui/interface/CityControlPanel.cpp::
 * UpdateBuildItem -> GetBuildIcon follows UnitRecord::GetDefaultIcon()->
 * IconRecord::GetLargeIcon, not "ICON_" + the unit's name. The original
 * controlpanel.ldl::CityTab.TabPanel.BuildProgress and ctp_template.ldl::
 * CTP2_PROGRESS_DISPLAY retain the portrait geometry. Library/Unit Manager
 * consume the same DefaultIcon record for their still/small/StatText links.
 * Installed default/gamedata/Units.txt::UNIT_CATAMARAN explicitly names
 * uniticon.txt::ICON_UNIT_CATAMARANS (plural), whose UPUP007L/A/B images and
 * UNIT_CATAMARAN_SUMMARY belong to the singular canonical unit. Stripping
 * ICON_ alone loses that association and made the city portrait blank.
 * GreatLibraryWindow::SetTechMode/GetIconRecText (released ui/interface/
 * greatlibrarywindow.cpp) likewise follows each category's GetDefaultIcon or
 * GetIcon, and ConceptDB's explicit CONCEPT_DEFAULT_ICON. Source greatlibrary.ldl
 * Statistics/Gameplay/History panels, science.ldl progress and controlpanel.ldl
 * portraits retain their existing geometry/fonts. The same defect affects three
 * renamed wonders, Freight Transport, all government keys and many terrain/goods
 * keys. Respect even an explicit default/logo image instead of an obsolete
 * similarly-named icon. Resolve every category once, read-only, without guessed
 * rules or sprite numbers; one frozen dictionary prevents cross-category alias
 * chains. Original NULL remains absent, not a fabricated replacement portrait.
 */
/// Rebinds canonical content to its explicit original icon; missing is unknown.
pub(super) fn bind(art: &mut BTreeMap<String, LibraryArt>, icons: &BTreeMap<String, LibraryArt>, source: &str, icon_field: &str) {
    for (id, fields) in records(source) {
        let linked = field(&fields, icon_field)
            .and_then(|icon| icon.strip_prefix("ICON_"))
            .and_then(|icon| icons.get(icon));
        if let Some(linked) = linked {
            art.insert(id, linked.clone());
        } else {
            art.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, LibraryArt};

    /// Opaque explicit associations, including alias-shaped keys, cannot depend
    /// on record order, guessed names, a nearby unit or stale fallback metadata.
    #[test]
    fn unit_art_joins_exact_default_icons_from_an_immutable_dictionary() {
        let one = LibraryArt { first_frame: Some("one.rim".to_owned()), ..LibraryArt::default() };
        let two = LibraryArt { first_frame: Some("two.rim".to_owned()), ..LibraryArt::default() };
        for units in [
            "UNIT_A { DefaultIcon ICON_UNIT_B } UNIT_B { DefaultIcon ICON_UNIT_A } UNIT_MISSING { DefaultIcon ICON_ABSENT } UNIT_NONE { Description X }",
            "UNIT_B { DefaultIcon ICON_UNIT_A } UNIT_A { DefaultIcon ICON_UNIT_B } UNIT_NONE { Description X } UNIT_MISSING { DefaultIcon ICON_ABSENT }",
        ] {
            let mut art = BTreeMap::from([("UNIT_A".to_owned(), one.clone()), ("UNIT_B".to_owned(), two.clone()), ("UNIT_MISSING".to_owned(), one.clone()), ("UNIT_NONE".to_owned(), two.clone()), ("CONCEPT_OTHER".to_owned(), one.clone())]);
            let icons = art.clone();
            super::bind(&mut art, &icons, units, "DefaultIcon");
            assert_eq!(art.get("UNIT_A"), Some(&two), "exact source association wins over matching suffix");
            assert_eq!(art.get("UNIT_B"), Some(&one), "lookup is not corrupted by an earlier alias insertion");
            assert!(!art.contains_key("UNIT_MISSING") && !art.contains_key("UNIT_NONE"), "missing DefaultIcon is not guessed art");
            assert_eq!(art.get("CONCEPT_OTHER"), Some(&one), "other-category metadata remains unchanged");
        }
    }
}
