//! Actual gameplay text routing across independent frame raster scopes.
use crate::{display::text_cache,gameplay::runtime::{font_loader::load_gameplay_font,fonts::RenderFonts,test_support::with_canvas}};
use sdl2::pixels::{Color,PixelFormatEnum};

#[test]
fn gameplay_text_reuses_actual_gpu_upload_between_independent_frame_scopes() {
    let result=with_canvas((240_u32,80_u32),|canvas| {
        let _cache=text_cache::Scope::for_memory_test(canvas);
        let ttf=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let font=load_gameplay_font(&ttf,None).ok_or("body font")?;
        let mut reference=None;
        for _frame in 0_u8..3_u8 {
            canvas.set_draw_color(Color::BLACK);canvas.clear();
            {
                let _raster=super::raster_memo::RasterScope::new(RenderFonts {body:Some(&font),management:None});
                super::draw_text(canvas,Some(&font),"Civilization production 123",4_i32,3_i32,Color::WHITE).map_err(|error|error.to_string())?;
            }
            assert_eq!(text_cache::entries_for_test(),1_usize,"the actual text path must retain its GPU upload after frame-local surfaces drop");
            let pixels=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
            if let Some(expected)=reference.as_ref() {assert_eq!(&pixels,expected,"unchanged cross-frame cached text pixels");}else{reference=Some(pixels);}
        }
        Ok(())
    });
    assert!(result.is_ok(),"production text texture lifetime: {result:?}");
}
