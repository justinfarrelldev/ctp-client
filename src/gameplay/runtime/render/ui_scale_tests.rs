//! Pixel-exact landscape invariance under HUD scaling; all rendering stays in memory.
use crate::{config::ctp2_options::ui_scale::UiScale,gameplay::{display,model::{GameState,FogState},runtime::{Camera,MovementInputState,textures::GameplayTextures},ui_model::InGameUiModel}};
use std::path::Path;
#[test]
fn ui_scale_fractional_adjacent_quads_never_leave_background_seams() {
    let result=crate::gameplay::runtime::test_support::with_canvas((200_u32,120_u32),|canvas| {
        let mut screen=display::Scope::new((200_u32,120_u32));let creator=canvas.texture_creator();let mut textures=GameplayTextures::information(Path::new(env!("CARGO_MANIFEST_DIR")),&creator);
        for percent in [75_u16,125_u16,150_u16,175_u16] {
            screen.set_ui_scale(UiScale::from_percent(percent).ok_or("scale")?);
            canvas.set_draw_color(sdl2::pixels::Color::RGB(3_u8,5_u8,7_u8));canvas.clear();
            crate::gameplay::runtime::ui_layer::draw(canvas,&mut textures,|target,_textures| {
                target.set_draw_color(sdl2::pixels::Color::RGB(90_u8,140_u8,190_u8));
                for x in 0_i32..100_i32 {target.fill_rect(sdl2::rect::Rect::new(x,0_i32,1_u32,16_u32)).map_err(crate::gameplay::runtime_error)?;}Ok(())
            }).map_err(|error|error.to_string())?;
            let pixels=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
            // Independent single-rectangle oracle: every pixel must match,
            // including filtered outer edges and completely untouched landscape.
            // An antialiased OUTER edge is coverage, not an inter-quad seam.
            let density=if percent<100_u16 {1_u32} else {2_u32};let extent=display::size();
            let mut reference=creator.create_texture_target(sdl2::pixels::PixelFormatEnum::RGBA8888,extent.0.saturating_mul(density),extent.1.saturating_mul(density)).map_err(|error|error.to_string())?;
            reference.set_blend_mode(sdl2::render::BlendMode::Blend);
            let mut filled=Ok(());
            canvas.with_texture_canvas(&mut reference,|target| {
                target.set_draw_color(sdl2::pixels::Color::RGBA(0_u8,0_u8,0_u8,0_u8));target.clear();
                target.set_draw_color(sdl2::pixels::Color::RGB(90_u8,140_u8,190_u8));
                filled=target.fill_rect(sdl2::rect::Rect::new(0_i32,0_i32,100_u32.saturating_mul(density),16_u32.saturating_mul(density)));
            }).map_err(|error|error.to_string())?;filled?;
            crate::gameplay::runtime::frame::linear_sampling(&reference).map_err(|error|error.to_string())?;
            canvas.set_draw_color(sdl2::pixels::Color::RGB(3_u8,5_u8,7_u8));canvas.clear();
            let (width,height)=display::pixel_point(i32::try_from(extent.0).map_err(|error|error.to_string())?,i32::try_from(extent.1).map_err(|error|error.to_string())?);
            canvas.copy(&reference,None,sdl2::rect::Rect::new(0_i32,0_i32,u32::try_from(width).map_err(|error|error.to_string())?,u32::try_from(height).map_err(|error|error.to_string())?))?;
            if pixels!=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)? {return Err(format!("{percent}% adjacent art quads do not match seamless filtered single-rectangle coverage"));}
            let untouched=60_usize.saturating_mul(200_usize).saturating_add(190_usize).saturating_mul(4_usize);if pixels[untouched..untouched.saturating_add(3_usize)]!=[3_u8,5_u8,7_u8] {return Err("transparent overlay changed uncovered landscape".to_owned());}
        }Ok(())
    });assert!(result.is_ok(),"fractional overlay rasterization: {result:?}");
}

#[test]
fn ui_scale_overlay_reuses_target_and_restores_renderer_after_paint_failure() {
    let result=crate::gameplay::runtime::test_support::with_canvas((200_u32,120_u32),|canvas| {
        let mut scope=display::Scope::new((200_u32,120_u32));scope.set_ui_scale(UiScale::from_percent(125_u16).ok_or("scale")?);
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::information(Path::new(env!("CARGO_MANIFEST_DIR")),&creator);
        let extent=crate::gameplay::runtime::ui_layer::raster_extent(display::size(),(2.0_f32,2.0_f32),125_u16).map_err(|error|error.to_string())?.0;
        let layer=textures.take_ui_layer(extent).map_err(|error|error.to_string())?;let identity=layer.raw();textures.retain_ui_layer(layer);
        canvas.set_scale(2.0_f32,2.0_f32)?;canvas.set_viewport(sdl2::rect::Rect::new(2_i32,3_i32,80_u32,40_u32));canvas.set_clip_rect(sdl2::rect::Rect::new(4_i32,5_i32,20_u32,10_u32));
        let viewport=canvas.viewport();let clip=canvas.clip_rect();
        let failure=crate::gameplay::runtime::ui_layer::draw(canvas,&mut textures,|_target,_textures|Err(crate::gameplay::runtime_error("injected paint failure".to_owned())));
        if failure.is_ok()||canvas.scale().0.to_bits()!=2.0_f32.to_bits()||canvas.viewport()!=viewport||canvas.clip_rect()!=clip||canvas.output_size()? != (200_u32,120_u32) {return Err("failed overlay leaked target/scale/viewport/clip".to_owned());}
        let retained=textures.take_ui_layer(extent).map_err(|error|error.to_string())?;if retained.raw()!=identity {return Err("unchanged UI target was reallocated".to_owned());}textures.retain_ui_layer(retained);
        scope.resize((240_u32,150_u32));let resized=textures.take_ui_layer(display::size()).map_err(|error|error.to_string())?;
        if (resized.query().width,resized.query().height)!=display::size() {return Err("UI target did not resize with virtual extent".to_owned());}Ok(())
    });assert!(result.is_ok(),"UI surface reuse/error recovery: {result:?}");
}

#[test]
fn ui_scale_cursor_retains_one_pixel_native_motion_even_when_ui_coordinates_round_equal() {
    let result=crate::gameplay::runtime::test_support::with_canvas((1920_u32,1080_u32),|canvas| {
        let mut screen=display::Scope::new((1920_u32,1080_u32));let scale=UiScale::from_percent(200_u16).ok_or("scale")?;screen.set_ui_scale(scale);
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);state.popups.clear();let mut ui=InGameUiModel::default();ui.management.ui_scale=scale;
        let mut frames=Vec::new();let mut points=Vec::new();
        for x in [1001_i32,1002_i32] {
            let point=display::ui_point(x,201_i32);points.push(point);ui.pointer=Some(point);canvas.set_draw_color(sdl2::pixels::Color::RGB(11_u8,22_u8,33_u8));canvas.clear();
            super::draw_cursor(canvas,&mut textures,&state,&ui,&MovementInputState::default()).map_err(|error|error.to_string())?;
            frames.push(canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?);
        }
        if points[0_usize]!=points[1_usize]||frames[0_usize]==frames[1_usize] {return Err("test must exercise equal UI points but distinct exact cursor pixels".to_owned());}
        for y in 150_usize..450_usize {for x in 950_usize..1300_usize {
            let before=y.saturating_mul(1920_usize).saturating_add(x).saturating_mul(4_usize);let after=before.saturating_add(4_usize);
            if frames[0_usize][before..before.saturating_add(4_usize)]!=frames[1_usize][after..after.saturating_add(4_usize)] {return Err("scaled cursor did not move exactly one native pixel".to_owned());}
        }}Ok(())
    });assert!(result.is_ok(),"exact scaled-cursor hotspot: {result:?}");
}

#[test]
fn ui_scale_leaves_terrain_units_and_landscape_target_pixel_identical() {
    let result=crate::gameplay::runtime::test_support::with_canvas((1920_u32,1080_u32),|canvas| {
        let mut screen=display::Scope::new((1920_u32,1080_u32));let creator=canvas.texture_creator();
        let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let mut state=GameState::new(24_u16,18_u16,1_u8,42_u64);state.popups.clear();for tile in &mut state.tiles {tile.fog=FogState::Visible;}
        let camera=Camera::centered_on_selected(&state);let input=MovementInputState::default();let mut ui=InGameUiModel::default();
        let target=crate::gameplay::runtime::frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
        let mut reference=None;let mut composed_reference=None;
        for percent in [25_u16,100_u16,175_u16,200_u16] {
            let selected=UiScale::from_percent(percent).ok_or_else(||"invalid test scale".to_owned())?;screen.set_ui_scale(selected);ui.management.ui_scale=selected;
            canvas.set_draw_color(sdl2::pixels::Color::RGB(0_u8,0_u8,0_u8));canvas.clear();
            super::terrain::draw_map(canvas,&mut textures,&state,&camera,&input).map_err(|error|error.to_string())?;
            let pixels=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;
            if let Some(expected)=reference.as_ref() {if expected!=&pixels {return Err(format!("landscape/units changed at{percent}% UI scale"));}}else{reference=Some(pixels);}
            if (target.query().width,target.query().height)!=(1920_u32,1080_u32) {return Err("UI scale changed terrain render-target size".to_owned());}
            super::draw_frame(canvas,&mut textures,&state,&ui,&camera,&input,None).map_err(|error|error.to_string())?;
            let composed=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;let mut crop=Vec::new();
            for y in 400_usize..620_usize {let start=y.saturating_mul(1920_usize).saturating_add(850_usize).saturating_mul(4_usize);crop.extend_from_slice(&composed[start..start.saturating_add(1000_usize)]);}
            if let Some(expected)=composed_reference.as_ref() {if expected!=&crop {return Err("UI composite changed visible landscape/units/map captions".to_owned());}}else{composed_reference=Some(crop);}
            let restored=canvas.scale();if (restored.0.to_bits(),restored.1.to_bits())!=(1.0_f32.to_bits(),1.0_f32.to_bits()) {return Err("overlay leaked SDL scaling into next landscape frame".to_owned());}
        }
        Ok(())
    });
    assert!(result.is_ok(),"UI-only scaling: {result:?}");
}
