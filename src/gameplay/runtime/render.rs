//! Original CTP2 gameplay frame, composed with SDL (no legacy renderer hooks).

extern crate alloc;

use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::Canvas;
use super::fonts::Font;
use sdl2::video::Window;

use super::MovementInputState;
use super::textures::GameplayTextures;
use super::view::Camera;
use crate::gameplay::model::{GameState, TerrainKind};
use crate::gameplay::ui_model::InGameUiModel;
use crate::gameplay::{GameplayError, runtime_error};

#[cfg(test)]
std::thread_local! {/// Count actual source control paints, NOT retained UI composites.
    static UI_PAINTS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Fileless unchanged-UI work observation across native scene damage.
#[cfg(test)]
pub(super) fn ui_paints(reset:bool)->usize {UI_PAINTS.with(|count|{let value=count.get();if reset {count.set(0_usize);}value})}

/// Actor rendering and original sprite anchoring.
pub(super) mod actors;
/// LDL chrome and original-art copy helpers.
pub(super) mod chrome;
/// Original city sprites and viewer-safe map caption strips.
mod cities;
/// Source-aligned context menus and terrain information.
mod context;
/// Original Statistics graph pane with only authorized own history.
mod history;
/// Original source-layout manager windows and controls.
mod management;
/// Original Battle View skin and explicit directional presentation frames.
pub(super) mod battle;
/// Native original-art/animation/lifecycle checks without capture file writes.
#[cfg(test)]
mod battle_tests;
/// Menu bar, resource counters and weakly-modal dropdowns.
mod menus;
/// Native private notification rows and original gold-framed message windows.
mod messages;
/// Drag-movement overlay drawing.
pub(super) mod movement;
/// Observed improvement art, remembered ruins and political edges.
mod observations;
/// Explicit source-style operation/target confirmation forms.
mod operations;
/// Complete lower-right control panel.
mod panel;
/// Exact typed ordinary-HUD dependencies shared by invalidation consumers.
pub(super) mod hud_inputs;
/// Exact non-ground map bodies/captions/resources/preview/route visual inputs.
pub(super) mod scene_inputs;
/// Lower-left radar and filter toolbar.
pub(super) mod radar;
/// Expanded unit/army portrait grid.
mod stack;
/// Ground/transition rendering and tile-local fog.
pub(super) mod terrain;
/// Label rendering with installed Times-compatible fonts.
mod text;

/// Seam-aware production framebuffer and source-actor identity regressions.
#[cfg(test)]
mod wrap_tests;
/// Source unit localization remains independent of drawable artwork.
#[cfg(test)]
mod unit_identity_tests;
/// UI scale must not alter even one landscape/unit pixel or the terrain target.
#[cfg(test)]
mod ui_scale_tests;

#[cfg(test)]
use terrain::draw_map;
use text::draw_text;

/// Original `MENU_TITLE_FONT` foreground, not pale text over pale art.
const TOP_MENU_TEXT_COLOR: Color = Color::RGB(90, 70, 60);
/// Enabled dropdown row text over original pale chrome.
const DROPDOWN_ENABLED_TEXT_COLOR: Color = Color::RGB(50, 50, 50);
/// Disabled dropdown row text over original pale chrome.
const DROPDOWN_DISABLED_TEXT_COLOR: Color = Color::RGB(126, 118, 108);

/// Prepare bounded static source art before interactive gameplay, without
/// painting controls, creating a city, or changing authoritative UI state.
pub(super) fn prepare_initial_ui_art(textures:&mut GameplayTextures<'_>,ui:&crate::gameplay::ui_model::management::ManagementUi,flags:u32){management::prewarm::prepare(textures,ui,flags);}

/// Renders one frame without presenting, allowing lossless framebuffer capture.
#[cfg(test)]
pub(super) fn draw_frame<'draw, 'ttf: 'draw, 'rwops: 'draw>(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    ui: &InGameUiModel,
    camera: &Camera,
    input: &MovementInputState,
    font_source: impl Into<super::fonts::RenderFonts<'draw, 'ttf, 'rwops>>,
) -> Result<(), GameplayError> {
    paint_frame(canvas,textures,state,ui,camera,input,font_source).map(|_targets|())
}

/// Complete paint transaction returns the exact source descriptors drawn by its actor pass.
pub(super) fn paint_frame<'draw,'ttf:'draw,'rwops:'draw>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,input:&MovementInputState,font_source:impl Into<super::fonts::RenderFonts<'draw,'ttf,'rwops>>)->Result<Vec<super::actor_hits::ActorHit>,GameplayError> {
    let fonts = font_source.into();
    let _ui_scope=crate::gameplay::display::UiScope::new(ui.management.ui_scale);
    let _raster_scope = text::raster_memo::RasterScope::new(fonts);
    let font = fonts.body;
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    /* SDL_RenderClear ignores scissor. A retained-scene repair must erase ONLY
     * its checked dirty region before replaying source layers, not the rest of
     * the explicit completed image (TiledMap::RepaintTiles provenance in scene).
     */
    if let Some(clip)=canvas.clip_rect().filter(|_clip|super::textures::retained::scene::repairing(textures)){let blend=canvas.blend_mode();canvas.set_blend_mode(sdl2::render::BlendMode::None);let erased=canvas.fill_rect(clip).map_err(runtime_error);canvas.set_blend_mode(blend);erased?;}else{canvas.clear();}
    let targets=terrain::draw_map_presented(canvas,textures,state,camera,input)?;
    for instance in camera.copies() {
        if let Some(point) = ui.hovered_tile {
            let (x, y) = instance.tile_to_screen(point);
            draw_dynamic_diamond(canvas,textures, &instance, x, y, Color::RGB(255, 255, 0))?;
        }
    }
    /* Original gfx/tilesys/tiledmap.cpp::TiledMap loads civ3.ldl::
     * TiledMapFontStringTable (Arial Bold9); tiledraw.cpp::DrawCityNames uses
     * it for city/population/production strips, not the Times menu/body font.
     * TileHighlight.cpp::DrawLegalMove/DrawUnfinishedMove instead uses Win32
     * primitives_DrawText for path turns. Our server-authoritative destination
     * annotations use the same portable map family, NOT a claim of exact GDI
     * path glyphs or invented turns. Current scaling/placement/values retained.
     */
    /* Released tiledraw.cpp::DrawCityNames and UnitActor.cpp::Draw share the
     * wrapped map view. Draw captions/intent overlays in the same domains as
     * ground and actors, never wrap HUD/LDL panels or duplicate canonical facts.
     */
    for instance in camera.copies() {
        movement::draw_planned_path(canvas, input, state, &instance, fonts.map())?;
        cities::draw_labels(canvas, textures, state, ui, &instance, fonts.map())?;
    }
    /* UI scale is a user-requested overlay transform, not retail map zoom.
     * Everything above (terrain, units, labels and selection) is already drawn
     * at unchanged landscape coordinates; only source UI/control art below
     * uses the multiplier. Restore SDL state even when an overlay draw fails.
     */
    super::textures::retained::ui(canvas,textures,state,ui,camera,fonts,|canvas,textures| {
    #[cfg(test)]
    UI_PAINTS.with(|count|count.set(count.get().saturating_add(1_usize)));
    panel::draw_panel(canvas, textures, state, ui, fonts)?;
    if state.filters.radar {
        radar::draw_radar_with_input(canvas, textures, state, camera,ui.radar_pressed)?;
    }
    menus::draw_top_menu(canvas, textures, state, ui, font)?;
    context::draw_context(canvas, textures, state, ui, font)?;
    management::draw_management(canvas, textures, state, ui, fonts)?;
    history::draw(canvas, state, ui, font)?;
    draw_popups(canvas, textures, state, font)?;
    messages::draw(canvas, textures, state, ui, font)?;
    operations::draw(canvas, textures, state, ui, fonts)?;
    if state.network != crate::gameplay::model::NetworkStatus::Ready {
        let center_x=crate::gameplay::display::signed().0.saturating_sub(340_i32).div_euclid(2_i32);
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas
            .fill_rect(Rect::new(center_x, 28, 340, 24))
            .map_err(runtime_error)?;
        let message = if state.network == crate::gameplay::model::NetworkStatus::Pending {
            "Waiting for server…"
        } else {
            "Resynchronizing…"
        };
        draw_text(canvas, font, message, center_x.saturating_add(10_i32), 31, Color::RGB(255, 230, 140))?;
    }
    if let Some(view)=ui.battle.as_ref() {battle::draw(canvas,textures,&ui.management.book,view,fonts)?;}
    Ok(())
    })?;
    draw_cursor(canvas,textures,state,ui,input)?;
    Ok(targets)
}

/// Captures last-presented own actor identities with the identical source geometry.
#[cfg(test)]
pub(super) fn actor_hit_targets(
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    camera: &Camera,
    input: &MovementInputState,
) -> Result<Vec<super::actor_hits::ActorHit>, GameplayError> {
    actors::hit_targets(textures, state, camera, input)
}

/* ctp2_source/ctp2_code/ui/aui_common/aui_mouse.cpp::aui_Mouse::SetCursor
 * and ctp2/ctp2_data/english/uidata/layouts/civ3.ldl::CivMouse define UC art
 * and hotspots, retained by runtime/cursor.rs.
 * The new UI multiplier scales that art, but draw AFTER restoring SDL's overlay
 * transform: use the exact retained native mouse point rather than a rounded
 * UI coordinate, which otherwise loses native-pixel motion at enlarged scales.
 */
/// Draws the retail pointer last, so captures include the same visible cursor.
fn draw_cursor(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    ui: &InGameUiModel,
    input: &MovementInputState,
) -> Result<(), GameplayError> {
    let Some((x, y)) = ui.pointer else {
        return Ok(());
    };
    let (x,y)=crate::gameplay::display::map_point(x,y);
    let kind = super::cursor::cursor_for_frame(state, ui, input);
    let (_, hotspot) = kind.art();
    let hotspot=crate::gameplay::display::pixel_point(hotspot.0,hotspot.1);
    if let Some(texture) = textures.cursor_texture(kind)? {
        let size = texture.query();
        let (width,height)=crate::gameplay::display::pixel_point(i32::try_from(size.width).unwrap_or(i32::MAX),i32::try_from(size.height).unwrap_or(i32::MAX));
        canvas
            .copy(
                texture,
                None,
                Rect::new(
                    x.saturating_sub(hotspot.0),
                    y.saturating_sub(hotspot.1),
                    u32::try_from(width.max(1_i32)).unwrap_or(1_u32),
                    u32::try_from(height.max(1_i32)).unwrap_or(1_u32),
                ),
            )
            .map_err(runtime_error)?;
    }
    Ok(())
}

/// Draws the diagnostic tile grid at its actual zoomed ground vertices.
/// Copies unchanged renderer-native line pixels when exact reuse is safe.
fn draw_dynamic_diamond(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,camera:&Camera,x:i32,y:i32,color:Color)->Result<(),GameplayError> {
    if crate::gameplay::runtime::textures::retained::diamonds::draw(canvas,textures,camera,x,y,color)? {Ok(())}else{draw_tile_diamond(canvas,camera,x,y,color)}
}

/// Unchanged original client line raster; also the independent cache oracle.
pub(super) fn draw_tile_diamond(
    canvas: &mut Canvas<Window>,
    camera: &Camera,
    screen_x: i32,
    screen_y: i32,
    color: Color,
) -> Result<(), GameplayError> {
    let width = i32::try_from(camera.tile_width()).map_or(94_i32, |v| v);
    let height = i32::try_from(camera.tile_height()).map_or(72_i32, |v| v);
    let half_width = width.div_euclid(2_i32);
    let step = height.div_euclid(3_i32);
    let points = [
        Point::new(
            screen_x,
            screen_y.saturating_add(step.saturating_mul(2_i32)),
        ),
        Point::new(
            screen_x.saturating_add(half_width),
            screen_y.saturating_add(step),
        ),
        Point::new(
            screen_x.saturating_add(width),
            screen_y.saturating_add(step.saturating_mul(2_i32)),
        ),
        Point::new(
            screen_x.saturating_add(half_width),
            screen_y.saturating_add(height),
        ),
        Point::new(
            screen_x,
            screen_y.saturating_add(step.saturating_mul(2_i32)),
        ),
    ];
    canvas.set_draw_color(color);
    canvas.draw_lines(points.as_slice()).map_err(runtime_error)
}

/// Draws pending gameplay messages above the chrome.
fn draw_popups(
    canvas: &mut Canvas<Window>,
    textures: &GameplayTextures<'_>,
    state: &GameState,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    let Some(popup) = state.popups.first() else {
        return Ok(());
    };
    let bounds=crate::gameplay::display::centered(crate::gameplay::ui_model::MenuRect {x:150_i32,y:150_i32,width:500_u32,height:170_u32});
    canvas.set_draw_color(Color::RGB(200, 192, 174));
    canvas
        .fill_rect(Rect::new(bounds.x, bounds.y, 500, 170))
        .map_err(runtime_error)?;
    chrome::draw_dropdown_chrome(canvas, textures, bounds.x, bounds.y, 500, 170)?;
    for (text, y) in [
        (popup.title.as_str(), 170_i32),
        (popup.body.as_str(), 204_i32),
        ("Click or Esc to continue", 280_i32),
    ] {
        draw_text(canvas, font, text, bounds.x.saturating_add(20_i32), bounds.y.saturating_add(y.saturating_sub(150_i32)), DROPDOWN_ENABLED_TEXT_COLOR)?;
    }
    Ok(())
}

/// Returns fallback terrain colors when source art is deliberately absent in tests.
const fn tile_color(terrain: TerrainKind) -> Color {
    let (red, green, blue) = terrain.fallback_color();
    Color::RGB(red, green, blue)
}

/// Source pixel masks and native moving-frame pointer identities.
#[cfg(test)]
mod actor_hit_tests;
#[cfg(test)]
mod animation_tests;
#[cfg(test)]
mod chart_tests;
/// Original GC building-art and remembered-city privacy regressions.
#[cfg(test)]
mod city_tests;
#[cfg(test)]
mod context_tests;
/// Original MessageBoxDialog art/extent readback, no snapshot writes.
#[cfg(test)]
mod confirmation_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod editor_tests;
#[cfg(test)]
mod fog_tests;
#[cfg(test)]
mod health_tests;
#[cfg(test)]
mod management_tests;
/// Original option slider pixels and popup lifecycle.
#[cfg(test)]
mod option_tests;
/// Native lower-panel portraits and semantic category selection.
#[cfg(test)]
mod panel_tests;
/// Native Arial exceptions for map labels and Unit numeric values.
#[cfg(test)]
mod font_tests;
#[cfg(test)]
mod pixel_tests;
/// Original player palette and exact-owner native flags/city/fog rendering.
#[cfg(test)]
mod player_color_tests;
/// Repaired server national territory, city influence and palette identity.
#[cfg(test)]
mod border_tests;
/// Actual-frame observation preparation counts with no assets/services/file effects.
#[cfg(test)]
mod observation_work_tests;
/// Source solid/dashed borders from authoritative observed assignments.
mod borders;
/// Standalone source information controls paint without a game state.
pub(super) mod information;
/// Independent source-art checks for native policy sliders and percentage controls.
#[cfg(test)]
mod policy_tests;
/// In-memory masked comparisons against supplied release captures.
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod resource_tests;
/// Independent source list-frame/content and discovery-column native pixel checks.
#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod scrollbar_tests;
/// Native five-part city dropdown artwork and detached-popup regressions.
#[cfg(test)]
mod selector_tests;
#[cfg(test)]
mod start_tests;
/// Native sizable-strip clipping regressions.
#[cfg(test)]
mod strip_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
/// Native source-art and newly populated contract-v2 UI regressions.
#[cfg(test)]
mod v2_tests;
#[cfg(test)]
mod visual_tests;
