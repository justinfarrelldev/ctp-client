//! Native cache work/pixel checks using synthetic surfaces and dummy SDL only.
use super::{Scope,texture,CACHE};
use crate::gameplay::runtime::test_support::with_canvas;
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,surface::Surface};
use alloc::rc::Rc;

thread_local! {/// Count actual successful cache-owned native allocations, not source hashes.
    static NATIVE_CREATIONS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Native owner constructor observation, inert outside fileless tests.
pub(super) fn note_native_creation(){NATIVE_CREATIONS.with(|count|count.set(count.get().saturating_add(1_usize)));}

/// Actual first-manager labels must not create one native GPU texture per raster.
#[test]
fn distinct_cold_rasters_share_bounded_native_storage_without_sharing_source_identity() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);NATIVE_CREATIONS.with(|count|count.set(0_usize));let mut owners=Vec::new();
        for value in 0_u8..24_u8 {
            let mut surface=raster(Color::RGBA(value,50_u8,150_u8,90_u8))?;surface.set_blend_mode(sdl2::render::BlendMode::Blend)?;
            let owner=texture(canvas,&surface)?.ok_or("cold actual raster")?;assert!(owners.iter().all(|old|!Rc::ptr_eq(old,&owner)),"source pixels/metadata remain independent exact entries, not a single overwritten raster");owners.push(owner);
        }
        assert_eq!(NATIVE_CREATIONS.with(core::cell::Cell::get),1_usize,"24 new manager labels must share ONE native storage allocation, not24 per-label creations");
        for owner in owners {owner.copy(canvas,Rect::new(0_i32,0_i32,9_u32,5_u32),false)?;}
        Ok(())
    });assert!(result.is_ok(),"cold labels keep source identity/native owner lifetime: {result:?}");
}

/// One charged page plus CPU rasters remains within the original total budget.
#[test]
fn page_storage_budget_and_unsupported_surface_properties_keep_exact_direct_fallback() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);let mut surface=raster(Color::RED)?;surface.set_blend_mode(sdl2::render::BlendMode::Blend)?;
        CACHE.with(|slot|slot.borrow_mut().as_mut().expect("cache").byte_limit=super::atlas::BYTES.saturating_add(180_usize));
        let first=texture(canvas,&surface)?.ok_or("packed source")?;surface.fill_rect(None,Color::BLUE)?;let _next=texture(canvas,&surface)?.ok_or("next packed source")?;
        CACHE.with(|slot| {let slot=slot.borrow();let cache=slot.as_ref().expect("cache");assert_eq!(cache.entries.len(),1_usize,"page bytes do not silently exceed the original retained native budget");assert_eq!(cache.bytes.saturating_add(super::atlas::BYTES),cache.byte_limit,"GPU page storage is charged alongside exact owned CPU comparison rasters");});
        for variant in 0_u8..4_u8 {
            let mut changed=raster(Color::GREEN)?;
            match variant {0_u8=>changed.set_alpha_mod(50_u8),1_u8=>changed.set_color_mod(Color::RGB(25_u8,50_u8,75_u8)),2_u8=>changed.set_color_key(true,Color::GREEN)?,_=>changed.set_blend_mode(sdl2::render::BlendMode::None)?}
            let ordinary=texture(canvas,&changed)?.ok_or("supported ordinary conversion")?;assert!(matches!(*ordinary,super::Raster::Direct(..)),"unsupported surface semantics MUST use SDL's unchanged standalone upload");
        }
        first.copy(canvas,Rect::new(0_i32,0_i32,9_u32,5_u32),false)?;
        Ok(())
    });assert!(result.is_ok(),"page budget/source conversion fallback: {result:?}");
}

/// A full page cannot overwrite a copied/evicted but still strongly held source.
#[test]
fn full_page_fallback_and_recycling_wait_for_every_held_source_owner() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);CACHE.with(|slot|slot.borrow_mut().as_mut().expect("cache").entry_limit=1_usize);NATIVE_CREATIONS.with(|count|count.set(0_usize));
        let mut surface=Surface::new(1022_u32,1022_u32,PixelFormatEnum::RGBA32)?;surface.set_blend_mode(sdl2::render::BlendMode::Blend)?;surface.fill_rect(None,Color::RED)?;
        let held=texture(canvas,&surface)?.ok_or("full first page")?;let page=CACHE.with(|slot|Rc::downgrade(slot.borrow().as_ref().expect("cache").page.as_ref().expect("source page")));
        surface.fill_rect(None,Color::BLUE)?;let second=texture(canvas,&surface)?.ok_or("page exhaustion remains direct")?;assert!(matches!(*second,super::Raster::Direct(..)),"full pages preserve direct behavior instead of overwriting retained sources");
        surface.fill_rect(None,Color::GREEN)?;let third=texture(canvas,&surface)?.ok_or("held evicted region")?;assert!(matches!(*third,super::Raster::Direct(..)),"eviction is NOT permission to overwrite an outside synchronous owner");
        canvas.set_draw_color(Color::BLACK);canvas.clear();held.copy(canvas,Rect::new(0_i32,0_i32,80_u32,60_u32),false)?;assert!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?.chunks_exact(4_usize).all(|pixel|pixel==[255_u8,0_u8,0_u8,255_u8]),"retired full source remains complete red, not new blue/green");drop(held);
        surface.fill_rect(None,Color::YELLOW)?;let _fourth=texture(canvas,&surface)?.ok_or("released page recycled")?;
        CACHE.with(|slot| {let slot=slot.borrow();let cache=slot.as_ref().expect("cache");assert!(page.ptr_eq(&Rc::downgrade(cache.page.as_ref().expect("same bounded page"))),"no extra page allocation on recycle");assert!(matches!(*cache.entries[0_usize].texture,super::Raster::Packed {..}),"fully unused page can pack new sources");});
        assert_eq!(NATIVE_CREATIONS.with(core::cell::Cell::get),3_usize,"one page plus two necessary full-page direct fallbacks, no fresh recycled page");Ok(())
    });assert!(result.is_ok(),"exhaustion and safe page reuse: {result:?}");
}

/// Independent surfaces can represent identical text from entirely different font owners.
fn raster(color:Color)->Result<Surface<'static>,String> {
    let mut surface=Surface::new(9_u32,5_u32,PixelFormatEnum::RGBA32)?;
    surface.fill_rect(None,color)?;
    Ok(surface)
}

/// SDL reset invalidates native uploads across nested menu/game scopes, not fonts.
#[test]
fn native_reset_discards_text_uploads_and_preserves_live_scope_ownership() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _menu=Scope::begin(canvas);let _game=Scope::begin(canvas);
        let pixels=raster(Color::GREEN)?;
        let previous=texture(canvas,&pixels)?.ok_or("initial cached owner")?;
        let epoch=super::reset_epoch();
        super::invalidate()?;
        assert_eq!(super::entries_for_test(),0_usize,"device/target reset cannot retain stale native text uploads");
        assert!(super::reset_epoch()>epoch||epoch==u64::MAX,"same-window resource owners can observe native invalidation");
        let fresh=texture(canvas,&pixels)?.ok_or("recreated cached owner")?;
        assert!(!Rc::ptr_eq(&previous,&fresh),"unchanged source pixels still need a fresh upload after reset");
        CACHE.with(|slot| {
            let held=slot.borrow();
            assert!(super::invalidate().is_err(),"reentrant reset must report the borrow failure rather than panic");
            assert_eq!(held.as_ref().map_or(0_usize,|cache|cache.entries.len()),1_usize,"failed reentrant clearing does not destroy in-use entries");
        });
        assert!(Rc::ptr_eq(&fresh,&texture(canvas,&pixels)?.ok_or("retained fresh owner")?),"remaining live scopes still share valid new pixels");
        Ok(())
    });
    assert!(result.is_ok(),"native reset ownership and retry boundary: {result:?}");
}

#[test]
fn gpu_text_cache_reuses_exact_pixels_across_frames_without_font_pointer_keys() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);
        let first=raster(Color::RGBA(20_u8,40_u8,60_u8,128_u8))?;
        let cold=texture(canvas,&first)?.ok_or("cold cached texture")?;
        drop(first);
        let mut next=raster(Color::RGBA(20_u8,40_u8,60_u8,128_u8))?;
        let warm=texture(canvas,&next)?.ok_or("warm cached texture")?;
        assert!(Rc::ptr_eq(&cold,&warm),"equal fresh rasters share the actual GPU upload across frames");
        next.fill_rect(Rect::new(0_i32,0_i32,1_u32,1_u32),Color::RED)?;
        let changed=texture(canvas,&next)?.ok_or("changed texture")?;
        assert!(!Rc::ptr_eq(&warm,&changed),"one changed pixel invalidates, even with same dimensions/font address");
        next.set_alpha_mod(50_u8);
        let alpha=texture(canvas,&next)?.ok_or("alpha texture")?;
        assert!(!Rc::ptr_eq(&changed,&alpha),"surface alpha metadata is part of exact upload identity");
        Ok(())
    });
    assert!(result.is_ok(),"cross-frame native text reuse: {result:?}");
}

#[test]
fn gpu_text_cache_nested_session_and_expired_scope_keep_ownership_safe() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let pixels=raster(Color::GREEN)?;
        assert!(texture(canvas,&pixels)?.is_none(),"outside a session remains ordinary");
        let software=Scope::new(canvas);
        assert!(texture(canvas,&pixels)?.is_none(),"software fallback must avoid GPU-cache hashing overhead");
        drop(software);
        let outer=Scope::begin(canvas);
        let original=texture(canvas,&pixels)?.ok_or("outer cache")?;
        {
            let _game=Scope::begin(canvas);
            let nested=texture(canvas,&pixels)?.ok_or("game cache")?;
            assert!(Rc::ptr_eq(&original,&nested),"same-window menu/game scopes share exact raster cache");
        }
        assert!(texture(canvas,&pixels)?.is_some(),"returning menu keeps caching");
        CACHE.with(|slot| {
            let _held=slot.borrow_mut();
            drop(outer);
        });
        assert!(texture(canvas,&pixels)?.is_none(),"expired deferred slot must not admit a stale owner");
        let _new=Scope::begin(canvas);
        let fresh=texture(canvas,&pixels)?.ok_or("new cache")?;
        assert!(!Rc::ptr_eq(&original,&fresh),"new session never resurrects old cache; old borrowed texture remains safely owned");
        Ok(())
    });
    assert!(result.is_ok(),"nested session ownership: {result:?}");
}

#[test]
fn gpu_text_cache_budgets_collisions_and_oversized_fallback_are_exact() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);
        let red=raster(Color::RED)?;
        let green=raster(Color::GREEN)?;
        let blue=raster(Color::BLUE)?;
        CACHE.with(|slot| {
            let mut slot=slot.borrow_mut();let cache=slot.as_mut().expect("active cache");
            cache.entry_limit=2_usize;cache.byte_limit=360_usize;
        });
        let original=texture(canvas,&red)?.ok_or("red texture")?;
        let mut hasher=super::DefaultHasher::new();super::Hasher::write(&mut hasher,green.without_lock().ok_or("green pixels")?);
        let collision=super::Hasher::finish(&hasher);
        CACHE.with(|slot|slot.borrow_mut().as_mut().expect("cache").entries[0_usize].fingerprint=collision);
        let different=texture(canvas,&green)?.ok_or("green texture")?;
        assert!(!Rc::ptr_eq(&original,&different),"fingerprint collision cannot replace full-byte proof");
        texture(canvas,&blue)?;
        CACHE.with(|slot| {
            let slot=slot.borrow();let cache=slot.as_ref().expect("cache");
            assert_eq!(cache.entries.len(),2_usize,"bounded entry count");
            assert_eq!(cache.bytes,360_usize,"bounded aggregate CPU/GPU raster bytes");
        });
        original.copy(canvas,Rect::new(0_i32,0_i32,9_u32,5_u32),false)?;
        CACHE.with(|slot|slot.borrow_mut().as_mut().expect("cache").byte_limit=1_usize);
        assert!(texture(canvas,&blue)?.is_none(),"oversized raster takes ordinary path even if previously cached");
        super::copy(canvas,&blue,Rect::new(0_i32,0_i32,9_u32,5_u32),false)?;
        Ok(())
    });
    assert!(result.is_ok(),"bounded exact text cache: {result:?}");
}

#[test]
fn gpu_text_cache_never_copies_another_renderers_native_resource() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _outer=Scope::begin(canvas);
        let surface=raster(Color::GREEN)?;
        let original=texture(canvas,&surface)?.ok_or("original")?;
        let window=canvas.window().subsystem().window("other memory renderer",80_u32,60_u32).hidden().build().map_err(|error|error.to_string())?;
        let mut other=window.into_canvas().software().build().map_err(|error|error.to_string())?;
        assert!(texture(&other,&surface)?.is_none(),"wrong renderer bypasses cache");
        assert!(original.copy(&mut other,Rect::new(0_i32,0_i32,9_u32,5_u32),false).is_err(),"reject mismatched owner before passing native texture to SDL");
        {
            let _other_scope=Scope::begin(&other);
            let separate=texture(&other,&surface)?.ok_or("separate")?;
            assert!(!Rc::ptr_eq(&original,&separate),"renderer ownership is not just identical raster bytes");
        }
        assert!(texture(canvas,&surface)?.is_none(),"different nested renderer must not resurrect discarded cache");
        Ok(())
    });
    assert!(result.is_ok(),"native texture ownership: {result:?}");
}

#[test]
fn gpu_text_cache_copies_match_ordinary_texture_pixels_with_clip_scale_and_filter_reset() {
    let result=with_canvas((80_u32,60_u32),|canvas| {
        let _scope=Scope::begin(canvas);
        let creator=canvas.texture_creator();
        let surface=raster(Color::RGBA(210_u8,70_u8,25_u8,120_u8))?;
        let ordinary=creator.create_texture_from_surface(&surface).map_err(|error|error.to_string())?;
        let destination=Rect::new(3_i32,4_i32,18_u32,10_u32);
        for scale in [1.0_f32,2.0_f32] {
            canvas.set_scale(scale,scale)?;
            canvas.set_clip_rect(Rect::new(4_i32,5_i32,20_u32,15_u32));
            canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();
            super::copy(canvas,&surface,destination,true)?;
            canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();
            super::copy(canvas,&surface,destination,false)?;
            let clip=canvas.clip_rect();
            canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
            let cached=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
            canvas.set_scale(scale,scale)?;canvas.set_clip_rect(clip);
            canvas.set_draw_color(Color::RGB(11_u8,22_u8,33_u8));canvas.clear();
            canvas.copy(&ordinary,None,destination)?;
            canvas.set_scale(1.0_f32,1.0_f32)?;canvas.set_clip_rect(None);
            assert_eq!(cached,canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,"cached upload preserves every pixel and resets filtering between copies");
        }
        Ok(())
    });
    assert!(result.is_ok(),"GPU text pixel invariance: {result:?}");
}
