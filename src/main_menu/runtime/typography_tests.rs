//! Shell typography follows inherited LDL faces, not one bold font everywhere.
use super::text::MenuFontCache;
use super::typography::ShellTypography;
use std::path::Path;

#[test]
fn menu_text_retains_actual_uploads_across_frames_and_physical_destinations() {
    let result=crate::gameplay::runtime::test_support::with_canvas((800_u32,600_u32),|canvas| {
        let _cache=crate::display::text_cache::Scope::for_memory_test(canvas);
        let ttf=sdl2::ttf::init().map_err(|error|error.to_string())?;
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let mut fonts=MenuFontCache::new(Some(&ttf),&root);
        let font=fonts.font_for_point_size(13_u16).standard().ok_or("menu font")?;
        let rect=crate::main_menu::MenuRect::new(20_i32,20_i32,200_u32,40_u32);
        for _frame in 0_u8..3_u8 {
            super::text::draw_centered_text(canvas,Some(font),&rect,"Multiplayer").map_err(|error|error.to_string())?;
            super::text::draw_text_at(canvas,Some(font),&rect,"Multiplayer").map_err(|error|error.to_string())?;
            assert_eq!(crate::display::text_cache::entries_for_test(),1_usize,"centered and positioned labels reuse the exact same GPU raster across menu frames");
        }
        Ok(())
    });
    assert!(result.is_ok(),"menu GPU upload lifetime: {result:?}");
}

#[test]
fn display_mode_shell_fonts_reuse_the_original_graphics_checkbox_template() {
    let typography = ShellTypography::parse(&[r#"
        GRAPHICS_CHECKBOX { string fontname "timesbd.ttf" int fontsize 10 }
        GraphicsWindow { int widthpix 680 }
    "#]).expect("source template");
    for (_, name) in crate::config::ctp2_options::Ctp2DisplayMode::CHOICES {
        let face = typography.face("GraphicsWindow", name).expect("extension inherits checkbox, not bare Arial12 fallback");
        assert_eq!(face.name, "timesbd.ttf", "same source face");
        assert_eq!(face.points, 10_u16, "same source points");
    }
    assert_eq!(typography.face("GraphicsWindow","ShowFpsButton").map(|face|(face.name.as_str(),face.points)),Some(("timesbd.ttf",10_u16)),"FPS extension inherits the checkbox face, not incidental fallback typography");
}

/// Original title and control templates differ in weight even within one screen.
#[test]
fn shell_font_faces_follow_source_inheritance_and_keep_control_identity() {
    let parsed = ShellTypography::parse(&[r#"
        template Standard { string fontname "timesbd.ttf" int fontsize 10 }
        template GreyTitle { string fontname "times.ttf" int fontsize 14 }
        SPNewGameWindow {
            CivilizationLabel:GreyTitle { }
            TribeButton:Standard { }
            Name:Standard { }
        }
        SoundWindow {
            Name:GreyTitle { }
            SFXName:Standard { }
        }
    "#]);
    assert!(parsed.is_ok(), "valid inherited source fonts");
    let typography = parsed.unwrap_or_default();
    assert_eq!(
        typography
            .face("SPNewGameWindow", "CivilizationLabel")
            .map(|face| face.name.as_str()),
        Some("times.ttf"),
        "regular Times title, not bold button font"
    );
    assert_eq!(
        typography
            .face("SPNewGameWindow", "Name")
            .map(|face| face.name.as_str()),
        Some("timesbd.ttf"),
        "same local Name identifier is a different control"
    );
    assert_eq!(
        typography
            .face("SoundWindow", "Name")
            .map(|face| face.name.as_str()),
        Some("times.ttf"),
        "screen-local title identity"
    );
    assert_eq!(
        typography
            .face("SoundWindow", "SFXName")
            .map(|face| face.name.as_str()),
        Some("timesbd.ttf"),
        "ordinary option label remains bold"
    );
    assert!(
        typography.face("SoundWindow", "removed").is_none(),
        "unknown controls use explicit standard fallback"
    );
}

/// Same-family controls still retain their distinct inherited point sizes.
#[test]
fn shell_font_sizes_follow_source_nodes_without_flattening() {
    let parsed = ShellTypography::parse(&[r#"
        template Standard { string fontname "timesbd.ttf" int fontsize 10 }
        SPNewGameWindow {
            Button:Standard { }
            Title:Standard { int fontsize 16 }
            Header { string fontname "times.ttf" int fontsize 8 }
        }
    "#]);
    assert!(parsed.is_ok(), "valid original point sizes");
    let typography = parsed.unwrap_or_default();
    for (control, points) in [("Button", 10_u16), ("Title", 16_u16), ("Header", 8_u16)] {
        assert_eq!(
            typography
                .face("SPNewGameWindow", control)
                .map(|face| face.points),
            Some(points),
            "inherit source size, not a uniform menu font: {control}"
        );
    }
    assert_eq!(
        typography.keys().len(),
        3_usize,
        "same face/different sizes are distinct cache keys"
    );
}

/// Installed data is read-only; the production cache must paint distinct faces.
#[test]
fn shell_font_cache_uses_actual_source_title_and_button_faces() {
    let result = super::with_sdl_test_lock(|| check_source_cache().map_err(super::runtime_error));
    assert!(
        result.is_ok(),
        "production source shell typography: {result:?}"
    );
}

/// Actual font handles and metrics remain owned by the source-sized session cache.
fn check_source_cache() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let context = sdl2::ttf::init().map_err(|error| error.to_string())?;
    let mut cache = MenuFontCache::new(Some(&context), &root);
    let fonts = cache.font_for_point_size(10_u16);
    let title = fonts
        .control("SPNewGameWindow", "CivilizationLabel")
        .ok_or_else(|| "missing source title font".to_owned())?;
    let button = fonts
        .control("SPNewGameWindow", "TribeButton")
        .ok_or_else(|| "missing source button font".to_owned())?;
    if core::ptr::eq(title, button) {
        return Err("production title still borrows the bold button face".to_owned());
    }
    let regular_style = title
        .face_style_name()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bold_style = button
        .face_style_name()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if regular_style.contains("bold") || !bold_style.contains("bold") {
        return Err("actual font weight does not match original title/button templates".to_owned());
    }
    let expected_title = context.load_font(cache_path("times.ttf")?, 18_u16)?;
    let expected_button = context.load_font(cache_path("timesbd.ttf")?, 13_u16)?;
    for (actual, expected) in [(title, &expected_title), (button, &expected_button)] {
        if actual.size_of("CIVILIZATION").ok() != expected.size_of("CIVILIZATION").ok() {
            return Err("native shell size differs from source points at 96 DPI".to_owned());
        }
    }
    let first_title_width = title
        .size_of("CIVILIZATION")
        .map_err(|error| error.to_string())?
        .0;
    let same_size = cache.font_for_point_size(10_u16);
    let cached_width = same_size
        .control("SPNewGameWindow", "CivilizationLabel")
        .and_then(|font| font.size_of("CIVILIZATION").ok())
        .map(|size| size.0);
    if cached_width != Some(first_title_width) {
        return Err("unchanged menu size lost its source font metrics".to_owned());
    }
    let doubled = cache.font_for_point_size(20_u16);
    let expected_doubled = context.load_font(cache_path("times.ttf")?, 36_u16)?;
    let doubled_size = doubled
        .control("SPNewGameWindow", "CivilizationLabel")
        .and_then(|font| font.size_of("CIVILIZATION").ok());
    if doubled_size != expected_doubled.size_of("CIVILIZATION").ok() {
        return Err("source point size did not follow the existing viewport scale".to_owned());
    }
    Ok(())
}

/// Resolve the same installed font policy without copying or changing files.
fn cache_path(name: &str) -> Result<std::path::PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    crate::fonts::find(Some(&root), name, false, false)
        .map(|resolved| resolved.0)
        .ok_or_else(|| format!("missing installed face: {name}"))
}

/// Duplicate nested names must not borrow an unrelated sibling's font.
#[test]
fn shell_font_faces_keep_synthetic_styles_and_reject_ambiguous_names() {
    let parsed = ShellTypography::parse(&[r#"
        OptionsWindow {
            Styled { string fontname "arial.ttf" bool boldfont true bool italicfont true }
            Left { Name { string fontname "times.ttf" } }
            Right { Name { string fontname "arial.ttf" } }
        }
    "#]);
    assert!(parsed.is_ok(), "valid explicit source styles");
    let typography = parsed.unwrap_or_default();
    assert_eq!(
        typography.face("OptionsWindow", "Styled").map(|face| (
            face.bold,
            face.italic,
            face.name.as_str()
        )),
        Some((true, true, "arial.ttf")),
        "preserve source family, weight and slant"
    );
    assert!(
        typography.face("OptionsWindow", "Name").is_none(),
        "ambiguous sibling is not a source style match"
    );
}
