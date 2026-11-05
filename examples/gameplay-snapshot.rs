//! Lossless original-art preview: no live server, settings writes or intro.
//!
//! `cargo run --example gameplay-snapshot -- ctp2 images/gameplay.png 640 480 [Options|none] [terrain]`

use ctp_client::gameplay::runtime::snapshot::render_preview_scene_scaled;
use ctp_client::config::ctp2_options::ui_scale::UiScale;
use ctp_client::gameplay::runtime::snapshot::scene::PreviewScene;
use ctp_client::gameplay::ui_model::{ControlPanelTab, MenuCategory, management::ManagerKind};
use std::error::Error;
use std::path::Path;

/// Captures the real renderer at a requested size and optional accessible menu title.
fn main() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<String> = std::env::args().skip(1_usize).collect();
    let scale=args.iter().find_map(|arg|arg.strip_prefix("--ui-scale=")).map(|value|->Result<UiScale,Box<dyn Error>> {UiScale::from_percent(value.parse::<u16>()?).ok_or_else(||"UI scale must be 25..200 percent in quarter steps".into())}).transpose()?.unwrap_or_default();
    args.retain(|arg|!arg.starts_with("--ui-scale="));
    let root = args.first().map_or("ctp2", String::as_str);
    let output = args
        .get(1_usize)
        .map_or("images/gameplay.png", String::as_str);
    let width = args
        .get(2_usize)
        .map_or(Ok(640_u32), |value| value.parse::<u32>())?;
    let height = args
        .get(3_usize)
        .map_or(Ok(480_u32), |value| value.parse::<u32>())?;
    let menu = args
        .get(4_usize)
        .filter(|label| !label.eq_ignore_ascii_case("none"))
        .map(|label| {
            [
                MenuCategory::Civilization,
                MenuCategory::Cities,
                MenuCategory::Units,
                MenuCategory::Diplomacy,
                MenuCategory::Info,
                MenuCategory::Options,
            ]
            .into_iter()
            .find(|category| category.title().eq_ignore_ascii_case(label))
            .ok_or("unknown menu title; use Empire, Cities, Units, Diplomacy, Stats or Options")
        })
        .transpose()?;
    let scene = match args.get(5_usize).map(String::as_str) {
        Some("battle-death")=>PreviewScene::BattleDeath {elapsed_ms:args.get(6_usize).map_or(Ok(750_u64),|value|value.parse::<u64>())?},
        Some("battle-formation")=>PreviewScene::BattleFormation {elapsed_ms:args.get(6_usize).map_or(Ok(300_u64),|value|value.parse::<u64>())?},
        Some("battle"|"battle-finished")=>PreviewScene::Battle {elapsed_ms:args.get(6_usize).map_or(Ok(300_u64),|value|value.parse::<u64>())?,finished:args.get(5_usize).is_some_and(|name|name=="battle-finished")},
        Some("motion") => PreviewScene::Motion {
            direction: args
                .get(6_usize)
                .map_or(Ok(3_u8), |value| value.parse::<u8>())?,
            quarter: args
                .get(7_usize)
                .map_or(Ok(2_u8), |value| value.parse::<u8>())?,
        },
        Some(name) if name.starts_with("panel-") => PreviewScene::Panel {
            tab: match name {
                "panel-empire" => ControlPanelTab::Domestic,
                "panel-city" | "panel-city-empty" => ControlPanelTab::City,
                "panel-msgs" => ControlPanelTab::Messages,
                "panel-tile" => ControlPanelTab::TileImprovements,
                _ => return Err("unknown panel scene".into()),
            },
            populated: name != "panel-city-empty",
        },
        Some("terrain") => PreviewScene::Terrain,
        Some("stack") => PreviewScene::Stack,
        Some("context") => PreviewScene::Context,
        Some("info") => PreviewScene::TerrainInfo,
        Some("city-chooser") => PreviewScene::CityChooser,
        Some("chart") => PreviewScene::PopulatedManager {
            kind: ManagerKind::Library,
            chart: true,
        },
        Some(name) if name.ends_with("-populated") => name
            .strip_suffix("-populated")
            .and_then(ManagerKind::from_name)
            .map_or(PreviewScene::Generated, |kind| {
                PreviewScene::PopulatedManager { kind, chart: false }
            }),
        name => name
            .and_then(ManagerKind::from_name)
            .map_or(PreviewScene::Generated, PreviewScene::Manager),
    };
    let mut frame = render_preview_scene_scaled(Path::new(root), (width, height), menu, scene, scale)?;
    frame.save_png(Path::new(output))?;
    println!("Saved {output} ({width}×{height}); deterministic preview, not a live game");
    Ok(())
}
