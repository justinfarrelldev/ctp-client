//! Native cache work/pixel checks using synthetic surfaces and dummy SDL only.
use super::{Scope,texture,CACHE};
use crate::gameplay::runtime::test_support::with_canvas;
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,surface::Surface};
use alloc::rc::Rc;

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
