//! Native seam movement submits canonical commands through inert workers.
use super::{Network, Outcome, workers::Delivery};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus},
    runtime::{
        Camera, MovementInputState, RuntimeAuthority, authority::state_from_authority_projection,
        handle_left_click, handle_left_release, sync,
    },
    server::{
        ServerClient, ServerConfig, ServerGameplaySession, ServerProjection,
        envelope::PreparedCommand,
    },
    ui_model::InGameUiModel,
};
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use serde_json::json;
use std::sync::mpsc::{self, Receiver, SyncSender};

/// Actual runtime state with captured envelopes and injected receipts only.
struct Harness {
    /// Session has no running transport.
    authority: RuntimeAuthority,
    /// Canonical received model.
    state: GameState,
    /// Native interaction state.
    ui: InGameUiModel,
    /// Selection, path and presentation state.
    input: MovementInputState,
    /// Seam-centered actual camera.
    camera: Camera,
    /// Immutable outbound commands, never executed.
    jobs: Receiver<PreparedCommand>,
    /// Injected exact server observations.
    results: SyncSender<Outcome>,
}

/// One received actor; opposite-edge geography is deliberately unavailable.
fn fixture(wrap_x: bool, wrap_y: bool) -> Harness {
    let viewer:ServerProjection=serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"account-7",
        "world":{"width":20_u16,"height":12_u16,"wrap_x":wrap_x,"wrap_y":wrap_y},
        "contract":{"version":2_u32,"features":{"retained_movement_orders":true}},
        "tiles":[{"id":"origin","x":0_u16,"y":0_u16,"terrain":"plains"}],
        "units":[{"id":"warrior","owner_id":"account-7","tile_id":"origin","type_id":"UNIT_WARRIOR","movement":100_u16}],
        "action_intents":[{"route":"set-movement-order","entity_id":"warrior","fields":["unit_id","target_x","target_y"],"payload":{"unit_id":"warrior"}}]
    })).expect("read-only server route contract");
    let (sender, jobs) = mpsc::sync_channel(1_usize);
    let (results, receiver) = mpsc::sync_channel(8_usize);
    let authority = RuntimeAuthority {
        io: Some(Network {
            jobs: sender,
            results: receiver,
            delivery: Arc::new(Delivery::new(7_i64, results.clone())),
            stop: Arc::new(AtomicBool::new(false)),
        }),
        client: ServerClient::from_config(&ServerConfig {
            base_url: "http://127.0.0.1:1".to_owned(),
            required: true,
        })
        .expect("unused endpoint"),
        session: ServerGameplaySession {
            roster: crate::gameplay::server::roster::PlayerRoster::default(),
            game_id: 44_i64,
            session_id: 71_i64,
            account_id: 7_i64,
            projection: Some(viewer.clone()),
        },
        empire_count: 1_u8,
        seed: 1_u64,
    };
    let mut state = state_from_authority_projection(&authority, &viewer);
    state.popups.clear();
    let mut camera = Camera::centered_on_selected(&state);
    camera.center_on(MapPoint::new(0_u16, 0_u16));
    Harness {
        authority,
        state,
        ui: InGameUiModel::default(),
        input: MovementInputState::default(),
        camera,
        jobs,
        results,
    }
}

/// Real native press/release on the displayed map, not a direct command helper.
fn click(harness: &mut Harness, x: i32, y: i32) {
    let down = handle_left_click(
        x,
        y,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.camera,
        &mut harness.input,
        Some(&mut harness.authority),
    );
    let up = handle_left_release(
        x,
        y,
        &mut harness.state,
        &mut harness.ui,
        &harness.camera,
        &mut harness.input,
        Some(&mut harness.authority),
    );
    assert!(
        down.is_none() && up.is_none(),
        "seam movement stays in the current game"
    );
}

/// Checks the actual immutable production envelope, including authorization scope.
fn assert_command(command: &PreparedCommand, target: MapPoint) {
    assert_eq!(
        command.path, "/game/44/set-movement-order",
        "real server route"
    );
    assert_eq!(command.body["target_x"], target.x, "canonical opposite X");
    assert_eq!(command.body["target_y"], target.y, "canonical opposite Y");
    assert_eq!(
        command.body["unit_id"], "warrior",
        "exact actor, not a periodic clone"
    );
    assert_eq!(
        command.body["expected_revision"], 7_i64,
        "immutable displayed revision"
    );
    assert_eq!(command.body["session_id"], 71_i64, "exact session");
}

#[test]
fn native_opposite_edge_click_enqueues_once_without_local_movement_or_hidden_ids() {
    for (wrap_x, wrap_y, target, delta) in [
        (
            true,
            false,
            MapPoint::new(19_u16, 0_u16),
            (-47_i32, -24_i32),
        ),
        (true, true, MapPoint::new(0_u16, 11_u16), (47_i32, -24_i32)),
        (true, true, MapPoint::new(19_u16, 11_u16), (0_i32, -48_i32)),
    ] {
        let mut harness = fixture(wrap_x, wrap_y);
        let original = harness.state.units.clone();
        click(&mut harness, 400_i32, 288_i32);
        click(&mut harness, 400_i32 + delta.0, 288_i32 + delta.1);
        let command = harness.jobs.try_recv().expect("one native seam intent");
        assert_command(&command, target);
        assert_eq!(
            harness.state.units, original,
            "input cannot move a unit before server confirmation"
        );
        assert_eq!(
            harness.state.network,
            NetworkStatus::Pending,
            "enqueued, not locally executed"
        );
        click(&mut harness, 400_i32 + delta.0, 288_i32 + delta.1);
        assert!(
            harness.jobs.try_recv().is_err(),
            "Pending cannot enqueue another seam command"
        );
        let mut snapshot = harness.state.viewer.clone().expect("current viewer");
        snapshot.revision = 8_i64;
        snapshot.tiles.push(
            serde_json::from_value(
                json!({"id":"destination","x":target.x,"y":target.y,"terrain":"plains"}),
            )
            .expect("received destination"),
        );
        snapshot.units[0_usize].tile_id = "destination".to_owned();
        harness
            .results
            .send(Outcome::Receipt(Box::new(snapshot)))
            .expect("inert receipt");
        sync::frame(
            Some(&mut harness.authority),
            &mut harness.state,
            &mut harness.ui,
            &mut harness.camera,
            &mut harness.input,
        );
        assert_eq!(
            harness.state.units[0_usize].position, target,
            "only received authority moves the actor across the seam"
        );
        assert_eq!(
            harness.state.network,
            NetworkStatus::Ready,
            "receipt clears Pending"
        );
        assert_eq!(
            harness.state.units.len(),
            1_usize,
            "periodic display creates no canonical clone"
        );
        assert!(
            harness.jobs.try_recv().is_err(),
            "receipt never sends a second move"
        );
    }
}
