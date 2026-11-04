//! Native health pixels remain authoritative and leave unfilled space black.

use super::panel::draw_health;
use crate::gameplay::runtime::test_support::with_canvas;
use crate::gameplay::server::ServerUnitProjection;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;

#[test]
fn cell_combat_fractional_hp_paints_source_width_and_threshold_pixels() {
    let result=with_canvas((100_u32,10_u32),|canvas| {
        for (field,version,current,mirror,width,color) in [("exact_health","ctp2-legacy-cell-exact-health-v1",3.25_f64,4_u8,31_usize,[255_u8,0_u8,0_u8]),("native_health","ctp2-source-unit-health-v1",6.5_f64,7_u8,62_usize,[255_u8,255_u8,0_u8])] {
            let mut source=ServerUnitProjection {facts:serde_json::json!({"health":mirror,"max_health":10_u8}),..ServerUnitProjection::default()};source.facts[field]=serde_json::json!({"version":version,"current":current});
            draw_health(canvas,Some(&source),Rect::new(0_i32,0_i32,96_u32,3_u32),false).map_err(|error|error.to_string())?;let pixels=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
            for x in 0_usize..96_usize {let offset=x.saturating_mul(4_usize);let expected=if x<width {color}else{[0_u8;3_usize]};if pixels[offset..offset.saturating_add(3_usize)]!=expected {return Err(format!("fractional HP {field} wrong at pixel{x}"));}}
        }Ok(())
    });assert!(result.is_ok(),"received fractional source HP pixels: {result:?}");
}

#[test]
fn map_herald_health_uses_received_fraction_and_original_quarter_colors() {
    let result=with_canvas((100_u32,40_u32),|canvas| {
        let creator=canvas.texture_creator();let mut textures=crate::gameplay::runtime::textures::GameplayTextures::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
        let width=usize::try_from(textures.map_icon(6_u16,Color::RGB(0_u8,0_u8,255_u8)).map_err(|error|error.to_string())?.ok_or("herald")?.query().width).map_err(|error|error.to_string())?;
        for (current,mirror,numerator,denominator,color) in [(3.25_f64,4_u8,325_usize,1000_usize,[255_u8,179_u8,69_u8]),(2.0_f64,2_u8,2_usize,10_usize,[255_u8,0_u8,0_u8]),(2.5_f64,3_u8,25_usize,100_usize,[255_u8,179_u8,69_u8]),(5.0_f64,5_u8,5_usize,10_usize,[255_u8,255_u8,0_u8]),(7.5_f64,8_u8,75_usize,100_usize,[0_u8,255_u8,0_u8]),(0.0_f64,0_u8,0_usize,1_usize,[0_u8;3_usize])] {
            canvas.set_draw_color(Color::RGB(17_u8,33_u8,55_u8));canvas.clear();
            let source=ServerUnitProjection {facts:serde_json::json!({"health":mirror,"max_health":10_u8,"exact_health":{"version":"ctp2-legacy-cell-exact-health-v1","current":current}}),..ServerUnitProjection::default()};
            super::actors::draw_stack_shield(canvas,&mut textures,1_usize,10_i32,20_i32,Color::RGB(0_u8,0_u8,255_u8),super::actors::health::Sample::new(Some(&source))).map_err(|error|error.to_string())?;
            let pixels=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;let filled=width.saturating_sub(2_usize).saturating_mul(numerator).div_euclid(denominator);
            for row in 0_usize..4_usize {for x in 0_usize..width {let sample=16_usize.saturating_add(row).saturating_mul(100_usize).saturating_add(10_usize).saturating_add(x).saturating_mul(4_usize);let expected=if (1_usize..3_usize).contains(&row)&&x>0_usize&&x<=filled {color}else{[0_u8;3_usize]};if pixels[sample..sample.saturating_add(3_usize)]!=expected {return Err(format!("map HP{current}: wrong source quarter color/frame/tail at{x},{row}"));}}}
        }
        canvas.set_draw_color(Color::RGB(17_u8,33_u8,55_u8));canvas.clear();super::actors::draw_stack_shield(canvas,&mut textures,1_usize,10_i32,20_i32,Color::RGB(0_u8,0_u8,255_u8),None).map_err(|error|error.to_string())?;
        let unknown=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;let sample=17_usize.saturating_mul(100_usize).saturating_add(11_usize).saturating_mul(4_usize);if unknown[sample..sample.saturating_add(3_usize)]!=[17_u8,33_u8,55_u8] {return Err("unknown/private HP must not paint any bar".to_owned());}Ok(())
    });assert!(result.is_ok(),"projected map herald HP: {result:?}");
}

#[test]
fn partial_dead_and_unknown_units_never_paint_a_full_green_bar() {
    let result = with_canvas((100_u32, 10_u32), |canvas| {
        for (health, width, expected) in [
            (25_u64, 24_usize, [255_u8, 0_u8, 0_u8]),
            (50, 48, [255, 255, 0]),
            (75, 72, [0, 255, 0]),
            (0, 0, [0, 0, 0]),
        ] {
            let source = ServerUnitProjection {
                facts: serde_json::json!({"health":health,"max_health":100_u64}),
                ..ServerUnitProjection::default()
            };
            canvas.set_draw_color(Color::RGB(255, 255, 255));
            canvas.clear();
            draw_health(canvas, Some(&source), Rect::new(0, 0, 96, 3), false)
                .map_err(|error| error.to_string())?;
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            if pixels[..3] != expected {
                return Err(format!("incorrect source health color at {health}"));
            }
            let tail = width.saturating_mul(4);
            if pixels[tail..tail.saturating_add(3)] != [0_u8; 3] {
                return Err(format!("unfilled health tail is not black at {health}"));
            }
        }
        draw_health(canvas, None, Rect::new(0, 0, 96, 3), false)
            .map_err(|error| error.to_string())?;
        let unknown = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        if unknown[..3] != [0_u8; 3] {
            return Err("missing authoritative health became a full green bar".to_owned());
        }
        Ok(())
    });
    assert!(result.is_ok(), "health framebuffer regression: {result:?}");
}
