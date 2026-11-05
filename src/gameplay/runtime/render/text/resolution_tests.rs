//! Fileless pixel evidence: enlarged gameplay text must be rasterized, not magnified.
use crate::gameplay::runtime::{font_loader::load_gameplay_font, fonts::discovery, test_support::with_canvas};
use crate::gameplay::ui_model::management::typography::SourceFont;
use sdl2::{pixels::{Color, PixelFormatEnum}, rect::Rect, ttf::Hinting};

#[test]
fn enlarged_gameplay_text_matches_output_resolution_glyphs() {
    let result = with_canvas((400_u32, 160_u32), |canvas| {
        let context = sdl2::ttf::init().map_err(|error| error.to_string())?;
        let font = load_gameplay_font(&context, None).ok_or("body font")?;
        let (path, _) = discovery::find(None, &SourceFont::default()).ok_or("reference font")?;
        let mut reference = context.load_font(path, 26_u16)?;
        reference.set_hinting(Hinting::Mono);
        let color = Color::RGB(230_u8, 220_u8, 200_u8);
        canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8)); canvas.clear();
        canvas.set_scale(2.0_f32, 2.0_f32)?;
        super::draw_text(canvas, Some(&font), "Civilization 123", 4_i32, 3_i32, color).map_err(|error| error.to_string())?;
        canvas.set_scale(1.0_f32, 1.0_f32)?;
        let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        canvas.clear();
        let surface = reference.render("Civilization 123").blended(color).map_err(|error| error.to_string())?;
        let creator = canvas.texture_creator();
        let texture = creator.create_texture_from_surface(&surface).map_err(|error| error.to_string())?;
        canvas.copy(&texture, None, Rect::new(8_i32, 6_i32, surface.width(), surface.height()))?;
        if actual != canvas.read_pixels(None, PixelFormatEnum::RGBA32)? { return Err("2x text is enlarged low-resolution glyphs instead of a native 26px raster".to_owned()); }
        Ok(())
    });
    assert!(result.is_ok(), "native output text: {result:?}");
}

#[test]
fn enlarged_wrapped_text_preserves_clip_viewport_scale_and_source_metrics() {
    let result = with_canvas((400_u32, 200_u32), |canvas| {
        let context = sdl2::ttf::init().map_err(|error| error.to_string())?;
        let font = load_gameplay_font(&context, None).ok_or("body font")?;
        let metrics = font.size_of("Civilization") .map_err(|error| error.to_string())?;
        let (path, _) = discovery::find(None, &SourceFont::default()).ok_or("reference font")?;
        let mut reference = context.load_font(path, 26_u16)?;
        reference.set_hinting(Hinting::Mono);
        let color = Color::RGB(230_u8, 220_u8, 200_u8);
        canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));canvas.clear();
        canvas.set_scale(2.0_f32, 2.0_f32)?;
        canvas.set_viewport(Rect::new(5_i32, 6_i32, 180_u32, 80_u32));
        canvas.set_clip_rect(Rect::new(8_i32, 7_i32, 50_u32, 40_u32));
        let viewport = canvas.viewport(); let clip = canvas.clip_rect();
        super::draw_wrapped_text(canvas, Some(&font), "Civilization and cities", Rect::new(4_i32, 3_i32, 65_u32, 70_u32), color).map_err(|error|error.to_string())?;
        if canvas.scale() != (2.0_f32, 2.0_f32) || canvas.viewport() != viewport || canvas.clip_rect() != clip {return Err("dense text leaked renderer state".to_owned());}
        // Read the entire physical target, not viewport-clipped readback padding.
        canvas.set_scale(1.0_f32, 1.0_f32)?;canvas.set_viewport(None);canvas.set_clip_rect(None);
        let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        canvas.clear();
        canvas.set_viewport(Rect::new(10_i32, 12_i32, 360_u32, 160_u32));
        canvas.set_clip_rect(Rect::new(16_i32, 14_i32, 100_u32, 80_u32));
        let surface = reference.render("Civilization and cities").blended_wrapped(color, 130_u32).map_err(|error|error.to_string())?;
        let creator = canvas.texture_creator();
        let texture = creator.create_texture_from_surface(&surface).map_err(|error|error.to_string())?;
        canvas.copy(&texture, None, Rect::new(8_i32, 6_i32, surface.width(), surface.height()))?;
        canvas.set_viewport(None);canvas.set_clip_rect(None);
        if actual != canvas.read_pixels(None, PixelFormatEnum::RGBA32)? { return Err("wrapped dense glyph pixels or clipping differ from independent 26px raster".to_owned()); }
        if metrics != font.size_of("Civilization").map_err(|error|error.to_string())? {return Err("raster density changed logical hit/layout metrics".to_owned());}
        Ok(())
    });
    assert!(result.is_ok(), "dense wrapping and state: {result:?}");
}

#[test]
fn enlarged_ui_layer_uses_native_output_pixels_for_text() {
    let result = with_canvas((400_u32, 200_u32), |canvas| {
        let mut scope = crate::gameplay::display::Scope::new((400_u32, 200_u32));
        scope.set_ui_scale(crate::config::ctp2_options::ui_scale::UiScale::from_percent(200_u16).ok_or("scale")?);
        let context = sdl2::ttf::init().map_err(|error|error.to_string())?;
        let font = load_gameplay_font(&context, None).ok_or("body font")?;
        let creator = canvas.texture_creator();
        let mut textures = crate::gameplay::runtime::textures::GameplayTextures::information(std::path::Path::new(env!("CARGO_MANIFEST_DIR")), &creator);
        let color = Color::RGB(230_u8, 220_u8, 200_u8);
        canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));canvas.clear();
        crate::gameplay::runtime::ui_layer::draw(canvas, &mut textures, |target, _textures| super::draw_text(target, Some(&font), "Civilization 123", 4_i32, 3_i32, color)).map_err(|error|error.to_string())?;
        let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        canvas.clear();
        let (path, _) = discovery::find(None, &SourceFont::default()).ok_or("reference font")?;
        let mut reference = context.load_font(path, 26_u16)?;reference.set_hinting(Hinting::Mono);
        let surface = reference.render("Civilization 123").blended(color).map_err(|error|error.to_string())?;
        let glyph = creator.create_texture_from_surface(&surface).map_err(|error|error.to_string())?;
        let mut layer = creator.create_texture_target(sdl2::pixels::PixelFormatEnum::RGBA8888, 400_u32, 200_u32).map_err(|error|error.to_string())?;
        layer.set_blend_mode(sdl2::render::BlendMode::Blend);
        let mut copied = Ok(());
        canvas.with_texture_canvas(&mut layer, |target| {
            target.set_draw_color(Color::RGBA(0_u8, 0_u8, 0_u8, 0_u8));target.clear();
            copied = target.copy(&glyph, None, Rect::new(8_i32, 6_i32, surface.width(), surface.height()));
        }).map_err(|error|error.to_string())?;
        copied?;canvas.copy(&layer, None, None)?;
        if actual != canvas.read_pixels(None, PixelFormatEnum::RGBA32)? {return Err("UI composite re-enlarged a low-resolution text layer".to_owned());}
        Ok(())
    });
    assert!(result.is_ok(), "output-density UI layer: {result:?}");
}

#[test]
fn output_density_selection_is_bounded_and_never_changes_source_metrics() {
    let result=with_canvas((80_u32,60_u32), |_canvas| {
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let font=load_gameplay_font(&context,None).ok_or("body font")?;
        let original=font.size_of("City 123").map_err(|error|error.to_string())?;
        for (scale,expected) in [(0.25_f32,1_u32),(1.0_f32,1_u32),(1.25_f32,2_u32),(2.0_f32,2_u32),(3.0_f32,4_u32),(4.0_f32,4_u32),(8.0_f32,8_u32),(16.0_f32,8_u32)] {
            let (_,density)=font.raster(scale);
            if density!=expected || font.size_of("City 123").map_err(|error|error.to_string())?!=original {return Err("raster selection changed logical metrics or exceeded bounded face policy".to_owned());}
        }
        Ok(())
    });
    assert!(result.is_ok(),"bounded font resources: {result:?}");
    for (scale,percent,expected) in [((1.0_f32,1.0_f32),25_u16,(200_u32,100_u32)),((1.0_f32,1.0_f32),125_u16,(400_u32,200_u32)),((2.0_f32,2.0_f32),200_u16,(800_u32,400_u32))] {
        assert_eq!(crate::gameplay::runtime::ui_layer::raster_extent((200_u32,100_u32),scale,percent).expect("bounded dimensions").0,expected,"integer raster density includes drawable DPI and requested UI scale");
    }
    assert!(crate::gameplay::runtime::ui_layer::raster_extent((u32::MAX,100_u32),(2.0_f32,2.0_f32),200_u16).is_err(),"overflow must be a typed error, not wrapped allocation dimensions");
}

#[test]
fn gameplay_framebuffer_uses_drawable_pixels_not_high_dpi_window_points() {
    let result = with_canvas((1600_u32, 1200_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut frame = crate::gameplay::runtime::frame::new_target(&creator, canvas).map_err(|error|error.to_string())?;
        if (frame.query().width, frame.query().height) != (1600_u32, 1200_u32) {return Err("high-DPI framebuffer is smaller than drawable output".to_owned());}
        let identity = frame.raw();
        crate::gameplay::runtime::frame::refresh_target(&creator, &mut frame, canvas).map_err(|error|error.to_string())?;
        if frame.raw() != identity {return Err("unchanged drawable reallocated framebuffer".to_owned());}
        Ok(())
    });
    assert!(result.is_ok(), "physical gameplay framebuffer: {result:?}");
}
