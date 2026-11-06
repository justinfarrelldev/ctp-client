//! Reference-sized presentation contracts, independent of server commands.

use super::{ManagementUi, ManagerKind,ManagerIntent};
use crate::gameplay::assets::layout::LayoutBook;
use crate::gameplay::model::GameState;
use crate::gameplay::server::ServerProjection;
use std::path::Path;

/// Installed read-only art/layout with a deliberately empty authoritative viewer.
fn fixture(kind: ManagerKind) -> (ManagementUi, GameState) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
    let mut ui = ManagementUi::new(LayoutBook::load(&root).expect("installed layout"))
        .expect("manager presentation");
    let state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
    ui.open(kind, &state, None);
    (ui, state)
}

/// User-requested acceleration opt-in must use the same native and accessible
/// descriptor and source switch artwork without moving any authoritative unit.
#[test]
fn camera_acceleration_checkbox_is_default_off_local_and_retained() {
    let (mut ui,state)=fixture(ManagerKind::Graphics);
    assert!(!ui.camera_acceleration.enabled(),"normal camera movement is the default");
    for expected in [false,true] {
        let widgets=ui.widgets(&state);
        let control=widgets.iter().find(|widget|widget.id=="CameraAccelerationButton").expect("source-styled acceleration option");
        assert_eq!(control.selected,expected,"selected art and actual camera policy agree");
        assert_eq!(control.node.field("image0"),Some(if expected {"upbt11u1.tga"}else{"upbt11u0.tga"}),"original Graphics switch art");
        let bounds=sdl2::rect::Rect::new(control.rect.x,control.rect.y,control.rect.width,control.rect.height);
        for other in widgets.iter().filter(|widget|widget.intent.is_some()&&widget.id!="CameraAccelerationButton") {
            assert!(!bounds.has_intersection(sdl2::rect::Rect::new(other.rect.x,other.rect.y,other.rect.width,other.rect.height)),"camera checkbox overlaps {}",other.id);
        }
        let intent=ui.activate("Accelerated Camera",&state).expect("accessible camera option");
        assert_eq!(ui.intent_at(control.rect.x+5_i32,control.rect.y+5_i32,&state),Some(intent.clone()),"same native control");
        assert!(ui.apply_local(intent),"camera policy is local, not a server request");
    }
    assert!(!ui.apply_local(ManagerIntent::Select("camera-acceleration".to_owned(),"invalid".to_owned())),"malformed values rejected");
    ui.open(ManagerKind::Sound,&state,None);
    assert!(!ui.apply_local(ManagerIntent::Select("camera-acceleration".to_owned(),"true".to_owned())),"wrong-manager activation rejected");
    ui.open(ManagerKind::Graphics,&state,None);
    assert!(!ui.camera_acceleration.enabled(),"last explicit choice survives manager navigation");
}

#[test]
fn fps_gameplay_checkbox_shares_native_semantic_binding_and_survives_navigation() {
    let (mut ui,state)=fixture(ManagerKind::Graphics);
    assert!(!ui.show_fps,"default-off diagnostic");
    for expected in [false,true] {
        let widgets=ui.widgets(&state);
        let control=widgets.iter().find(|widget|widget.id=="ShowFpsButton").expect("FPS source-style descriptor");
        assert_eq!(control.selected,expected,"selected art follows local preference");
        let bounds=sdl2::rect::Rect::new(control.rect.x,control.rect.y,control.rect.width,control.rect.height);
        for other in widgets.iter().filter(|widget|widget.intent.is_some() && widget.id!="ShowFpsButton") {
            assert!(!bounds.has_intersection(sdl2::rect::Rect::new(other.rect.x,other.rect.y,other.rect.width,other.rect.height)),"gameplay FPS checkbox is obscured by {}",other.id);
        }
        assert_eq!(control.node.field("image0"),Some(if expected {"upbt11u1.tga"}else{"upbt11u0.tga"}),"same art as other Graphics switches");
        let intent=ui.activate("Show FPS",&state).expect("accessible checkbox");
        assert_eq!(ui.intent_at(control.rect.x+5_i32,control.rect.y+5_i32,&state),Some(intent.clone()),"native and semantic input are identical");
        assert!(ui.apply_local(intent),"local preference is not a server command");
    }
    assert!(!ui.apply_local(ManagerIntent::Select("show-fps".to_owned(),"invalid".to_owned())),"reject malformed value");
    ui.open(ManagerKind::Sound,&state,None);
    assert!(!ui.apply_local(ManagerIntent::Select("show-fps".to_owned(),"true".to_owned())),"cross-manager activation cannot mutate the preference");
    ui.open(ManagerKind::Graphics,&state,None);
    assert!(!ui.show_fps,"navigation preserves the last explicit choice");
}

#[test]
fn display_mode_choices_are_shared_by_semantic_and_pointer_input() {
    let (mut ui, state) = fixture(ManagerKind::Graphics);
    assert!(ui.widgets(&state).iter().any(|widget| widget.label == "Fullscreen" && widget.selected), "fullscreen initially selected");
    assert!(!ui.apply_local(ManagerIntent::Select("display-mode".to_owned(), "invalid".to_owned())), "reject invalid preference");
    for chosen in ["Fullscreen", "Borderless", "Windowed", "Fullscreen"] {
        let widgets = ui.widgets(&state);
        let choice = widgets.iter().find(|widget| widget.label == chosen).expect("display mode choice");
        assert_eq!(choice.node.field("image0"), Some(if choice.selected { "upbt11u1.tga" } else { "upbt11u0.tga" }), "painted source image must agree with selected state");
        assert_eq!(choice.node.field("image1"), Some("upbt11u1.tga"), "source selected switch art");
        let root = widgets.first().expect("root").rect;
        assert!(root.contains(choice.rect.x, choice.rect.y) && root.contains(choice.rect.x + 199, choice.rect.y + 23), "extension stays in popup bounds");
        let intent = ui.activate(chosen, &state).expect("accessible display mode");
        assert_eq!(ui.intent_at(choice.rect.x + 5, choice.rect.y + 5, &state), Some(intent.clone()), "same native action");
        assert!(ui.apply_local(intent), "local display choice applies without a command");
        let updated = ui.widgets(&state);
        for name in ["Fullscreen", "Borderless", "Windowed"] {
            assert_eq!(updated.iter().find(|widget| widget.label == name).expect("choice").selected, name == chosen, "exclusive selection");
        }
    }
    ui.open(ManagerKind::Sound, &state, None);
    assert!(!ui.apply_local(ManagerIntent::Select("display-mode".to_owned(), "Windowed".to_owned())), "cross-popup preference rejected");
    ui.open(ManagerKind::Graphics, &state, None);
    assert!(ui.widgets(&state).iter().any(|widget| widget.label == "Fullscreen" && widget.selected), "manager navigation does not reset choice");
}

#[test]
fn reference_empire_fills_the_screen_and_separates_food_production_and_split_commerce() {
    let (ui, state) = fixture(ManagerKind::Empire);
    let widgets = ui.widgets(&state);
    let bounds = widgets.first().expect("Empire").rect;
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        (0_i32, 28_i32, 800_u32, 558_u32),
        "reference root leaves top menu and status visible"
    );
    for (path, x, width) in [
        ("Food", 40_i32, 196_u32),
        ("Production", 236_i32, 196_u32),
        ("Commerce", 432_i32, 328_u32),
    ] {
        let group = widgets
            .iter()
            .find(|widget| widget.id == format!("TabGroup.Tab1.TabPanel.{path}"))
            .expect("source column");
        assert_eq!(
            (
                group.rect.x,
                group.rect.y,
                group.rect.width,
                group.rect.height
            ),
            (x, 133_i32, width, 414_u32),
            "reference column {path}"
        );
    }
    for path in ["Food", "Production", "Commerce"] {
        let slider = widgets
            .iter()
            .find(|widget| {
                widget.id == format!("TabGroup.Tab1.TabPanel.{path}.Modify.Primary.Slider")
            })
            .expect("policy slider");
        assert_eq!(
            slider.rect.width, 152_u32,
            "reference quantized slider span"
        );
    }
    assert!(
        widgets
            .iter()
            .any(|widget| widget.id
                == "TabGroup.Tab1.TabPanel.Commerce.InformationSummary.GoldTitle"),
        "reference commerce splits into science and gold"
    );
    assert!(
        widgets
            .iter()
            .any(|widget| widget.id == "OptimizeSlidersButton" && widget.intent.is_none()),
        "source optimizer remains visible but not a fake operation"
    );
    assert!(
        !widgets
            .iter()
            .any(|widget| widget.label.starts_with("str_ldl_")),
        "missing retail keys must not leak onto the screen: {:?}",
        widgets
            .iter()
            .filter(|widget| widget.label.starts_with("str_ldl_"))
            .map(|widget| (&widget.id, &widget.label))
            .collect::<Vec<_>>()
    );
}

#[test]
fn reference_graphics_keeps_source_controls_and_adds_ui_scale_without_fake_commands() {
    let (ui, state) = fixture(ManagerKind::Graphics);
    let widgets = ui.widgets(&state);
    let root = widgets.first().expect("Graphics").rect;
    assert_eq!(
        (root.x, root.y, root.width, root.height),
        (60_i32, 25_i32, 680_u32, 550_u32),
        "source/reference rows plus explicit display-mode, UI-scale, FPS and camera option extensions"
    );
    for id in ["UnitSpeedSlider", "CityNameAlphaSlider", "UiScaleSlider"] {
        assert!(
            widgets
                .iter()
                .any(|widget| widget.id == format!("{id}/track")),
            "native source groove for {id}"
        );
        assert!(
            widgets
                .iter()
                .any(|widget| widget.id == format!("{id}/thumb")),
            "native thumb for {id}"
        );
    }
    for id in [
        "WalkButton",
        "TradeButton",
        "WonderButton",
        "ArmyNamesButton",
        "CivFlagButton",
        "ShowCityProdButton",
        "PoliticalBordersButton",
        "TradeRoutesButton",
        "CityInflenceButton",
        "GridButton",
        "SmoothButton",
        "GoodsButton",
    ] {
        let switch = widgets
            .iter()
            .find(|widget| widget.id == id)
            .expect("reference switch");
        assert!(
            !switch.label.is_empty(),
            "source stringtable caption for {id}"
        );
        let local_key=match id {"PoliticalBordersButton"=>Some("map-filter:political"),"CityInflenceButton"=>Some("map-filter:influence"),_=>None};
        if let Some(key)=local_key {
            assert_eq!(switch.intent,Some(ManagerIntent::Select(key.to_owned(),"false".to_owned())),"only the two implemented source callbacks may change local overlays");
            assert!(switch.unavailable.is_none()&&switch.selected,"actual source ON flag is available without server authority");
        } else {
            assert!(switch.intent.is_none(),"unimplemented option {id} must remain disabled; no fake command");
        }
    }
}

#[test]
fn in_game_audio_settings_have_live_semantic_controls_and_distinct_music_entry() {
    let (ui, state) = fixture(ManagerKind::Sound);
    let widgets = ui.widgets(&state);
    for id in ["SFXSlider", "MusicSlider"] {
        let slider = widgets.iter().find(|widget| widget.id == id).expect("source slider");
        assert!(slider.intent.is_some(), "in-game {id} must affect the actual audio player");
    }
    let model = crate::gameplay::ui_model::InGameUiModel::default();
    let entries = &model.menu_items;
    let sound = entries.iter().find(|entry| entry.label == "Sound").expect("Sound menu entry");
    let music = entries.iter().find(|entry| entry.label == "Music").expect("Music menu entry");
    assert_ne!(sound.action, music.action, "Music must not alias the volume-only Sound popup");
}

#[test]
fn sound_sliders_are_atomic_so_thumbs_never_remain_at_the_left_edge() {
    let (ui, state) = fixture(ManagerKind::Sound);
    let widgets = ui.widgets(&state);
    for id in ["SFXSlider", "VoiceSlider", "MusicSlider"] {
        let owner = widgets
            .iter()
            .find(|widget| widget.id == id)
            .expect("slider");
        let thumb = widgets
            .iter()
            .find(|widget| widget.id == format!("{id}/thumb"))
            .expect("atomic thumb");
        assert_eq!(
            thumb.rect.x,
            owner.rect.x.saturating_add(76_i32),
            "source value5 at midpoint"
        );
        assert!(
            !widgets
                .iter()
                .any(|widget| widget.id == format!("{id}.thumb")),
            "unpositioned LDL child must not overpaint real thumb"
        );
    }
}
