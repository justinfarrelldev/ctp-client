//! Actual world-chunk dependency/work boundaries; no files, clocks or services.
use super::draw;
use crate::gameplay::{display,model::{GameState,FogState},runtime::{Camera,test_support::with_canvas,textures::GameplayTextures}};

/// Radar/caption/trade switches and separately drawn deposits are not ground pixels.
#[test]
fn unrelated_overlay_switches_and_separate_goods_preserve_actual_warm_ground_targets() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);for tile in &mut state.tiles {tile.fog=FogState::Visible;}
        let camera=Camera::centered_on_selected(&state);let mut paints=0_usize;
        draw(canvas,&mut textures,&state,&camera,|_,_,_| {paints=paints.saturating_add(1_usize);Ok(())}).map_err(|error|error.to_string())?;let initial=paints;
        for case in 0_u8..4_u8 {
            match case {0_u8=>state.filters.radar= !state.filters.radar,1_u8=>state.filters.city_names= !state.filters.city_names,2_u8=>state.filters.trade_routes= !state.filters.trade_routes,_=>state.tiles[0_usize].good_id=Some("separately-painted-deposit".to_owned())}
            draw(canvas,&mut textures,&state,&camera,|_,_,_| {paints=paints.saturating_add(1_usize);Ok(())}).map_err(|error|error.to_string())?;
            assert_eq!(paints,initial,"unrelated source-layer dependency case{case} must not throw away unchanged native terrain");
        }
        state.filters.grid= !state.filters.grid;
        draw(canvas,&mut textures,&state,&camera,|_,_,_| {paints=paints.saturating_add(1_usize);Ok(())}).map_err(|error|error.to_string())?;
        assert!(paints>initial,"actual source ground grid still invalidates existing images");Ok(())
    });assert!(result.is_ok(),"actual ground scope: {result:?}");
}

/// Immutable current source arrays should not re-interpret every observed row each frame.
#[test]
fn actual_ground_source_witness_reuses_validated_rows_and_adopts_equal_new_metadata() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _screen=display::Scope::new((800_u32,600_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let mut state=GameState::new(16_u16,16_u16,1_u8,42_u64);for tile in &mut state.tiles {tile.fog=FogState::Visible;}
        let tiles=(0_u16..16_u16).flat_map(|y|(0_u16..16_u16).map(move|x|serde_json::json!({"id":format!("observed-{x}-{y}"),"x":x,"y":y,"terrain":"TERRAIN_PLAINS"}))).collect::<Vec<_>>();
        state.viewer=Some(serde_json::from_value(serde_json::json!({"revision":7_i64,"turn":1_u32,"tiles":tiles})).map_err(|error|error.to_string())?);
        let camera=Camera::centered_on_selected(&state);
        draw(canvas,&mut textures,&state,&camera,|_,_,_|Ok(())).map_err(|error|error.to_string())?;let _previous=super::inputs::row_checks(true);
        draw(canvas,&mut textures,&state,&camera,|_,_,_|Ok(())).map_err(|error|error.to_string())?;
        assert_eq!(super::inputs::row_checks(false),0_usize,"same immutable observed rows/domain need no full row geometry/overlay re-interpretation");
        state.viewer.as_mut().ok_or("viewer")?.tiles[0_usize].facts["unpainted_metadata"]=serde_json::json!(9_u8);
        draw(canvas,&mut textures,&state,&camera,|_,_,_|Err(crate::gameplay::runtime_error("nonvisual source metadata must not paint".to_owned()))).map_err(|error|error.to_string())?;
        assert!(super::inputs::row_checks(true)>0_usize,"independently mutable/new source data requires exact current visual validation first");
        draw(canvas,&mut textures,&state,&camera,|_,_,_|Ok(())).map_err(|error|error.to_string())?;
        assert_eq!(super::inputs::row_checks(false),0_usize,"equal visual data adopts the current immutable witness, not repeated all-row comparison forever");Ok(())
    });assert!(result.is_ok(),"actual terrain source-row witness: {result:?}");
}
