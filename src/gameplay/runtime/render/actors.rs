//! Full-resolution CTP2 idle actors, numbered shields and original map-icon reticles.

use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use super::movement;
use crate::gameplay::model::{FogState, GameState, MapPoint, PlayerId, UnitKind};
use crate::gameplay::runtime::textures::{GameplayTextures,actor_atlas};
use crate::gameplay::runtime::{Camera, MovementInputState};
use crate::gameplay::{GameplayError, runtime_error};

#[cfg(test)]
std::thread_local! {/// Count actual actor paint entries, not metadata/picking probes.
    static PAINTS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Actual draw work only; fileless source-scene damage regressions.
#[cfg(test)]
pub(in crate::gameplay::runtime) fn paints(reset:bool)->usize {PAINTS.with(|count|{let value=count.get();if reset {count.set(0_usize);}value})}

/// Frame-local resource art work and exact offscreen bounds.
mod goods;
pub(super) use goods::FrameGoods;
/// Same SPR bounds/alpha and presented identities for pointer input.
mod hits;
/// Pure presented-group and authoritative membership regressions.
#[cfg(test)]
mod stack_tests;
/// Independent installed-mask/color/position regressions with fileless rendering.
#[cfg(test)]
mod selection_tests;
/// Prepared viewer-permitted poses keep motion and hidden members out of false stacks.
mod stacks;
/// Source metadata proves complete offscreen exclusion before native realization.
pub(super) mod bounds;
/// Actual wrapped/preparation/publication work; fileless native-regression fixtures.
#[cfg(test)]
mod preparation_tests;
/// Native metadata bounds preserve shadows, fortification and selection overhang.
#[cfg(test)]
mod bounds_tests;
/// Authoritative map-health samples and original herald-bar painting.
pub(super) mod health;
/// Native source-copy work and exact retained-versus-reference actor pixels.
#[cfg(test)]
mod herald_tests;

/// Current sampled source masks and exact group IDs, never canonical-cell guesses.
#[cfg(test)]
pub(super) fn hit_targets(
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
    input: &MovementInputState,
) -> Result<Vec<crate::gameplay::runtime::actor_hits::ActorHit>, GameplayError> {
    hits::collect(textures, state, camera, input)
}

/// Direct test entry prepares current resource cells, without any cross-frame cache.
#[cfg(test)]
pub(super) fn draw_goods(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
) -> Result<(), GameplayError> {
    FrameGoods::new(state).draw(canvas, textures, camera)
}

/// Returns the selected settler's original small city-radius preview.
/// Unknown/stale cells are excluded, so the overlay cannot reveal hidden terrain.
pub(super) fn settlement_preview_points(state: &GameState) -> Vec<MapPoint> {
    let Some(unit) = state.selected_unit().filter(|unit| {
        unit.kind == UnitKind::Settler
            && unit.owner == PlayerId::Human
            && state.city_at(unit.position).is_none()
    }) else {
        return Vec::new();
    };
    let mut points = Vec::with_capacity(9_usize);
    for dy in -1_i16..=1_i16 {
        for dx in -1_i16..=1_i16 {
            if let Some(point) = crate::gameplay::model::topology::Topology::from_state(state)
                .and_then(|topology| topology.offset(unit.position, dx, dy))
                .filter(|point| {
                    state
                        .tile(*point)
                        .is_some_and(|tile| tile.fog == FogState::Visible)
                })
            {
                points.push(point);
            }
        }
    }
    points
}

/// Reproduces the green `DrawCityRadius` preview, not a permanent world grid.
pub(super) fn draw_settlement_preview(
    canvas: &mut Canvas<Window>,
    textures:&GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
) -> Result<(), GameplayError> {
    for point in settlement_preview_points(state) {
        let (x, y) = camera.tile_to_screen(point);
        super::draw_dynamic_diamond(canvas,textures, camera, x, y, Color::RGB(0, 255, 0))?;
    }
    Ok(())
}

/// Draws only the top visible actor of each stack, never overlapping whole sprites.
#[cfg(test)]
pub(super) fn draw_units(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
    input: &MovementInputState,
) -> Result<(), GameplayError> {
    draw_units_mode(canvas,textures,state,camera,input,true)
}
/// Same complete actor painter; direct mode is the unchanged native pixel oracle.
#[cfg(test)]
fn draw_units_mode(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera,input:&MovementInputState,retained:bool)->Result<(),GameplayError> {
    draw_presented_mode(canvas,textures,state,camera,input,retained).map(|_targets|())
}
/// Independent unculled original wrapped actor route for complete source pixel oracles.
#[cfg(test)]
pub(super) fn draw_reference(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera,input:&MovementInputState)->Result<(),GameplayError> {
    draw_units_mode(canvas,textures,state,camera,input,false)
}
/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::{Process,
 * Draw,DrawHerald,DrawHealthBar,DrawSelectionBrackets} and ui/aui_ctp2/
 * SelItemClick.cpp::SelectedItem::GetClickedThing keep presentation separate
 * from canonical army selection/orders. Preserve source geometry/alpha/overlap
 * order; derive this client's alpha masks from the SAME actual source sample
 * while painting, not another world scan/texture sample after the frame.
 * The returned descriptors own only immutable masks/identity/bounds and publish
 * only after every later world/HUD/cursor pass succeeds. Server ownership,
 * revision/pinned-intent guards and native/accessible callbacks stay unchanged.
 */
/// Painting and picking consume one grouped source scene and the same texture sample.
pub(super) fn draw_presented(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera,input:&MovementInputState)->Result<Vec<crate::gameplay::runtime::actor_hits::ActorHit>,GameplayError> {
    draw_presented_mode(canvas,textures,state,camera,input,true)
}
/// Return descriptors only after every actor copy succeeded; never publish a partial scene.
fn draw_presented_mode(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,camera:&Camera,input:&MovementInputState,retained:bool)->Result<Vec<crate::gameplay::runtime::actor_hits::ActorHit>,GameplayError> {
    textures.with_actor_atlas(|textures,atlas,creator| {
    atlas.begin(canvas);
    let mut targets=Vec::new();
    let screen=retained.then(||bounds::viewport(canvas)).flatten();
    #[cfg(test)]
    let scene=if retained {stacks::prepare_scene(textures,state,camera,input)?}else{stacks::reference(textures,state,camera,input)?};
    #[cfg(not(test))]
    let scene=stacks::prepare_scene(textures,state,camera,input)?;
    for presented in scene {
        if screen.is_some_and(|screen|!bounds::actor(textures,state,camera,input,&presented).has_intersection(screen)) {bounds::terminal(canvas,textures,state,input,&presented);continue;}
        /* UnitActor source component bounds (bounds.rs) gate native painting,
         * not picking. Unchanged retained own pixels still get the SAME current
         * source sample/mask/order in this single prepared-scene traversal.
         * No second picking preparation, canonical fallback or command rebasing.
         */
        if screen.is_some()&&canvas.clip_rect().is_some_and(|clip|!bounds::actor(textures,state,camera,input,&presented).has_intersection(clip)) {
            if presented.unit.owner==PlayerId::Human {
                let sampled=presented.sprite.map(|sprite|textures.unit_texture(sprite,presented.pose,presented.duration,input.actors.enabled)).transpose()?.flatten();
                targets.push(hits::from_draw(&presented,sampled.as_ref(),camera));
            }
            bounds::terminal(canvas,textures,state,input,&presented);continue;
        }
        #[cfg(test)]
        PAINTS.with(|count|count.set(count.get().saturating_add(1_usize)));
        let unit = presented.unit;
        let sprite = presented.sprite;
        let duration = presented.duration;
        let pose = presented.pose;
        let (x, y) = pose.position;
        let zoom = i32::try_from(camera.tile_width()).map_or(1_i32, |v| v.div_euclid(94_i32));
        draw_fortification(canvas,textures,presented.fortified,pose.position,camera)?;
        let sampled = if let Some(id) = sprite {
            textures.unit_texture(id, pose, duration, input.actors.enabled)?
        } else {
            None
        };
        if unit.owner==PlayerId::Human {targets.push(hits::from_draw(&presented,sampled.as_ref(),camera));}
        let shield = if let Some(actor) = sampled {
            let size = actor.frame.sprite.texture.query();
            let target = hits::sprite_bounds(
                size.width,
                size.height,
                actor.frame.sprite.hotpoint,
                actor.delta,
                pose,
                camera,
            );
            let shared=if let (true,Some(creator))=(retained,creator) {
                atlas.copy(canvas,creator,actor_atlas::Request {key:actor_atlas::Key::Sprite(actor.key),size:(size.width,size.height),destination:target,flipped:actor.flipped,alpha:actor.alpha},||Ok(alloc::borrow::Cow::Borrowed(actor.rgba)))?
            }else{false};
            if !shared {canvas.copy_ex(&actor.frame.sprite.texture,None,target,0.0_f64,None,actor.flipped,false).map_err(runtime_error)?;}
            actor.frame.shield
        } else {
            canvas.set_draw_color(textures.player_color(state,&unit.owner,false));
            canvas
                .fill_rect(hits::fallback_bounds(pose))
                .map_err(runtime_error)?;
            (70_i32, 10_i32)
        };
        let stack = presented.count;
        let shield_x = x.saturating_add(shield.0.saturating_mul(zoom));
        let shield_y = y.saturating_add(shield.1.saturating_mul(zoom));
        /* Released source under ctp2_source/ctp2_code/:
         * gfx/spritesys/UnitActor.cpp::{DrawHerald,DrawStackingIndicator}
         * tint runtime MAPICON_HERALD silhouettes with ColorSet::GetPlayerColor.
         * Colors00.txt supplies the table; tilesys/tileset.h supplies icon IDs,
         * not LDL. The same color now feeds the existing client MAPICON_FLAG
         * overlay; that extra overlay/placement is not certified retail behavior
         * (retail tiledmap.cpp::DrawStartingLocations uses flags for the editor).
         * This change restores identity/color only, without changing geometry.
         */
        let color=textures.player_color(state,&unit.owner,false);
        /* Released UnitActor::{DrawHerald,DrawHealthBar,DrawStackingIndicator}
         * /tileset.h::MAPICON_HERALD* define these same source glyphs. Cache only
         * disjoint existing herald/HP/flag regions (textures/herald.rs), never
         * group actors, flatten the sprite/shadow or alter their painter order.
         */
        if !retained||!crate::gameplay::runtime::textures::herald::draw_with_atlas(canvas,textures,herald_index(stack),color,((shield_x,shield_y),u32::try_from(zoom).unwrap_or(1_u32)),|width|presented.health.map(|sample|sample.pixels(width)),Some(&mut *atlas))? {
            draw_map_shield(canvas,textures,stack,(shield_x,shield_y),color,presented.health,u32::try_from(zoom).unwrap_or(1_u32))?;
            draw_flag(canvas,textures,color,shield_x,shield_y,u32::try_from(zoom).unwrap_or(1_u32))?;
        }
        if Some(unit.id) == input.active_unit() || Some(unit.id) == state.selected_unit {
            draw_selection(
                canvas,
                textures,
                camera,
                pose.position,
                movement::selection_feedback_color(unit.movement_points > 0_i16),
            )?;
        }
    }
    Ok(targets)
    })
}

/// Paints the source flag above its traveling herald anchor.
fn draw_flag(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    color: Color,
    x: i32,
    y: i32,
    zoom:u32,
) -> Result<(), GameplayError> {
    if let Some(flag) = textures.map_icon(23, color)? {
        let size = flag.query();
        let top = y
            .saturating_sub(i32::try_from(size.height.saturating_add(5_u32).saturating_mul(zoom)).unwrap_or(0_i32));
        canvas
            .copy(flag, None, Rect::new(x, top, size.width.saturating_mul(zoom), size.height.saturating_mul(zoom)))
            .map_err(runtime_error)?;
        #[cfg(test)]
        crate::gameplay::runtime::textures::herald::note(textures);
    }
    Ok(())
}

/// Uses the actual fortified fact and `UnitActor::DrawFortified` overlay 34.
fn draw_fortification(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    fortified:bool,
    position: (i32, i32),
    camera: &Camera,
) -> Result<(), GameplayError> {
    if fortified {
        if let Some(texture) = textures.improvement_texture(34)? {
            canvas
                .copy(
                    texture,
                    None,
                    Rect::new(
                        position.0,
                        position.1,
                        camera.tile_width(),
                        camera.tile_height(),
                    ),
                )
                .map_err(runtime_error)?;
        }
    }
    Ok(())
}

/// Original actor center is (48,48); subtract the SPR hotspot, then zoom uniformly.
pub(super) fn unit_target_rect(
    width: u32,
    height: u32,
    hotpoint: (i32, i32),
    position: (i32, i32),
    zoom: i32,
) -> Rect {
    let scale = u32::try_from(zoom).map_or(1_u32, |v| v);
    Rect::new(
        position
            .0
            .saturating_add(48_i32.saturating_sub(hotpoint.0).saturating_mul(zoom)),
        position
            .1
            .saturating_add(48_i32.saturating_sub(hotpoint.1).saturating_mul(zoom)),
        width.saturating_mul(scale),
        height.saturating_mul(scale),
    )
}

/// Original single/numbered stack icon identity, shared by direct/retained paths.
fn herald_index(count:usize)->u16 {
    if count<=1_usize {6_u16}else{10_u16.saturating_add(u16::try_from(count.min(9_usize)).map_or(2_u16,|value|value))}
}
/// Paints original herald silhouettes/numbers, including a four-pixel health bar.
pub(super) fn draw_stack_shield(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    count: usize,
    x: i32,
    y: i32,
    color: Color,
    health: Option<health::Sample>,
) -> Result<(), GameplayError> {
    let index = herald_index(count);
    if let Some(icon) = textures.map_icon(index, color)? {
        let size = icon.query();
        canvas
            .copy(icon, None, Rect::new(x, y, size.width, size.height))
            .map_err(runtime_error)?;
        #[cfg(test)]
        crate::gameplay::runtime::textures::herald::note(textures);
        if let Some(sample)=health {sample.draw(canvas,x,y,size.width)?;}
    }
    Ok(())
}

/// World herald and its HP retain source pixels/semantics while zooming together.
fn draw_map_shield(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,count:usize,origin:(i32,i32),color:Color,health:Option<health::Sample>,zoom:u32)->Result<(),GameplayError> {
    if zoom==1_u32 {return draw_stack_shield(canvas,textures,count,origin.0,origin.1,color,health);}
    if let Some(icon)=textures.map_icon(herald_index(count),color)? {
        let size=icon.query();
        canvas.copy(icon,None,Rect::new(origin.0,origin.1,size.width.saturating_mul(zoom),size.height.saturating_mul(zoom))).map_err(runtime_error)?;
        #[cfg(test)]
        crate::gameplay::runtime::textures::herald::note(textures);
        if let Some(sample)=health {sample.draw_scaled(canvas,origin,size.width,zoom)?;}
    }Ok(())
}

/* Released gfx/spritesys/UnitActor.cpp::DrawSelectionBrackets uses COLOR_RED
 * for a selected city, GREEN for a movable army, YELLOW otherwise; installed
 * ctp2_data/default/gamedata/Colors00.txt defines these exact RGB values. Geometry is
 * the same center +(tile width/2, grid height/2), InflateRect25 and four source
 * icons. gfx/tilesys/tileset.h::MAPICON_BRACKET1..4 indexes8..11 and
 * tileset.cpp::LoadMapIcons names upc008..011.rim; installed ctp2_data/default/
 * graphics/pictures/UPC008..011.TGA supplies the masks (not an LDL widget). Reuse existing unit bracket geometry/current scaling for cities;
 * no city-sprite-sized box or simultaneous unit/city reticles.
 */
/// Draws the exclusive fresh owned city reticle over any garrison sprite.
pub(super) fn draw_city_selection(canvas: &mut Canvas<Window>, textures: &mut GameplayTextures<'_>, state: &GameState, camera: &Camera) -> Result<(), GameplayError> {
    if let Some(city) = state.selected_city.and_then(|id| crate::gameplay::model::selection::selectable_city(state,id)) {
        draw_selection(canvas,textures,camera,camera.tile_to_screen(city.position),Color::RGB(255_u8,0_u8,0_u8))?;
    }
    Ok(())
}

/// Paints the actual four shaped bracket icons; lines are only a missing-art fallback.
fn draw_selection(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    camera: &Camera,
    position: (i32, i32),
    color: Color,
) -> Result<(), GameplayError> {
    /* UnitActor::DrawSelectionBrackets/tileset.h MAPICON_BRACKET1..4 establish
     * the source25px extent and four masks. Requested world-zoom behavior scales
     * both extent and mask dimensions; this is not a global/per-widget UI scale.
     */
    let factor=camera.tile_width().div_euclid(94_u32).max(1_u32);
    let extent=25_i32.saturating_mul(i32::try_from(factor).unwrap_or(1_i32));
    let (x, y) = position;
    let center_x = x
        .saturating_add(i32::try_from(camera.tile_width()).map_or(47_i32, |v| v.div_euclid(2_i32)));
    let center_y = y.saturating_add(
        i32::try_from(camera.tile_height()).map_or(36_i32, |v| v.div_euclid(2_i32)),
    );
    for (index, right, bottom) in [
        (8_u16, false, false),
        (9, true, false),
        (10, true, true),
        (11, false, true),
    ] {
        let Some(icon) = textures.map_icon(index, color)? else {
            return movement::draw_screen_selection_brackets(canvas, camera, position, color);
        };
        let size = icon.query();
        let width=size.width.saturating_mul(factor);let height=size.height.saturating_mul(factor);
        let left = if right {center_x.saturating_add(extent).saturating_sub(i32::try_from(width).unwrap_or(0_i32))}else{center_x.saturating_sub(extent)};
        let top = if bottom {center_y.saturating_add(extent).saturating_sub(i32::try_from(height).unwrap_or(0_i32))}else{center_y.saturating_sub(extent)};
        canvas
            .copy(icon, None, Rect::new(left, top, width, height))
            .map_err(runtime_error)?;
    }
    Ok(())
}
