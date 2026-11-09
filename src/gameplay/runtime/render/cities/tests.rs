//! Actual city-caption paths, original geometry and explicit viewer-only facts.
use crate::gameplay::{model::{GameState,MapPoint,FogState,City,CityId,PlayerId},runtime::{Camera,test_support::with_canvas,textures::GameplayTextures},server::ServerProjection,ui_model::InGameUiModel};
use serde_json::json;

/// Offscreen complete rows cannot keep formatting/measuring/rasterizing source labels.
#[test]
fn offscreen_city_caption_rows_skip_all_text_measurement_before_source_paint() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));
        let projection:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","color_index":0_u8}],"world":{"width":32_u16,"height":32_u16,"coordinate_system":"cartesian"},"tiles":[{"id":"town","x":0_u16,"y":0_u16,"terrain":"TERRAIN_PLAINS"}],"cities":[{"id":"city","owner_id":"human","tile_id":"town","population":3_u32,"name":"Observed city","queue":[]}]})).map_err(|error|error.to_string())?;
        let mut state=GameState::from_server_projection(&projection,1_u8,42_u64);for tile in &mut state.tiles {tile.fog=FogState::Visible;}
        let textures=GameplayTextures::without_assets_for_test();let ui=InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(0_u16,0_u16));
        super::measures(true);super::draw_labels(canvas,&textures,&state,&ui,&camera,None).map_err(|error|error.to_string())?;
        assert!(super::measures(true)>0_u32,"actual visible caption exercises text geometry");
        camera.pan_pixels(0_i32,10_000_i32);
        super::draw_labels(canvas,&textures,&state,&ui,&camera,None).map_err(|error|error.to_string())?;
        assert_eq!(super::measures(false),0_u32,"complete invisible source rows must be rejected before text metrics or native work");
        Ok(())
    });
    assert!(result.is_ok(),"early source caption exclusion: {result:?}");
}

/// Full independent source captions preserve trailing glyph ink and terminal state.
#[test]
fn caption_exclusion_preserves_complete_native_and_bitmap_edge_pixels_and_state() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));
        let root=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ctp2");let ttf=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let font=crate::gameplay::runtime::load_gameplay_font(&ttf,Some(&root)).ok_or("source font")?;
        let mut state=GameState::new(32_u16,32_u16,1_u8,42_u64);for tile in &mut state.tiles {tile.fog=FogState::Visible;}
        state.cities=vec![City {id:CityId::from_server_id("own-city"),owner:PlayerId::Human,position:MapPoint::new(0_u16,0_u16),name:String::new(),build_item:String::new()}];
        let ui=InGameUiModel::default();let textures=GameplayTextures::without_assets_for_test();let mut base=Camera::centered_on_selected(&state);base.center_on(MapPoint::new(0_u16,0_u16));
        for face in [None,Some(&font)] {
            for name in ["Town","","Long caption with source overhang"] {
                state.cities[0_usize].name=name.to_owned();
                for shift in [(-1000_i32,0_i32),(-410_i32,0_i32),(410_i32,0_i32),(1000_i32,0_i32),(0_i32,-1000_i32),(0_i32,-310_i32),(0_i32,310_i32),(0_i32,1000_i32)] {
                    let mut camera=base;camera.pan_pixels(shift.0,shift.1);
                    canvas.set_draw_color(sdl2::pixels::Color::RGB(30_u8,60_u8,90_u8));canvas.clear();
                    super::draw_labels_mode(canvas,&textures,&state,&ui,&camera,face,true).map_err(|error|error.to_string())?;
                    let actual=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;let terminal=canvas.draw_color();
                    canvas.set_draw_color(sdl2::pixels::Color::RGB(30_u8,60_u8,90_u8));canvas.clear();
                    super::draw_labels_mode(canvas,&textures,&state,&ui,&camera,face,false).map_err(|error|error.to_string())?;
                    assert_eq!(canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?,actual,"whole source caption pixels at {shift:?}/{name}");
                    assert_eq!(canvas.draw_color(),terminal,"source terminal caption color at {shift:?}/{name}");
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(),"exact source label culling: {result:?}");
}
