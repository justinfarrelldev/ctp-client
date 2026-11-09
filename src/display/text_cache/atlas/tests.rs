//! Upload publication and four-channel source packing on inert memory SDL only.
use super::{Page,Metadata,SIDE};
use crate::gameplay::runtime::test_support::with_canvas;
use alloc::rc::Rc;
use sdl2::{pixels::{Color,PixelFormatEnum},surface::Surface};
/// Failed native work must leave the candidate's entire shelf address uncommitted.
#[test]
fn failed_upload_never_advances_or_overlaps_existing_regions() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let page=Page::new(Rc::new(canvas.texture_creator()))?;
        let mut surface=Surface::new(7_u32,5_u32,PixelFormatEnum::RGBA32)?;surface.fill_rect(None,Color::RGBA(100_u8,50_u8,25_u8,90_u8))?;let metadata=Metadata::new(&surface);
        let first=page.insert(&surface,&metadata)?.ok_or("first complete region")?;
        let next=page.shelf.get().place((7_u32,5_u32),SIDE).ok_or("next candidate")?;
        let failure=page.insert_with(&surface,&metadata,|rect,pixels,pitch| {assert_eq!(rect,next.outer,"same candidate upload");assert_eq!(pixels.len(),pitch.saturating_mul(7_usize),"complete padded5+2 rows supplied");Err("mock native upload failure".to_owned())});
        assert!(failure.is_err(),"the publication boundary reports failure");let retry=page.insert(&surface,&metadata)?.ok_or("retry complete upload")?;
        assert_eq!(retry,next.inner,"failed publication does not consume shelf or admit incomplete pixels");assert!(!first.has_intersection(retry),"prior source region remains intact");Ok(())
    });assert!(result.is_ok(),"failed native region publication: {result:?}");
}
