//! Helpers for keeping render state aligned with the authoritative server session.

extern crate alloc;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use super::super::model::{GameState, MapPoint, PlayerId, UnitId};
use super::super::server::{ServerClient, ServerGameplaySession, ServerProjection};

/// Live authoritative server state for an interactive runtime session.
pub(super) struct RuntimeAuthority {
    /// Production-only asynchronous IO; isolated legacy harnesses inject synchronous stubs.
    pub(super) io: Option<super::network::Network>,
    /// Blocking command client used by worker-owned transport and isolated tests.
    pub(super) client: ServerClient,
    /// Current authoritative session metadata.
    pub(super) session: ServerGameplaySession,
    /// Configured empire count for rebuilding projection state.
    pub(super) empire_count: u8,
    /// Configured deterministic fallback seed.
    pub(super) seed: u64,
}

/// Builds local render state from an authoritative projection and session account.
pub(super) fn state_from_authority_projection(
    authority: &RuntimeAuthority,
    projection: &ServerProjection,
) -> GameState {
    let mut state =
        GameState::from_server_projection(projection, authority.empire_count, authority.seed);
    bind_current_owner(authority, &mut state, projection);
    state
}

/// Account and legacy roster are CURRENT UI-session facts, never worker startup guesses.
fn bind_current_owner(authority: &RuntimeAuthority, state: &mut GameState, projection: &ServerProjection) {
    state.roster=if state.roster.uses_server_slots(){state.roster.for_account(authority.session.account_id)}else{authority.session.roster.for_account(authority.session.account_id)};
    apply_authority_owner_mapping(state, projection);
}

/// Replaces render state monotonically while preserving current owned selection,
/// display filters and new-city navigation; revision facts stay server-owned.
pub(super) fn replace_state_from_projection(
    authority: &RuntimeAuthority,
    state: &mut GameState,
    projection: &ServerProjection,
) {
    drop(replace_and_take_previous(authority, state, projection));
}

/// Builds independently owned next state, moving the actual prior model to its reader.
pub(super) fn replace_and_take_previous(
    authority: &RuntimeAuthority,
    state: &mut GameState,
    projection: &ServerProjection,
) -> Option<GameState> {
    replace_with_material(authority, state, projection, None)
}

/// Only sealed packet-derived material with exact current constructor context is eligible.
pub(super) fn replace_with_material(
    authority: &RuntimeAuthority,
    state: &mut GameState,
    projection: &ServerProjection,
    material: Option<super::prepared_display::Material>,
) -> Option<GameState> {
    if state
        .viewer
        .as_ref()
        .is_some_and(|current| current.revision > projection.revision)
    {
        return None;
    }
    let filters = state.filters;
    let selected = state.selected_unit;
    let context = super::prepared_display::DisplayContext { empire_count:authority.empire_count, seed:authority.seed };
    let mut next = material.and_then(|material| material.into_state(context)).map_or_else(
        || state_from_authority_projection(authority, projection),
        |mut prepared| { bind_current_owner(authority, &mut prepared, projection); prepared });
    /* Released ui/aui_ctp2/SelItem.cpp::{SetSelectCity,Deselect,ClipCurrentItem}
     * preserves local selection type until invalidated. Projection defaults are
     * startup only; an unrelated server receipt must not restore a first unit.
     */
    next.selected_unit = selected.filter(|id| next.units.iter().any(|unit| unit.id == *id && unit.alive && unit.owner == PlayerId::Human));
    next.selected_city = state.selected_city.filter(|id| super::super::model::selection::selectable_city(&next,*id).is_some());
    /* SelItem.cpp::{DirectorUnitSelection,NextUnmovedUnit} has one selection
     * transition per director action. New-turn focus owns turn-boundary motion;
     * applying the ordinary move handoff too would skip the first eligible unit.
     */
    if next.turn == state.turn {
        if let Some(before) = state.selected_unit() { super::super::model::selection::select_after_movement(&mut next,before); }
    }
    let previous_cities: BTreeSet<_> = state.cities.iter().map(|city| city.id).collect();
    next.city_build_menu = next
        .cities
        .iter()
        .find(|city| {
            city.owner == PlayerId::Human
                && !previous_cities.contains(&city.id)
        })
        .map(|city| city.id);
    next.filters = filters;
    next.popups.clear();
    /* The UI owns this model exclusively during publication. Its old tiles,
     * viewer and roster can move to the read-only actor/research observers rather
     * than be cloned and then dropped. The existing SelItem selection policy
     * above is unchanged; no source control/LDL/style or authority decision moves
     * into this ownership operation. Independently build next BEFORE swapping;
     * the complete old model remains owned until synchronous observers finish.
     */
    Some(core::mem::replace(state, next))
}

/// Returns the exact server identity, including for units sharing one tile.
pub(super) fn server_unit_id_for_unit(authority: &RuntimeAuthority, unit_id: UnitId) -> String {
    let Some(projection) = authority.session.projection.as_ref() else {
        return String::new();
    };
    let roster=crate::gameplay::server::roster::PlayerRoster::from_projection(&projection.interface).unwrap_or_else(||authority.session.roster.clone()).for_account(authority.session.account_id);
    let Some(human_owner_id)=roster.viewer()else{return String::new();};
    projection
        .units
        .iter()
        .find(|unit| unit.owner_id == human_owner_id && UnitId::from_server_id(&unit.id) == unit_id)
        .map_or_else(String::new, |unit| unit.id.clone())
}

/// Returns authoritative tile ids for every point in a drawn path.
pub(super) fn server_tile_ids_for_path(
    projection: Option<&ServerProjection>,
    path: &[MapPoint],
) -> Option<Vec<String>> {
    if path.is_empty() {
        return None;
    }
    let projection = projection?;
    let mut ids = Vec::with_capacity(path.len());
    for point in path {
        let id = server_tile_id(Some(projection), *point);
        if id.is_empty() {
            return None;
        }
        ids.push(id);
    }
    Some(ids)
}

/// Applies the authenticated account id to ownership in the render-only model.
fn apply_authority_owner_mapping(
    state: &mut GameState,
    projection: &ServerProjection,
) {
    let human_owner_id=state.roster.viewer().unwrap_or_default().to_owned();
    // FIRST eligible local handle, then sequential projected overwrites: retain
    // legacy duplicate/hash-alias behavior without rescanning the display cohort.
    let units = first_indices(state.units.iter().enumerate().filter(|&(_, unit)| unit.alive).map(|(index, unit)| (unit.id, index)));
    let cities = first_indices(state.cities.iter().enumerate().map(|(index, city)| (city.id, index)));
    for server_unit in &projection.units {
        let id = UnitId::from_server_id(&server_unit.id);
        let owner = player_id_from_authority_owner(&server_unit.owner_id, &human_owner_id);
        if let Some(unit) = units.get(&id).and_then(|index| state.units.get_mut(*index)) {
            unit.owner = owner;
        }
    }
    for server_city in &projection.cities {
        let owner = player_id_from_authority_owner(&server_city.owner_id, &human_owner_id);
        let id=super::super::model::CityId::from_server_id(&server_city.id);
        if let Some(city) = cities.get(&id).and_then(|index| state.cities.get_mut(*index)) {
            city.owner = owner;
        }
    }
    state.selected_unit = state
        .units
        .iter()
        .find(|unit| unit.owner == PlayerId::Human && unit.alive)
        .map(|unit| unit.id);
}

/// Prepares FIRST eligible display handles without owning or relabelling any rows.
fn first_indices<Id: Ord>(cohort: impl Iterator<Item = (Id, usize)>) -> BTreeMap<Id, usize> {
    let mut indices = BTreeMap::new();
    for (id, index) in cohort {
        indices.entry(id).or_insert(index);
    }
    indices
}

/// Converts a server owner id into the local owner id for the authenticated account.
fn player_id_from_authority_owner(owner_id: &str, human_owner_id: &str) -> PlayerId {
    PlayerId::authenticated(owner_id,human_owner_id)
}

/// Returns the server tile id for a local map point.
fn server_tile_id(projection: Option<&ServerProjection>, point: MapPoint) -> String {
    let Some(projection) = projection else {
        return String::new();
    };
    projection
        .tiles
        .iter()
        .find(|tile| tile.x == point.x && tile.y == point.y)
        .map_or_else(String::new, |tile| tile.id.clone())
}

/// Exact owner/roster/receipt regressions with no services or file effects.
#[cfg(test)]
mod owner_tests;
#[cfg(test)]
mod tests {
    //! Authoritative projection tile-id conversion tests.

    use alloc::vec;

    use super::{MapPoint, server_tile_ids_for_path};
    use crate::gameplay::server::{ServerProjection, ServerTileProjection};

    #[test]
    fn server_path_conversion_preserves_dragged_tile_order() {
        let projection = ServerProjection {
            tiles: vec![
                ServerTileProjection {
                    id: "origin".to_owned(),
                    x: 4,
                    y: 4,
                    terrain: "plains".to_owned(),
                    ..ServerTileProjection::default()
                },
                ServerTileProjection {
                    id: "east".to_owned(),
                    x: 5,
                    y: 4,
                    terrain: "plains".to_owned(),
                    ..ServerTileProjection::default()
                },
                ServerTileProjection {
                    id: "south-east".to_owned(),
                    x: 6,
                    y: 5,
                    terrain: "plains".to_owned(),
                    ..ServerTileProjection::default()
                },
            ].into(),
            ..ServerProjection::default()
        };

        let ids = server_tile_ids_for_path(
            Some(&projection),
            &[MapPoint::new(5, 4), MapPoint::new(6, 5)],
        )
        .expect("all dragged tiles should map to server ids");

        assert_eq!(
            ids,
            vec!["east".to_owned(), "south-east".to_owned()],
            "authoritative move payload should preserve the drag path, not collapse to one target"
        );
    }

    #[test]
    fn server_path_conversion_never_synthesizes_hidden_tile_ids() {
        let projection = ServerProjection {
            tiles: vec![ServerTileProjection {
                id: "east".to_owned(),
                x: 5,
                y: 4,
                terrain: "plains".to_owned(),
                ..ServerTileProjection::default()
            }].into(),
            ..ServerProjection::default()
        };

        assert!(
            server_tile_ids_for_path(
                Some(&projection),
                &[MapPoint::new(5, 4), MapPoint::new(6, 5)],
            )
            .is_none(),
            "frontier exploration uses coordinate intents, never fabricated tile IDs"
        );
    }
}
