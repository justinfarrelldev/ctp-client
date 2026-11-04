//! Resource preparation is ephemeral, positive-observation-only and deterministic.
use super::{DrawRegion, FrameGoods, cached_recipe, draw_in_region};
use sdl2::rect::Rect;
use alloc::collections::BTreeMap;
use crate::gameplay::{model::{FogState, GameState, MapPoint}, runtime::{Camera, test_support::with_canvas, textures::{GameplayTextures, SpriteTexture}}, server::ServerProjection};
use sdl2::{pixels::{Color, PixelFormatEnum}, render::{Canvas, TextureCreator}, surface::Surface, video::{Window, WindowContext}};

/// Exact offscreen exclusion skips only the copy, never an earlier recipe/error.
#[test]
fn goods_copy_work_requires_actual_region_overlap_or_uncertainty() {
    for (region, target, expected) in [
        (DrawRegion::Bounds(Rect::new(0, 0, 100, 80)), Rect::new(100, 0, 20, 20), 0_usize),
        (DrawRegion::Bounds(Rect::new(0, 0, 100, 80)), Rect::new(-20, 0, 20, 20), 0),
        (DrawRegion::Bounds(Rect::new(0, 0, 100, 80)), Rect::new(99, 0, 20, 20), 1),
        (DrawRegion::Bounds(Rect::new(0, 0, 100, 80)), Rect::new(-500, -500, 1000, 1000), 1),
        (DrawRegion::Empty, Rect::new(0, 0, 20, 20), 0),
        (DrawRegion::Uncertain, Rect::new(1000, 1000, 20, 20), 1),
    ] {
        let mut copies = 0_usize;
        draw_in_region(region, target, || { copies = copies.saturating_add(1); Ok(()) }).expect("injected copy work");
        assert_eq!(copies, expected, "only exact full exclusion omits a copy at {target:?}");
    }
}

/// Repeated copies must not repeatedly resolve the same current art/shading pair.
#[test]
fn goods_recipe_work_is_once_per_actual_key_and_errors_are_not_cached() {
    let mut cache = BTreeMap::new();
    let mut calls = 0_usize;
    for _ in 0_u8..3 {
        let recipe = cached_recipe(&mut cache, "GOOD", false, || { calls = calls.saturating_add(1); Ok::<_, &str>(Some(7_u16)) }).expect("known current recipe");
        assert_eq!(recipe, Some(7), "actual current recipe is stable");
    }
    assert_eq!(calls, 1, "three camera copies resolve one actual ID/fog pair only once");
    assert_eq!(cached_recipe(&mut cache, "GOOD", true, || Ok::<_, &str>(Some(8_u16))), Ok(Some(8)), "fog shading is a separate exact recipe");
    assert_eq!(cached_recipe(&mut cache, "good", false, || Ok::<_, &str>(Some(11_u16))), Ok(Some(11)), "distinct actual input bytes are not silently relabelled by the frame memo");
    assert_eq!(cached_recipe(&mut cache, "missing", false, || Ok::<_, &str>(None)), Ok(None), "missing art is not fabricated");
    let mut missing_calls = 0_usize;
    assert_eq!(cached_recipe(&mut cache, "missing", false, || { missing_calls = missing_calls.saturating_add(1); Ok::<_, &str>(Some(9_u16)) }), Ok(None), "immutable frame missing art is memoized");
    assert_eq!(missing_calls, 0, "missing art does not trigger repeated lookups");
    assert_eq!(cached_recipe(&mut cache, "error", false, || Err::<Option<u16>, _>("actual load failure")), Err("actual load failure"), "real loader errors are retained");
    assert_eq!(cached_recipe(&mut cache, "error", false, || Ok::<_, &str>(Some(10_u16))), Ok(Some(10)), "errors never install a negative entry");
}

/// Only explicit permitted model cells enter the ephemeral sparse painter cohort.
#[test]
fn goods_frame_reads_actual_cells_once_and_does_not_reuse_old_visibility() {
    let mut state = fixture();
    let frame = FrameGoods::new(&state);
    let actual: Vec<_> = frame.cells.iter().map(|cell| (cell.point, cell.id, cell.explored)).collect();
    assert_eq!(actual, vec![(MapPoint::new(0, 1), "A", true), (MapPoint::new(1, 0), "A", false), (MapPoint::new(10, 0), "BIG", false), (MapPoint::new(19, 11), "missing", false)], "exact old painter order and fog recipe keys; no hidden/inferred resource");
    assert!(frame.recipes.is_empty(), "preparing cells never loads art early or changes first-error order");
    state.tiles[1].good_id = None;
    state.tiles[usize::from(state.width)].fog = FogState::Hidden;
    state.filters.fog_of_war = false;
    let changed = FrameGoods::new(&state);
    assert_eq!(changed.cells.len(), 2, "a new actual model cannot reuse stale goods or fog presence");
}

/// Sparse/dense 9,800-cell worlds retain every permitted row with borrowed IDs.
#[test]
fn goods_frames_preserve_sparse_and_dense_9800_cell_cohorts() {
    for stride in [1_usize, 10] {
        let mut state = GameState::new(140, 70, 1, 42);
        let width = state.width;
        for (index, tile) in state.tiles.iter_mut().enumerate() {
            tile.good_id = (index.rem_euclid(stride) == 0).then(|| "A".to_owned());
            tile.fog = if index.rem_euclid(7) == 0 { FogState::Hidden } else if index.rem_euclid(5) == 0 { FogState::Explored } else { FogState::Visible };
        }
        let frame = FrameGoods::new(&state);
        let expected: Vec<_> = crate::gameplay::runtime::view::painter_order(state.width, state.height).filter_map(|point| {
            let tile = state.tile(point).filter(|tile| tile.fog != FogState::Hidden)?;
            Some((point, tile.good_id.as_deref()?, state.filters.fog_of_war && tile.fog == FogState::Explored))
        }).collect();
        let actual: Vec<_> = frame.cells.iter().map(|cell| (cell.point, cell.id, cell.explored)).collect();
        assert_eq!(state.tiles.len(), 9_800, "actual populated workload");
        assert_eq!(actual, expected, "stride {stride} preserves all and only actual permitted rows in old order");
        for cell in &frame.cells {
            let index = usize::from(cell.point.y).saturating_mul(usize::from(width)).saturating_add(usize::from(cell.point.x));
            assert_eq!(cell.id.as_ptr(), state.tiles[index].good_id.as_ref().expect("observed good ID").as_ptr(), "frame borrows current IDs, no duplicate owned geography");
        }
        assert!(frame.recipes.is_empty(), "no asset loads move ahead of first actual draw");
    }
}

/// Known generated data, including a hidden art-bearing cell and offscreen anchor.
fn fixture() -> GameState {
    let mut state = GameState::new(20, 12, 1, 42);
    state.units.clear();
    state.cities.clear();
    for tile in &mut state.tiles { tile.good_id = None; tile.fog = FogState::Hidden; }
    for (point, id, fog) in [(MapPoint::new(0, 1), "A", FogState::Explored), (MapPoint::new(1, 0), "A", FogState::Visible), (MapPoint::new(10, 0), "BIG", FogState::Visible), (MapPoint::new(19, 11), "missing", FogState::Visible), (MapPoint::new(1, 1), "HIDDEN", FogState::Hidden)] {
        let index = usize::from(point.y).saturating_mul(usize::from(state.width)).saturating_add(usize::from(point.x));
        state.tiles[index].good_id = Some(id.to_owned());
        state.tiles[index].fog = fog;
    }
    state
}

/// Solid generated SPR stand-ins, with real native extent/hotpoint metadata.
fn art(creator: &TextureCreator<WindowContext>) -> Result<GameplayTextures<'_>, String> {
    let mut textures = GameplayTextures::without_assets_for_test();
    for (id, key, size, hotpoint) in [("A", 1_u16, (7_u32, 11_u32), (48_i32, 48_i32)), ("BIG", 2, (800, 400), (800_i32, 300_i32)), ("HIDDEN", 3, (64, 64), (0_i32, 0_i32))] {
        for explored in [false, true] {
            let mut surface = Surface::new(size.0, size.1, PixelFormatEnum::RGBA32)?;
            surface.fill_rect(None, if explored { Color::RGBA(31, 61, 41, 211) } else { Color::RGBA(97, 211, 173, 211) })?;
            let texture = creator.create_texture_from_surface(&surface).map_err(|error| error.to_string())?;
            textures.install_good_for_test(creator, id, (key, explored), SpriteTexture { texture, hotpoint });
        }
    }
    Ok(textures)
}

/// Frozen former whole-map loop, independent of sparse/cull/cache helpers.
fn legacy_draw(canvas: &mut Canvas<Window>, textures: &mut GameplayTextures<'_>, state: &GameState, camera: &Camera) -> Result<(), String> {
    let zoom = i32::try_from(camera.tile_width()).map_or(1_i32, |width| width.div_euclid(94));
    for point in crate::gameplay::runtime::view::painter_order(state.width, state.height) {
        let Some(tile) = state.tile(point).filter(|tile| tile.fog != FogState::Hidden) else { continue; };
        let Some(id) = tile.good_id.as_deref() else { continue; };
        let Some(actor) = textures.good_texture(id, state.filters.fog_of_war && tile.fog == FogState::Explored).map_err(|error| error.to_string())? else { continue; };
        let size = actor.texture.query();
        let target = super::super::unit_target_rect(size.width, size.height, actor.hotpoint, camera.tile_to_screen(point), zoom);
        canvas.copy(&actor.texture, None, target)?;
    }
    Ok(())
}

/// Read physical pixels with normalized capture state, independent of draw viewport.
fn read_full_frame(canvas: &mut Canvas<Window>) -> Result<Vec<u8>, String> {
    let scale = canvas.scale();
    let viewport = canvas.viewport();
    let clip = canvas.clip_rect();
    let (width, height) = canvas.output_size()?;
    canvas.set_scale(1.0_f32, 1.0_f32)?;
    canvas.set_viewport(None);
    canvas.set_clip_rect(None);
    let pixels = canvas.read_pixels(Rect::new(0, 0, width, height), PixelFormatEnum::RGBA32);
    canvas.set_scale(scale.0, scale.1)?;
    canvas.set_viewport(viewport);
    canvas.set_clip_rect(clip);
    pixels
}

/// Full framebuffer equivalence covers copies, fog, overhangs, clipping and scaling.
#[test]
fn prepared_goods_match_old_pixels_across_wrap_clip_scale_and_oversized_art() {
    let result = with_canvas((128, 128), |canvas| {
        let creator = canvas.texture_creator();
        let mut textures = art(&creator)?;
        for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true)] {
            let mut state = fixture();
            state.viewer = Some(serde_json::from_value::<ServerProjection>(serde_json::json!({"revision":1_i64,"turn":1_u32,"world":{"min_x":0_u16,"min_y":0_u16,"width":20_u16,"height":12_u16,"wrap_x":wrap_x,"wrap_y":wrap_y}})).map_err(|error| error.to_string())?);
            let mut camera = Camera::for_test_identity();
            camera.constrain(&state);
            let copies = camera.copies();
            for scale in [1.0_f32, 0.5_f32, 2.0_f32] {
                canvas.set_scale(scale, scale)?;
                canvas.set_viewport(Rect::new(9, 7, 100, 90));
                for clip in [None, Some(Rect::new(10, 10, 30, 30)), Some(Rect::new(200, 200, 5, 5))] {
                    canvas.set_clip_rect(None);
                    canvas.set_draw_color(Color::RGB(0, 0, 0));
                    canvas.clear();
                    canvas.set_clip_rect(clip);
                    let mut frame = FrameGoods::new(&state);
                    for instance in &copies { frame.draw(canvas, &mut textures, instance).map_err(|error| error.to_string())?; }
                    let actual = read_full_frame(canvas)?;
                    if clip.is_none() && actual.chunks_exact(4).all(|pixel| pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0) {
                        return Err("actual oversized offscreen-anchor art must contribute visible pixels".to_owned());
                    }
                    if frame.recipes.len() != 4 { return Err("each actual ID/fog pair must resolve once, hidden IDs never enter recipes".to_owned()); }
                    canvas.set_clip_rect(None);
                    canvas.clear();
                    canvas.set_clip_rect(clip);
                    for instance in &copies { legacy_draw(canvas, &mut textures, &state, instance)?; }
                    let expected = read_full_frame(canvas)?;
                    if actual != expected { return Err(format!("goods pixels differ for wrap {wrap_x}/{wrap_y}, scale {scale}, clip {clip:?}")); }
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "actual memory resource pipeline: {result:?}");
}

