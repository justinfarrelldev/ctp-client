//! Fileless palette-order/art-family validation; actual installation pixels have native tests.
use super::{PlayerPalette,radar::RadarPalette,packed};
use crate::gameplay::assets::tile::PixelFormat;
use core::fmt::Write as _;

/// Artificial unique rows, never an embedded original asset palette.
fn colors()->PlayerPalette {
    let mut input=String::from("29\nCOLORSET\n{\n");for index in 0_u8..29_u8 {writeln!(&mut input,"COLORSET_COLOR {} {} {}",index.wrapping_mul(7_u8),index.wrapping_mul(5_u8),index.wrapping_mul(3_u8)).expect("memory formatting");}input.push('}');PlayerPalette::parse(&input).expect("artificial complete table")
}
/// Tiny fake record association preserves the real forest database/art distinction.
const TERRAIN:&str="TERRAIN_FOREST { TilesetIndex 22 } TERRAIN_GRASSLAND { TilesetIndex 4 } TERRAIN_WATER_DEEP { TilesetIndex 11 }";
#[test]
fn radar_palette_maps_database_order_not_art_number_and_preserves_native_formats() {
    let colors=colors();let palette=RadarPalette::parse(&colors,TERRAIN).expect("scoped visual association");
    for format in [PixelFormat::Rgb565,PixelFormat::Rgb555] {
        let row=|index:u8|packed([index.wrapping_mul(7_u8),index.wrapping_mul(5_u8),index.wrapping_mul(3_u8)],format,false);
        assert_eq!(palette.terrain(22_u8,format),Some(row(26_u8)),"forest art22 consumes FIRST database terrain row26");assert_eq!(palette.terrain(4_u8,format),Some(row(27_u8)),"use actual synthetic record order, not a hardcoded retail palette array");assert_eq!(palette.terrain(11_u8,format),Some(row(28_u8)),"water consumes its own source row");assert_eq!(palette.simplified(true,format),Some(row(27_u8)),"named grassland rather than copied data");assert_eq!(palette.simplified(false,format),Some(row(28_u8)),"named deep water rather than inferred unknown terrain");assert_eq!(palette.selected_city(format),row(2_u8),"COLOR_RED exact source enum");assert_eq!(palette.trade(format),row(5_u8),"COLOR_YELLOW exact source enum");assert_eq!(palette.terrain(0_u8,format),None,"unsupported art family remains unavailable");assert_eq!(colors.color(17_u8,format,false),None,"complete palette storage never turns terrain rows into player slots");
    }
}
#[test]
fn radar_palette_rejects_ambiguous_missing_and_oversized_visual_metadata() {
    let colors=colors();
    for invalid in [String::new(),"TERRAIN_X { TilesetIndex -1 }".to_owned(),"TERRAIN_X { TilesetIndex 256 }".to_owned(),"TERRAIN_X { Nested { TilesetIndex 4 } }".to_owned(),"TERRAIN_X { TilesetIndex 4 TilesetIndex 5 }".to_owned(),"TERRAIN_X { TilesetIndex 4 } TERRAIN_X { TilesetIndex 5 }".to_owned(),"TERRAIN_X { TilesetIndex 4 } TERRAIN_Y { TilesetIndex 4 }".to_owned(),"NOT_TERRAIN { TilesetIndex 4 }".to_owned(),format!("{TERRAIN} TERRAIN_EXTRA {{ TilesetIndex 9 }}"),"TERRAIN_X { TilesetIndex 4".to_owned(),"x".repeat(0x0010_0001_usize)] {assert!(RadarPalette::parse(&colors,&invalid).is_err(),"bad source associations cannot fabricate known palette colors");}
    let minimal=RadarPalette::parse(&colors,"TERRAIN_X { TilesetIndex 9 }").expect("explicit custom art metadata can lack original simplified categories");assert_eq!(minimal.simplified(true,PixelFormat::Rgb565),None,"missing named land category stays unknown");assert_eq!(minimal.simplified(false,PixelFormat::Rgb565),None,"missing named water category stays unknown");
}
