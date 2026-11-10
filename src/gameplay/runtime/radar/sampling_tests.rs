//! Literal Scale16 phase/packed-weight oracles, with safe chart-edge repairs.
use super::{Projection,sampling::{Cell,Kernel}};
use crate::gameplay::{model::{GameState,MapPoint},assets::{pixel::{expand5,expand6},tile::PixelFormat},server::ServerProjection};

/// Four-by-four source chart, independent from any running game or database.
fn projection()->Projection {
    let viewer:ServerProjection=serde_json::from_value(serde_json::json!({"revision":1_i64,"turn":1_u32,"world":{"min_x":7_i64,"min_y":9_i64,"width":4_i64,"height":4_i64,"wrap_x":true,"wrap_y":true},"tiles":[]})).expect("literal public projection");Projection::new(&GameState::from_server_projection(&viewer,1_u8,1_u64)).expect("public chart")
}
#[test]
fn radar_filter_uses_literal_packed_source_weights_not_rgb_or_sdl_interpolation() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let projection=projection();let plot=projection.plot();
    for format in [PixelFormat::Rgb565,PixelFormat::Rgb555] {
        let green=if format==PixelFormat::Rgb565 {63_u8}else{31_u8};let half=green.div_euclid(2_u8);let expand_green=|value|if format==PixelFormat::Rgb565 {expand6(value)}else{expand5(value)};
        let actual=Kernel::new(projection,plot.x().saturating_add(64_i32),plot.y().saturating_add(64_i32),true).expect("source kernel").mix(format,|point| {
            let channels=match (point.x,point.y) {(8_u16,9_u16)=>[31_u8,green,0_u8],(7_u16,10_u16)=>[0_u8,0_u8,31_u8],(8_u16,10_u16)=>[15_u8,half,17_u8],_=>[0_u8;3_usize]};Cell {rgb:[expand5(channels[0_usize]),expand_green(channels[1_usize]),expand5(channels[2_usize])],native:true}
        });
        // x=64: src425/174=2+77/174; y=64: src169/174.
        // Raw halves(2,0),(3,0) share cell(1,0), weight870/30276.
        // Remaining cells(0,1),(1,1) weigh16393/30276 and13013/30276.
        let channel=|first:u64,second:u64,third:u64|u8::try_from(first.saturating_mul(870_u64).saturating_add(second.saturating_mul(0x4009_u64)).saturating_add(third.saturating_mul(13_013_u64)).div_euclid(30_276_u64)).expect("bounded literal weighted channel");
        let expected=[expand5(channel(31_u64,0_u64,15_u64)),expand_green(channel(u64::from(green),0_u64,u64::from(half))),expand5(channel(0_u64,31_u64,17_u64))];assert_eq!(actual,expected,"literal released packed-channel truncation {format:?}");
    }
}
#[test]
fn radar_filtered_edge_clamps_both_parents_without_out_of_domain_reads_or_dark_stripes() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let projection=projection();let plot=projection.plot();
    for (x,y,expected) in [(plot.x(),plot.y(),MapPoint::new(7_u16,9_u16)),(plot.right().saturating_sub(1_i32),plot.bottom().saturating_sub(1_i32),MapPoint::new(9_u16,12_u16))] {
        let kernel=Kernel::new(projection,x,y,true).expect("edge kernel");assert!(kernel.taps().iter().all(|&(point,_)|point==expected),"original unsafe negative/one-past reads become replicated real source edge");
        let rgb=[expand5(31_u8),expand6(63_u8),expand5(17_u8)];assert_eq!(kernel.mix(PixelFormat::Rgb565,|point| {assert_eq!(point,expected,"no hidden/outside neighbor reads");Cell{rgb,native:true}}),rgb,"uniform source color remains exactly uniform, without float-accumulation stripes");
    }
    assert!(Kernel::new(projection,plot.x().saturating_sub(1_i32),plot.y(),true).is_none(),"frame never becomes chart data");assert!(Kernel::new(projection,plot.right(),plot.y(),false).is_none(),"half-open source extent");
}
#[test]
fn radar_unfiltered_scan_preserves_explicit_asset_fallback_precision() {
    let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));let projection=projection();let plot=projection.plot();let rgb=[74_u8,143_u8,54_u8];
    assert_eq!(Kernel::new(projection,plot.x(),plot.y(),false).expect("nearest source").mix(PixelFormat::Rgb565,|point| {assert_eq!(point,MapPoint::new(7_u16,9_u16),"source zero phase");Cell {rgb,native:false}}),rgb,"explicit debug/art fallback is not silently quantized into a fake original palette");
}
