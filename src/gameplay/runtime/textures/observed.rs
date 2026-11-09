//! Exact-dependency lookup prepared once per frame, never per drawn edge.
use crate::gameplay::{
    model::MapPoint,
    server::{ServerProjection, ServerTileProjection},
};
use alloc::collections::{BTreeMap,BTreeSet};

/// Index metadata only; no cached terrain/ownership world or hidden facts.
#[derive(Debug, Default)]
pub(super) struct ObservedTiles {
    /// Owned exact index dependencies; revision alone is not an identity proof.
    dependencies: Option<ObservedDependencies>,
    /// Explicit observed coordinates mapped back into that snapshot.
    indices: BTreeMap<(u16, u16), usize>,
    /// Exact currently visible city IDs only; influence does not reveal hidden city facts.
    influence_cities:BTreeSet<String>,
    /// Test-only work counter, not persisted/display/game authority.
    #[cfg(test)]
    preparations: usize,
}
/// Complete ordered dependencies of coordinate indices and visible-city membership.
#[derive(Debug)]
struct ObservedDependencies {
    /// Row order matters because indices address the actual current tile array.
    tiles: Vec<TileDependency>,
    /// City identity, referenced tile and current/remembered status determine membership.
    cities: Vec<CityDependency>,
}

/// Only fields used by coordinate indexing or observed visible-tile membership.
#[derive(Debug)]
struct TileDependency {
    /// Exact ID used by the visible-tile membership producer.
    id: String,
    /// Coordinate used by index construction.
    x: u16,
    /// Coordinate used by index construction.
    y: u16,
    /// Remembered tiles cannot authorize current city membership.
    stale: bool,
}

/// Only fields used by the visible-city membership producer.
#[derive(Debug)]
struct CityDependency {
    /// Exact identity retained only for currently visible cities.
    id: String,
    /// Current observed tile binding, never inferred from coordinates.
    tile_id: String,
    /// Remembered cities cannot remain in current membership.
    stale: bool,
}

impl ObservedDependencies {
    /// Owns dependencies, never a borrowed-root identity or cached private record.
    fn new(viewer: &ServerProjection) -> Self {
        Self {
            tiles: viewer.tiles.iter().map(|tile| TileDependency { id: tile.id.clone(), x: tile.x, y: tile.y, stale: tile.stale }).collect(),
            cities: viewer.cities.iter().map(|city| CityDependency { id: city.id.clone(), tile_id: city.tile_id.clone(), stale: city.stale }).collect(),
        }
    }

    /// Warm comparisons allocate nothing and never depend on revision or account hints.
    fn matches(&self, viewer: &ServerProjection) -> bool {
        self.tiles.len() == viewer.tiles.len()
            && self.cities.len() == viewer.cities.len()
            && self.tiles.iter().zip(&viewer.tiles).all(|(old, tile)| old.id == tile.id && old.x == tile.x && old.y == tile.y && old.stale == tile.stale)
            && self.cities.iter().zip(&viewer.cities).all(|(old, city)| old.id == city.id && old.tile_id == city.tile_id && old.stale == city.stale)
    }
}

impl ObservedTiles {
    /// Compares exact dependencies once per frame; unrelated fact/revision changes reuse handles.
    pub(super) fn update(&mut self, viewer: &ServerProjection) {
        /* Released gfx/tilesys/tiledraw.cpp::TiledMap::DrawImprovementsLayer
         * distinguishes IsVisible from GetLastSeen on every actual observation.
         * This server-display integration likewise cannot let a revision hint
         * preserve old current-city membership. Own only complete index inputs;
         * get() still reads the caller's current permitted record. No source
         * control/LDL/style changes or extra geography/ownership cache.
         */
        #[cfg(test)]
        { self.preparations = self.preparations.saturating_add(1); }
        if self.dependencies.as_ref().is_some_and(|dependencies| dependencies.matches(viewer)) {
            return;
        }
        let indices = viewer.tiles.iter().enumerate().map(|(index, tile)| ((tile.x, tile.y), index)).collect();
        let visible_tiles: BTreeSet<_> = viewer.tiles.iter().filter(|tile| !tile.stale && !tile.id.is_empty()).map(|tile| tile.id.as_str()).collect();
        let influence_cities = viewer.cities.iter().filter(|city| !city.stale && !city.id.is_empty() && !city.tile_id.is_empty() && visible_tiles.contains(city.tile_id.as_str())).map(|city| city.id.clone()).collect();
        let dependencies = ObservedDependencies::new(viewer);
        self.indices = indices;
        self.influence_cities = influence_cities;
        self.dependencies = Some(dependencies);
    }
    /// Returns the actual observed record, never a neighbor or manufactured cell.
    pub(super) fn get<'viewer>(
        &self,
        viewer: &'viewer ServerProjection,
        point: MapPoint,
    ) -> Option<&'viewer ServerTileProjection> {
        self.indices
            .get(&(point.x, point.y))
            .and_then(|index| viewer.tiles.get(*index))
            .filter(|tile| tile.x == point.x && tile.y == point.y)
    }
}

impl super::GameplayTextures<'_> {
    /// Last-observed influence IDs do not authorize hidden/current city lookups.
    pub(in crate::gameplay::runtime) fn influence_city_visible(&self,id:&str)->bool {self.observed.influence_cities.contains(id)}
    /// Updates only coordinate indices, never copies or extrapolates tile facts.
    pub(in crate::gameplay::runtime) fn observe_tiles(&mut self, viewer: &ServerProjection) {
        self.observed.update(viewer);
    }
    /// Fileless actual-frame work instrumentation, absent from production builds.
    #[cfg(test)]
    pub(in crate::gameplay::runtime) const fn observation_preparations_for_test(&self) -> usize { self.observed.preparations }
    /// Returns the snapshot's own cached record at exactly the observed point.
    pub(in crate::gameplay::runtime) fn observed_tile<'viewer>(
        &self,
        viewer: &'viewer ServerProjection,
        point: MapPoint,
    ) -> Option<&'viewer ServerTileProjection> {
        self.observed.get(viewer, point)
    }
}

#[cfg(test)]
mod tests {
    use super::ObservedTiles;
    use crate::gameplay::{
        model::MapPoint,
        server::{ServerProjection, ServerTileProjection},
    };
    /// Equal revision does not certify immutable coordinate/source identity.
    #[test]
    fn same_revision_coordinate_and_row_changes_refresh_actual_indices() {
        let mut viewer = ServerProjection {
            revision: 1,
            tiles: vec![
                ServerTileProjection { id: "a".to_owned(), x: 1, y: 1, ..ServerTileProjection::default() },
                ServerTileProjection { id: "b".to_owned(), x: 2, y: 1, ..ServerTileProjection::default() },
            ].into(),
            ..ServerProjection::default()
        };
        let mut index = ObservedTiles::default();
        index.update(&viewer);
        viewer.tiles[0].x = 3;
        index.update(&viewer);
        assert_eq!(index.get(&viewer, MapPoint::new(3, 1)).map(|tile| tile.id.as_str()), Some("a"), "same-revision actual new coordinate is observed");
        assert!(index.get(&viewer, MapPoint::new(1, 1)).is_none(), "removed coordinate cannot be inferred");
        viewer.tiles.reverse();
        index.update(&viewer);
        assert_eq!(index.get(&viewer, MapPoint::new(3, 1)).map(|tile| tile.id.as_str()), Some("a"), "reordered storage cannot leave stale handles");
    }

    /// Visibility is derived from actual source rows, never from an earlier revision hint.
    #[test]
    fn same_revision_city_and_tile_visibility_refresh_influence_membership() {
        let mut viewer: ServerProjection = serde_json::from_value(serde_json::json!({
            "revision":1_i64,"turn":1_u32,
            "tiles":[{"id":"tile-a","x":1_u16,"y":1_u16}],
            "cities":[{"id":"city-a","tile_id":"tile-a"}]
        })).expect("explicit observed city");
        let mut index = ObservedTiles::default();
        index.update(&viewer);
        assert!(index.influence_cities.contains("city-a"), "actual current observed city");
        viewer.tiles[0].stale = true;
        index.update(&viewer);
        assert!(index.influence_cities.is_empty(), "remembered tile cannot retain current city authority");
        viewer.tiles[0].stale = false;
        viewer.cities[0].id = "city-b".to_owned();
        index.update(&viewer);
        assert!(!index.influence_cities.contains("city-a"), "old viewer city identity is discarded");
        assert!(index.influence_cities.contains("city-b"), "actual replacement identity is retained");
        viewer.cities[0].stale = true;
        index.update(&viewer);
        assert!(index.influence_cities.is_empty(), "remembered city cannot remain current");
    }

    /// Nondependencies are read from the caller's actual current root, not cached.
    #[test]
    fn unchanged_index_dependencies_reuse_handles_but_read_current_records() {
        let mut viewer: ServerProjection = serde_json::from_value(serde_json::json!({
            "revision":1_i64,"turn":1_u32,
            "tiles":[{"id":"first","x":1_u16,"y":1_u16},{"id":"last","x":1_u16,"y":1_u16}],
            "cities":[{"id":"city","tile_id":"last"}]
        })).expect("duplicate observed coordinate");
        let mut index = ObservedTiles::default();
        index.update(&viewer);
        let pointer = core::ptr::from_ref(index.indices.get(&(1, 1)).expect("coordinate handle"));
        viewer.revision = 2;
        viewer.tiles[1].terrain = "current-terrain".to_owned();
        viewer.tiles[1].facts = serde_json::json!({"owner_id":"current-owner"});
        viewer.cities[0].population = 99;
        index.update(&viewer);
        assert_eq!(core::ptr::from_ref(index.indices.get(&(1, 1)).expect("same handle")), pointer, "unrelated revision/facts do not rebuild the immutable index");
        let current = index.get(&viewer, MapPoint::new(1, 1)).expect("actual current observed row");
        assert_eq!(current.id, "last", "LAST duplicate coordinate semantics retained");
        assert_eq!(current.terrain, "current-terrain", "getters never return cached old facts");
        assert_eq!(current.facts["owner_id"], "current-owner", "current owner facts remain caller-owned");
    }

    /// Every producer dependency is included; old empty/missing rows cannot revive.
    #[test]
    fn observation_dependency_key_covers_all_ordered_source_fields() {
        let viewer: ServerProjection = serde_json::from_value(serde_json::json!({
            "revision":1_i64,"turn":1_u32,
            "tiles":[{"id":"a","x":1_u16,"y":1_u16},{"id":"b","x":2_u16,"y":1_u16}],
            "cities":[{"id":"ca","tile_id":"a"},{"id":"cb","tile_id":"b"}]
        })).expect("observed dependency cohort");
        let dependencies = super::ObservedDependencies::new(&viewer);
        assert!(dependencies.matches(&viewer), "complete identical dependencies match");
        for change in 0_u8..11 {
            let mut changed = viewer.clone();
            match change {
                0 => changed.tiles[0].id = "different".to_owned(),
                1 => changed.tiles[0].x = 3,
                2 => changed.tiles[0].y = 3,
                3 => changed.tiles[0].stale = true,
                4 => changed.tiles.clear(),
                5 => changed.tiles.reverse(),
                6 => changed.cities[0].id = "different".to_owned(),
                7 => changed.cities[0].tile_id = "different".to_owned(),
                8 => changed.cities[0].stale = true,
                9 => changed.cities.clear(),
                _ => changed.cities.reverse(),
            }
            assert!(!dependencies.matches(&changed), "changed dependency {change} cannot hit an earlier root");
        }
    }

    #[test]
    fn index_contains_only_observations_and_replaces_indices_with_new_revisions() {
        let mut viewer = ServerProjection {
            revision: 1,
            tiles: vec![ServerTileProjection {
                x: 1,
                y: 1,
                ..ServerTileProjection::default()
            }].into(),
            ..ServerProjection::default()
        };
        let mut index = ObservedTiles::default();
        index.update(&viewer);
        assert!(
            index.get(&viewer, MapPoint::new(1, 1)).is_some(),
            "actual observed cell"
        );
        assert!(
            index.get(&viewer, MapPoint::new(2, 1)).is_none(),
            "hidden cell cannot be manufactured"
        );
        viewer.revision = 2;
        viewer.tiles[0].x = 2;
        index.update(&viewer);
        assert!(
            index.get(&viewer, MapPoint::new(1, 1)).is_none(),
            "old location removed completely"
        );
        assert!(
            index.get(&viewer, MapPoint::new(2, 1)).is_some(),
            "new snapshot record returned"
        );
    }
}
