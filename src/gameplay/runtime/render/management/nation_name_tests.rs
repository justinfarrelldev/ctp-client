//! Native row name rendering uses public civilization metadata, not account IDs.
use crate::gameplay::{
    assets::layout::LayoutBook,
    model::GameState,
    runtime::{fonts::ManagementFonts, test_support::with_canvas, textures::GameplayTextures},
    server::ServerProjection,
    ui_model::management::{ManagementUi, ManagerKind, typography::SourceFont},
};
use sdl2::pixels::{Color, PixelFormatEnum};
use serde_json::json;
use std::path::Path;

#[test]
fn diplomacy_nation_column_pixels_match_original_localized_country_at_unchanged_bounds() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let projection: ServerProjection = serde_json::from_value(json!({"revision":6_i64,"turn":2_u32,"players":[{"id":"account-682","civilization_id":"GREEK"}],"diplomacy":{"relations":[{"target_player_id":"account-682","treaty":"hotwar"}]}})).map_err(|error| error.to_string())?;
        let mut state = GameState::from_server_projection(&projection, 3_u8, 1_u64);
        state.popups.clear();
        let mut ui = ManagementUi::new(LayoutBook::load(&root).map_err(|error| error.to_string())?).map_err(|error| error.to_string())?;
        ui.open(ManagerKind::Diplomacy, &state, None);
        let context = sdl2::ttf::init().map_err(|error| error.to_string())?;
        let fonts = ManagementFonts::load_measured(&context, &mut ui).map_err(|error| error.to_string())?;
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let actual = ui.widgets(&state).into_iter().find(|widget| widget.id == "DiplomacyTabs.Intelligence.TabPanel.List/account-682/cell/Nation").ok_or("source Nation column")?;
        let font = fonts.get(&SourceFont::from_node(&actual.node)).ok_or("source nation font")?;
        let mut expected = actual.clone();
        expected.label = ui.book.label("GREEK_COUNTRY_NAME").to_owned();
        canvas.set_draw_color(Color::RGB(240_u8, 230_u8, 210_u8));
        canvas.clear();
        super::draw_widget(canvas, &mut textures, &expected, Some(font)).map_err(|error| error.to_string())?;
        let reference = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        canvas.clear();
        super::draw_widget(canvas, &mut textures, &actual, Some(font)).map_err(|error| error.to_string())?;
        let received = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        assert_eq!(received.iter().zip(&reference).position(|(left, right)| left != right), None, "all Nation text pixels at original source bounds, no ID label or geometry change");
        let mut interface = crate::gameplay::ui_model::InGameUiModel { management: ui, ..crate::gameplay::ui_model::InGameUiModel::default() };
        let mut camera = crate::gameplay::runtime::Camera::for_test_identity();
        let mut movement = crate::gameplay::runtime::MovementInputState::default();
        let event = sdl2::event::Event::MouseButtonDown { timestamp: 0_u32, window_id: 0_u32, which: 0_u32, mouse_btn: sdl2::mouse::MouseButton::Left, clicks: 1_u8, x: actual.rect.x.saturating_add(2_i32), y: actual.rect.y.saturating_add(2_i32) };
        assert!(crate::gameplay::runtime::handle_event(&event, &mut state, &mut interface, &mut camera, &mut movement, None).is_none(), "native semantic-resolved name cell is view-only");
        assert_eq!(interface.management.view.as_ref().ok_or("manager")?.selections.get("contact").map(String::as_str), Some("account-682"), "clicking Greece selects its opaque identity, not country text or a neighbor");
        Ok(())
    });
    assert!(result.is_ok(), "native diplomacy country label: {result:?}");
}
