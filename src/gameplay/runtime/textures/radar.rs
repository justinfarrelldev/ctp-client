//! Renderer-owned original radar field; selected marker and viewport remain live.
use crate::gameplay::{GameplayError,model::{FogState,GameState,MapPoint},runtime::radar::{Projection,content::Contents,sampling::{Cell,Kernel}},runtime_error,assets::{player_colors::{PlayerPalette,radar::RadarPalette},tile::PixelFormat}};
use alloc::{collections::BTreeMap,sync::Arc};
use sdl2::{pixels::PixelFormatEnum,render::{Texture,TextureCreator},surface::Surface,video::WindowContext};

/// Safe native reuse/publication and partial-upload invalidation.
mod upload;
/// Same exact sampled chart pixels in root frame demand, without GPU work.
pub(in crate::gameplay::runtime) mod inputs;

/// One bounded source field and its exact observed cell dependencies.
#[derive(Default)]
pub(super) struct TerrainCache<'texture> {
    /// Public geometry and actual logical source chart placement.
    projection:Option<Projection>,
    /// Immutable installation metadata, bound before this renderer publishes a frame.
    palette:Option<RadarPalette>,
    /// Same original owner palette as main-map actors; never inferred nation colors.
    players:Option<PlayerPalette>,
    /// Source channel packing, independent of SDL output format/density.
    format:PixelFormat,
    /// Only actually sampled source parents, with exact packing provenance.
    samples:Vec<(MapPoint,Cell)>,
    /// Opaque source field owned by the same SDL creator as gameplay art.
    texture:Option<Texture<'texture>>,
    /// Successfully validated immutable values and actual contact/owner content.
    source:Option<Source>,
}
/// Non-owning witnesses plus only sanitized drawable content, never a full snapshot.
struct Source {
    /// Plain model cells cannot mutate without breaking the weak witness.
    tiles:crate::gameplay::shared_vec::Stamp<crate::gameplay::model::MapTile>,
    /// Canonical row stride/bounds, independent of public source domain.
    dimensions:(u16,u16),
    /// Actual terrain mode affects the cell-color function.
    terrain:bool,
    /// Filter geometry and authorized contacts/owners from the same state.
    content:Arc<Contents>,
}
impl Source {
    /// Adopt current immutable ownership only after exact successful validation/publication.
    fn capture(state:&GameState,content:Arc<Contents>)->Self {Self {tiles:state.tiles.stamp(),dimensions:(state.width,state.height),terrain:state.filters.radar_options.terrain,content}}
    /// Same raw cells alone do not prove unchanged contact colors or filtered geometry.
    fn matches(&self,state:&GameState,content:&Contents)->bool {self.tiles.matches(&state.tiles)&&self.dimensions==(state.width,state.height)&&self.terrain==state.filters.radar_options.terrain&&self.content.as_ref()==content}
}
#[cfg(test)]
std::thread_local! {
    /// Inert per-test exact cell reads, not timing or server-revision guesses.
    static COLORS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Return/reset actual test cell reads without touching files or global services.
#[cfg(test)]
fn color_lookups(reset:bool)->usize {COLORS.with(|count|if reset {count.replace(0_usize)}else{count.get()})}

/// Actual source cell color; missing/hidden cells reveal no terrain/contact metadata.
fn color(state:&GameState,point:MapPoint,palette:Option<&RadarPalette>,format:PixelFormat,content:&Contents)->Cell {
    #[cfg(test)]
    COLORS.with(|count|count.set(count.get().saturating_add(1_usize)));
    let Some(tile)=state.tile(point).filter(|tile|tile.fog!=FogState::Hidden) else {return Cell {rgb:[0_u8;3_usize],native:true};};
    if let Some(contact)=content.contact(point) {return contact;}
    let source=palette.and_then(|palette|if state.filters.radar_options.terrain {tile.art_base_type.and_then(|art|palette.terrain(art,format))}else{palette.simplified(tile.terrain.passable_by_land(),format)});
    Cell {rgb:source.unwrap_or_else(||if state.filters.radar_options.terrain {tile.terrain.fallback_color().into()}else if tile.terrain.passable_by_land() {crate::gameplay::model::TerrainKind::Grassland.fallback_color().into()}else{crate::gameplay::model::TerrainKind::Water.fallback_color().into()}),native:source.is_some()}
}
/// Sample original field and paint known-owner edges after filtering, as retail does.
fn pixel(state:&GameState,projection:Projection,x:i32,y:i32,format:PixelFormat,content:&Contents,mut sample:impl FnMut(MapPoint)->Cell)->[u8;3] {
    content.border(state,x,y).unwrap_or_else(||Kernel::new(projection,x,y,state.filters.radar_options.filter).map_or([0_u8;3_usize],|kernel|kernel.mix(format,&mut sample)))
}

impl<'texture> TerrainCache<'texture> {
    /// Bind immutable source metadata before publishing any renderer/frame ownership.
    pub(super) fn with_palette(palette:RadarPalette,players:PlayerPalette,format:PixelFormat)->Self {Self {palette:Some(palette),players:Some(players),format,..Self::default()}}
    /// Capture only actual drawable content, reusing bounded sampling/owner metadata safely.
    fn content(&self,state:&GameState,projection:Projection)->Arc<Contents> {Arc::new(Contents::capture(self.source.as_ref().map(|source|source.content.as_ref()),state,projection,self.players.as_ref(),self.palette.as_ref(),self.format))}
    /// Whether actual source raster/upload work was necessary.
    pub(super) fn prepare(&mut self,creator:&'texture TextureCreator<WindowContext>,state:&GameState,projection:Projection)->Result<bool,GameplayError> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::{RadarTileColor,
         * RenderMap,RenderTileBorder,RenderTrade,UpdateMap,DrawThis} retains
         * the source field, filtering contacts/terrain before owner/trade edges
         * and finally adding RenderViewRect. Installed controlpanel.ldl::
         * RadarWindow.RadarMap and TopBorder.Button1..6 define174px plot and
         * independent layers. Original database-order palette is immutable
         * renderer metadata, never a server economy/movement rule. Selected
         * yellow5px marker is the existing client addition, not retail content.
         * Keep nearest SDL density upload (global scaling deferred); filtering
         * happens only in the bounded literal source kernel. Compare exact
         * sampled parents/packing/content, not revision, TTL or raw addresses.
         * Public sampled cells and observed owner/contact colors are the ONLY
         * retained data; no full snapshot, hidden roster or private breakdown.
         */
        if self.current(state,projection) {return Ok(false);}
        let content=self.content(state,projection);let rect=projection.plot();let mut surface=Surface::new(rect.width(),rect.height(),PixelFormatEnum::RGBA32).map_err(runtime_error)?;let pitch=usize::try_from(surface.pitch()).map_err(|error|runtime_error(error.to_string()))?;let mut samples=BTreeMap::new();
        surface.with_lock_mut(|pixels| {
            for (y,row) in (rect.y()..rect.bottom()).zip(pixels.chunks_exact_mut(pitch)) {for (x,destination) in (rect.x()..rect.right()).zip(row.chunks_exact_mut(4_usize)) {
                let rgb=pixel(state,projection,x,y,self.format,&content,|point|*samples.entry(point).or_insert_with(||color(state,point,self.palette.as_ref(),self.format,&content)));
                destination.copy_from_slice(&[rgb[0_usize],rgb[1_usize],rgb[2_usize],255_u8]);
            }}
        });
        // Border-covered parents must also be retained for future source-edge changes.
        for point in content.points() {samples.entry(point).or_insert_with(||color(state,point,self.palette.as_ref(),self.format,&content));}
        upload::publish(&mut self.texture,|texture| {let info=texture.query();info.width==rect.width()&&info.height==rect.height()&&info.format==PixelFormatEnum::RGBA32},||creator.create_texture_static(PixelFormatEnum::RGBA32,rect.width(),rect.height()).map_err(|error|runtime_error(error.to_string())),|texture| {
            texture.set_blend_mode(surface.blend_mode());surface.with_lock(|pixels|texture.update(None,pixels,pitch)).map_err(|error|runtime_error(error.to_string()))?;super::super::frame::texture_sampling(texture,false)
        })?;
        self.projection=Some(projection);self.samples=samples.into_iter().collect();self.source=Some(Source::capture(state,content));Ok(true)
    }
    /// Same actual output dependencies reuse the native field, including same-revision updates.
    pub(super) fn current(&mut self,state:&GameState,projection:Projection)->bool {
        if self.texture.is_none()||self.projection!=Some(projection)||self.samples.is_empty() {return false;}
        let content=self.content(state,projection);
        let matching=self.source.as_ref().is_some_and(|source|source.matches(state,&content));
        let same_layout=self.source.as_ref().is_some_and(|source|source.content.as_ref()==content.as_ref());
        if matching||(same_layout&&self.samples.iter().all(|&(point,previous)|color(state,point,self.palette.as_ref(),self.format,&content)==previous)) {self.source=Some(Source::capture(state,content));true}else{false}
    }
    /// Native source texture, already validated for the current state by `prepare()`.
    pub(super) const fn texture(&self)->Option<&Texture<'texture>> {self.texture.as_ref()}
    /// Inspect desired chart pixels independently of successful GPU publication.
    pub(super) fn inputs(&self,previous:Option<&inputs::Inputs>,state:&GameState,camera:&crate::gameplay::runtime::Camera)->Option<inputs::Inputs> {inputs::Inputs::capture(self,previous,state,camera)}
    /// A chart-only repair requires a real source painter with matching geometry.
    pub(super) fn is_prepared(&self,projection:Projection)->bool {self.texture.is_some()&&self.projection==Some(projection)}
}

/// Independent uncached native path, with the same explicit no-assets fallback contract.
pub(in crate::gameplay::runtime) fn uncached_content(state:&GameState,projection:Projection)->Contents {Contents::capture(None,state,projection,None,None,PixelFormat::default())}
/// Direct native row helper without GPU ownership, used by reference/fallback paths.
pub(in crate::gameplay::runtime) fn uncached_pixel(state:&GameState,projection:Projection,x:i32,y:i32,content:&Contents)->[u8;3] {pixel(state,projection,x,y,PixelFormat::default(),content,|point|color(state,point,None,PixelFormat::default(),content))}

#[cfg(test)]
mod tests;
/// Installed source switch compositor/pressed-image native evidence.
#[cfg(test)]
mod chrome_tests;
