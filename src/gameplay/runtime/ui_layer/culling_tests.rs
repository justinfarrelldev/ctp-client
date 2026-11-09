//! Exact global UV/filter composition with authored transparent center and alpha edges.
use super::copy_bands;
use sdl2::{rect::Rect,pixels::{Color,PixelFormatEnum},render::{Canvas,BlendMode},video::Window};
use crate::gameplay::{GameplayError,runtime_error,runtime::{test_support::with_canvas,textures::GameplayTextures}};
/// Authored alpha rows at every source-band edge, no real assets or guessed crop UVs.
fn paint(canvas:&mut Canvas<Window>)->Result<(),GameplayError> {let (width,height)=crate::gameplay::display::size();canvas.set_blend_mode(BlendMode::Blend);canvas.set_draw_color(Color::RGBA(221_u8,33_u8,55_u8,147_u8));canvas.fill_rect(Rect::new(0_i32,0_i32,width,24_u32)).map_err(runtime_error)?;canvas.set_draw_color(Color::RGBA(17_u8,199_u8,77_u8,111_u8));canvas.fill_rect(Rect::new(0_i32,i32::try_from(height).unwrap_or(i32::MAX).saturating_sub(i32::try_from(crate::gameplay::runtime::layout::RADAR_HEIGHT).unwrap_or(222_i32)),width,crate::gameplay::runtime::layout::RADAR_HEIGHT)).map_err(runtime_error)}
#[test]
fn scissored_source_bands_preserve_whole_frame_uv_filter_and_alpha_pixels() {
    let result=with_canvas((1920_u32,1080_u32),|canvas| {let mut screen=crate::gameplay::display::Scope::new((1920_u32,1080_u32));let creator=canvas.texture_creator();let mut full=GameplayTextures::with_creator_for_test(&creator);let mut culled=GameplayTextures::with_creator_for_test(&creator);
        for percent in [100_u16,175_u16] {screen.set_ui_scale(crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).ok_or("scale")?);for clip in [None,Some(Rect::new(7_i32,13_i32,1801_u32,1001_u32))] {
            canvas.set_clip_rect(None);canvas.set_draw_color(Color::RGB(23_u8,41_u8,67_u8));canvas.clear();canvas.set_clip_rect(clip);super::draw_cached(canvas,&mut full,false,false,|canvas,_|paint(canvas)).map_err(|error|error.to_string())?;canvas.set_clip_rect(None);let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
            canvas.set_draw_color(Color::RGB(23_u8,41_u8,67_u8));canvas.clear();canvas.set_clip_rect(clip);super::draw_cached(canvas,&mut culled,false,true,|canvas,_|paint(canvas)).map_err(|error|error.to_string())?;assert_eq!(canvas.clip_rect(),clip,"native parent clip preserved");canvas.set_clip_rect(None);let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"same full-frame{percent}% alpha/edge/filter samples under clip{clip:?}");
        }}Ok(())});assert!(result.is_ok(),"sparse native source UI composite: {result:?}");
}
#[test]
fn source_hud_bounds_do_not_submit_empty_middle_fragments() {
    let mut screen=crate::gameplay::display::Scope::new((1920_u32,1080_u32));
    for percent in [100_u16,175_u16] {screen.set_ui_scale(crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).expect("valid source scale"));let bands=copy_bands(Rect::new(0_i32,0_i32,1920_u32,1080_u32));assert!(bands.iter().any(|band|band.contains_point((1_i32,1_i32))),"source top menu remains visible");assert!(bands.iter().any(|band|band.contains_point((1_i32,1079_i32))),"radar/panel remain visible");assert!(bands.iter().all(|band|!band.contains_point((500_i32,300_i32))),"unobscured source HUD has no middle-screen pixels to blend");}
}
