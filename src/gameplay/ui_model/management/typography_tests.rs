//! Source font choices/metrics are data, independently testable without SDL or files.

use super::typography::{FontMetrics, SourceFont};
use super::{ManagementUi,ManagerKind};
use crate::gameplay::assets::library::{LibraryArticle,LibraryDocument,LibrarySection};
use alloc::{sync::Arc,collections::BTreeMap};
use core::cell::RefCell;
use crate::gameplay::assets::layout::{LayoutBook, LayoutNode};

#[test]
fn source_points_use_original_96_dpi_and_do_not_turn_regular_headers_into_bold_body_text() {
    let mut node = LayoutNode::default();
    node.fields
        .insert("fontname".to_owned(), "times.ttf".to_owned());
    node.fields.insert("fontsize".to_owned(), "8".to_owned());
    let header = SourceFont::from_node(&node);
    assert_eq!(header.name, "times.ttf", "actual regular source family");
    assert_eq!(header.pixel_size(), 10_u16, "original 96-dpi 8-point font");
    let body = SourceFont::default();
    assert_eq!(body.pixel_size(), 13_u16, "10-point body");
    node.fields.insert("fontsize".to_owned(), "14".to_owned());
    assert_eq!(
        SourceFont::from_node(&node).pixel_size(),
        18_u16,
        "14-point title"
    );
}

/// Bare AUI controls use the engine default, not the standard LDL template.
#[test]
fn source_font_missing_attributes_use_original_aui_defaults() {
    let key = SourceFont::from_node(&LayoutNode::default());
    assert_eq!(key.name, "arial.ttf", "aui_TextBase default filename");
    assert_eq!(key.points, 12_u16, "aui_TextBase default point size");
    assert_eq!(key.pixel_size(), 16_u16, "12 source points at 96 DPI");
    assert!(!key.bold && !key.italic, "no synthetic style without source flags");
}

/// Runtime-created map fonts must respect installed table values and safe defaults.
#[test]
fn map_font_table_preserves_literal_variant_and_rejects_invalid_point_sizes() {
    let parsed = LayoutBook::parse(&[r#"
        TiledMapFontStringTable { string string0 "ariali.ttf" string string1 "11" }
    "#]);
    assert!(parsed.is_ok(), "valid injected map table");
    let variant = SourceFont::tiled_map(&parsed.unwrap_or_default());
    assert_eq!(
        variant.name, "ariali.ttf",
        "keep actual installed variant face"
    );
    assert_eq!(
        variant.points, 11_u16,
        "keep actual installed variant points"
    );
    for invalid in ["0", "-1", "bad", "70000"] {
        let source = format!("TiledMapFontStringTable {{ string string1 \"{invalid}\" }}");
        let book = LayoutBook::parse(&[&source]).unwrap_or_default();
        let fallback = SourceFont::tiled_map(&book);
        assert_eq!(
            fallback.name, "arialbd.ttf",
            "missing face uses released map default"
        );
        assert_eq!(
            fallback.points, 9_u16,
            "invalid size uses released map default"
        );
    }
    assert_eq!(
        SourceFont::tiled_map(&LayoutBook::default()).points,
        9_u16,
        "absent table preserves original map default"
    );
}

/// No installed files: literal catalog content and unrelated source control styles.
fn catalog_ui()->ManagementUi {
    let mut ui=ManagementUi::default();
    Arc::make_mut(&mut ui.library.catalog).articles.insert("UNIT_TEST".to_owned(),LibraryArticle {id:"UNIT_TEST".to_owned(),sections:BTreeMap::from([(LibrarySection::Gameplay,LibraryDocument::parse("AVATAR café AVATAR"))])});ui
}
/// Synthetic inherited source node, never a native face/file.
fn text_node(name:&str,points:u16)->LayoutNode {LayoutNode {name:name.to_owned(),fields:BTreeMap::from([("fontname".to_owned(),"synthetic.ttf".to_owned()),("fontsize".to_owned(),points.to_string())]),..LayoutNode::default()}}

#[test]
fn source_word_measurements_follow_article_consumers_not_unrelated_control_styles() {
    let mut ui=catalog_ui();let article=text_node("ItemDescription",11_u16);let expected=SourceFont::from_node(&article);
    Arc::make_mut(&mut ui.layouts).insert(ManagerKind::Build,LayoutNode {children:vec![article],..LayoutNode::default()});
    Arc::make_mut(&mut ui.layouts).insert(ManagerKind::Graphics,text_node("UnrelatedControl",47_u16));
    let words=RefCell::new(Vec::new());ui.measure_source_fonts(|font,text|{if text.chars().count()>1_usize {words.borrow_mut().push((font.clone(),text.to_owned()));}777_u32},|_font|19_u32);
    assert_eq!(*words.borrow(),vec![(expected.clone(),"AVATAR".to_owned()),(expected.clone(),"café".to_owned())],"whole-word kerning belongs ONLY to actual article consumers, deduplicated once each");
    let metrics=ui.font_metrics.get(&expected).expect("current actual article style");
    assert_eq!(metrics.width("AVATAR"),777_u32,"do not replace actual native whole-word kerning with glyph sums");assert_eq!(metrics.width("é"),777_u32,"all original non-ASCII article glyphs remain measured");
    assert!(ui.font_metrics.values().all(|style|style.line_height==19_u32&&style.words.contains_key("7")),"every source control retains its exact line height and numeric glyph fallback");
}

#[test]
fn every_bound_article_style_keeps_exact_words_after_source_style_mutation() {
    let mut ui=catalog_ui();let mut styles=Vec::new();
    for (kind,paths) in [(ManagerKind::Build,&["ItemDescription"][..]),(ManagerKind::Science,&["CurrentResearch.Description"][..]),(ManagerKind::Research,&["Background.Message","Background.GlStats"][..]),(ManagerKind::Library,&["RequirementsText","VariablesText","Tabs.Gameplay.TabPanel.GameplayText","Tabs.Historical.TabPanel.HistoricalText"][..])] {
        let mut root=LayoutNode::default();for path in paths {let points=20_u16.saturating_add(u16::try_from(styles.len()).expect("bounded styles"));let mut node=&mut root;let parts:Vec<_>=path.split('.').collect();for part in &parts {if !node.children.iter().any(|child|child.name==*part){node.children.push(LayoutNode {name:(*part).to_owned(),..LayoutNode::default()});}node=node.children.iter_mut().find(|child|child.name==*part).expect("new existing source child");}*node=text_node(parts.last().expect("nonempty source path"),points);styles.push(SourceFont::from_node(node));}Arc::make_mut(&mut ui.layouts).insert(kind,root);
    }
    ui.measure_source_fonts(|font,_text|u32::from(font.points),|font|u32::from(font.points));let old=Arc::clone(&ui.font_metrics);
    for style in &styles {assert_eq!(old.get(style).expect("actual bound article style").words.get("AVATAR"),Some(&u32::from(style.points)),"every original article/Research binding retains exact whole words");}
    let root=Arc::make_mut(&mut ui.layouts).get_mut(&ManagerKind::Build).expect("Build root");root.children[0_usize].fields.insert("fontsize".to_owned(),"99".to_owned());
    ui.measure_source_fonts(|font,_text|u32::from(font.points),|font|u32::from(font.points));let updated=SourceFont::from_node(root_node(&ui));
    assert_eq!(ui.font_metrics.get(&updated).expect("changed source face").words.get("AVATAR"),Some(&99_u32),"do not reuse a stale style/path witness after actual source change");
    assert_eq!(old.get(&styles[0_usize]).expect("retained immutable metrics").words.get("AVATAR"),Some(&20_u32),"new measurement never mutates an old UI snapshot");
}
/// Borrow the test's actual changed bound source node.
fn root_node(ui:&ManagementUi)->&LayoutNode {&ui.layouts.get(&ManagerKind::Build).expect("Build root").children[0_usize]}

#[test]
fn measured_style_words_preserve_real_extents_and_numeric_glyph_fallbacks() {
    let mut metrics = FontMetrics::default();
    metrics.words.insert("known".to_owned(), 19_u32);
    metrics.words.insert("1".to_owned(), 3_u32);
    metrics.words.insert("2".to_owned(), 4_u32);
    assert_eq!(
        metrics.width("known"),
        19_u32,
        "actual measured word extent"
    );
    assert_eq!(
        metrics.width("12"),
        7_u32,
        "new authoritative values use measured glyph advances"
    );
}
