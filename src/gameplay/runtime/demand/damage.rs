//! Exact desired-value proofs and conservative old/new source component repair.
use super::{Inspection,Key};
use crate::{display::demand::Demand,gameplay::{GameplayError,display,runtime::{fonts::RenderFonts,textures::{GameplayTextures,retained::scene::{Damage,Request}}}}};
use alloc::{sync::Arc,collections::BTreeSet};
use sdl2::rect::Rect;
    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
     * RepaintTiles/UpdateMixFromMap and gfx/spritesys/UnitActor.cpp::
     * Draw/DrawHerald/DrawHealthBar/DrawSelectionBrackets restore dirty screen
     * extents before replaying overlapping actors. CivMouse in installed
     * english/uidata/layouts/civ3.ldl and aui_common/aui_mouse.cpp::SetCursor
     * define cursor art/hotspots. Use those SAME complete current envelopes,
     * wrapped copies and native source cursor pixels, never tile-sized actor
     * guesses or window-backbuffer retention. Proof leases are shared ONLY
     * after exact typed drawable equality; they authorize no gameplay action.
     */
    /// Reuse the actual inspected sample; no second source animation or world scan.
    pub(super) fn request(inspection:&Inspection,previous:&Demand<Key>,textures:&mut GameplayTextures<'_>,fonts:RenderFonts<'_, '_, '_>)->Result<Request,GameplayError> {
        let current=&inspection.key;let old=previous.last();
        let damage=if let Some(old)=old {damage(inspection,old,textures,fonts)?}else{Damage::Full};
        Ok(Request {before:old.map(|old|Arc::clone(&old.lease)),after:Arc::clone(&current.lease),damage})
    }
    /// Unknown consumers/transforms remain complete; known source changes keep old AND new pixels.
    fn damage(inspection:&Inspection,old:&Key,textures:&mut GameplayTextures<'_>,fonts:RenderFonts<'_, '_, '_>)->Result<Damage,GameplayError> {
        let new=&inspection.key;
        if old.camera!=new.camera||old.state.is_some()||new.state.is_some() {return Ok(Damage::Direct);}
        if old==new {return Ok(Damage::Empty);}
        if old.output!=new.output||old.map_extent!=new.map_extent||old.style!=new.style||old.ui!=new.ui||old.radar!=new.radar||old.battle!=new.battle {return Ok(Damage::Full);}
        if old.objects.is_some()!=new.objects.is_some() {return Ok(Damage::Full);}
        let mut region=match new.ground.since(&old.ground) {Damage::Direct=>return Ok(Damage::Direct),Damage::Full=>return Ok(Damage::Full),Damage::Empty=>None,Damage::Rect(rect)=>Some(rect)};
        let mut add=|rect:Rect|{region=Some(region.map_or(rect,|area|area.union(rect)));};
        if let Some((old,new))=old.objects.as_ref().zip(new.objects.as_ref()).filter(|&(old,new)|old!=new) {for rect in new.damage(old,textures,&inspection.key.camera,fonts.map())? {add(rect);}}
        let changed:BTreeSet<_>=old.actors.iter().zip(&new.actors).filter(|&(old,new)|old!=new).flat_map(|(old,new)|[old.canonical,new.canonical]).chain(old.actors.iter().skip(new.actors.len()).map(|actor|actor.canonical)).chain(new.actors.iter().skip(old.actors.len()).map(|actor|actor.canonical)).collect();
        for actor in old.actors.iter().chain(&new.actors).filter(|actor|changed.contains(&actor.canonical)) {for rect in &actor.bounds {add(*rect);}}
        if old.paths!=new.paths {for rect in old.paths.bounds(&old.camera,fonts.map()).into_iter().chain(new.paths.bounds(&new.camera,fonts.map())) {add(rect);}}
        if old.input.hovered!=new.input.hovered {
            for key in [old,new] {if let Some(point)=key.input.hovered {for instance in key.camera.copies(){let (x,y)=instance.tile_to_screen(point);add(Rect::new(x.saturating_sub(2_i32),y.saturating_sub(2_i32),instance.tile_width().saturating_add(4_u32),instance.tile_height().saturating_add(4_u32)));}}}
        }
        let cursor_changed=old.input.pointer!=new.input.pointer||old.input.cursor!=new.input.cursor;
        let _scope=display::UiScope::new(crate::config::ctp2_options::ui_scale::UiScale::from_percent(new.style.0).unwrap_or_default());
        /* CivMouse/aui_Mouse source provenance above defines complete pointer
         * art. Even an UNMOVED scaled cursor must join intersecting map damage:
         * clipping through its fractional source quad changed edge pixels on
         * the native-source software oracle. Repair its complete unchanged
         * extent, not a resampled/cropped approximation or a scaling adjustment.
         */
        for key in [old,new] {if let Some(rect)=cursor_rect(key,textures)? {if cursor_changed||region.is_some_and(|area|area.has_intersection(rect)) {region=Some(region.map_or(rect,|area|area.union(rect)));}}}
        let screen=Rect::new(0_i32,0_i32,new.output.0,new.output.1);
        Ok(region.and_then(|region|region.intersection(screen)).map_or(Damage::Empty,Damage::Rect))
    }
/// Exact same art query/hotspot/rounding as `render::draw_cursor`; only during actual paint.
fn cursor_rect(key:&Key,textures:&mut GameplayTextures<'_>)->Result<Option<Rect>,GameplayError> {
    let Some((x,y))=key.input.pointer else{return Ok(None);};let (_,hotspot)=key.input.cursor.art();let hotspot=display::pixel_point(hotspot.0,hotspot.1);
    let Some(texture)=textures.cursor_texture(key.input.cursor)? else{return Ok(None);};let size=texture.query();let extent=display::pixel_point(i32::try_from(size.width).unwrap_or(i32::MAX),i32::try_from(size.height).unwrap_or(i32::MAX));
    Ok(Some(Rect::new(x.saturating_sub(hotspot.0),y.saturating_sub(hotspot.1),u32::try_from(extent.0.max(1_i32)).unwrap_or(1_u32),u32::try_from(extent.1.max(1_i32)).unwrap_or(1_u32))))
}
