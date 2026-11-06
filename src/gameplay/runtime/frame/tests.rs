//! The native1:1 frame needs neither an intermediate image nor a final blit.
#[test]
fn exact_native_output_avoids_redundant_full_frame_target() {
    for (output,logical,expected) in [((1920_u32,1080_u32),(1920_u32,1080_u32),true),((800_u32,600_u32),(800_u32,600_u32),true),((1600_u32,1200_u32),(800_u32,600_u32),false),((640_u32,480_u32),(800_u32,600_u32),false),((0_u32,0_u32),(0_u32,0_u32),false)] {
        assert_eq!(super::direct_output(output,logical),expected,"native direct path must never downsample or change DPI/minimum-size fallback");
    }
}
