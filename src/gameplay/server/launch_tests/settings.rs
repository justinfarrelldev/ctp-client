//! Exact current Go setup contracts. Only isolated sockets; never a live server.
use super::gateway::request;
use crate::gameplay::{
    GameplayError,
    server::{ServerClient, ServerConfig, test_support::starting_projection_json},
    setup::GameSetup,
};
use serde_json::{Value, json};
use std::{
    io::Write,
    net::TcpListener,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Joined isolated worker plus its non-live client connection settings.
pub struct Gateway {
    /// Ephemeral loopback address, never a user-configured server.
    config: ServerConfig,
    /// Completed routes only; random credentials are never retained in evidence.
    worker: JoinHandle<Vec<String>>,
}
impl Gateway {
    /// Starts source-shaped handlers; optional failure occurs before any later route.
    pub fn start(setup: &GameSetup, reject: Option<&'static str>, limited: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("isolated listener");
        let port = listener.local_addr().expect("address").port();
        let captured = setup.clone();
        let worker = thread::spawn(move || serve(&listener, &captured, reject, limited));
        Self {
            config: ServerConfig {
                base_url: format!("http://127.0.0.1:{port}"),
                required: true,
            },
            worker,
        }
    }
    /// Join normally: assertions in the server double must never be lost.
    pub fn finish(self) -> Vec<String> {
        self.worker.join().expect("exact mocked server contracts")
    }
    /// Isolated connection policy, shared with the real native launch test.
    pub const fn config(&self) -> &ServerConfig {
        &self.config
    }
}
/// Independent expected rule schema from `internal/game/retail_setup.go` and
/// `internal/world/retail_settings.go` at d05750d, not `GameSetup::rules` under test.
fn expected_rules(setup: &GameSetup) -> Value {
    json!([
        format!("difficulty:{}", setup.difficulty),
        format!("barbarian-risk:{}", setup.barbarian_risk),
        format!("bloodlust:{}", if setup.bloodlust { "on" } else { "off" }),
        format!("pollution:{}", if setup.pollution { "on" } else { "off" }),
        format!("map-wet-dry:{}", setup.map.wet_dry),
        format!("map-warm-cold:{}", setup.map.warm_cold),
        format!("map-ocean-land:{}", setup.map.ocean_land),
        format!("map-island-continent:{}", setup.map.island_continent),
        format!("map-homogeneous-diverse:{}", setup.map.homogeneous_diverse),
        format!("map-trade-goods:{}", setup.map.trade_goods)
    ])
}
/// The real server requires a single authenticated game and exact endpoint order.
fn expected_calls(setup: &GameSetup) -> Vec<(&'static str, Value)> {
    let account_name = if setup.leader_name.trim().is_empty() {
        "CTP Player"
    } else {
        setup.leader_name.trim()
    };
    let mut calls = vec![
        ("/health", Value::Null),
        ("/account/create_account", Value::Null),
        ("/account/login", Value::Null),
        (
            "/game/create_game",
            json!({"session_id":11_i64,"owner_account_id":7_i64,"name":format!("{account_name}'s Local Game"),"style":"sequential","starting_settlers":1_i32,"rules_json":expected_rules(setup),"map_shape":setup.map_shape,"is_public":false,"is_locked":true,"password_protected":false}),
        ),
        (
            "/game/update_style",
            json!({"session_id":11_i64,"game_id":44_i64,"style":"sequential","map_size":setup.map_size,"map_shape":setup.map_shape}),
        ),
        (
            "/game/select_country",
            json!({"session_id":11_i64,"game_id":44_i64,"country":setup.country,"leader_name":setup.leader_name}),
        ),
    ];
    // Canonical identity deduplication, not alias-string comparisons: a human
    // Greek/Roman/etc must not collide with one of the seven managed AI slots.
    for (index, country) in [
        "GREEK", "ROMAN", "ENGLISH", "EGYPTIAN", "JAPANESE", "VIKING", "PERSIAN", "ZULU",
    ]
    .iter()
    .filter(|country| **country != setup.country)
    .take(usize::from(setup.empire_count.saturating_sub(1_u8)))
    .enumerate()
    {
        calls.push(("/game/add_ai",json!({"session_id":11_i64,"game_id":44_i64,"country":country,"name":format!("AI {}",index.saturating_add(1_usize))})));
    }
    calls.push((
        "/game/start_game",
        json!({"session_id":11_i64,"game_id":44_i64}),
    ));
    calls.push(("/game/44/events?session_id=11", Value::Null));
    calls
}
/// Source-shaped public projection fixture: dimensions from `retail_settings.go`,
/// setup from `visibility.go` and opaque identity from `player_identity.go`. This
/// tests ingestion, not local evaluation of Go map generation or difficulty.
fn received_snapshot(setup: &GameSetup) -> String {
    let (width, height) = match setup.map_size.as_str() {
        "duel" => (20_u16, 40_u16),
        "small" => (26_u16, 52_u16),
        "large" => (64_u16, 128_u16),
        "huge" => (70_u16, 140_u16),
        _ => (48_u16, 96_u16),
    };
    let mut snapshot = starting_projection_json();
    snapshot["world"] = json!({"min_x":0_i32,"min_y":0_i32,"width":width,"height":height,"map_shape":setup.map_shape,"wrap_x":setup.map_shape!="flat","wrap_y":setup.map_shape=="donut","generator_version":"ctp2-setup-settings-v5","resource_catalog":"ctp2-original-resources-v1"});
    snapshot["tiles"] = json!([{"id":"tile-2-3","x":2_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"}]);
    snapshot["units"][0_usize]["tile_id"] = json!("tile-2-3");
    snapshot["rules"] = json!({"family":"retail","setup":{"difficulty_id":setup.difficulty,"barbarian_risk":setup.barbarian_risk,"bloodlust":setup.bloodlust,"pollution":setup.pollution}});
    snapshot["viewer_player_id"] = json!("account-7");
    snapshot["players"] = json!([{"id":"account-7","nation_id":"nation-account-7","civilization_id":setup.country,"leader_name":setup.leader_name,"color_index":0_u8}]);
    snapshot["legal_actions"][0_usize]["payload"]["name"] = json!("Server-provided city name");
    format!(
        "id: 1\nevent: resync\ndata: {}\n\n",
        json!({"current_revision":1_i64,"snapshot":snapshot})
    )
}
/// Reads exact bodies with deadlines. Accepted non-credential fields match Go
/// CreateGameArgs/UpdateStyleArgs/SelectGameCountryArgs/AddAIArgs/StartGameArgs;
/// fake replies are deliberately not evidence of executing the actual Go engine.
fn serve(
    listener: &TcpListener,
    setup: &GameSetup,
    reject: Option<&str>,
    limited: bool,
) -> Vec<String> {
    listener.set_nonblocking(true).expect("bounded admission");
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10_u64))
        .expect("deadline");
    let mut routes = Vec::new();
    let mut credentials = None;
    let mut capacity_used = false;
    for (expected_path, expected_body) in expected_calls(setup) {
        loop {
            let (mut stream, _) = loop {
                match listener.accept() {
                    Ok(connection) => break connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            Instant::now() < deadline,
                            "missing expected setup request {expected_path}"
                        );
                        thread::sleep(Duration::from_millis(2_u64));
                    }
                    Err(error) => assert_eq!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock,
                        "isolated accept failed"
                    ),
                }
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(2_u64)))
                .expect("bounded request");
            let (path, body) = request(&mut stream);
            assert_eq!(
                path, expected_path,
                "setup order must not start before every setting/participant"
            );
            match path.as_str() {
                "/account/create_account" => {
                    let account_name = if setup.leader_name.trim().is_empty() {
                        "CTP Player"
                    } else {
                        setup.leader_name.trim()
                    };
                    assert_eq!(
                        body["account"]["name"], account_name,
                        "current name reaches account too"
                    );
                    credentials =
                        Some((body["account"]["email"].clone(), body["password"].clone()));
                }
                "/account/login" => {
                    let login = credentials.as_ref().expect("account before login");
                    assert_eq!(body["email"], login.0, "same ephemeral account");
                    assert_eq!(body["password"], login.1, "same password");
                }
                _ => assert_eq!(
                    body, expected_body,
                    "exact setup fields, no hidden defaults, labels, extra players or credentials"
                ),
            }
            routes.push(path.clone());
            let reject_now = reject == Some(path.as_str());
            let rate = limited && !capacity_used && path == "/game/add_ai";
            let (status, response) = if rate {
                capacity_used = true;
                (429_u16,json!({"status":"Request Failed","body":"The API is at capacity, try again later."}).to_string())
            } else if reject_now {
                (400_u16, "invalid setup settings".to_owned())
            } else {
                match path.as_str() {
                    "/health" => (200_u16, json!({"status":"OK"}).to_string()),
                    "/account/create_account" => (200_u16, "1".to_owned()),
                    "/account/login" => (
                        200_u16,
                        json!({"account_id":7_i64,"session_id":11_i64}).to_string(),
                    ),
                    "/game/44/events?session_id=11" => (200_u16, received_snapshot(setup)),
                    _ => (200_u16, json!({"id":44_i64}).to_string()),
                }
            };
            write!(stream,"HTTP/1.1 {status} Result\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",response.len()).expect("isolated response");
            if reject_now {
                return routes;
            }
            if !rate {
                break;
            }
        }
    }
    routes
}

#[test]
fn new_game_exact_http_supports_all_shapes_sizes_difficulties_risks_and_eight_unique_empires() {
    let countries = [
        "GREEK",
        "ROMAN",
        "ENGLISH",
        "EGYPTIAN",
        "JAPANESE",
        "VIKING",
        "PERSIAN",
        "ZULU",
        "NATIVE_AMERICAN",
    ];
    for (index, country) in countries.iter().enumerate() {
        let setup = GameSetup {
            country: (*country).to_owned(),
            leader_name: if index == 8_usize {
                String::new()
            } else {
                "Élan 雪".to_owned()
            },
            empire_count: if index == 8_usize { 1_u8 } else { 8_u8 },
            difficulty: [
                "beginner",
                "easy",
                "medium",
                "hard",
                "very-hard",
                "impossible",
            ][index % 6_usize]
                .to_owned(),
            barbarian_risk: [
                "villages-only",
                "boring-hordes",
                "decent-hordes",
                "raging-hordes",
            ][index % 4_usize]
                .to_owned(),
            map_size: ["small", "medium", "large", "huge"][index % 4_usize].to_owned(),
            map_shape: ["earth", "donut", "flat"][index % 3_usize].to_owned(),
            bloodlust: index % 2_usize == 0_usize,
            pollution: index % 2_usize != 0_usize,
            ..GameSetup::default()
        };
        let gateway = Gateway::start(&setup, None, index == 0_usize);
        let client = ServerClient::from_config(&gateway.config).expect("isolated client");
        let session = client
            .bootstrap_local_singleplayer(&setup)
            .expect("exact complete setup");
        assert_eq!(session.game_id, 44_i64, "one game only");
        let routes = gateway.finish();
        assert_eq!(
            routes
                .iter()
                .filter(|path| path.as_str() == "/game/start_game")
                .count(),
            1_usize,
            "one start"
        );
        assert_eq!(
            routes
                .iter()
                .filter(|path| path.as_str() == "/game/add_ai")
                .count(),
            if index == 0_usize {
                8_usize
            } else {
                usize::from(setup.empire_count.saturating_sub(1_u8))
            },
            "count includes only the one intentional immutable429 retry"
        );
    }
}
#[test]
fn new_game_terminal_rejection_never_starts_or_fetches_a_partial_setup() {
    for stage in [
        "/game/create_game",
        "/game/update_style",
        "/game/select_country",
        "/game/add_ai",
        "/game/start_game",
    ] {
        let setup = GameSetup::default();
        let gateway = Gateway::start(&setup, Some(stage), false);
        let client = ServerClient::from_config(&gateway.config).expect("isolated client");
        let result = client.bootstrap_local_singleplayer(&setup);
        let routes = gateway.finish();
        assert!(
            matches!(result,Err(GameplayError::Setup {stage:received,status:Some(400_u16),..}) if received==stage),
            "retain exact failing stage/status"
        );
        assert_eq!(
            routes.last().map(String::as_str),
            Some(stage),
            "no later requests or automatic restart/cleanup"
        );
    }
}
#[test]
fn new_game_invalid_options_do_not_even_contact_health() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("isolated listener");
    listener.set_nonblocking(true).expect("no waiting");
    let port = listener.local_addr().expect("address").port();
    let client = ServerClient::from_config(&ServerConfig {
        base_url: format!("http://127.0.0.1:{port}"),
        required: true,
    })
    .expect("client");
    let result = client.bootstrap_local_singleplayer(&GameSetup {
        empire_count: 0,
        ..GameSetup::default()
    });
    assert!(
        matches!(result,Err(GameplayError::Setup {stage,..}) if stage=="setup options"),
        "validation first"
    );
    assert!(
        listener
            .accept()
            .is_err_and(|error| error.kind() == std::io::ErrorKind::WouldBlock),
        "no network I/O for invalid setup"
    );
}
