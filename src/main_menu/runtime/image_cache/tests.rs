//! Actual cached SDL uploads with injected synthetic decoding, never asset/file I/O.
use super::ImageCache;
use crate::{gameplay::runtime::test_support::with_canvas,main_menu::{MenuAssetReference,runtime::assets::RgbaImage}};
use core::cell::Cell;
use alloc::rc::Rc;

#[test]
fn menu_images_decode_and_upload_once_per_archive_entry_and_chroma_policy() {
    let result=with_canvas((40_u32,40_u32),|canvas| {
        let creator=canvas.texture_creator();
        let images=ImageCache::new(&creator,std::path::Path::new("inert-installation"));
        let source=MenuAssetReference {archive_relative_path:"pictures.zfs",entry_name:"upsg002.rim"};
        let decodes=Cell::new(0_u8);
        let mut first=None;
        for _frame in 0_u8..4_u8 {
            let texture=images.asset_using(&source,None,|| {decodes.set(decodes.get()+1_u8);Ok(RgbaImage {width:1_u32,height:1_u32,pitch:4_usize,data:vec![21_u8,43_u8,65_u8,255_u8]})}).map_err(|error|error.to_string())?;
            if let Some(old)=first.as_ref() {assert!(Rc::ptr_eq(old,&texture),"actual uploaded texture reused, not just cached decompression");}
            canvas.copy(&texture,None,None)?;
            first=Some(texture);
        }
        assert_eq!(decodes.get(),1_u8,"no archive/decode/upload work on warm frames");
        assert_eq!(canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?.get(0_usize..3_usize),Some([21_u8,43_u8,65_u8].as_slice()),"unchanged copied pixels");
        for (archive,chroma) in [("pictures.zfs",Some((248_u8,0_u8,248_u8))),("other.zfs",None)] {
            let other=MenuAssetReference {archive_relative_path:archive,entry_name:"upsg002.rim"};
            images.asset_using(&other,chroma,|| {decodes.set(decodes.get()+1_u8);Ok(RgbaImage {width:1_u32,height:1_u32,pitch:4_usize,data:vec![0_u8;4_usize]})}).map_err(|error|error.to_string())?;
        }
        assert_eq!(decodes.get(),3_u8,"archive and chroma differences cannot alias");
        let failures=Cell::new(0_u8);
        let missing=MenuAssetReference {archive_relative_path:"pictures.zfs",entry_name:"missing.rim"};
        for _frame in 0_u8..3_u8 {
            assert!(images.asset_using(&missing,None,|| {failures.set(failures.get()+1_u8);Err(super::runtime_error("missing".to_owned()))}).is_err(),"retain existing fallback/error, not a fabricated successful texture");
        }
        assert_eq!(failures.get(),1_u8,"missing optional image is not reopened every frame");
        Ok(())
    });
    assert!(result.is_ok(),"menu image ownership: {result:?}");
}
