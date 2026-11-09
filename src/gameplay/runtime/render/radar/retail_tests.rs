//! Released RadarMap formulas, not production-derived chart positions.
use crate::gameplay::{model::{GameState,MapPoint},runtime::{Camera,layout,radar::Projection,test_support::with_canvas},server::ServerProjection};
use sdl2::pixels::{Color,PixelFormatEnum};
use serde_json::json;

/// Public rectangular world, no invented discovery or test services.
fn world()->GameState {
    let viewer:ServerProjection=serde_json::from_value(json!({"revision":1_i64,"turn":1_u32,"world":{"min_x":7_u16,"min_y":9_u16,"width":64_u16,"height":128_u16,"wrap_x":true,"wrap_y":false},"tiles":[]})).expect("public64x128 source-shaped world");
    GameState::from_server_projection(&viewer,1_u8,1_u64)
}

#[test]
fn released_minimap_fills_every_chart_pixel_with_exact_staggered_row_inverse() {
    let state=world();let projection=Projection::new(&state).expect("chart");let plot=layout::radar_map_rect();
    for y in 0_i32..174_i32 {for x in 0_i32..174_i32 {
        let row=(2_i32.saturating_mul(y).saturating_add(1_i32)).saturating_mul(128_i32).div_euclid(348_i32);
        let half_column=(2_i32.saturating_mul(x).saturating_add(1_i32)).saturating_mul(64_i32).div_euclid(174_i32);
        let column=half_column.saturating_sub(row).div_euclid(2_i32).rem_euclid(64_i32);
        let expected=MapPoint::new(7_u16.saturating_add(u16::try_from(column).expect("column")),9_u16.saturating_add(u16::try_from(row).expect("row")));
        assert_eq!(projection.tile_at(plot.x().saturating_add(x),plot.y().saturating_add(y)),Some(expected),"source2W temporary raster/odd half-cell seam at{x},{y}; no diamond voids");
    }}
}

/// Real source seams remain open in BOTH direct and retained native rendering.
#[test]
fn wrapped_radar_omits_artificial_closing_edges_and_preserves_single_row_geometry() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let state=world();
        let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(7_u16,9_u16));
        let creator=canvas.texture_creator();let mut textures=crate::gameplay::runtime::textures::GameplayTextures::with_creator_for_test(&creator);
        let plot=layout::radar_map_rect();
        for cached in [false,true] {
            canvas.set_draw_color(Color::BLACK);canvas.clear();
            if cached {super::draw_chart(canvas,Some(&mut textures),&state,&camera,plot).map_err(|error|error.to_string())?;}else{super::draw_minimap(canvas,&state,&camera,plot).map_err(|error|error.to_string())?;}
            for x in [plot.x(),plot.right().saturating_sub(1_i32)] {
                let pixel=canvas.read_pixels(Some(sdl2::rect::Rect::new(x,plot.y().saturating_add(7_i32),1_u32,1_u32)),PixelFormatEnum::RGBA32)?;
                assert_eq!(&pixel[..3_usize],&[0_u8;3_usize],"wrap fragment has no fake vertical closing edge cached={cached}");
            }
        }
        let book=crate::gameplay::assets::layout::LayoutBook::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).map_err(|error|error.to_string())?;
        let source=book.resolve("RadarWindow").map_err(|error|error.to_string())?;
        assert_eq!(source.child("TopBorder").and_then(|node|node.integer("heightpix")),Some(36_i32),"installed source has only one toolbar row");
        assert_eq!((layout::RADAR_HEIGHT,layout::RADAR_TOOLBAR_HEIGHT),(222_u32,36_u32),"36+174+12 source geometry, not a fabricated duplicate row");
        assert_eq!(plot,sdl2::rect::Rect::new(12_i32,414_i32,174_u32,174_u32),"existing map size/anchor/global UI scale preserved");
        Ok(())
    });assert!(result.is_ok(),"source open-wrap/toolbar pixels: {result:?}");
}

/// Number of actual white4-connected outline components; no geometry helper oracle.
fn components(pixels:&[u8],width:usize)->usize {
    let count=pixels.len().div_euclid(4_usize);let mut seen=vec![false;count];let mut total=0_usize;
    let white=|index:usize|pixels.get(index.saturating_mul(4_usize)..index.saturating_mul(4_usize).saturating_add(3_usize))==Some([255_u8;3_usize].as_slice());
    for index in 0_usize..count {
        if seen[index]||!white(index) {continue;}total=total.saturating_add(1_usize);let mut stack=vec![index];seen[index]=true;
        while let Some(current)=stack.pop() {
            let candidates=[current.checked_sub(width),current.checked_add(width).filter(|next|*next<count),current.checked_sub(1_usize).filter(|_|current.rem_euclid(width)>0_usize),current.checked_add(1_usize).filter(|next|next.rem_euclid(width)>0_usize&&*next<count)];
            for next in candidates.into_iter().flatten() {if !seen[next]&&white(next) {seen[next]=true;stack.push(next);}}
        }
    }total
}

#[test]
fn interior_regular_map_has_one_native_view_outline_not_floating_periodic_boxes() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let state=world();
        let mut camera=Camera::centered_on_selected(&state);camera.center_on(MapPoint::new(25_u16,73_u16));
        canvas.set_draw_color(Color::BLACK);canvas.clear();
        super::draw_minimap(canvas,&state,&camera,layout::radar_map_rect()).map_err(|error|error.to_string())?;
        let pixels=canvas.read_pixels(Some(layout::radar_map_rect()),PixelFormatEnum::RGBA32)?;
        assert_eq!(components(&pixels,174_usize),1_usize,"only one current source map view; Camera::copies must not create a second floating box in unexplored chart space");
        Ok(())
    });assert!(result.is_ok(),"source/native regular-map outline: {result:?}");
}
