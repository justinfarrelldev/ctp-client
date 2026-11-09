//! Fileless native equivalence to the unchanged released-ground scanline painter.
use super::{draw_cached_hidden,draw_fallback_tile};
use crate::gameplay::model::{FogState,GameState,TerrainKind};
use crate::gameplay::runtime::{Camera,textures::GameplayTextures,test_support::with_canvas};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::BlendMode};

#[test]
fn hidden_ground_retains_exact_scanline_pixels_across_zoom_clips_and_density() {
    let result=with_canvas((800_u32,600_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let mut camera=Camera::centered_on_selected(&GameState::new(1_u16,1_u16,1_u8,1_u64));
        for zoom in 1_u8..=3_u8 {
            for scale in [1.0_f32,2.0_f32,3.0_f32,4.0_f32,1.5_f32,5.0_f32] {
                for clip in [None,Some(Rect::new(31_i32,49_i32,255_u32,191_u32))] {
                    for blend in [BlendMode::None,BlendMode::Blend,BlendMode::Add] {
                        let mut captures=Vec::new();
                        for retained in [true,false] {
                            canvas.set_scale(scale,scale)?;canvas.set_viewport(Rect::new(7_i32,11_i32,370_u32,280_u32));canvas.set_clip_rect(None);canvas.set_blend_mode(BlendMode::None);canvas.set_draw_color(Color::RGB(71_u8,113_u8,173_u8));canvas.clear();canvas.set_clip_rect(clip);canvas.set_blend_mode(blend);
                            // Negative/partial tiles, overlaid neighbors, unscaled headroom,
                            // asymmetric edges and several terrain values must remain identical.
                            //32 opaque black copies exercise BOTH16-copy native lanes
                            //for every exact source clip/density/blend matrix entry.
                            for _lane in 0_u8..8_u8 {for (x,y,terrain) in [(-33_i32,-29_i32,TerrainKind::Desert),(43_i32,37_i32,TerrainKind::Plains),(90_i32,61_i32,TerrainKind::Water),(184_i32,37_i32,TerrainKind::Forest)] {
                                let used=retained && draw_cached_hidden(canvas,&mut textures,&camera,x,y).map_err(|error|error.to_string())?;
                                if retained {assert_eq!(used,scale.to_bits()!=1.5_f32.to_bits() && scale.to_bits()!=5.0_f32.to_bits() && blend!=BlendMode::Add,"integer-density ordinary blending must use the retained path; incompatible transforms retain the exact fallback");}
                                if !used {draw_fallback_tile(canvas,&camera,terrain,x,y,FogState::Hidden).map_err(|error|error.to_string())?;}
                            }}
                            assert_eq!(canvas.draw_color(),Color::RGB(0_u8,0_u8,0_u8),"preserve old painter's terminal draw color");
                            assert_eq!(canvas.clip_rect(),clip,"do not mutate source clip");assert_eq!(canvas.blend_mode(),blend,"do not mutate source draw blending");
                            canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_viewport(None);canvas.set_clip_rect(None);
                            captures.push(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?);
                        }
                        let mismatch=captures[0_usize].iter().zip(&captures[1_usize]).position(|(cached,original)|cached!=original);
                        assert_eq!(mismatch,None,"exact diamond/headroom/overlap/outside at zoom{zoom}, density{scale}, clip{clip:?}, blend{blend:?}");
                    }
                }
            }
            camera.zoom_in();
        }
        Ok(())
    });
    assert!(result.is_ok(),"native hidden-ground equivalence: {result:?}");
}

#[test]
fn hidden_ground_cache_is_bounded_reused_and_owned_by_each_renderer() {
    let result=with_canvas((400_u32,300_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=GameplayTextures::with_creator_for_test(&creator);
        let first=textures.hidden_ground_texture((1_u32,1_u32)).map_err(|error|error.to_string())?.ok_or("mask missing")?.raw();
        let mut owners=alloc::collections::BTreeSet::from([first]);
        for _sample in 0_u16..1000_u16 {
            let warm=textures.hidden_ground_texture((1_u32,1_u32)).map_err(|error|error.to_string())?.ok_or("warm mask missing")?;owners.insert(warm.raw());
            assert!(owners.len()<=2_usize,"all tiles/frames reuse at most two live exact masks");
        }
        assert_eq!(owners.len(),2_usize,"bounded native lanes must both be reusable");
        for magnification in [(0_u32,1_u32),(1_u32,0_u32),(13_u32,1_u32),(u32::MAX,u32::MAX)] {
            assert!(textures.hidden_ground_texture(magnification).map_err(|error|error.to_string())?.is_none(),"reject unbounded magnification without allocating/discarding existing mask");
        }
        assert!(core::ptr::eq(first,textures.hidden_ground_texture((1_u32,1_u32)).map_err(|error|error.to_string())?.ok_or("retained after invalid request")?.raw()),"invalid requests preserve mask");
        let resized=textures.hidden_ground_texture((3_u32,2_u32)).map_err(|error|error.to_string())?.ok_or("new density missing")?.query();
        assert_eq!((resized.width,resized.height),(282_u32,144_u32),"rasterize zoom/density before copy; do not nearest-stretch3x edges");
        let second_window=canvas.window().subsystem().window("isolated second renderer",100_u32,100_u32).hidden().build().map_err(|error|error.to_string())?;
        let second_canvas=second_window.into_canvas().software().build().map_err(|error|error.to_string())?;
        let second_creator=second_canvas.texture_creator();let mut second_textures=GameplayTextures::with_creator_for_test(&second_creator);
        let second=second_textures.hidden_ground_texture((3_u32,2_u32)).map_err(|error|error.to_string())?.ok_or("second mask missing")?.raw();
        assert!(!core::ptr::eq(second,textures.hidden_ground_texture((3_u32,2_u32)).map_err(|error|error.to_string())?.ok_or("first renderer mask missing")?.raw()),"never reuse another renderer's texture");
        assert!(GameplayTextures::without_assets_for_test().hidden_ground_texture((1_u32,1_u32)).map_err(|error|error.to_string())?.is_none(),"asset-free fallback requires no creator or files");
        Ok(())
    });
    assert!(result.is_ok(),"native cache lifecycle: {result:?}");
}
