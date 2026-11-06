//! Native Research words must use the hypertext pane clip, not the hit rectangle.
use crate::gameplay::{
    assets::layout::LayoutBook,
    model::GameState,
    runtime::{fonts::ManagementFonts, test_support::with_canvas, textures::GameplayTextures},
    ui_model::management::{ManagementUi, ManagerKind, typography::SourceFont},
};
use sdl2::{pixels::{Color, PixelFormatEnum}, rect::Rect};
use serde_json::json;
use std::path::Path;

/// Real source controls, source fonts, actual generated Gives/completion words,
/// and no lower-density substitutions or widened semantic hit rectangles.
#[test]
fn research_words_keep_complete_dense_glyphs_inside_original_hypertext_panes() {
    let result = with_canvas((1600_u32, 1200_u32), |canvas| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let mut ui = ManagementUi::new(LayoutBook::load(&root).map_err(|error| error.to_string())?).map_err(|error| error.to_string())?;
        let mut state = GameState::new(8_u16, 8_u16, 1_u8, 1_u64);
        state.viewer = Some(serde_json::from_value(json!({"revision":1_i64,"turn":1_u32,"research":{"available":["ADVANCE_MASONRY"],"target_id":"ADVANCE_MASONRY"}})).map_err(|error| error.to_string())?);
        ui.open(ManagerKind::Research, &state, None);
        ui.view.as_mut().ok_or("research")?.selections.insert("research-completed".to_owned(), "ADVANCE_BALLISTICS".to_owned());
        let context = sdl2::ttf::init().map_err(|error| error.to_string())?;
        let fonts = ManagementFonts::load_measured(&context, &mut ui).map_err(|error| error.to_string())?;
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::with_creator_for_test(&creator);
        let widgets = ui.widgets(&state);
        for scale in [1.0_f32, 2.0_f32] {
            canvas.set_scale(scale, scale)?;
            for (path, label) in [("Background.GlStats", "Aqueduct"), ("Background.Message", "discovered"), ("Background.Message", "Ballistics")] {
                let source_word = widgets.iter().find(|widget| widget.id.starts_with(&format!("{path}/word-")) && widget.label == label).ok_or_else(|| format!("missing original word {label}"))?;
                let pane = widgets.iter().find(|widget| widget.id == path).ok_or("source pane")?;
                let field = |name| pane.node.field(name).ok_or("source content extent");
                let clip = Rect::new(field("list-content-x")?.parse::<i32>().map_err(|error| error.to_string())?, field("list-content-y")?.parse::<i32>().map_err(|error| error.to_string())?, field("list-content-width")?.parse::<u32>().map_err(|error| error.to_string())?, field("list-content-height")?.parse::<u32>().map_err(|error| error.to_string())?);
                let font = fonts.get(&SourceFont::from_node(&source_word.node)).ok_or("source word font")?;
                assert_eq!(source_word.rect.width, font.size_of(&source_word.label).map_err(|error| error.to_string())?.0, "semantic word advance is not widened to hide the rendering defect");
                for edge in [false, true] {
                let mut placed = source_word.clone();
                if edge {
                    placed.rect.x = clip.right().saturating_sub(10_i32);
                    placed.rect.y = clip.bottom().saturating_sub(5_i32);
                }
                let widget = &placed;
                let ancestor = Rect::new(0_i32, 0_i32, 570_u32, 500_u32);
                canvas.set_clip_rect(ancestor);
                canvas.set_draw_color(Color::RGB(234_u8, 225_u8, 200_u8));
                canvas.clear();
                super::draw_widget(canvas, &mut textures, widget, Some(font)).map_err(|error| error.to_string())?;
                let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                canvas.set_draw_color(Color::RGB(234_u8, 225_u8, 200_u8));
                canvas.clear();
                assert_eq!(canvas.clip_rect(), Some(ancestor), "word painting restores the caller's clip");
                canvas.set_clip_rect(clip.intersection(ancestor));
                super::labels::draw(canvas, widget, Some(font)).map_err(|error| error.to_string())?;
                canvas.set_clip_rect(None);
                let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                assert_eq!(actual.iter().zip(&expected).position(|(left, right)| left != right), None, "complete original word {label} at density {scale}, edge={edge}, without per-hit-box clipping or parent-pane escape");
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "original Research glyph clips: {result:?}");
}
