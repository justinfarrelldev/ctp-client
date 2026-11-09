//! Memory-only native candidate failure, proof/fallback and output restoration.
use super::{draw,Damage,Request};
use crate::gameplay::{runtime::{textures::GameplayTextures,test_support::with_canvas},runtime_error};
use alloc::sync::Arc;
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect};
/// Pure no-allocation admission covers unsupported transforms/software/overflow/physical density.
#[test]
fn native_scene_storage_has_a_fixed_full_density_budget_and_conservative_admission() {
    for (extent,native,accelerated,expected) in [((2560_u32,1600_u32),true,true,true),((4096_u32,1024_u32),true,true,true),((4096_u32,1025_u32),true,true,false),((u32::MAX,u32::MAX),true,true,false),((0_u32,600_u32),true,true,false),((800_u32,600_u32),false,true,false),((800_u32,600_u32),true,false,false)] {
        assert_eq!(super::supported(extent,native,accelerated),expected,"no unbounded scene allocation/downsample or guessed coordinate transform");
    }
}
/// A failed candidate must preserve front pixels/proof and must not poison a later retry.
#[test]
fn partial_scene_failure_preserves_completed_pixels_and_exact_retry_proof() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);let before=Arc::new(());let after=Arc::new(());
        let initial=Request {before:None,after:Arc::clone(&before),damage:Damage::Full};draw(canvas,&mut textures,initial,Vec::new(),|canvas,_textures|{canvas.set_draw_color(Color::RED);canvas.clear();Ok(Vec::new())}).map_err(|error|error.to_string())?;
        let old=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;let old_color=canvas.draw_color();let rect=Rect::new(5_i32,7_i32,11_u32,13_u32);
        let request=Request {before:Some(Arc::clone(&before)),after:Arc::clone(&after),damage:Damage::Rect(rect)};
        let failed=draw(canvas,&mut textures,request,Vec::new(),|canvas,_textures|{canvas.set_draw_color(Color::BLUE);canvas.fill_rect(rect).map_err(runtime_error)?;Err(runtime_error("mock later cursor/HUD paint failure".to_owned()))});
        assert!(failed.is_err(),"native candidate error must propagate, never fabricate a full successful frame");assert_eq!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,old,"failed native candidate cannot overwrite the completed output");assert_eq!(canvas.draw_color(),old_color,"failed transaction restores original output primitive state");assert!(textures.retained.scene.proof.as_ref().is_some_and(|proof|Arc::ptr_eq(proof,&before)),"failed candidate never acknowledges the desired new proof");
        let retry=Request {before:Some(Arc::clone(&before)),after:Arc::clone(&after),damage:Damage::Rect(rect)};
        draw(canvas,&mut textures,retry,Vec::new(),|canvas,_textures|{assert_eq!(canvas.clip_rect(),Some(rect),"same old desired-input transition is retried exactly");canvas.set_draw_color(Color::GREEN);canvas.fill_rect(rect).map_err(runtime_error)?;Ok(Vec::new())}).map_err(|error|error.to_string())?;
        let good=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
        for (index,pixel) in good.chunks_exact(4_usize).enumerate(){let x=i32::try_from(index%80_usize).map_err(|error|error.to_string())?;let y=i32::try_from(index.div_euclid(80_usize)).map_err(|error|error.to_string())?;assert_eq!(pixel,if rect.contains_point((x,y)){&[0_u8,255_u8,0_u8,255_u8]}else{&[255_u8,0_u8,0_u8,255_u8]},"retry must repair only requested pixels, including no failed blue residue");}
        canvas.set_draw_color(Color::MAGENTA);canvas.clear();let same=Request {before:Some(Arc::clone(&after)),after:Arc::clone(&after),damage:Damage::Empty};draw(canvas,&mut textures,same,Vec::new(),|_canvas,_textures|Err(runtime_error("unchanged retained pixels must NOT paint again".to_owned()))).map_err(|error|error.to_string())?;assert_eq!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,good,"whole explicit image restores an invalidated window backbuffer after exposure");
        let foreign=Request {before:Some(Arc::new(())),after:Arc::new(()),damage:Damage::Rect(rect)};draw(canvas,&mut textures,foreign,Vec::new(),|canvas,_textures|{assert!(canvas.clip_rect().is_none(),"unrelated desired/input history requires full redraw, never a partial old-image assumption");canvas.set_draw_color(Color::YELLOW);canvas.clear();Ok(Vec::new())}).map_err(|error|error.to_string())?;
        Ok(())
    });assert!(result.is_ok(),"transactional retained native scene retry: {result:?}");
}
