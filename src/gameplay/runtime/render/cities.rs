//! Original GC building sprites and viewer-safe city/production name strips.
//!
//! Names, observed age/capital and private production come from viewer facts.
//! Culture/style remain unavailable: installed default styling is explicitly a
//! visual fallback, never an inferred civilization or simulated city state.

use super::{
    actors::unit_target_rect,
    text::map_zoom,
};
use crate::gameplay::model::{City, CityId, FogState, GameState, PlayerId, TerrainKind};
use crate::gameplay::runtime::{Camera, textures::GameplayTextures};
use crate::gameplay::server::ServerCityProjection;
use crate::gameplay::ui_model::InGameUiModel;
use crate::gameplay::{GameplayError, runtime_error};
use sdl2::{pixels::Color, rect::Rect, render::Canvas, video::Window};
use crate::gameplay::runtime::fonts::Font;

#[cfg(test)]
std::thread_local! {
    /// Native/fallback metric requests, not timing guesses.
    static MEASURES:core::cell::Cell<u32>=const {core::cell::Cell::new(0_u32)};
}
/// Fileless row-exclusion work observation.
#[cfg(test)]
fn measures(reset:bool)->u32 {MEASURES.with(|count|{let previous=count.get();if reset {count.set(0_u32);}previous})}
/// Caption visibility/source/measurement regression fixtures.
#[cfg(test)]
mod tests;

/// Exact projected identity; coordinates or a duplicate name are not identity.
pub(super) fn source<'state>(state: &'state GameState, city: &City) -> Option<&'state ServerCityProjection> {
    state
        .viewer
        .as_ref()?
        .cities
        .iter()
        .find(|source| CityId::from_server_id(&source.id) == city.id)
}

/// Foreign remembered cities must use a stale observation, not current metadata.
pub(super) fn visible(state: &GameState, city: &City) -> bool {
    let Some(tile) = state.tile(city.position) else {
        return false;
    };
    if tile.fog == FogState::Hidden {
        return false;
    }
    if !state.authoritative {
        return true;
    }
    let Some(projected) = source(state, city) else {
        return false;
    };
    if city.owner == PlayerId::Human && !projected.stale {
        return true;
    }
    projected.stale == (tile.fog == FogState::Explored)
}

/// Native building frames keep original hotspots, alpha and remembered shading.
pub(super) fn draw_cities(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
) -> Result<(), GameplayError> {
    let mut cities: Vec<_> = state
        .cities
        .iter()
        .filter(|city| visible(state, city))
        .collect();
    cities.sort_unstable_by_key(|city| {
        (
            u32::from(city.position.x).saturating_add(u32::from(city.position.y)),
            city.position.x,
        )
    });
    for city in cities {
        let point = city.position;
        let population = source(state, city).map_or(1_u32, |city| city.population);
        let explored = state
            .tile(point)
            .is_some_and(|tile| tile.fog == FogState::Explored);
        let water = state
            .tile(point)
            .is_some_and(|tile| tile.terrain == TerrainKind::Water);
        let Some(sprite) = textures.city_texture(
            population,
            water,
            explored,
            source(state, city)
                .and_then(|source| source.art.as_ref())
                .map(|art| art.age_id.as_str()),
        )?
        else {
            continue;
        };
        let size = sprite.texture.query();
        let zoom = i32::try_from(camera.tile_width().div_euclid(94_u32))
            .unwrap_or(1_i32)
            .max(1_i32);
        canvas
            .copy(
                &sprite.texture,
                None,
                unit_target_rect(
                    size.width,
                    size.height,
                    sprite.hotpoint,
                    camera.tile_to_screen(point),
                    zoom,
                ),
            )
            .map_err(runtime_error)?;
    }
    Ok(())
}

/// City captions paint above actors and paths, as in the supplied release captures.
pub(super) fn draw_labels(
    canvas: &mut Canvas<Window>,
    textures:&GameplayTextures<'_>,
    state: &GameState,
    ui: &InGameUiModel,
    camera: &Camera,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    draw_labels_mode(canvas,textures,state,ui,camera,font,true)
}
/// Original caption painter remains an independent unculled pixel/state oracle.
fn draw_labels_mode(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,font:Option<&Font<'_,'_>>,cull:bool)->Result<(),GameplayError> {
    if !state.filters.city_names {return Ok(());}
    let screen=cull.then(||super::actors::bounds::viewport(canvas)).flatten().and_then(|screen|canvas.clip_rect().map_or(Some(screen),|clip|screen.intersection(clip)));
    let zoom=i32::try_from(camera.tile_width().div_euclid(94_u32)).unwrap_or(1_i32).max(1_i32);
    /* TiledMap::DrawCityNames (released tiledraw.cpp)
     * and civ3.ldl::TiledMapFontStringTable establish source caption metrics.
     * Requested world zoom scales whole strips/fonts/padding, not only anchors;
     * original overlay UI scaling stays unchanged. Production remains the
     * explicitly approved own-city extension and uses only received estimates.
     */
    let factor=u32::try_from(zoom).unwrap_or(1_u32);
    let height=u32::try_from(font.map_or(12_i32,|font|font.height())).unwrap_or(12_u32).max(10_u32).saturating_mul(factor);
    for city in state.cities.iter().filter(|city| visible(state, city)) {
        let (x,anchor_y)=camera.tile_to_screen(city.position);
        let y=anchor_y.saturating_sub(12_i32.saturating_mul(zoom));
        /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledraw.cpp::TiledMap::
         * DrawCityNames paints source-font strips, not one guessed tile box.
         * Preserve current anchors/height and the approved owned production row.
         * Both rows and source glyph surfaces start at/after this x/y; rejecting
         * the entire two-row vertical extent or right-of-viewport start requires
         * no name/production formatting or TTF measurement. Negative x needs
         * actual widths and is NOT rejected. Unusual/DPI transforms stay direct.
         */
        if can_skip_label(state,city,font)&&screen.is_some_and(|screen|x>=screen.right()||y>=screen.bottom()||y.saturating_add(i32::try_from(height).unwrap_or(i32::MAX).saturating_mul(2_i32)).saturating_add(1_i32)<=screen.y()) {
            skipped_label_color(canvas,textures,state,city,font);
            continue;
        }
        let source = source(state, city);
        let name = if state.authoritative {
            source
                .and_then(|source| source.facts["name"].as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("—")
        } else {
            city.name.as_str()
        };
        let capital_name = source
            .filter(|source| source.art.as_ref().is_some_and(|art| art.capital))
            .map(|_source| format!("{name} *"));
        let name = capital_name.as_deref().unwrap_or(name);
        /* Released source under ctp2_source/ctp2_code/:
         * gfx/tilesys/tiledraw.cpp::TiledMap::DrawCityNames selects
         * ColorSet::{GetPlayerColor,GetDarkPlayerColor} for name frames and
         * population backgrounds from the observed city's owner (also unseen
         * city memories), using Colors00.txt rather than an LDL color node.
         * Restore that shared normal/packed-dark owner palette here; retain
         * existing caption geometry, not full city-caption/reference parity.
         * Exact city identity is bound upstream; a co-located observation may
         * not overwrite another city's owner or reveal current hidden facts.
         */
        let color = textures.player_color(
            state,&city.owner,
            state
                .tile(city.position)
                .is_some_and(|tile| tile.fog == FogState::Explored),
        );
        let population = source
            .filter(|source| source.population > 0_u32)
            .map_or_else(|| "—".to_owned(), |source| source.population.to_string());
        let name_width = text_width(font, name).saturating_add(6_u32).saturating_mul(factor);
        let population_width = text_width(font, &population)
            .saturating_add(4_u32)
            .max(12_u32).saturating_mul(factor);
        let population_rect = Rect::new(x, y, population_width, height);
        canvas.set_draw_color(color);
        canvas.fill_rect(population_rect).map_err(runtime_error)?;
        map_zoom::centered(
            canvas,
            font,
            &population,
            population_rect,
            Color::RGB(255_u8, 255_u8, 255_u8),
            factor,
        )?;
        let name_rect = Rect::new(
            x.saturating_add(i32::try_from(population_width).unwrap_or(0_i32)),
            y,
            name_width,
            height,
        );
        strip(canvas, font, name, name_rect, color,factor)?;
        if city.owner == PlayerId::Human {
            if let Some(item) = source
                .and_then(|source| source.facts["queue"].as_array())
                .and_then(|queue| queue.first())
                .and_then(|item| item["id"].as_str())
            {
                let label = ui.management.book.label(item);
                let mut production = if label == item {
                    item.trim_start_matches("UNIT_")
                        .trim_start_matches("IMPROVE_")
                        .replace('_', " ")
                } else {
                    label.to_owned()
                };
                if let (Some(source), Some(viewer)) = (source, state.viewer.as_ref()) {
                    let turns =
                        crate::gameplay::ui_model::observed::production(source, viewer.revision);
                    if turns != "—" {
                        /* Released ctp2_source/ctp2_code/gfx/tilesys/
                         * tiledraw.cpp::TiledMap::DrawCityNames draws names,
                         * population and status icons directly (no LDL node).
                         * The user explicitly approves retaining this owned-city
                         * production hint (an Apolyton-inspired exception), not
                         * general Apolyton UI behavior or implementation; this
                         * is an extension, not a retail map-caption template;
                         * english/gamedata/Strings.txt -> gl_str.txt::UNIT_*
                         * supplies the localized item name. Preserve its current
                         * placement/font/scale and server-projected estimate.
                         * User-requested plain spacing removes decorative
                         * parentheses: the emergency bitmap font lacks them and
                         * displayed question marks instead. Unknown/stale turns
                         * stay omitted; do not strip punctuation from real names.
                         */
                        production = format!("{production} {turns}");
                    }
                }
                let rect = Rect::new(
                    x,
                    y.saturating_add(i32::try_from(height).unwrap_or(12_i32)),
                    text_width(font, &production).saturating_add(6_u32).saturating_mul(factor),
                    height,
                );
                strip(canvas, font, &production, rect, color,factor)?;
            }
        }
    }
    Ok(())
}

/// Unknown bitmap-only empty/production cases retain the old direct state/error path.
fn can_skip_label(state:&GameState,city:&City,font:Option<&Font<'_,'_>>)->bool {
    if font.is_some() {return true;}
    let projected=source(state,city);
    let name=state.authoritative||!city.name.is_empty()||projected.is_some_and(|source|source.art.as_ref().is_some_and(|art|art.capital));
    let production=city.owner==PlayerId::Human&&projected.is_some_and(|source|source.facts["queue"].as_array().and_then(|queue|queue.first()).and_then(|item|item["id"].as_str()).is_some());
    name&&!production
}
/// Offscreen source strips still leave the same terminal primitive color.
fn skipped_label_color(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,state:&GameState,city:&City,font:Option<&Font<'_,'_>>) {
    let color=if font.is_none() {Color::WHITE}else{textures.player_color(state,&city.owner,state.tile(city.position).is_some_and(|tile|tile.fog==FogState::Explored))};
    canvas.set_draw_color(color);
}

/// Small black name/production strip with the original player-colour frame.
fn strip(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    text: &str,
    rect: Rect,
    color: Color,
    zoom:u32,
) -> Result<(), GameplayError> {
    canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
    canvas.fill_rect(rect).map_err(runtime_error)?;
    canvas.set_draw_color(color);
    for inset in 0_u32..zoom {
        let step=i32::try_from(inset).unwrap_or(0_i32);
        canvas.draw_rect(Rect::new(rect.x().saturating_add(step),rect.y().saturating_add(step),rect.width().saturating_sub(inset.saturating_mul(2_u32)),rect.height().saturating_sub(inset.saturating_mul(2_u32)))).map_err(runtime_error)?;
    }
    map_zoom::at(canvas,font,text,(rect.x().saturating_add(3_i32.saturating_mul(i32::try_from(zoom).unwrap_or(1_i32))),rect.y()),Color::RGB(255_u8,255_u8,255_u8),zoom)
}

/// Actual font metrics; fallback is only for deliberate font-free tests.
fn text_width(font: Option<&Font<'_, '_>>, text: &str) -> u32 {
    #[cfg(test)]
    MEASURES.with(|count|count.set(count.get().saturating_add(1_u32)));
    font.and_then(|font| font.size_of(text).ok()).map_or_else(
        || {
            u32::try_from(text.chars().count())
                .unwrap_or(0_u32)
                .saturating_mul(6_u32)
        },
        |size| size.0,
    )
}
