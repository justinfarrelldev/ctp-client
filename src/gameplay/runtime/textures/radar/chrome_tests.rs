//! Actual installed source switch images, centering and bevel-after-image native pixels.
use crate::gameplay::{GameplayError,assets::rim::RgbaImage,model::{GameState,radar::RadarOption},runtime::{Camera,radar::options,render::radar::draw_radar_with_input,test_support::with_canvas}};
use super::super::{GameplayTextures,art};
use sdl2::pixels::{Color,PixelFormatEnum};

/// Original chromakey images are copied over the pattern BEFORE `ctp2_Switch`'s bevel.
fn original_switch(pattern:&RgbaImage,image:&RgbaImage,on:bool)->Result<RgbaImage,GameplayError> {
    let mut expected=art::tiled_pattern(pattern,24_u32,20_u32)?;
    let left=24_u32.saturating_sub(image.width).div_euclid(2_u32);let top=20_u32.saturating_sub(image.height).div_euclid(2_u32);
    for y in 0_u32..image.height.min(20_u32.saturating_sub(top)) {for x in 0_u32..image.width.min(24_u32.saturating_sub(left)) {
        let source=usize::try_from(y).unwrap_or(0_usize).saturating_mul(image.pitch).saturating_add(usize::try_from(x).unwrap_or(0_usize).saturating_mul(4_usize));let destination=usize::try_from(y.saturating_add(top)).unwrap_or(0_usize).saturating_mul(expected.pitch).saturating_add(usize::try_from(x.saturating_add(left)).unwrap_or(0_usize).saturating_mul(4_usize));
        if let Some(pixel)=image.data.get(source..source.saturating_add(4_usize)) {if !matches!(pixel[3_usize],0_u8|255_u8) {return Err(crate::gameplay::asset_error("source chromakey, not invented alpha blending".to_owned()));}
            if pixel[3_usize]==255_u8 {expected.data[destination..destination.saturating_add(4_usize)].copy_from_slice(pixel);}}
    }}
    art::apply_original_bevel(&mut expected,3_u32,on);Ok(expected)
}
#[test]
fn native_radar_switch_images_and_bevel_match_released_draw_this_order() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&root,&creator,false).map_err(|error|error.to_string())?;let pattern=textures.pictures.load("uptg32.rim").map_err(|error|error.to_string())?;let mut state=GameState::new(24_u16,18_u16,1_u8,9_u64);let camera=Camera::centered_on_selected(&state);
        for on in [false,true] {
            state.filters.radar_options.units=on;state.filters.radar_options.cities=on;state.filters.radar_options.borders=on;state.filters.radar_options.filter=on;state.filters.radar_options.trade=on;state.filters.radar_options.terrain=on;state.filters.radar_options.minimized=on;
            canvas.set_draw_color(Color::BLACK);canvas.clear();draw_radar_with_input(canvas,&mut textures,&state,&camera,None).map_err(|error|error.to_string())?;
            for (control,off,on_image) in options::switches(&state) {
                let crate::gameplay::runtime::controls::ControlIntent::Radar(option)=control.intent else {return Err("source switch intent".to_owned());};let active=state.filters.radar_options.enabled(option);let image=textures.pictures.load(if active {on_image}else{off}).map_err(|error|error.to_string())?;let expected=original_switch(&pattern,&image,active).map_err(|error|error.to_string())?;
                let actual=canvas.read_pixels(Some(sdl2::rect::Rect::new(control.rect.x,control.rect.y,control.rect.width,control.rect.height)),PixelFormatEnum::RGBA32)?;assert_eq!(actual.iter().zip(&expected.data).position(|(left,right)|left!=right),None,"actual installed {option:?} image/pattern/bevel order source state{on}");
            }
        }
        state.filters.radar_options.units=false;state.filters.radar_options.minimized=false;draw_radar_with_input(canvas,&mut textures,&state,&camera,Some(RadarOption::Units)).map_err(|error|error.to_string())?;let control=options::switches(&state).into_iter().find(|&(control,_,_)|control.label=="Radar Units").ok_or("units control")?;let image=textures.pictures.load(control.2).map_err(|error|error.to_string())?;let expected=original_switch(&pattern,&image,true).map_err(|error|error.to_string())?;let actual=canvas.read_pixels(Some(sdl2::rect::Rect::new(control.0.rect.x,control.0.rect.y,24_u32,20_u32)),PixelFormatEnum::RGBA32)?;assert_eq!(actual,expected.data,"off switch shows ON image/bevel during source grab without changing its preference");assert!(!state.filters.radar_options.units,"transient paint does not toggle state");Ok(())
    });assert!(result.is_ok(),"native original switch compositor: {result:?}");
}
