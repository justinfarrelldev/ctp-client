//! Exact original SDL line raster versus generated native overlay pixels.
use super::draw;
use crate::gameplay::{model::GameState,runtime::{Camera,test_support::with_canvas,textures::GameplayTextures,render::draw_tile_diamond}};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect};
#[test]
fn preview_diamonds_use_retained_pixels_and_match_native_line_raster() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let textures=GameplayTextures::with_creator_for_test(&creator);let mut camera=Camera::centered_on_selected(&GameState::new(24_u16,18_u16,1_u8,42_u64));
        for zoom in 1_u8..=3_u8 {
            for scale in [1.0_f32,2.0_f32,4.0_f32,1.5_f32] {
                for (x,y,clip) in [(17_i32,23_i32,None),(-3_i32,-5_i32,None),(-5000_i32,-5000_i32,None),(17_i32,23_i32,Some(Rect::new(31_i32,37_i32,50_u32,50_u32)))] {
                    canvas.set_scale(scale,scale)?;canvas.set_clip_rect(None);canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();canvas.set_clip_rect(clip);
                    let used=draw(canvas,&textures,&camera,x,y,Color::RGB(0_u8,255_u8,0_u8)).map_err(|error|error.to_string())?;
                    if x< -1000_i32 && scale.to_bits()==1.0_f32.to_bits() {assert!(used,"fully offscreen map overlays must not fall back to submitting line geometry");}
                    if zoom==1_u8 && scale.to_bits()==1.0_f32.to_bits() && x>0_i32 && clip.is_none() {assert!(used,"native complete previews must avoid immediate point geometry");}
                    if !used {draw_tile_diamond(canvas,&camera,x,y,Color::RGB(0_u8,255_u8,0_u8)).map_err(|error|error.to_string())?;}
                    canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                    canvas.set_scale(scale,scale)?;canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();canvas.set_clip_rect(clip);draw_tile_diamond(canvas,&camera,x,y,Color::RGB(0_u8,255_u8,0_u8)).map_err(|error|error.to_string())?;
                    canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                    assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"exact line pixels at zoom{zoom}, scale{scale}, position{x},{y}, clip{clip:?}");
                }
            }
            camera.zoom_in();
        }Ok(())
    });
    assert!(result.is_ok(),"native generated overlay raster: {result:?}");
}
