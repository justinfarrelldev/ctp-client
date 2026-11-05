//! Cached source Battle View viewport ring, derived only from installed backdrop art.
use super::{GameplayTextures,art,texture_from_rgba};
use crate::gameplay::{GameplayError,asset_error,assets::{layout::{LayoutBook,LayoutNode},rim::RgbaImage},ui_model::MenuRect};
use sdl2::render::Texture;

/* Released ui/interface/battleviewwindow.cpp::DrawThis inflates BattleViewArea
 * by5 then calls primitives_BevelRect16(...,5,1,16,16). All five shaded pixels
 * lie OUTSIDE the terrain surface: they shade the original Top/Left/Right/Bottom
 * border art from battleview.ldl, not an invented gray frame or the battlefield.
 * Compose only that ring from original native tiled strips; reuse existing
 * packed565 half-white/half-black bevel math. Cache once per immutable source
 * layout/texture owner: no GPU readback, per-frame upload or art-file copy.
 */
impl<'texture> GameplayTextures<'texture> {
    /// Native recessed ring; None only for deliberately inert texture owners.
    pub(in crate::gameplay::runtime) fn battle_view_bevel(&mut self,book:&LayoutBook)->Result<Option<&Texture<'texture>>,GameplayError> {
        let Some(creator)=self.creator else{return Ok(None);};let key="battle-view-viewport-bevel";
        if !self.dynamic_ui.contains_key(key) {let root=book.resolve("BattleViewWindow")?;let image=build(&root,|name|self.pictures.load(&name.to_ascii_lowercase().replace(".tga",".rim")))?;self.dynamic_ui.insert(key.to_owned(),texture_from_rgba(creator,&image)?);}
        Ok(self.dynamic_ui.get(key))
    }
}
/// One source-native tiled strip; rectangles are window-local, never world space.
struct Layer<'image> {
    /// Actual immutable original decoded picture.
    image:&'image RgbaImage,
    /// Resolved piece rectangle, matching native nine-cell piece placement.
    bounds:MenuRect,
}
/// Resolves exactly the original border cells needed by the outside-only ring.
fn build(root:&LayoutNode,mut load:impl FnMut(&str)->Result<RgbaImage,GameplayError>)->Result<RgbaImage,GameplayError> {
    let top=node(root,"TopBorder")?;let left=node(root,"LeftBorder")?;let right=node(root,"RightBorder")?;let bottom=node(root,"BottomBorder")?;
    let top_left=picture(top,"image00",&mut load)?;let top_right=picture(top,"image02",&mut load)?;let side_left=picture(top,"image03",&mut load)?;let parchment=picture(top,"image04",&mut load)?;let side_right=picture(top,"image05",&mut load)?;let corner_left=picture(left,"image01",&mut load)?;let corner_right=picture(right,"image01",&mut load)?;let bottom_image=picture(bottom,"image00",&mut load)?;
    let top_bounds=bounds(top)?;let left_bounds=bounds(left)?;let right_bounds=bounds(right)?;let bottom_bounds=bounds(bottom)?;
    let columns=(top_left.width.max(side_left.width),top_right.width.max(side_right.width));let header=top_left.height.max(top_right.height);let header_y=top_bounds.y.saturating_add(signed(header));let header_height=top_bounds.height.saturating_sub(header);
    let left_height=left_bounds.height.saturating_sub(corner_left.height);let right_height=right_bounds.height.saturating_sub(corner_right.height);
    let layers=[
        Layer {image:&side_left,bounds:MenuRect {x:top_bounds.x,y:header_y,width:columns.0,height:header_height}},
        Layer {image:&parchment,bounds:MenuRect {x:top_bounds.x.saturating_add(signed(columns.0)),y:header_y,width:top_bounds.width.saturating_sub(columns.0).saturating_sub(columns.1),height:header_height}},
        Layer {image:&side_right,bounds:MenuRect {x:top_bounds.x.saturating_add(signed(top_bounds.width.saturating_sub(columns.1))),y:header_y,width:columns.1,height:header_height}},
        Layer {image:&side_left,bounds:MenuRect {height:left_height,..left_bounds}},
        Layer {image:&corner_left,bounds:MenuRect {y:left_bounds.y.saturating_add(signed(left_height)),height:corner_left.height,..left_bounds}},
        Layer {image:&side_right,bounds:MenuRect {height:right_height,..right_bounds}},
        Layer {image:&corner_right,bounds:MenuRect {y:right_bounds.y.saturating_add(signed(right_height)),height:corner_right.height,..right_bounds}},
        Layer {image:&bottom_image,bounds:bottom_bounds},
    ];compose(bounds(node(root,"BattleViewArea")?)?,&layers)
}
/// Exact cached rim dimensions and transparent interior, including source corners.
fn compose(area:MenuRect,layers:&[Layer<'_>])->Result<RgbaImage,GameplayError> {
    let width=area.width.checked_add(10_u32).ok_or_else(||asset_error("battle bevel width overflow".to_owned()))?;let height=area.height.checked_add(10_u32).ok_or_else(||asset_error("battle bevel height overflow".to_owned()))?;
    let pitch=usize::try_from(width).ok().and_then(|width|width.checked_mul(4_usize)).ok_or_else(||asset_error("battle bevel pitch overflow".to_owned()))?;let length=usize::try_from(height).ok().and_then(|height|height.checked_mul(pitch)).ok_or_else(||asset_error("battle bevel length overflow".to_owned()))?;
    if length>16_usize.saturating_mul(1024_usize).saturating_mul(1024_usize) {return Err(asset_error("battle bevel exceeds bounded source window".to_owned()));}
    let mut image=RgbaImage {width,height,pitch,data:vec![0_u8;length]};
    for y in 0_u32..height {for x in 0_u32..width {if x>=5_u32&&x<width.saturating_sub(5_u32)&&y>=5_u32&&y<height.saturating_sub(5_u32) {continue;}let point=(area.x.saturating_sub(5_i32).saturating_add(signed(x)),area.y.saturating_sub(5_i32).saturating_add(signed(y)));let layer=layers.iter().rev().find(|layer|layer.bounds.contains(point.0,point.1)).ok_or_else(||asset_error("battle bevel outside source border layers".to_owned()))?;let pixel=sample(layer,point)?;let offset=usize::try_from(y).unwrap_or(0_usize).saturating_mul(pitch).saturating_add(usize::try_from(x).unwrap_or(0_usize).saturating_mul(4_usize));let target=&mut image.data[offset..offset.saturating_add(4_usize)];for channel in 0_usize..3_usize {target[channel]=u8::try_from(u16::from(pixel[channel]).saturating_mul(u16::from(pixel[3_usize])).div_euclid(255_u16)).unwrap_or(0_u8);}target[3_usize]=255_u8;}}
    art::apply_original_bevel(&mut image,5_u32,true);Ok(image)
}
/// Tiles the original strip without resampling it or borrowing another frame.
fn sample<'image>(layer:&Layer<'image>,point:(i32,i32))->Result<&'image [u8],GameplayError> {
    let source=layer.image;let x=u32::try_from(point.0.saturating_sub(layer.bounds.x)).ok().and_then(|x|x.checked_rem(source.width)).ok_or_else(||asset_error("empty battle border width".to_owned()))?;let y=u32::try_from(point.1.saturating_sub(layer.bounds.y)).ok().and_then(|y|y.checked_rem(source.height)).ok_or_else(||asset_error("empty battle border height".to_owned()))?;let offset=usize::try_from(y).unwrap_or(0_usize).saturating_mul(source.pitch).saturating_add(usize::try_from(x).unwrap_or(0_usize).saturating_mul(4_usize));source.data.get(offset..offset.saturating_add(4_usize)).ok_or_else(||asset_error("truncated battle border image".to_owned()))
}
/// Converts only bounded decoded source dimensions at the SDL coordinate boundary.
fn signed(value:u32)->i32 {i32::try_from(value).unwrap_or(i32::MAX)}
/// Required original window child, with a typed error instead of a fallback frame.
fn node<'root>(root:&'root LayoutNode,name:&str)->Result<&'root LayoutNode,GameplayError> {root.child(name).ok_or_else(||asset_error(format!("missing battle border node {name}")))}
/// Reads explicit original dimensions, rejecting unavailable/negative rectangles.
fn bounds(node:&LayoutNode)->Result<MenuRect,GameplayError> {let dimension=|key:&str|node.integer(key).and_then(|value|u32::try_from(value).ok()).ok_or_else(||asset_error(format!("invalid battle border dimension {}.{key}",node.name)));Ok(MenuRect {x:node.integer("xpix").unwrap_or(0_i32),y:node.integer("ypix").unwrap_or(0_i32),width:dimension("widthpix")?,height:dimension("heightpix")?})}
/// Loads only the source field's exact picture; never invents a nearby asset.
fn picture(node:&LayoutNode,key:&str,load:&mut impl FnMut(&str)->Result<RgbaImage,GameplayError>)->Result<RgbaImage,GameplayError> {let name=node.field(key).ok_or_else(||asset_error(format!("missing battle border picture {}.{key}",node.name)))?;load(name)}

#[cfg(test)]
mod tests {
    use super::{compose,Layer};
    use crate::gameplay::{assets::rim::RgbaImage,ui_model::MenuRect};
    #[test]
    fn battle_view_bevel_preserves_transparent_interior_and_shades_only_native_five_pixel_ring() {
        let source=RgbaImage {width:1_u32,height:1_u32,pitch:4_usize,data:vec![132_u8,130_u8,132_u8,255_u8]};let layer=Layer {image:&source,bounds:MenuRect {x:5_i32,y:5_i32,width:14_u32,height:14_u32}};let area=MenuRect {x:10_i32,y:10_i32,width:4_u32,height:4_u32};let image=compose(area,&[layer]).expect("bounded synthetic source");assert_eq!((image.width,image.height),(14_u32,14_u32),"five source pixels on each edge");assert_eq!(&image.data[..4_usize],&[66_u8,65_u8,66_u8,255_u8],"source packed565 recessed top-left");let bottom=13_usize.saturating_mul(image.pitch).saturating_add(28_usize);assert_eq!(&image.data[bottom..bottom.saturating_add(4_usize)],&[189_u8,190_u8,189_u8,255_u8],"source packed565 bottom highlight");for y in 5_usize..9_usize {for x in 5_usize..9_usize {let index=y.saturating_mul(image.pitch).saturating_add(x.saturating_mul(4_usize));assert_eq!(&image.data[index..index.saturating_add(4_usize)],&[0_u8;4_usize],"never cover terrain or actors");}}
        assert!(compose(area,&[]).is_err(),"never guess missing backing art");let empty=RgbaImage {width:0_u32,height:0_u32,pitch:0_usize,data:Vec::new()};let missing=Layer {image:&empty,bounds:MenuRect {x:5_i32,y:5_i32,width:14_u32,height:14_u32}};assert!(compose(area,&[missing]).is_err(),"zero dimensions cannot divide by zero");let huge=MenuRect {width:u32::MAX,..area};assert!(compose(huge,&[]).is_err(),"untrusted source extent cannot overflow/allocate");
    }
}
