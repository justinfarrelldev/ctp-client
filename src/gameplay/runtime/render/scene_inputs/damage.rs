//! Same actual city/resource/selection anchors, without guessed tile sprite bounds.
use super::{Map,City};
use crate::gameplay::{GameplayError,runtime::{Camera,fonts::Font,textures::GameplayTextures},model::MapPoint};
use sdl2::rect::Rect;
    /* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::
     * Draw (the city-unit path, DrawCityWalls) and goodactor.cpp::GoodActor::Draw,
     * plus gfx/tilesys/tiledraw.cpp::TiledMap::DrawCityNames establish body
     * hotspots, original source font strips and paint order. Current own second
     * production strip is the approved client extension documented in cities.rs.
     * TileHighlight.cpp::DrawCityRadius and UnitActor::DrawSelectionBrackets
     * supply existing line/icon bounds. Keep exact current full art geometry;
     * unknown caption width conservatively repairs the FULL horizontal row,
     * not a guessed char count or source-size/scale adjustment.
     */
    /// Old and new drawable rows/bodies; ordered comparison also catches overlap reordering.
    pub(super) fn damage(new:&Map,old:&Map,textures:&mut GameplayTextures<'_>,camera:&Camera,font:Option<&Font<'_, '_>>)->Result<Vec<Rect>,GameplayError> {
        let mut regions=Vec::new();
        for city in different(&old.cities,&new.cities) {city.bounds(textures,camera,font,&mut regions)?;}
        for good in different(&old.goods.cells,&new.goods.cells) {
            if let Some(recipe)=textures.good_recipe(&good.id,good.explored)? {let size=recipe.dimensions();for instance in camera.copies(){regions.push(super::super::actors::unit_target_rect(size.0,size.1,recipe.hotpoint(),instance.tile_to_screen(good.point),zoom(camera)));}}
        }
        if new.selected_city!=old.selected_city {for point in old.selected_city.into_iter().chain(new.selected_city) {for instance in camera.copies(){regions.push(super::super::actors::bounds::selection(textures,&instance,instance.tile_to_screen(point)));}}}
        if new.settlement!=old.settlement {for point in old.settlement.iter().chain(&new.settlement) {diamonds(camera,*point,&mut regions);}}
        Ok(regions)
    }
impl City {
    /// Actual original body plus complete two-caption vertical extent and native font height.
    fn bounds(&self,textures:&mut GameplayTextures<'_>,camera:&Camera,font:Option<&Font<'_, '_>>,regions:&mut Vec<Rect>)->Result<(),GameplayError> {
        if let Some(sprite)=textures.city_texture(self.population,self.water,self.explored,self.age.as_deref())? {let size=sprite.texture.query();for instance in camera.copies(){regions.push(super::super::actors::unit_target_rect(size.width,size.height,sprite.hotpoint,instance.tile_to_screen(self.point),zoom(camera)));}}
        if self.caption.is_some() {
            let height=u32::try_from(font.map_or(12_i32,|font|font.height())).unwrap_or(12_u32).max(10_u32).saturating_mul(u32::try_from(zoom(camera)).unwrap_or(1_u32));let extent=crate::gameplay::display::map_size();
            for instance in camera.copies(){let y=instance.tile_to_screen(self.point).1.saturating_sub(12_i32.saturating_mul(zoom(camera)));regions.push(Rect::new(0_i32,y,extent.0,height.saturating_mul(2_u32).saturating_add(1_u32)));}
        }Ok(())
    }
}
/// Exact positional differences plus removed/added rows; bounded linear traversal.
fn different<'rows,T:PartialEq>(old:&'rows [T],new:&'rows [T])->Vec<&'rows T> {
    old.iter().zip(new).filter(|&(old,new)|old!=new).flat_map(<[&T;2_usize]>::from).chain(old.iter().skip(new.len())).chain(new.iter().skip(old.len())).collect()
}
/// Existing integer map-art zoom, not overlay density or a new scaling policy.
fn zoom(camera:&Camera)->i32 {i32::try_from(camera.tile_width().div_euclid(94_u32)).unwrap_or(1_i32).max(1_i32)}
/// Source diamond contains its original hat/line extents plus inclusive endpoints.
pub(in crate::gameplay::runtime) fn diamonds(camera:&Camera,point:MapPoint,regions:&mut Vec<Rect>) {
    for instance in camera.copies(){let (x,y)=instance.tile_to_screen(point);regions.push(Rect::new(x.saturating_sub(2_i32),y.saturating_sub(2_i32),instance.tile_width().saturating_add(4_u32),instance.tile_height().saturating_add(4_u32)));}
}
