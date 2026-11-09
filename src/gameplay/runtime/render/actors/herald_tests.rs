//! Actual native map-icon copies, with original body/shadows/art still rendered.
use crate::gameplay::{
    model::GameState,
    runtime::{
        Camera, MovementInputState,
        test_support::with_canvas,
        textures::{GameplayTextures, herald},
    },
    server::ServerProjection,
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use serde_json::json;
use std::path::Path;

/// Four live Warriors must retain all source herald/health/flag pixels but submit
/// only one retained map-icon texture per actor, not independent shield and flag.
#[test]
fn moving_warriors_use_one_herald_copy_each_without_removing_any_source_art() {
    let before = fixture();
    let mut projection = before.viewer.clone().expect("viewer");
    projection.revision = 8_i64;
    for (index, unit) in projection.units.iter_mut().enumerate() {
        let index = u16::try_from(index).expect("fixture index");
        unit.tile_id = format!(
            "t{}-{}",
            15_u16.saturating_add(index.rem_euclid(2_u16)),
            14_u16.saturating_add(index.div_euclid(2_u16))
        );
    }
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    state.popups.clear();
    let camera = Camera::centered_on_selected(&state);
    let mut input = MovementInputState::default();
    for unit in &state.units {
        input.actors.remember(unit.id, &[unit.position]);
    }
    input.actors.reconcile(&before, &state);
    input.actors.begin_frame(50_u64);
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
            &creator,
            true,
        )
        .map_err(|error| error.to_string())?;
        canvas.set_draw_color(Color::RGB(40_u8, 80_u8, 120_u8));
        canvas.clear();
        super::draw_units(canvas, &mut textures, &state, &camera, &input)
            .map_err(|error| error.to_string())?;
        if herald::copies(&textures)
            != u64::try_from(state.units.len()).map_err(|error| error.to_string())?
        {
            return Err(format!(
                "{} native map-icon copies for {} actual source actors; expected one composite each",
                herald::copies(&textures),
                state.units.len()
            ));
        }
        let (pages,sprites,heralds)=textures.actor_atlas_inventory();
        if pages!=1_usize||sprites==0_usize||heralds==0_usize {return Err(format!("actual actor sprite+herald must share one native page, got{pages} pages/{sprites} sprites/{heralds} heralds"));}
        Ok(())
    });
    assert!(result.is_ok(), "native actor submission RED: {result:?}");
}
/// Compare every actual native sprite/shadow/herald/HP/flag/selection pixel and
/// terminal SDL state against the unchanged individual painter, not new recipes.
#[test]
fn retained_heralds_preserve_complete_moving_actor_frames_density_clip_and_health() {
    for density in [1_u16, 2_u16] {
        let result = with_canvas(
            (
                800_u32.saturating_mul(u32::from(density)),
                600_u32.saturating_mul(u32::from(density)),
            ),
            |canvas| {
                let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
                canvas.set_scale(f32::from(density), f32::from(density))?;
                let creator = canvas.texture_creator();
                let mut textures = GameplayTextures::load(
                    &Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),
                    &creator,
                    true,
                )
                .map_err(|error| error.to_string())?;
                for variant in 0_u8..8_u8 {
                    let before = fixture();
                    let state = variant_state(&before, variant);
                    let camera = Camera::centered_on_selected(&state);
                    let mut input = motion(&before, &state);
                    for now in [50_u64, 110_u64, 310_u64] {
                        input.actors.begin_frame(now);
                        for clipped in [false, true] {
                            canvas.set_clip_rect(
                                clipped.then_some(Rect::new(360_i32, 280_i32, 160_u32, 130_u32)),
                            );
                            canvas.set_draw_color(Color::RGB(49_u8, 83_u8, 121_u8));
                            canvas.clear();
                            super::draw_units_mode(
                                canvas,
                                &mut textures,
                                &state,
                                &camera,
                                &input,
                                true,
                            )
                            .map_err(|error| error.to_string())?;
                            let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                            let current = (
                                canvas.draw_color(),
                                canvas.blend_mode(),
                                canvas.scale(),
                                canvas.clip_rect(),
                                canvas.viewport(),
                            );
                            let uploads = herald::uploads(&textures);
                            canvas.set_draw_color(Color::RGB(49_u8, 83_u8, 121_u8));
                            canvas.clear();
                            super::draw_units_mode(
                                canvas,
                                &mut textures,
                                &state,
                                &camera,
                                &input,
                                false,
                            )
                            .map_err(|error| error.to_string())?;
                            let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                            if actual != expected {
                                return Err(format!(
                                    "complete sprite/shadow/health/flag pixels differ variant{variant} density{density} now{now} clip{clipped}"
                                ));
                            }
                            if current
                                != (
                                    canvas.draw_color(),
                                    canvas.blend_mode(),
                                    canvas.scale(),
                                    canvas.clip_rect(),
                                    canvas.viewport(),
                                )
                            {
                                return Err("retained herald changed terminal SDL state".to_owned());
                            }
                            super::draw_units_mode(
                                canvas,
                                &mut textures,
                                &state,
                                &camera,
                                &input,
                                true,
                            )
                            .map_err(|error| error.to_string())?;
                            if herald::uploads(&textures) != uploads {
                                return Err("unchanged recipe uploaded again".to_owned());
                            }
                        }
                    }
                }
                Ok(())
            },
        );
        assert!(
            result.is_ok(),
            "exact source retained actor frames: {result:?}"
        );
    }
}
/// Independent old wrapped preparation/direct painter guards all viewport edges.
#[test]
fn source_actor_culling_keeps_every_shadow_herald_and_selection_pixel_at_viewport_edges() {
    for density in [1_u16,2_u16] {
        let result=with_canvas((640_u32.saturating_mul(u32::from(density)),480_u32.saturating_mul(u32::from(density))),|canvas| {
            let _scope=crate::gameplay::display::Scope::new((640_u32,480_u32));canvas.set_scale(f32::from(density),f32::from(density))?;
            let creator=canvas.texture_creator();let mut textures=GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"),&creator,true).map_err(|error|error.to_string())?;
            for variant in [0_u8,3_u8,6_u8] {
                let before=fixture();let state=variant_state(&before,variant);let base=Camera::centered_on_selected(&state);let mut input=motion(&before,&state);
                for shift in [(-700_i32,0_i32),(-340_i32,0_i32),(340_i32,0_i32),(700_i32,0_i32),(0_i32,-510_i32),(0_i32,-260_i32),(0_i32,260_i32),(0_i32,510_i32)] {
                    let mut camera=base;camera.pan_pixels(shift.0,shift.1);
                    for now in [110_u64,310_u64] {
                        input.actors.begin_frame(now);
                        canvas.set_draw_color(Color::RGB(49_u8,83_u8,121_u8));canvas.clear();
                        super::draw_units_mode(canvas,&mut textures,&state,&camera,&input,true).map_err(|error|error.to_string())?;
                        let actual=canvas.read_pixels(None,PixelFormatEnum::RGBA32)?;
                        let terminal=(canvas.draw_color(),canvas.blend_mode(),canvas.scale(),canvas.viewport(),canvas.clip_rect());
                        canvas.set_draw_color(Color::RGB(49_u8,83_u8,121_u8));canvas.clear();
                        super::draw_units_mode(canvas,&mut textures,&state,&camera,&input,false).map_err(|error|error.to_string())?;
                        assert_eq!(canvas.read_pixels(None,PixelFormatEnum::RGBA32)?,actual,"complete original SPR/shadow/HP/flag/selection at density{density} variant{variant} shift{shift:?} time{now}");
                        assert_eq!((canvas.draw_color(),canvas.blend_mode(),canvas.scale(),canvas.viewport(),canvas.clip_rect()),terminal,"offscreen rejection preserves source terminal SDL state");
                    }
                }
            }
            Ok(())
        });
        assert!(result.is_ok(),"exact early source actor culling: {result:?}");
    }
}

/// Exact received endpoints animate at a fixed injected frame epoch.
fn motion(before: &GameState, after: &GameState) -> MovementInputState {
    let mut input = MovementInputState::default();
    for unit in &after.units {
        input.actors.remember(unit.id, &[unit.position]);
    }
    input.actors.reconcile(before, after);
    input.actors.begin_frame(50_u64);
    input
}
/// Supplied variations include moving, actual stacks, capped numbers and private
/// fractional/unknown/zero HP; no local movement legality or invented roster.
fn variant_state(before: &GameState, variant: u8) -> GameState {
    let mut projection = before.viewer.clone().expect("fixture viewer");
    projection.revision = 8_i64;
    for (index, unit) in projection.units.iter_mut().enumerate() {
        let index = u16::try_from(index).expect("fixture index");
        unit.tile_id = format!(
            "t{}-{}",
            15_u16.saturating_add(index.rem_euclid(2_u16)),
            14_u16.saturating_add(index.div_euclid(2_u16))
        );
        match variant {
            0_u8 => {}
            1_u8 => unit.tile_id = "t15-14".to_owned(),
            2_u8 => {
                unit.facts["health"] = json!(4_u8);
                unit.facts["exact_health"] =
                    json!({"version":"ctp2-legacy-cell-exact-health-v1","current":3.25_f64});
            }
            3_u8 => {
                unit.facts["health"] = json!(7_u8);
                unit.facts["native_health"] =
                    json!({"version":"ctp2-source-unit-health-v1","current":6.5_f64});
            }
            4_u8 => {
                unit.facts.as_object_mut().expect("facts").remove("health");
                unit.facts
                    .as_object_mut()
                    .expect("facts")
                    .remove("max_health");
            }
            5_u8 => unit.facts["health"] = json!(0_u8),
            6_u8 => {
                unit.facts["health"] = json!(1_u8);
                unit.facts["max_health"] = json!(4_u8);
            }
            _ => unit.facts["health"] = json!(9_u8),
        }
    }
    if variant == 7_u8 {
        for index in 4_u8..12_u8 {
            let mut unit = projection.units[0_usize].clone();
            unit.id = format!("added-{index}");
            projection.units.push(unit);
        }
    }
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    state.popups.clear();
    state
}
/// Public exact own facts, not an invented hidden roster or a local movement rule.
fn fixture() -> GameState {
    let tiles = (14_u16..16_u16)
        .flat_map(|y| {
            (14_u16..17_u16).map(
                move |x| json!({"id":format!("t{x}-{y}"),"x":x,"y":y,"terrain":"TERRAIN_PLAINS"}),
            )
        })
        .collect::<Vec<_>>();
    let units=(0_u16..4_u16).map(|index|json!({"id":format!("warrior-{index}"),"owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":format!("t{}-{}",14_u16.saturating_add(index.rem_euclid(2_u16)),14_u16.saturating_add(index.div_euclid(2_u16))),"movement":100_i16,"max_movement":100_i16,"health":10_u8,"max_health":10_u8})).collect::<Vec<_>>();
    let projection:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"me","players":[{"id":"me","color_index":0_u8}],"world":{"width":32_u16,"height":24_u16,"coordinate_system":"cartesian","wrap_x":false,"wrap_y":false},"tiles":tiles,"units":units})).expect("current sparse own visibility");
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    state.popups.clear();
    state
}
