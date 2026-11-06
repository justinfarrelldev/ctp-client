//! Render the real game loop while the returning menu still owns SDL_ttf.
use crate::gameplay::{SinglePlayerLaunchConfig, GameplayOutcome, GameplayError, server::ServerConfig};
use crate::gameplay::runtime::{test_support::with_canvas, fonts::{ManagementFonts, RenderFonts}, textures::GameplayTextures, Camera, MovementInputState, frame, load_gameplay_font};
use crate::config::ctp2_options::{Ctp2GraphicsOptions, ui_scale::UiScale};
use sdl2::{pixels::PixelFormatEnum, rect::Rect};
use std::path::Path;

#[test]
fn menu_owned_ttf_gameplay_handoff_renders_native_fonts_and_preserves_returning_menu() {
    let result=with_canvas((1920_u32,1080_u32), |canvas| {
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let menu_font=load_gameplay_font(&context,Some(&root)).ok_or("menu source font")?;
        let metrics=menu_font.size_of("Return to menu").map_err(|error|error.to_string())?;
        let window=canvas.window().id();
        let sdl=canvas.window().subsystem().sdl();
        let mut events=sdl.event_pump()?;
        let crop=Rect::new(0_i32,0_i32,1000_u32,50_u32);
        for percent in [100_u16,175_u16] {
            let config=SinglePlayerLaunchConfig {
                installation_root:root.clone(),setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,
                server:ServerConfig::disabled_for_test(),
                graphics:Ctp2GraphicsOptions {ui_scale:UiScale::from_percent(percent).ok_or("UI scale")?,..Ctp2GraphicsOptions::default()},
            };
            let mut mode=config.graphics.display_mode;let mut scale=config.graphics.ui_scale;
            let outcome=super::run_sdl_game_on_canvas(&config,canvas,&mut events,Some(1_u32),None,&mut mode,&mut scale,&mut false,Some(&context)).map_err(|error|error.to_string())?;
            if outcome!=GameplayOutcome::Closed {return Err("bounded game frame did not return to its owner".to_owned());}
            let actual=canvas.read_pixels(Some(crop),PixelFormatEnum::RGBA32)?;
            let _scope=crate::gameplay::display::Scope::new((1920_u32,1080_u32));
            let creator=canvas.texture_creator();
            let mut textures=GameplayTextures::load(&root,&creator,false).map_err(|error|error.to_string())?;
            let (_,state)=super::bootstrap(&config).map_err(|error|error.to_string())?;
            let mut ui=super::interface(&config,Some(&menu_font),None).map_err(|error|error.to_string())?;
            let management=ManagementFonts::load_measured(&context,&mut ui.management).map_err(|error|error.to_string())?;
            let fonts=RenderFonts {body:Some(&menu_font),management:Some(&management)};
            let mut target=frame::new_target(&creator,canvas).map_err(|error|error.to_string())?;
            frame::draw_scaled_frame(canvas,&mut target,&mut textures,&state,&ui,&Camera::centered_on_selected(&state),&MovementInputState::default(),fonts).map_err(|error|error.to_string())?;
            if actual!=canvas.read_pixels(Some(crop),PixelFormatEnum::RGBA32)? {return Err(format!("menu-to-game handoff paints bitmap fallback instead of source-font pixels at {percent}%"));}
            if canvas.window().id()!=window || !sdl2::ttf::has_been_initialized() || menu_font.size_of("Return to menu").map_err(|error|error.to_string())?!=metrics {return Err("gameplay shut down or replaced menu-owned font/window resources".to_owned());}
        }
        Ok(())
    });
    assert!(result.is_ok(),"actual menu-owned TTF/game frame: {result:?}");
}

#[test]
fn missing_shared_font_owner_is_reported_instead_of_silent_bitmap_success() {
    let result=with_canvas((800_u32,600_u32), |canvas| {
        let context=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let config=SinglePlayerLaunchConfig {installation_root:Path::new("absent-preview-assets").to_path_buf(),setup:crate::gameplay::setup::GameSetup::default(),seed:1_u64,server:ServerConfig::disabled_for_test(),graphics:Ctp2GraphicsOptions::default()};
        let sdl=canvas.window().subsystem().sdl();let mut events=sdl.event_pump()?;
        let mut mode=config.graphics.display_mode;let mut scale=config.graphics.ui_scale;
        let outcome=super::run_sdl_game_on_canvas(&config,canvas,&mut events,Some(1_u32),None,&mut mode,&mut scale,&mut false,None);
        if !matches!(outcome,Err(GameplayError::Runtime {..})) {return Err("duplicate SDL_ttf initialization silently selected bitmap gameplay".to_owned());}
        if !sdl2::ttf::has_been_initialized() {return Err("failed initialization dropped the other owner's TTF lifetime".to_owned());}
        drop(context);
        if sdl2::ttf::has_been_initialized() {return Err("failed game leaked its own TTF initialization".to_owned());}
        for _ in 0_u8..2_u8 {
            super::run_sdl_game_on_canvas(&config,canvas,&mut events,Some(1_u32),None,&mut mode,&mut scale,&mut false,None).map_err(|error|error.to_string())?;
            if sdl2::ttf::has_been_initialized() {return Err("standalone gameplay failed to release its own TTF owner".to_owned());}
        }
        Ok(())
    });
    assert!(result.is_ok(),"borrowed/standalone TTF ownership and failure: {result:?}");
}
