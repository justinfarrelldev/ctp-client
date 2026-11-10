//! Original database-order radar colors, not main-map terrain fallback RGB.
use super::{PlayerPalette,packed};
use crate::gameplay::{GameplayError,assets::{asset_error,database,text,tile::PixelFormat}};
use alloc::collections::{BTreeMap,BTreeSet};
use std::{fs::File,io::Read,path::Path};

/// `COLOR_TERRAIN_0` follows nine generic and seventeen player colors.
const TERRAIN_OFFSET:usize=26_usize;
/// Bounded original visual metadata, never a rules interpreter or copied asset table.
const MAX_BYTES:u64=0x0010_0000_u64;

/// Immutable renderer-installation metadata; canonical cells still own knowledge.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct RadarPalette {
    /// Source art family to original database-order color association.
    terrain:BTreeMap<u8,[u8;3]>,
    /// Source `TERRAIN_GRASSLAND` color used when distinguishing terrain is off.
    land:Option<[u8;3]>,
    /// Source `TERRAIN_WATER_DEEP` equivalent for observed water.
    water:Option<[u8;3]>,
    /// `COLOR_RED` for the selected known city.
    red:[u8;3],
    /// `COLOR_YELLOW` for an actually supplied route cell.
    yellow:[u8;3],
}
impl RadarPalette {
    /// Associate a validated color set with scoped original terrain records.
    /// # Errors
    /// Rejects oversized/missing, duplicate or malformed art families/color rows.
    pub fn parse(palette:&PlayerPalette,input:&str)->Result<Self,GameplayError> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::RadarTileColor uses
         * COLOR_TERRAIN_0 + terrain DATABASE index, not TilesetIndex. Forest
         * database0 has art family22. gfx/gfx_utils/colorset.h establishes26;
         * ColorSet.cpp::Import packs original Colors00 rows565/555. Installed
         * default/gamedata/{terrain,Colors00}.txt are read-only associations.
         * Renderer MapTile::art_base_type already records exact original art
         * families; using them avoids scanning viewer DTOs or inventing terrain
         * mechanics. Unsupported custom families stay unavailable to this
         * palette, retaining the existing explicitly documented art fallback.
         * Terrain-off uses the source named grass/deep rows, never hidden live
         * cells. RadarTileColor's remembered-cell terrain-off live-world query
         * is intentionally NOT copied: only observed client land/water is used.
         */
        if u64::try_from(input.len()).unwrap_or(u64::MAX)>MAX_BYTES {return Err(asset_error("radar terrain palette metadata exceeds1MiB".to_owned()));}
        let mut terrain=BTreeMap::new();let mut names=BTreeSet::new();let mut land=None;let mut water=None;
        for (index,(name,fields)) in database::scoped_records(input).into_iter().enumerate() {
            if !name.starts_with("TERRAIN_")||!names.insert(name.clone()) {return Err(asset_error("ambiguous original radar terrain record".to_owned()));}
            let art=fields.field("TilesetIndex").and_then(|value|value.parse::<u8>().ok()).ok_or_else(||asset_error("invalid original radar art family".to_owned()))?;
            let rgb=palette.colors.get(TERRAIN_OFFSET.saturating_add(index)).copied().ok_or_else(||asset_error("original radar terrain color missing".to_owned()))?;
            if terrain.insert(art,rgb).is_some() {return Err(asset_error("duplicate original radar art family".to_owned()));}
            if name=="TERRAIN_GRASSLAND" {land=Some(rgb);}
            if name=="TERRAIN_WATER_DEEP" {water=Some(rgb);}
        }
        if terrain.is_empty() {return Err(asset_error("original radar terrain records missing".to_owned()));}
        let generic=|index|palette.colors.get(index).copied().ok_or_else(||asset_error("original radar generic color missing".to_owned()));
        Ok(Self {terrain,land,water,red:generic(2_usize)?,yellow:generic(5_usize)?})
    }
    /// Load original ANSI terrain metadata once; never copy or alter assets.
    /// # Errors
    /// Reports missing/unreadable/malformed metadata rather than guessing order.
    pub fn load(root:&Path,palette:&PlayerPalette)->Result<Self,GameplayError> {
        let mut bytes=Vec::new();File::open(root.join("ctp2_data/default/gamedata/terrain.txt")).map_err(|error|asset_error(format!("original radar terrain metadata: {error}")))?.take(MAX_BYTES.saturating_add(1_u64)).read_to_end(&mut bytes).map_err(|error|asset_error(format!("original radar terrain metadata: {error}")))?;
        Self::parse(palette,&text::decode(&bytes))
    }
    /// Exact source color for an observed original art family, without fog tint.
    #[must_use]
    pub fn terrain(&self,art:u8,format:PixelFormat)->Option<[u8;3]> {self.terrain.get(&art).map(|rgb|packed(*rgb,format,false))}
    /// Terrain-off's source land/deep-water colors, using observed classification only.
    #[must_use]
    pub fn simplified(&self,land:bool,format:PixelFormat)->Option<[u8;3]> {if land {self.land}else{self.water}.map(|rgb|packed(rgb,format,false))}
    /// Actual source selected-city marker, not a hardcoded replacement tint.
    #[must_use]
    pub fn selected_city(&self,format:PixelFormat)->[u8;3] {packed(self.red,format,false)}
    /// Actual source route-cell color; callers still need authorized cell geometry.
    #[must_use]
    pub fn trade(&self,format:PixelFormat)->[u8;3] {packed(self.yellow,format,false)}
}
