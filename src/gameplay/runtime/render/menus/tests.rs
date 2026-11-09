//! Actual retained header pixels from server-shaped receipts; no files/services.
use crate::gameplay::{
    model::GameState,
    runtime::{
        Camera, MovementInputState, render, test_support::with_canvas, textures::GameplayTextures,
    },
    server::ServerProjection,
    ui_model::InGameUiModel,
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::Canvas,
    video::Window,
};
use std::path::Path;

/// Independent reference repaint of the original resource field and expected
/// received text. Preserve native state so the next actual frame may stay cached.
fn expected_counter(
    canvas: &mut Canvas<Window>,
    textures: &GameplayTextures<'_>,
    rect: Rect,
    text: &str,
) -> Result<Vec<u8>, String> {
    let color = canvas.draw_color();
    let blend = canvas.blend_mode();
    super::tiled_ui(canvas, textures, "uptb02.rim", rect).map_err(|error| error.to_string())?;
    let cap = textures
        .ui_texture("uptb03.rim")
        .ok_or("source cap")?
        .query();
    super::draw_art(
        canvas,
        textures,
        "uptb03.rim",
        rect.right()
            .saturating_sub(i32::try_from(cap.width).map_err(|error| error.to_string())?),
        0_i32,
    )
    .map_err(|error| error.to_string())?;
    super::draw_centered_text(
        canvas,
        None,
        text,
        rect,
        Color::RGB(50_u8, 50_u8, 50_u8),
        false,
    )
    .map_err(|error| error.to_string())?;
    let pixels = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
    canvas.set_draw_color(color);
    canvas.set_blend_mode(blend);
    Ok(pixels)
}

/// Direct source `ctp2_MenuBar::AddChild` right-pack order, using installed intrinsic icon widths
/// rather than any frontend value/descriptor to select expected monetary fields.
fn balance_rects(textures: &GameplayTextures<'_>) -> Result<(Rect, Rect), String> {
    let width = |name: &str| {
        textures
            .ui_texture(name)
            .and_then(|texture| i32::try_from(texture.query().width).ok())
            .ok_or_else(|| format!("missing source icon {name}"))
    };
    let before_pw = 800_i32
        .saturating_sub(36_i32)
        .saturating_sub(width("upic36.rim")?)
        .saturating_sub(36_i32)
        .saturating_sub(width("upic35.rim")?);
    let pw = Rect::new(before_pw.saturating_sub(82_i32), 0_i32, 82_u32, 24_u32);
    let gold = Rect::new(
        pw.x()
            .saturating_sub(width("upic33.rim")?)
            .saturating_sub(82_i32),
        0_i32,
        82_u32,
        24_u32,
    );
    Ok((gold, pw))
}

/// Gold/PW are balances, never city yields, queued cost, statistics or an inferred
/// foreign account. Explicit omitted zeros inside present diplomacy are valid;
/// an absent own-nation envelope is NOT a projected zero balance.
#[test]
fn retained_gold_and_public_works_follow_receipts_and_missing_nation_is_unavailable() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let mut textures =
            GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let ui = InGameUiModel::default();
        let input = MovementInputState::default();
        let (gold, pw) = balance_rects(&textures)?;
        for (revision, viewer, nation, expected_gold, expected_pw) in [
            (
                1_i64,
                "me",
                serde_json::json!({"gold":17_i32,"public_works":23_i32}),
                "17",
                "23",
            ),
            (
                2_i64,
                "me",
                serde_json::json!({"public_works":7_i32}),
                "0",
                "7",
            ),
            (3_i64, "me", serde_json::json!({"gold":101_i32}), "101", "0"),
            (4_i64, "me", serde_json::json!({}), "0", "0"),
            (4_i64, "me", serde_json::Value::Null, "---", "---"),
            (
                5_i64,
                "another-owner",
                serde_json::json!({"gold":41_i32,"public_works":59_i32}),
                "41",
                "59",
            ),
        ] {
            let mut wire = serde_json::json!({"revision":revision,"turn":1_u32,"contract":{"version":2_u32},"viewer_player_id":viewer,"players":[{"id":viewer,"color_index":1_u8},{"id":"foreign","color_index":2_u8}],"world":{"min_x":0_i32,"min_y":0_i32,"width":8_i32,"height":8_i32,"wrap_x":false,"wrap_y":false},"city_reports":[{"city_id":"other","owner_id":viewer,"tile_id":"elsewhere","turn":0_u32,"effects":[{"id":"income","kind":"yield_gold","value":9999_i32}]}],"statistics":[{"turn":0_u32,"score":8888_i32,"city_count":3_u32,"unit_count":4_u32,"population":5_u64}]});
            if !nation.is_null() {
                wire["diplomacy"] = nation;
                wire["diplomacy"]["government_id"] = serde_json::json!("GOVERNMENT_ANARCHY");
            }
            let received: ServerProjection =
                serde_json::from_value(wire).map_err(|error| error.to_string())?;
            let mut state = GameState::from_server_projection(&received, 1_u8, 1_u64);
            state.popups.clear();
            let camera = Camera::centered_on_selected(&state);
            render::draw_frame(canvas, &mut textures, &state, &ui, &camera, &input, None)
                .map_err(|error| error.to_string())?;
            for (rect, text) in [(gold, expected_gold), (pw, expected_pw)] {
                let actual = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
                let expected = expected_counter(canvas, &textures, rect, text)?;
                if actual != expected {
                    return Err(format!(
                        "receipt{revision} monetary field {rect:?} does not display {text}"
                    ));
                }
            }
        }
        for malformed in [
            serde_json::json!({"gold":"foreign-account"}),
            serde_json::json!({"gold":null}),
            serde_json::json!({"public_works":[]}),
        ] {
            if serde_json::from_value::<ServerProjection>(
                serde_json::json!({"diplomacy":malformed}),
            )
            .is_ok()
            {
                return Err(
                    "malformed balances must fail deserialization, not become zero".to_owned(),
                );
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "actual retained monetary readouts: {result:?}"
    );
}

/// Actual public aggregate drives original inset pixels, never hidden tile sums.
#[test]
fn public_pollution_meter_uses_scoped_signed_level_and_explicit_status() {
    let result = with_canvas((800_u32,600_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32,600_u32));
        let creator = canvas.texture_creator();
        let textures = GameplayTextures::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2"), &creator, true).map_err(|error|error.to_string())?;
        for mode in 0_u8..14_u8 {
            let mut observation = serde_json::json!({"version":"ctp2-public-global-pollution-v1","revision":17_i64,"turn":4_u32,"rules_hash":"pin","status":"available","level":50_i64,"next_trigger":100_i64});
            match mode {
                1 => observation["level"] = serde_json::json!(0_i64),
                2 => observation["level"] = serde_json::json!(-50_i64),
                3 => observation["level"] = serde_json::json!(200_i64),
                4 => observation["next_trigger"] = serde_json::json!(0_i64),
                5 => observation["level"] = serde_json::json!(null),
                6 => observation["revision"] = serde_json::json!(16_i64),
                7 => observation["turn"] = serde_json::json!(3_u32),
                8 => observation["rules_hash"] = serde_json::json!("other"),
                9 => observation["version"] = serde_json::json!("future"),
                10 => observation["status"] = serde_json::json!("disabled"),
                11 => observation["status"] = serde_json::json!("unavailable"),
                12 => observation["status"] = serde_json::json!("future"),
                13 => { observation["level"] = serde_json::json!(i64::MAX); observation["next_trigger"] = serde_json::json!(1_i64); }
                _ => {}
            }
            let received:ServerProjection=serde_json::from_value(serde_json::json!({"revision":17_i64,"turn":4_u32,"rules":{"content_hash":"pin"},"global_pollution":observation})).map_err(|error|error.to_string())?;
            let state=GameState::from_server_projection(&received,1_u8,1_u64);
            super::draw_resources(canvas,&textures,&state,None).map_err(|error|error.to_string())?;
            let rect=Rect::new(768_i32,5_i32,26_u32,14_u32);
            let actual=canvas.read_pixels(Some(rect),PixelFormatEnum::RGBA32)?;
            canvas.set_draw_color(Color::BLACK); canvas.fill_rect(rect)?;
            let red=match mode { 0=>13_u32,3|13=>26_u32,_=>0_u32 };
            if red>0_u32 { canvas.set_draw_color(Color::RGB(255_u8,0_u8,0_u8)); canvas.fill_rect(Rect::new(768_i32,5_i32,red,14_u32))?; }
            let marker=match mode { 0..=3|13=>None,10=>Some("OFF"),_=>Some("---") };
            if let Some(marker)=marker { super::draw_centered_text(canvas,None,marker,Rect::new(764_i32,0_i32,36_u32,24_u32),Color::WHITE,false).map_err(|error|error.to_string())?; }
            let expected=canvas.read_pixels(Some(rect),PixelFormatEnum::RGBA32)?;
            if actual!=expected {return Err(format!("pollution source meter mode {mode} mismatches"));}
        }
        Ok(())
    });
    assert!(result.is_ok(),"public meter pixels: {result:?}");
}

/// Legacy visibility schema has no global pollution level/next-trigger pair.
/// Observed tile pollution or static rules cannot become a false zero meter.
#[test]
fn pollution_without_global_authority_is_visibly_unavailable_not_a_zero_bar() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _scope = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        let textures =
            GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let received:ServerProjection=serde_json::from_value(serde_json::json!({"revision":1_i64,"turn":1_u32,"contract":{"version":2_u32},"viewer_player_id":"me","tiles":[{"id":"known","x":0_u16,"y":0_u16,"pollution":1_i32}],"rules":{"pollution_model":{"population_start":3_i32,"population_ratio":10_i32,"production_start":4_i32,"production_ratio":50_i32}},"diplomacy":{}})).map_err(|error|error.to_string())?;
        let state = GameState::from_server_projection(&received, 1_u8, 1_u64);
        super::draw_resources(canvas, &textures, &state, None)
            .map_err(|error| error.to_string())?;
        let rect = Rect::new(768_i32, 5_i32, 26_u32, 14_u32);
        let actual = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
        canvas.set_draw_color(Color::BLACK);
        canvas.fill_rect(rect)?;
        super::draw_centered_text(
            canvas,
            None,
            "---",
            Rect::new(764_i32, 0_i32, 36_u32, 24_u32),
            Color::WHITE,
            false,
        )
        .map_err(|error| error.to_string())?;
        let expected = canvas.read_pixels(Some(rect), PixelFormatEnum::RGBA32)?;
        if actual != expected {
            return Err(
                "unavailable global pollution is currently painted as known zero".to_owned(),
            );
        }
        Ok(())
    });
    assert!(result.is_ok(), "honest pollution availability: {result:?}");
}
