//! Real native menu -> immutable launch -> real HTTP client -> isolated Go-shaped handlers.
use super::{
    super::{RuntimeLoopOptions, with_sdl_test_lock},
    tests::{click, shell_click},
};
use crate::gameplay::{
    GameplayOutcome, SinglePlayerLaunchConfig,
    server::{ServerClient, ServerGameplaySession, launch_tests::settings::Gateway},
    setup::{GameSetup, MapSettings},
};
use crate::main_menu::{
    MainMenuAction, MainMenuError, MainMenuModel,
    shell::{
        ShellAction, ShellScreenId, screen_for_test_defaults,
        setup::{CustomMapField, GameSetupField},
    },
};
use sdl2::{
    event::Event,
    keyboard::{Keycode, Mod},
    mouse::MouseState,
};
use std::path::Path;

/// Source semantic slider drag, relative to its descriptor bounds/range, not screen coordinates.
fn slider_events(field: CustomMapField, value: i32) -> Vec<Event> {
    let screen = screen_for_test_defaults(ShellScreenId::CustomMap);
    let control = screen
        .controls()
        .iter()
        .find(|control| control.action() == Some(ShellAction::AdjustCustomMap(field)))
        .expect("source slider");
    let rect = control.rect();
    let x = screen.rect().x.saturating_add(rect.x).saturating_add(
        i32::try_from(rect.width)
            .expect("source width")
            .saturating_mul(value)
            .div_euclid(10_i32),
    );
    let down = shell_click(
        ShellScreenId::CustomMap,
        ShellAction::AdjustCustomMap(field),
    );
    let y = if let Event::MouseButtonDown { y, .. } = down {
        y
    } else {
        0_i32
    };
    vec![
        down,
        Event::MouseMotion {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mousestate: MouseState::from_sdl_state(1_u32),
            x,
            y,
            xrel: 0_i32,
            yrel: 0_i32,
        },
        Event::MouseButtonUp {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: sdl2::mouse::MouseButton::Left,
            clicks: 1_u8,
            x,
            y,
        },
    ]
}

/// Independently expected values for the explicit native interaction sequence.
fn expected_setup() -> GameSetup {
    GameSetup {
        country: "NATIVE_AMERICAN".to_owned(),
        leader_name: "Ninja".to_owned(),
        empire_count: 8_u8,
        difficulty: "very-hard".to_owned(),
        barbarian_risk: "raging-hordes".to_owned(),
        map_size: "huge".to_owned(),
        map_shape: "donut".to_owned(),
        bloodlust: true,
        pollution: false,
        map: MapSettings {
            wet_dry: 0_i32,
            warm_cold: 10_i32,
            ocean_land: 1_i32,
            island_continent: 9_i32,
            homogeneous_diverse: 2_i32,
            trade_goods: 8_i32,
        },
    }
}

/// Native radio clicks retain each modal until its explicit Back control.
fn picker_events() -> Vec<Event> {
    let mut events = vec![
        shell_click(
            ShellScreenId::NewGame,
            ShellAction::OpenPicker(GameSetupField::Nation),
        ),
        shell_click(
            ShellScreenId::NationPicker,
            ShellAction::SelectGameSetupInPlace(GameSetupField::Nation, 5_usize),
        ),
        shell_click(ShellScreenId::NationPicker, ShellAction::Back),
    ];
    for (field, popup, index) in [
        (
            GameSetupField::Difficulty,
            ShellScreenId::DifficultyPicker,
            4_usize,
        ),
        (
            GameSetupField::BarbarianRisk,
            ShellScreenId::DifficultyPicker,
            3_usize,
        ),
        (
            GameSetupField::MapSize,
            ShellScreenId::MapSizePicker,
            3_usize,
        ),
        (
            GameSetupField::WorldShape,
            ShellScreenId::WorldShapePicker,
            1_usize,
        ),
        (
            GameSetupField::Players,
            ShellScreenId::PlayersPicker,
            5_usize,
        ),
    ] {
        let opener = if field == GameSetupField::BarbarianRisk {
            GameSetupField::Difficulty
        } else {
            field
        };
        events.push(shell_click(
            ShellScreenId::NewGame,
            ShellAction::OpenPicker(opener),
        ));
        events.push(shell_click(
            popup,
            ShellAction::SelectGameSetupInPlace(field, index),
        ));
        events.push(shell_click(popup, ShellAction::Back));
    }
    events
}

/// Rules, actual slider drags and native name editing, then one deliberate Launch.
fn map_and_name_events() -> Vec<Event> {
    let mut events = vec![
        shell_click(
            ShellScreenId::NewGame,
            ShellAction::OpenPicker(GameSetupField::Rules),
        ),
        shell_click(
            ShellScreenId::RulesPicker,
            ShellAction::SelectGameSetupInPlace(GameSetupField::Rules, 0_usize),
        ),
        shell_click(
            ShellScreenId::RulesPicker,
            ShellAction::SelectGameSetupInPlace(GameSetupField::Rules, 1_usize),
        ),
        shell_click(ShellScreenId::RulesPicker, ShellAction::Back),
        shell_click(
            ShellScreenId::NewGame,
            ShellAction::Navigate(ShellScreenId::CustomMap),
        ),
    ];
    for (field, value) in [
        (CustomMapField::WetDry, 0_i32),
        (CustomMapField::WarmCold, 10_i32),
        (CustomMapField::OceanLand, 1_i32),
        (CustomMapField::IslandContinent, 9_i32),
        (CustomMapField::HomoDiverse, 2_i32),
        (CustomMapField::GoodCount, 8_i32),
    ] {
        events.extend(slider_events(field, value));
    }
    events.extend([
        shell_click(ShellScreenId::CustomMap, ShellAction::Back),
        shell_click(ShellScreenId::NewGame, ShellAction::FocusLeaderName),
    ]);
    // rust-sdl2 cannot push TextInput through its event queue. Actual keydown
    // text fallback exercises this owner; Unicode is covered in shell/wire tests.
    for (keycode, keymod) in [
        (Keycode::N, Mod::LSHIFTMOD),
        (Keycode::I, Mod::NOMOD),
        (Keycode::N, Mod::NOMOD),
        (Keycode::J, Mod::NOMOD),
        (Keycode::A, Mod::NOMOD),
    ] {
        events.push(Event::KeyDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            keycode: Some(keycode),
            scancode: None,
            keymod,
            repeat: false,
        });
    }
    events.push(shell_click(ShellScreenId::NewGame, ShellAction::LaunchGame));
    events
}

/// Received identity/naming and wrapped extents must not be overwritten by local defaults.
fn assert_received(config: &SinglePlayerLaunchConfig, session: &ServerGameplaySession) {
    assert_eq!(session.game_id, 44_i64, "receive same server game");
    let projection = session
        .projection
        .as_ref()
        .expect("world fetched only after successful start");
    let state = crate::gameplay::model::GameState::from_server_projection(
        projection,
        config.setup.empire_count,
        config.seed,
    );
    assert_eq!(
        (state.width, state.height),
        (70_u16, 140_u16),
        "wrapped Gigantic world retains public received extents"
    );
    assert_eq!(
        projection
            .interface
            .players
            .as_ref()
            .expect("public identity")[0_usize]["civilization_id"],
        "NATIVE_AMERICAN",
        "received civilization not overwritten with Greek"
    );
    assert_eq!(
        projection.interface.legal_actions[0_usize].payload["name"], "Server-provided city name",
        "client retains the server suggestion, never invents Athens"
    );
}

#[test]
fn new_game_native_all_settings_reach_exact_server_requests_and_received_world() {
    let result = with_sdl_test_lock(|| {
        let expected = expected_setup();
        let gateway = Gateway::start(&expected, None, true);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let model = MainMenuModel::ctp2_landing(root.clone());
        let landing = model
            .buttons
            .iter()
            .find(|button| button.action == MainMenuAction::SinglePlayer)
            .expect("semantic Single Player");
        let mut events = vec![
            click(landing.rect),
            shell_click(
                ShellScreenId::SinglePlayerHub,
                ShellAction::Navigate(ShellScreenId::NewGame),
            ),
        ];
        events.extend(picker_events());
        events.extend(map_and_name_events());
        let base = SinglePlayerLaunchConfig {
            installation_root: root,
            setup: GameSetup::default(),
            seed: 1_u64,
            server: gateway.config().clone(),
            graphics: crate::config::ctp2_options::Ctp2GraphicsOptions::default(),
        };
        let mut launches = 0_u8;
        let action = super::run(
            &model,
            RuntimeLoopOptions {
                initial_events: events,
                initial_window_size: (800_u32, 600_u32),
                initial_display_mode: None,
                frame_limit: Some(4_u32),
            },
            None,
            Some(&base),
            |config, canvas, _, _audio, _display_mode, _ui_scale, ttf_context| {
                assert!(ttf_context.is_some(), "real shell setup lends its live font owner");
                launches = launches.saturating_add(1_u8);
                assert_eq!(
                    config.setup, expected,
                    "real native controls, not constructor defaults"
                );
                assert_eq!(config.server, base.server, "preserve connection policy");
                let session = ServerClient::from_config(&config.server)?
                    .bootstrap_local_singleplayer(&config.setup)?;
                assert_received(config, &session);
                canvas
                    .window()
                    .subsystem()
                    .sdl()
                    .event()
                    .expect("events")
                    .push_event(Event::Quit { timestamp: 0_u32 })
                    .expect("explicit later Quit");
                Ok(GameplayOutcome::NewGame)
            },
        );
        assert!(action.is_ok(), "native menu result: {action:?}");
        assert_eq!(launches, 1_u8, "no replay or duplicate launch");
        assert_eq!(
            action?,
            MainMenuAction::Quit,
            "New Game returns to menu owner until explicit Quit"
        );
        let routes = gateway.finish();
        assert_eq!(
            routes.last().map(String::as_str),
            Some("/game/44/events?session_id=11"),
            "authoritative snapshot completes setup"
        );
        Ok::<(), MainMenuError>(())
    });
    assert!(result.is_ok(), "complete native setup: {result:?}");
}
