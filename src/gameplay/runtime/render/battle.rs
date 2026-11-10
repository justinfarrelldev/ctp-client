//! Native released Battle View renderer; consumes explicit permitted frame data only.
use super::{management::draw_widget,runtime_error};
use crate::gameplay::{GameplayError,assets::layout::LayoutBook,ui_model::{MenuRect,battle::{Action,Frame,Layout,Side,View},management::ManagerWidget},runtime::{animation::{ActorPose,Facing},fonts::RenderFonts,textures::GameplayTextures}};
use alloc::collections::BTreeMap;
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};

/// Resolves art-intrinsic control sizes once; never guesses from desktop captures.
pub(in crate::gameplay::runtime) fn layout(textures:&mut GameplayTextures<'_>,book:&LayoutBook)->Result<Layout,GameplayError> {
    let root=book.resolve("BattleViewWindow")?;let mut sizes=BTreeMap::new();
    for node in &root.children {if node.integer("widthpix").is_some()&&node.integer("heightpix").is_some() {continue;}
        if let Some(name)=node.field("image00") {let texture=textures.dynamic_ui(&super::management::art_name(name))?.ok_or_else(||runtime_error(format!("missing Battle View art {name}")))?;let size=texture.query();sizes.insert(name.to_owned(),(size.width,size.height));}}
    Layout::new(book,|name|sizes.get(name).copied())
}
/* battleviewwindow.cpp::InitCommonLdl and battleview.ldl define a6-cell top
 * (three columns/two rows),2-cell vertical side strips and one bottom strip.
 * The existing native nine-cell renderer can paint them losslessly by leaving
 * unused rows/columns empty: no fabricated artwork, resampling or new geometry.
 * Retreat remains explicitly unavailable without a server live-battle action;
 * the original source callback calls CTP2Combat::Retreat, not a replay edit.
 */
/// Retains source piece placement using the shared native art/clip renderer.
fn skin(widget:&ManagerWidget)->ManagerWidget {
    let mut result=widget.clone();let node=&mut result.node;
    match node.name.as_str() {
        "TopBorder"=>{node.fields.insert("imagesperlayer".to_owned(),"9".to_owned());},
        "LeftBorder"|"RightBorder"=>{
            let edge=node.field("image00").map(str::to_owned);let corner=node.field("image01").map(str::to_owned);node.fields.remove("image00");node.fields.remove("image01");node.fields.insert("imagesperlayer".to_owned(),"9".to_owned());
            let (edge_key,corner_key,stretch)=if node.name=="LeftBorder" {("image03","image06","imagestretchy03")}else{("image05","image08","imagestretchy05")};
            if let Some(name)=edge {node.fields.insert(edge_key.to_owned(),name);}
            if let Some(name)=corner {node.fields.insert(corner_key.to_owned(),name);}node.fields.insert(stretch.to_owned(),"true".to_owned());
        },
        "BottomBorder"=>{node.fields.insert("imageblttype00".to_owned(),"tile".to_owned());},_=>{},
    }result
}
/* battleviewwindow.cpp::SetupBattle uses battleview.ldl terrain/city tables,
 * replacing them with UPBG006/UPBO006 for an explicitly supplied sea-to-land
 * split. City art is right-aligned, flags use original player slots, and unknown
 * bonus values stay explicit rather than guessing private city buildings.
 * This consumes a supplied presentation; no aggregate result opens/fills it.
 */
/// Paints source window/controls/scenery and directional actors at native UI pixels.
pub(in crate::gameplay::runtime) fn draw(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,book:&LayoutBook,view:&View,fonts:RenderFonts<'_, '_, '_>)->Result<(),GameplayError> {
    if view.closed() {return Ok(());}let extent=crate::gameplay::display::size();let window_bounds=view.layout().bounds(extent);
    canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.fill_rect(rect(window_bounds)).map_err(runtime_error)?;
    let widgets=view.widgets(book,extent);
    for widget in &widgets {if !matches!(widget.node.name.as_str(),"AttackersFlag"|"DefendersFlag"|"CityName") {draw_widget(canvas,textures,&skin(widget),fonts.control(&widget.node))?;}}
    let (_,area)=view.layout().node("BattleViewArea",extent).ok_or_else(||runtime_error("missing Battle View area".to_owned()))?;
    let frame=view.frame();let table=book.resolve("BattleViewTerrainTable")?;let image=if frame.split {"upbg006.tga"}else{table.field(&format!("string{}",frame.terrain)).ok_or_else(||runtime_error("missing battle terrain image".to_owned()))?};
    let texture=textures.dynamic_ui(&super::management::art_name(image))?.ok_or_else(||runtime_error("missing battle scenery".to_owned()))?;canvas.copy(texture,None,rect(area)).map_err(runtime_error)?;
    if frame.city.is_some() {let city_table=book.resolve("BattleViewCityTable")?;let name=if frame.split {"upbo006.tga"}else{city_table.field(&format!("string{}",frame.terrain)).ok_or_else(||runtime_error("missing battle city image".to_owned()))?};let city=textures.dynamic_ui(&super::management::art_name(name))?.ok_or_else(||runtime_error("missing battle city overlay".to_owned()))?;let size=city.query();canvas.copy(city,None,Rect::new(area.x.saturating_add(i32::try_from(area.width.saturating_sub(size.width)).unwrap_or(0_i32)),area.y,size.width,size.height)).map_err(runtime_error)?;}
    for (node,slot) in [("AttackersFlag",frame.attacker_color),("DefendersFlag",frame.defender_color)] {if let Some((_,bounds))=view.layout().node(node,extent) {let color=textures.slot_color(Some(slot),false);if let Some(flag)=textures.map_icon(23_u16,color)? {let size=flag.query();canvas.copy(flag,None,Rect::new(bounds.x,bounds.y,size.width,size.height)).map_err(runtime_error)?;}}}
    let previous=canvas.clip_rect();let clip=previous.map_or_else(||Some(rect(area)),|clip|clip.intersection(rect(area)));canvas.set_clip_rect(clip);
    let result=if clip.is_some() {actors(canvas,textures,frame,area,view.elapsed_ms())}else{Ok(())};canvas.set_clip_rect(previous);result?;
    if let Some(bevel)=textures.battle_view_bevel(book)? {canvas.copy(bevel,None,Rect::new(area.x.saturating_sub(5_i32),area.y.saturating_sub(5_i32),area.width.saturating_add(10_u32),area.height.saturating_add(10_u32))).map_err(runtime_error)?;}
    for widget in widgets.iter().filter(|widget|widget.node.name=="CityName") {draw_widget(canvas,textures,widget,fonts.control(&widget.node))?;}
    Ok(())
}
/// SDL boundary uses the same dimensions as native/accessible controls.
fn rect(bounds:MenuRect)->Rect {Rect::new(bounds.x,bounds.y,bounds.width,bounds.height)}
/* battleview.cpp::DrawDefenders/DrawAttackers use DIFFERENT painter sorts and
 * defenders first. BattleViewActor::DrawDirect adds Actor.h48/48 and draws at1x;
 * original facings1/5 map to NE/SW sprite tables with western mirroring.
 * BattleViewActor::DrawHealthBar uses action shield points/MAPICON_HERALD6,
 *4px black frame, event-local HP thirds0.3/0.7 (not map quarters), player tint;
 * unknown health is deliberately hidden under the server privacy contract.
 * BattleViewWindow::SetupBattle uses MAPICON_FLAG23 for the nameplate banners.
 */
/// Samples explicit original SPR attack/idle actions, not placeholder animations.
fn actors(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,frame:&Frame,area:MenuRect,elapsed:u64)->Result<(),GameplayError> {
    for side in [Side::Defender,Side::Attacker] {
        let mut actors:Vec<_>=frame.actors.iter().filter(|actor|actor.side==side).collect();actors.sort_by(|left,right| {let a=left.position();let b=right.position();match side {Side::Attacker=>a.1.cmp(&b.1).then(b.0.cmp(&a.0)),Side::Defender=>b.0.cmp(&a.0).then(a.1.cmp(&b.1))}});
        for actor in actors {
            let (anchor_x,anchor_y)=actor.position();let pose=ActorPose {position:(area.x.saturating_add(anchor_x),area.y.saturating_add(anchor_y)),facing:Facing::from_delta(if side==Side::Attacker {(1_i32,-1_i32)}else{(-1_i32,1_i32)}),moving:false,elapsed:actor.elapsed_ms.saturating_add(elapsed),idle_delay:0_u16};
            let sampled=match actor.action {Action::Idle=>textures.battle_unit_texture(actor.sprite,pose,2_usize)?,Action::Attack=>textures.battle_unit_texture(actor.sprite,pose,1_usize)?,Action::Death=>textures.battle_death_texture(actor.sprite,pose)?};
            if actor.action==Action::Death&&sampled.is_none() {continue;}
            let mut shield=(70_i32,10_i32);
            if let Some(draw)=sampled {shield=draw.frame.shield;let size=draw.frame.sprite.texture.query();let hot=pose.facing.hotpoint(draw.frame.sprite.hotpoint,u16::try_from(size.width).unwrap_or(u16::MAX));let dest=Rect::new(pose.position.0.saturating_add(48_i32).saturating_sub(hot.0).saturating_add(draw.delta.0),pose.position.1.saturating_add(48_i32).saturating_sub(hot.1).saturating_add(draw.delta.1),size.width,size.height);canvas.copy_ex(&draw.frame.sprite.texture,None,dest,0.0_f64,None,draw.flipped,false).map_err(runtime_error)?;}
            let color=textures.slot_color(Some(if side==Side::Attacker {frame.attacker_color}else{frame.defender_color}),false);
            if let Some(icon)=textures.map_icon(6_u16,color)? {let size=icon.query();let x=pose.position.0.saturating_add(shield.0);let y=pose.position.1.saturating_add(shield.1);canvas.copy(icon,None,Rect::new(x,y,size.width,size.height)).map_err(runtime_error)?;
                if let Some(hp)=actor.health {canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.fill_rect(Rect::new(x,y.saturating_sub(4_i32),size.width,4_u32)).map_err(runtime_error)?;let width=size.width.saturating_sub(2_u32).saturating_mul(u32::from(hp)).div_euclid(1000_u32);if width>0_u32 {canvas.set_draw_color(if hp<300_u16 {Color::RGB(255_u8,0_u8,0_u8)}else if hp<700_u16 {Color::RGB(255_u8,255_u8,0_u8)}else{Color::RGB(0_u8,255_u8,0_u8)});canvas.fill_rect(Rect::new(x.saturating_add(1_i32),y.saturating_sub(3_i32),width,2_u32)).map_err(runtime_error)?;}}
            }
        }
    }Ok(())
}
