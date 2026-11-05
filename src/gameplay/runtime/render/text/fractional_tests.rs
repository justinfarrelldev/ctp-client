//! Compare the final fractional UI glyph pixels, not just its intermediate raster.
use crate::gameplay::{display, runtime::{font_loader::load_gameplay_font, fonts::discovery, test_support::with_canvas, textures::GameplayTextures}, ui_model::management::typography::SourceFont};
use crate::config::ctp2_options::ui_scale::UiScale;
use sdl2::{pixels::{Color,PixelFormatEnum}, rect::Rect, render::BlendMode, ttf::Hinting};
use std::path::Path;

#[test]
fn fractional_ui_text_matches_independently_filtered_dense_glyphs() {
    let result=with_canvas((448_u32,280_u32), |canvas| {
        let mut scope=display::Scope::new((448_u32,280_u32));
        scope.set_ui_scale(UiScale::from_percent(175_u16).ok_or("scale")?);
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let font=load_gameplay_font(&context,None).ok_or("body font")?;
        let (path,_)=discovery::find(None,&SourceFont::default()).ok_or("reference font")?;
        let mut reference=context.load_font(path,26_u16)?;reference.set_hinting(Hinting::Mono);
        let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::information(Path::new(env!("CARGO_MANIFEST_DIR")),&creator);
        let background=Color::RGB(210_u8,205_u8,190_u8);
        let color=Color::RGB(40_u8,35_u8,30_u8);
        canvas.set_draw_color(background);canvas.clear();
        crate::gameplay::runtime::ui_layer::draw(canvas,&mut textures,|target,_textures| {
            target.set_draw_color(background);target.clear();
            super::draw_text(target,Some(&font),"Hoplite Warrior 10 15",8_i32,6_i32,color)
        }).map_err(|error|error.to_string())?;
        let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        let surface=reference.render("Hoplite Warrior 10 15").blended(color).map_err(|error|error.to_string())?;
        let glyph=creator.create_texture_from_surface(&surface).map_err(|error|error.to_string())?;
        let mut layer=creator.create_texture_target(PixelFormatEnum::RGBA8888,512_u32,320_u32).map_err(|error|error.to_string())?;
        layer.set_blend_mode(BlendMode::Blend);
        let mut painted=Ok(());
        canvas.with_texture_canvas(&mut layer,|target| {
            target.set_draw_color(background);target.clear();
            painted=target.copy(&glyph,None,Rect::new(16_i32,12_i32,surface.width(),surface.height()));
        }).map_err(|error|error.to_string())?;painted?;
        crate::gameplay::runtime::frame::linear_sampling(&layer).map_err(|error|error.to_string())?;
        canvas.set_draw_color(background);canvas.clear();canvas.copy(&layer,None,None)?;
        let expected=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        if actual!=expected {return Err("175% final text uses nearest-neighbor stroke selection instead of filtered dense glyph coverage".to_owned());}
        Ok(())
    });
    assert!(result.is_ok(),"fractional final glyph sampling: {result:?}");
}

#[test]
fn fractional_sampling_policy_includes_ui_scale_and_drawable_dpi() {
    for (scale,percent,density,expected) in [
        ((1.0_f32,1.0_f32),175_u16,2.0_f32,true),
        ((1.0_f32,1.0_f32),75_u16,1.0_f32,true),
        ((1.0_f32,1.0_f32),200_u16,2.0_f32,false),
        ((2.0_f32,2.0_f32),50_u16,1.0_f32,false),
        ((1.25_f32,1.25_f32),200_u16,4.0_f32,true),
        ((1.0_f32,2.0_f32),200_u16,4.0_f32,true),
        ((4.0_f32,4.0_f32),200_u16,8.0_f32,false),
    ] {
        assert_eq!(crate::gameplay::runtime::ui_layer::needs_filter(scale,percent,density),expected,"native copies must stay exact; either fractional output axis needs coverage filtering");
    }
}

#[test]
fn exact_density_ui_resets_previously_filtered_cached_texture() {
    let result=with_canvas((448_u32,280_u32), |canvas| {
        let mut scope=display::Scope::new((448_u32,280_u32));
        scope.set_ui_scale(UiScale::from_percent(200_u16).ok_or("scale")?);
        let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::information(Path::new(env!("CARGO_MANIFEST_DIR")),&creator);
        let layer=textures.take_ui_layer((448_u32,280_u32)).map_err(|error|error.to_string())?;
        let identity=layer.raw();
        crate::gameplay::runtime::frame::linear_sampling(&layer).map_err(|error|error.to_string())?;
        textures.retain_ui_layer(layer);
        crate::gameplay::runtime::ui_layer::draw(canvas,&mut textures,|_target,_textures|Ok(())).map_err(|error|error.to_string())?;
        let retained=textures.take_ui_layer((448_u32,280_u32)).map_err(|error|error.to_string())?;
        if retained.raw()!=identity {return Err("sampling-only update reallocated the UI target".to_owned());}
        let mut mode=sdl2::sys::SDL_ScaleMode::SDL_ScaleModeLinear;
        // SAFETY: The texture is live on this renderer's thread, and mode is
        // a valid writable SDL enum output for this synchronous query.
        let status=unsafe {sdl2::sys::SDL_GetTextureScaleMode(retained.raw(),core::ptr::addr_of_mut!(mode))};
        if status!=0_i32 {return Err(sdl2::get_error());}
        if mode!=sdl2::sys::SDL_ScaleMode::SDL_ScaleModeNearest {return Err("native output retained stale fractional filtering on cached texture".to_owned());}
        Ok(())
    });
    assert!(result.is_ok(),"cached native sampling reset: {result:?}");
}
