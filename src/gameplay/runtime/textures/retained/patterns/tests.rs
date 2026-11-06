//! Authored source pixels; no real picture/archive reads or filesystem writes.
use super::{Source,note,draw};
use crate::gameplay::{assets::rim::RgbaImage,runtime::{test_support::with_canvas,textures::{GameplayTextures,texture_from_rgba}}};
use sdl2::{rect::Rect,pixels::{Color,PixelFormatEnum}};
/// Authored opaque/nonopaque source, sampled exactly as the unchanged tile loop.
#[test]
fn patterned_chrome_preserves_density_clipping_modulation_and_transparency() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let image=RgbaImage {width:3_u32,height:2_u32,pitch:12_usize,data:[17_u8,31_u8,47_u8,255_u8].repeat(6_usize)};
        textures.ui.push(("authored-pattern",texture_from_rgba(&creator,&image).map_err(|error|error.to_string())?));note(&textures,Source::Ui("authored-pattern"),&image);
        for scale in [1.0_f32,2.0_f32,4.0_f32,1.5_f32] {for (color,alpha) in [((255_u8,255_u8,255_u8),255_u8),((77_u8,133_u8,199_u8),255_u8),((255_u8,255_u8,255_u8),128_u8)] {for clip in [None,Some(Rect::new(7_i32,11_i32,59_u32,67_u32))] {
            let texture=&mut textures.ui[0_usize].1;texture.set_color_mod(color.0,color.1,color.2);texture.set_alpha_mod(alpha);
            let rect=Rect::new(-3_i32,17_i32,111_u32,79_u32);canvas.set_scale(scale,scale)?;canvas.set_clip_rect(None);canvas.set_draw_color(Color::RGB(1_u8,2_u8,3_u8));canvas.clear();canvas.set_clip_rect(clip);
            draw(canvas,&textures,Source::Ui("authored-pattern"),rect).map_err(|error|error.to_string())?;canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
            canvas.set_scale(scale,scale)?;canvas.set_draw_color(Color::RGB(1_u8,2_u8,3_u8));canvas.clear();canvas.set_clip_rect(clip);crate::gameplay::runtime::render::chrome::tile_texture(canvas,&textures.ui[0_usize].1,rect.x(),rect.y(),rect.width(),rect.height()).map_err(|error|error.to_string())?;canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
            let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;assert_eq!(actual.iter().zip(&expected).position(|(left,right)|left!=right),None,"same physical pattern at density{scale}/mod{color:?}/alpha{alpha}/clip{clip:?}");
        }}}
        let before=textures.retained.patterns.borrow().builds;
        let transparent=RgbaImage {width:1_u32,height:1_u32,pitch:4_usize,data:vec![77_u8,88_u8,99_u8,0_u8]};textures.dynamic_ui.insert("authored-pattern".to_owned(),texture_from_rgba(&creator,&transparent).map_err(|error|error.to_string())?);note(&textures,Source::Dynamic("authored-pattern"),&transparent);
        draw(canvas,&textures,Source::Dynamic("authored-pattern"),Rect::new(17_i32,23_i32,111_u32,79_u32)).map_err(|error|error.to_string())?;
        assert_eq!(textures.retained.patterns.borrow().builds,before,"transparent dynamic source cannot reuse the identically named opaque/beveled UI source");
        textures.ui[0_usize].1.set_alpha_mod(255_u8);
        for width in 1_u32..=67_u32 {draw(canvas,&textures,Source::Ui("authored-pattern"),Rect::new(1_i32,2_i32,width,2_u32)).map_err(|error|error.to_string())?;}
        let cache=textures.retained.patterns.borrow();assert_eq!(cache.targets.len(),64_usize,"changing dialog sizes evict into a bounded GPU recipe set");assert!(cache.bytes<=64_usize*1024_usize*1024_usize,"aggregate native expansion budget");Ok(())
    });assert!(result.is_ok(),"pattern recipe parity/negative paths: {result:?}");
}
#[test]
fn changing_ui_can_reuse_one_expanded_pattern_with_exact_original_tile_pixels() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let image=RgbaImage {width:3_u32,height:2_u32,pitch:12_usize,data:vec![11_u8,22_u8,33_u8,255_u8,44_u8,55_u8,66_u8,255_u8,77_u8,88_u8,99_u8,255_u8,99_u8,88_u8,77_u8,255_u8,66_u8,55_u8,44_u8,255_u8,33_u8,22_u8,11_u8,255_u8]};
        textures.ui.push(("authored-pattern",texture_from_rgba(&creator,&image).map_err(|error|error.to_string())?));note(&textures,Source::Ui("authored-pattern"),&image);
        for _frame in 0_u8..3_u8 {
            canvas.set_draw_color(Color::RGB(1_u8,2_u8,3_u8));canvas.clear();
            draw(canvas,&textures,Source::Ui("authored-pattern"),Rect::new(17_i32,23_i32,111_u32,79_u32)).map_err(|error|error.to_string())?;
        }
        assert_eq!(textures.retained.patterns.borrow().builds,1_u32,"UI value changes must not resubmit hundreds of pattern quads");
        let cached=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        canvas.set_draw_color(Color::RGB(1_u8,2_u8,3_u8));canvas.clear();
        crate::gameplay::runtime::render::chrome::tile_texture(canvas,textures.ui_texture("authored-pattern").ok_or("authored source")?,17_i32,23_i32,111_u32,79_u32).map_err(|error|error.to_string())?;
        assert_eq!(cached,canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,"whole expanded/frozen tiled frame must match exactly");Ok(())
    });
    assert!(result.is_ok(),"retained UI background: {result:?}");
}
