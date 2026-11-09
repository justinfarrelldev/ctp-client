//! Conservative complete source-actor extents, without native frame realization.
use super::{hits,stacks::Presented};
use crate::gameplay::{model::GameState,runtime::{Camera,MovementInputState,animation::ActorPose,textures::{GameplayTextures,units::probe::Visual}}};
use sdl2::{rect::Rect,render::Canvas,video::Window};

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::{Draw,
 * DrawHerald,DrawHealthBar,DrawFortified,DrawSelectionBrackets} and
 * gfx/tilesys/tileset.h::MAPICON_* define the existing component anchors.
 * Native source SPR dimensions/hotpoint/reflection/delta INCLUDE their shadows;
 * map icons come from TileSet::LoadMapIcons, not a guessed tile-sized LDL box.
 * Preserve all current renderer geometry, including its documented client flag
 * overlay, fallback body/brackets and original HP inset. This is only a
 * whole-component exclusion proof; do not clip sprites to canonical cells,
 * remove a visible overhang, change scaling or infer hidden members/health.
 */
/// Normal native whole-map coordinates admit exact early viewport exclusion.
pub(in crate::gameplay::runtime::render) fn viewport(canvas:&Canvas<Window>)->Option<Rect> {
    let size=crate::gameplay::display::map_size();let scale=canvas.scale();
    let full=Rect::new(0_i32,0_i32,size.0,size.1);
    (canvas.logical_size()==(0_u32,0_u32)&&scale.0.to_bits()==1.0_f32.to_bits()&&scale.1.to_bits()==1.0_f32.to_bits()&&canvas.viewport()==full).then_some(full)
}
/// Body, source shadow, fortification, herald/HP/flag and selection all contribute.
pub(super) fn actor(textures:&GameplayTextures<'_>,state:&GameState,camera:&Camera,input:&MovementInputState,actor:&Presented<'_>)->Rect {
    let zoom=i32::try_from(camera.tile_width()).map_or(1_i32,|width|width.div_euclid(94_i32));
    let mut bounds=actor.visual.map_or_else(||hits::fallback_bounds(actor.pose),|visual|hits::sprite_bounds(visual.size.0,visual.size.1,visual.hotpoint,visual.delta,actor.pose,camera));
    if actor.fortified {bounds=bounds.union(Rect::new(actor.pose.position.0,actor.pose.position.1,camera.tile_width(),camera.tile_height()));}
    let shield=actor.visual.map_or((70_i32,10_i32),|visual|visual.shield);
    let x=actor.pose.position.0.saturating_add(shield.0.saturating_mul(zoom));
    let y=actor.pose.position.1.saturating_add(shield.1.saturating_mul(zoom));
    if let Some(size)=icon_size(textures,super::herald_index(actor.count),zoom) {
        bounds=bounds.union(Rect::new(x,y,size.0,size.1));
        if actor.health.is_some() {bounds=bounds.union(Rect::new(x,y.saturating_sub(4_i32.saturating_mul(zoom)),size.0,4_u32.saturating_mul(u32::try_from(zoom).unwrap_or(1_u32))));}
    }
    if let Some(size)=icon_size(textures,23_u16,zoom) {
        let top=y.saturating_sub(i32::try_from(size.1).unwrap_or(i32::MAX)).saturating_sub(5_i32.saturating_mul(zoom));
        bounds=bounds.union(Rect::new(x,top,size.0,size.1));
    }
    if state.selected_unit==Some(actor.unit.id)||input.active_unit()==Some(actor.unit.id) {
        bounds=bounds.union(selection(textures,camera,actor.pose.position));
    }
    bounds
}
/* The source components cited above also bound a potential presented cohort.
 * A member outside the screen may contribute to another representative's count/
 * HP. Union EVERY possible original herald size, including its4px health strip,
 * before excluding its source-clock appearance. This is a metadata envelope,
 * never a fabricated painted stack/count or canonical membership assumption.
 */
/// Complete possible source component envelope before actual cohort preparation.
pub(in crate::gameplay::runtime::render) fn possible(textures:&GameplayTextures<'_>,camera:&Camera,pose:ActorPose,visual:Option<Visual>,fortified:bool,selected:bool)->Rect {
    let zoom=i32::try_from(camera.tile_width()).map_or(1_i32,|width|width.div_euclid(94_i32));
    let mut bounds=visual.map_or_else(||hits::fallback_bounds(pose),|visual|hits::sprite_bounds(visual.size.0,visual.size.1,visual.hotpoint,visual.delta,pose,camera));
    if fortified {bounds=bounds.union(Rect::new(pose.position.0,pose.position.1,camera.tile_width(),camera.tile_height()));}
    let shield=visual.map_or((70_i32,10_i32),|visual|visual.shield);let x=pose.position.0.saturating_add(shield.0.saturating_mul(zoom));let y=pose.position.1.saturating_add(shield.1.saturating_mul(zoom));
    for index in core::iter::once(6_u16).chain(12_u16..=19_u16) {
        if let Some(size)=icon_size(textures,index,zoom) {bounds=bounds.union(Rect::new(x,y.saturating_sub(4_i32.saturating_mul(zoom)),size.0,size.1.saturating_add(4_u32.saturating_mul(u32::try_from(zoom).unwrap_or(1_u32)))));}
    }
    if let Some(size)=icon_size(textures,23_u16,zoom) {bounds=bounds.union(Rect::new(x,y.saturating_sub(i32::try_from(size.1).unwrap_or(i32::MAX)).saturating_sub(5_i32.saturating_mul(zoom)),size.0,size.1));}
    if selected {bounds=bounds.union(selection(textures,camera,pose.position));}bounds
}

/// Offscreen copies still have the old painter's terminal primitive-color semantics.
pub(super) fn terminal(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,state:&GameState,input:&MovementInputState,actor:&Presented<'_>) {
    if actor.visual.is_none() {canvas.set_draw_color(textures.player_color(state,&actor.unit.owner,false));}
    if let Some(size)=textures.map_icon_size(super::herald_index(actor.count)) {
        if let Some(sample)=actor.health {
            let (filled,color)=sample.pixels(size.0);canvas.set_draw_color(if filled>0_u32 {color}else{sdl2::pixels::Color::BLACK});
        }
    }
    if (state.selected_unit==Some(actor.unit.id)||input.active_unit()==Some(actor.unit.id)) && [8_u16,9_u16,10_u16,11_u16].into_iter().any(|index|textures.map_icon_size(index).is_none()) {
        canvas.set_draw_color(crate::gameplay::runtime::render::movement::selection_feedback_color(actor.unit.movement_points>0_i16));
    }
}

/// Same source mask metadata as painting, scaled by world zoom only.
fn icon_size(textures:&GameplayTextures<'_>,index:u16,zoom:i32)->Option<(u32,u32)> {
    let factor=u32::try_from(zoom).ok()?;let size=textures.map_icon_size(index)?;
    Some((size.0.saturating_mul(factor),size.1.saturating_mul(factor)))
}

/// Existing source/fallback brackets retain their complete outward icon/stroke edges.
pub(in crate::gameplay::runtime::render) fn selection(textures:&GameplayTextures<'_>,camera:&Camera,position:(i32,i32))->Rect {
    let center=(position.0.saturating_add(i32::try_from(camera.tile_width()).unwrap_or(i32::MAX).div_euclid(2_i32)),position.1.saturating_add(i32::try_from(camera.tile_height()).unwrap_or(i32::MAX).div_euclid(2_i32)));
    // Match inclusive fallback endpoints and its actual existing stroke offsets.
    let stroke=crate::gameplay::runtime::render::movement::movement_feedback_stroke_offsets().iter().map(|offset|offset.saturating_abs()).max().unwrap_or(0_i32);
    let zoom=i32::try_from(camera.tile_width().div_euclid(94_u32)).unwrap_or(1_i32);
    let base=25_i32.saturating_mul(zoom);
    let radius=base.saturating_add(stroke.saturating_mul(zoom));let extent=u32::try_from(radius.saturating_mul(2_i32).saturating_add(zoom)).unwrap_or(u32::MAX);
    let mut bounds=Rect::new(center.0.saturating_sub(radius),center.1.saturating_sub(radius),extent,extent);
    for (index,right,bottom) in [(8_u16,false,false),(9_u16,true,false),(10_u16,true,true),(11_u16,false,true)] {
        if let Some(size)=icon_size(textures,index,zoom) {
            let x=if right {center.0.saturating_add(base).saturating_sub(i32::try_from(size.0).unwrap_or(i32::MAX))}else{center.0.saturating_sub(base)};
            let y=if bottom {center.1.saturating_add(base).saturating_sub(i32::try_from(size.1).unwrap_or(i32::MAX))}else{center.1.saturating_sub(base)};
            bounds=bounds.union(Rect::new(x,y,size.0,size.1));
        }
    }
    bounds
}
