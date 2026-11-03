//! Unit names remain localized even when drawing art is unavailable.
use crate::gameplay::{
    assets::layout::LayoutBook,
    model::GameState,
    runtime::{layout::panel_rect, test_support::with_canvas, textures::GameplayTextures},
    server::ServerProjection,
    ui_model::{ControlPanelTab, InGameUiModel, management::ManagementUi},
};
use sdl2::pixels::{Color, PixelFormatEnum};
use serde_json::json;
use std::path::Path;

#[test]
fn samurai_panel_name_uses_localization_even_without_a_drawable_sprite() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let ui = InGameUiModel {
            active_tab: ControlPanelTab::Unit,
            management: ManagementUi::new(
                LayoutBook::load(&root).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?,
            ..InGameUiModel::default()
        };
        let viewer:ServerProjection=serde_json::from_value(json!({"revision":1_i64,"turn":1_u32,"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"plains"}],"units":[{"id":"samurai","owner_id":"human","tile_id":"a","type_id":"UNIT_SWORDSMAN","movement":100_u16}]})).map_err(|error|error.to_string())?;
        let state = GameState::from_server_projection(&viewer, 1_u8, 1_u64);
        let mut textures = GameplayTextures::without_assets_for_test();
        let label = panel_rect(205_i32, 50_i32, 124_u32, 24_u32);
        canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
        canvas.clear();
        super::text::draw_centered_text(
            canvas,
            None,
            "Samurai",
            label,
            Color::RGB(50_u8, 50_u8, 50_u8),
            false,
        )
        .map_err(|error| error.to_string())?;
        let expected = canvas.read_pixels(label, PixelFormatEnum::RGBA32)?;
        canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
        canvas.clear();
        super::panel::draw_panel(canvas, &mut textures, &state, &ui, None)
            .map_err(|error| error.to_string())?;
        let actual = canvas.read_pixels(label, PixelFormatEnum::RGBA32)?;
        if actual != expected {
            return Err("unit title depends on sprite lookup and exposes SWORDSMAN instead of localized Samurai".to_owned());
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "original GetName versus art lookup: {result:?}"
    );
}
