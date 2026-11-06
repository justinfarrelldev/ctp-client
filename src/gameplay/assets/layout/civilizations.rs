//! Read-only civilization text identity, never selectable factions or game rules.
use crate::gameplay::{GameplayError, asset_error};
use alloc::collections::BTreeMap;
use std::path::Path;

/* Released ctp2_source/ctp2_code/gs/slic/SlicBuiltin.cpp::PlayerSymbol_CivNamePlural
 * uses the original
 * Civilisation record's CIV_PLURAL (not the ID, country or singular). Installed
 * default/gamedata/civilisation.txt maps AMERICANS -> AMERICAN_PLURAL, for
 * example; english/gamedata/civ_str.txt supplies localized Americans. Cache once
 * with LayoutBook so attack dialogs never scan assets or guess plural suffixes.
 */
/// Adds original IDs with present localized country/singular/plural labels.
pub(super) fn load(
    root: &Path,
    labels: &mut BTreeMap<String, String>,
) -> Result<(), GameplayError> {
    let path = root.join("ctp2_data/default/gamedata/civilisation.txt");
    let bytes = std::fs::read(&path)
        .map_err(|error| asset_error(format!("{}: {error}", path.display())))?;
    insert(&super::super::text::decode(&bytes), labels);
    Ok(())
}
/// Pure shared text-record scan, ignoring comments and unknown localization keys.
fn insert(text: &str, labels: &mut BTreeMap<String, String>) {
    for (id, words) in super::super::database::records(text) {
        /* Released gs/gameobj/Civilisation.cpp::GetSingularCivName and
         * ui/aui_ctp2/InfoBar.cpp::SetTextFromMap use CIV_SINGULAR for tile
         * ownership, unlike SLIC's plural. civilisation.txt/civ_str.txt own
         * both forms; never derive a singular by trimming a plural suffix.
         * IntelligenceWindow::Update (released ui/interface/intelligencewindow.cpp)
         * instead calls GetCountryName: CIV_COUNTRY supplies Greece rather than
         * Greek/Greeks. Cache that distinct field for diplomacywindow.ldl's
         * IntelligenceListItem.Nation, without changing any source geometry.
         */
        for (field, suffix) in [("CIV_PLURAL", "plural"), ("CIV_SINGULAR", "singular"), ("CIV_COUNTRY", "country")] {
            if let Some(value) = super::super::database::field(&words, field)
                .and_then(|key| labels.get(key)).cloned() {
                labels.insert(format!("civilization/{id}/{suffix}"), value);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{BTreeMap, insert};
    #[test]
    fn original_plural_uses_exact_record_and_localized_key_not_id_suffix() {
        let mut labels = BTreeMap::from([
            ("AMERICAN_PLURAL".to_owned(), "Americans".to_owned()),
            ("GREEK_PLURAL".to_owned(), "Greeks".to_owned()),
        ]);
        insert(
            "3 # count\n AMERICANS { CIV_PLURAL AMERICAN_PLURAL } GREEK { # CIV_PLURAL WRONG\n CIV_PLURAL GREEK_PLURAL } UNKNOWN { CIV_PLURAL MISSING }",
            &mut labels,
        );
        assert_eq!(
            labels
                .get("civilization/AMERICANS/plural")
                .map(String::as_str),
            Some("Americans"),
            "original irregular identifier"
        );
        assert_eq!(
            labels.get("civilization/GREEK/plural").map(String::as_str),
            Some("Greeks"),
            "not singular Greek"
        );
        assert!(
            !labels.contains_key("civilization/UNKNOWN/plural"),
            "no invented translations"
        );
    }
}
