//! Fileless Build estimates use received effective rates, never a local economy.
use super::super::super::{ManagementUi, ManagerIntent, ManagerKind};
use crate::gameplay::{assets::layout::LayoutBook, model::GameState, server::ServerProjection};
use serde_json::json;
use std::path::Path;

/// Two identical content IDs deliberately have distinct queue identities/progress.
fn fixture() -> (ManagementUi, GameState) {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":4_u32,
        "tiles":[{"id":"t","x":1_u16,"y":1_u16,"terrain":"plains"}],
        "cities":[{"id":"c","owner_id":"human","tile_id":"t","stored_production":60_i64,
            "queue":[{"entry_id":"first","id":"UNIT_WARRIOR","kind":"unit","cost":150_i64},
                     {"entry_id":"second","id":"UNIT_WARRIOR","kind":"unit","cost":150_i64},
                     {"entry_id":"third","id":"UNIT_HOPLITE","kind":"unit","cost":175_i64}],
            "production_forecast":{"revision":7_i64,"status":"estimated","rate":14_i64,"turns":7_u32,"assumption":"constant-current-economy"}}],
        "rules":{"units":[{"id":"UNIT_WARRIOR"},{"id":"UNIT_HOPLITE"}]},
        "legal_actions":[{"route":"queue-production","entity_id":"c","target_id":"UNIT_HOPLITE","payload":{"city_id":"c","item":{"id":"UNIT_HOPLITE","kind":"unit","cost":175_i64}}}]
    })).expect("public owner projection");
    let state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    let mut ui = ManagementUi::new(
        LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("source LDL"),
    )
    .expect("manager");
    ui.open(ManagerKind::Build, &state, Some("c"));
    (ui, state)
}

/// Read the actual source row descriptor, including its enforced clipping.
fn label(ui: &ManagementUi, state: &GameState, id: &str) -> String {
    ui.widgets(state)
        .into_iter()
        .find(|widget| widget.id == id)
        .expect("source estimate cell")
        .label
}

/// Candidate forecasts do not depend on a queue, its rate or its stored shields.
#[test]
fn current_candidate_forecasts_are_queue_independent_adjusted_and_exactly_snapshot_bound() {
    let (mut ui,mut original)=fixture();let viewer=original.viewer.as_mut().expect("viewer");
    viewer.interface.viewer_player_id=Some(json!("human"));
    viewer.interface.contract=Some(serde_json::from_value(json!({"version":2_u32,"features":{"production_options":true,"production_candidate_forecasts":true}})).expect("current candidate contract"));
    viewer.interface.rules=Some(json!({"content_hash":"pin","units":[{"id":"UNIT_HOPLITE","production_cost":999_i64}]}).into());
    viewer.interface.legal_actions=serde_json::from_value(json!([{"route":"edit-production","entity_id":"c","payload":{"city_id":"c","entries":[]}}])).expect("own edit authority");
    viewer.cities[0_usize].facts["queue"]=json!([]);
    viewer.cities[0_usize].production_forecast=Some(serde_json::from_value(json!({"revision":7_i64,"status":"no-target","assumption":"constant-current-economy"})).expect("empty queue head"));
    viewer.cities[0_usize].facts["production_options"]=json!({"revision":7_i64,"city_id":"c","content_hash":"pin","operation":"append","status":"complete","items":[{"id":"UNIT_HOPLITE","kind":"unit","cost":140_i64}],"candidate_forecasts":{"version":"ctp2-production-candidate-forecasts-v1","player_id":"human","turn":4_u32,"status":"available","rate":40_i64,"assumption":"full-cost-at-current-effective-rate","estimates":[{"item_id":"UNIT_HOPLITE","adjusted_cost":280_i64,"status":"estimated","turns":7_u32}]}});
    for mode in 0_u8..16_u8 {
        let mut state=original.clone();let current_viewer=state.viewer.as_mut().expect("viewer");let city=&mut current_viewer.cities[0_usize];
        match mode {
            1=>city.production_forecast=None,
            2=>city.production_forecast=Some(serde_json::from_value(json!({"revision":7_i64,"status":"estimated","rate":999_i64,"turns":1_u32,"assumption":"constant-current-economy"})).expect("irrelevant head forecast")),
            3=>{let duplicate=city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize].clone();city.facts["production_options"]["candidate_forecasts"]["estimates"].as_array_mut().expect("estimates").push(duplicate);}
            4=>city.facts["production_options"]["candidate_forecasts"]["player_id"]=json!("foreign"),
            5=>city.facts["production_options"]["candidate_forecasts"]["turn"]=json!(3_u32),
            6=>city.facts["production_options"]["revision"]=json!(6_i64),
            7=>city.facts["production_options"]["content_hash"]=json!("other"),
            8=>city.facts["production_options"]["candidate_forecasts"]["version"]=json!("future"),
            9=>city.facts["production_options"]["candidate_forecasts"]["assumption"]=json!("unknown"),
            10=>{city.facts["production_options"]["candidate_forecasts"]["status"]=json!("stalled");city.facts["production_options"]["candidate_forecasts"]["rate"]=json!(0_i64);}
            11=>city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["status"]=json!("unavailable"),
            12=>city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["status"]=json!("continuous"),
            13=>city.facts["production_options"]["candidate_forecasts"]["rate"]=json!(null),
            14=>{city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["status"]=json!("completed");city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["turns"]=json!(0_u32);city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["adjusted_cost"]=json!(0_i64);}
            15=>city.facts["production_options"]["candidate_forecasts"]["estimates"][0_usize]["adjusted_cost"]=json!(null),_=>{}
        }
        ui.reconcile(&state);let expected=match mode {0..=2=>"7",14=>"0",_=>"---"};
        assert_eq!(super::text(&state,ui.view.as_ref().expect("Build"),"ItemsBox.UnitsList","UNIT_HOPLITE","Time").as_deref(),Some(expected),"candidate full-cost/current-bound mode{mode}");
        if mode<=2_u8||mode==14_u8 {assert_eq!(label(&ui,&state,"ItemsBox.UnitsList/UNIT_HOPLITE/cell/box.Time"),expected,"actual original candidate Time cell");}
    }
}

#[test]
fn build_estimates_distinguish_remaining_head_from_full_cost_duplicate_and_choice() {
    let (ui, state) = fixture();
    for (id, expected) in [
        ("QueueGroup.QueueList/first/cell/StaticThing.Turns", "7"),
        ("QueueGroup.QueueList/second/cell/StaticThing.Turns", "11"),
        ("QueueGroup.QueueList/third/cell/StaticThing.Turns", "13"),
        ("ItemsBox.UnitsList/UNIT_HOPLITE/cell/box.Time", "13"),
    ] {
        assert_eq!(
            label(&ui, &state, id),
            expected,
            "source per-item duration, not cumulative queue completion: {id}"
        );
    }
}

#[test]
fn build_estimates_keep_entire_right_aligned_turn_field_inside_its_queue_row() {
    let (ui, state) = fixture();
    let widgets = ui.widgets(&state);
    let row = widgets
        .iter()
        .find(|widget| widget.id == "QueueGroup.QueueList/first")
        .expect("row");
    let cell = widgets
        .iter()
        .find(|widget| widget.id == "QueueGroup.QueueList/first/cell/StaticThing.Turns")
        .expect("turn field");
    assert!(
        cell.rect
            .x
            .saturating_add(i32::try_from(cell.rect.width).expect("small width"))
            <= row
                .rect
                .x
                .saturating_add(i32::try_from(row.rect.width).expect("small width")),
        "source's four-pixel wrapper offset must not clip the last digit"
    );
}

#[test]
fn build_estimates_use_received_append_prices_instead_of_catalog_or_stored_progress() {
    let (mut ui, mut state) = fixture();
    let viewer = state.viewer.as_mut().expect("viewer");
    viewer.interface.contract = Some(
        serde_json::from_value(json!({"version":2_u32,"features":{"production_options":true}}))
            .expect("contract"),
    );
    viewer.interface.rules = Some(
        json!({"content_hash":"pin","units":[{"id":"UNIT_HOPLITE","production_cost":999_i64}]}).into(),
    );
    viewer.interface.legal_actions = serde_json::from_value(
        json!([{"route":"edit-production","entity_id":"c","payload":{"city_id":"c"}}]),
    )
    .expect("edit authorization");
    viewer.cities[0].facts["production_options"] = json!({"revision":7_i64,"city_id":"c","content_hash":"pin","operation":"append","status":"complete","items":[{"id":"UNIT_HOPLITE","kind":"unit","cost":140_i64}]});
    ui.reconcile(&state);
    assert_eq!(
        label(&ui, &state, "ItemsBox.UnitsList/UNIT_HOPLITE/cell/box.Time"),
        "10",
        "current append cost/rate, not public catalog999 or remaining80"
    );
    assert_eq!(
        label(
            &ui,
            &state,
            "QueueGroup.QueueList/third/cell/StaticThing.Turns"
        ),
        "13",
        "already queued175 keeps its exact received cost"
    );
}

#[test]
fn build_estimates_preserve_authoritative_completed_head_without_inventing_future_rates() {
    let (ui, mut state) = fixture();
    let forecast = state.viewer.as_mut().expect("viewer").cities[0]
        .production_forecast
        .as_mut()
        .expect("forecast");
    "completed".clone_into(&mut forecast.status);
    forecast.turns = Some(0_u32);
    forecast.rate = None;
    assert_eq!(
        label(
            &ui,
            &state,
            "QueueGroup.QueueList/first/cell/StaticThing.Turns"
        ),
        "0",
        "do not change server completed0 to source minimum1"
    );
    assert_eq!(
        label(
            &ui,
            &state,
            "QueueGroup.QueueList/second/cell/StaticThing.Turns"
        ),
        "---",
        "completion is not a future rate"
    );
    state.viewer.as_mut().expect("viewer").cities[0].facts["queue"][0_usize]["kind"] =
        json!("capitalization");
    assert_eq!(
        label(
            &ui,
            &state,
            "QueueGroup.QueueList/first/cell/StaticThing.Turns"
        ),
        "---",
        "continuous conversion never has a finite duration"
    );
}

#[test]
fn build_estimates_validate_assumptions_costs_overflow_and_exact_entry_identity() {
    let (ui, mut state) = fixture();
    state.viewer.as_mut().expect("viewer").cities[0].facts["queue"][1_usize]["cost"] =
        json!(i64::MAX);
    assert_eq!(
        label(
            &ui,
            &state,
            "QueueGroup.QueueList/second/cell/StaticThing.Turns"
        ),
        "658812288346769701",
        "ceiling division cannot overflow cost+rate-1"
    );
    for cost in [json!(-1_i64), json!(0_i64), json!(null), json!("150")] {
        state.viewer.as_mut().expect("viewer").cities[0].facts["queue"][1_usize]["cost"] = cost;
        assert_eq!(
            label(
                &ui,
                &state,
                "QueueGroup.QueueList/second/cell/StaticThing.Turns"
            ),
            "---",
            "missing/malformed/nonpositive cost never becomes free0"
        );
    }
    let forecast = state.viewer.as_mut().expect("viewer").cities[0]
        .production_forecast
        .as_mut()
        .expect("forecast");
    "different-assumption".clone_into(&mut forecast.assumption);
    assert_eq!(
        label(&ui, &state, "ItemsBox.UnitsList/UNIT_HOPLITE/cell/box.Time"),
        "---",
        "unknown economic assumptions cannot supply a full-cost duration"
    );
    state.viewer.as_mut().expect("viewer").cities[0].facts["queue"][1_usize]["entry_id"] =
        json!("first");
    assert_eq!(
        super::text(
            &state,
            ui.view.as_ref().expect("view"),
            "QueueGroup.QueueList",
            "first",
            "Turns"
        )
        .as_deref(),
        Some("---"),
        "ambiguous repeated identity cannot receive the head forecast"
    );
}

/// Investigate the reported Samurai/wonder city parity using actual widgets and
/// city-switch intents. Only received city rates may distinguish durations;
/// base terrain yields must not become a second client-side economic simulation.
#[test]
fn selected_desert_and_mountain_cities_use_their_own_rates_and_each_wonder_cost() {
    /* Released ctp2_source/ctp2_code/gs/world/Cell.cpp::GetShieldsFromTerrain ADDS EnvBase and EnvCity.
     * Installed ctp2/ctp2_data/default/gamedata/terrain.txt::{TERRAIN_DESERT,TERRAIN_MOUNTAIN}
     * therefore supply 0+15 and 15+15 BEFORE workers/other modifiers, not two
     * identical 15-production centres. Units.txt::UNIT_SWORDSMAN costs460;
     * Wonder.txt::{WONDER_PYRAMIDS,WONDER_ARISTOTLES_LYCEUM} cost2160/3240.
     * These supplied rates/costs exercise CityData.cpp::HowMuchLonger's rounded
     * duration through EditQueue.cpp's selected-city/category control models.
     * Engine forecasts.go owns final rates; its legacy cities.go::
     * cityTileYieldAtTile replaces EnvBase, unlike native_economy_cells.go::
     * cellYield. The final equal-rate receipt deliberately verifies authority,
     * NOT that such a server rate matches released-source terrain arithmetic.
     */
    let options = |city: &str| json!({"revision":7_i64,"city_id":city,"content_hash":"pin","operation":"append","status":"complete","items":[{"id":"UNIT_SWORDSMAN","kind":"unit","cost":460_i64},{"id":"WONDER_PYRAMIDS","kind":"wonder","cost":2160_i64},{"id":"WONDER_ARISTOTLES_LYCEUM","kind":"wonder","cost":3240_i64}]});
    let projection:ServerProjection=serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"human","players":[{"id":"human","nation_id":"nh","color_index":0_u8}],"contract":{"version":2_u32,"features":{"production_options":true}},
        "tiles":[{"id":"desert","x":1_u16,"y":1_u16,"terrain":"TERRAIN_DESERT","yields":{"food":0_i64,"production":0_i64,"gold":5_i64}},{"id":"mountain","x":2_u16,"y":1_u16,"terrain":"TERRAIN_MOUNTAIN","yields":{"food":0_i64,"production":15_i64,"gold":10_i64}}],
        "cities":[{"id":"d","owner_id":"human","tile_id":"desert","queue":[{"entry_id":"head-d","id":"UNIT_SWORDSMAN","kind":"unit","cost":460_i64}],"production_options":options("d"),"production_forecast":{"revision":7_i64,"status":"estimated","rate":15_i64,"turns":31_u32,"assumption":"constant-current-economy"}},
                  {"id":"m","owner_id":"human","tile_id":"mountain","queue":[{"entry_id":"head-m","id":"UNIT_SWORDSMAN","kind":"unit","cost":460_i64}],"production_options":options("m"),"production_forecast":{"revision":7_i64,"status":"estimated","rate":30_i64,"turns":16_u32,"assumption":"constant-current-economy"}}],
        "rules":{"content_hash":"pin","units":[{"id":"UNIT_SWORDSMAN"}],"production":[{"id":"WONDER_PYRAMIDS","kind":"wonder","cost":2160_i64},{"id":"WONDER_ARISTOTLES_LYCEUM","kind":"wonder","cost":3240_i64}]},
        "legal_actions":[{"route":"edit-production","entity_id":"d","payload":{"city_id":"d"}},{"route":"edit-production","entity_id":"m","payload":{"city_id":"m"}}]
    })).expect("owned server-shaped rates/choices");
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    let mut ui = ManagementUi::new(
        LayoutBook::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2")).expect("source LDL"),
    )
    .expect("manager");
    ui.open(ManagerKind::Build, &state, Some("d"));
    for (city, samurai, pyramids, lyceum) in [
        ("d", "31", "144", "216"),
        ("m", "16", "72", "108"),
        ("d", "31", "144", "216"),
    ] {
        assert!(
            ui.apply_local(ManagerIntent::Select("city".to_owned(), city.to_owned())),
            "actual city change"
        );
        assert!(
            ui.apply_local(ManagerIntent::Select(
                "build-category".to_owned(),
                "Units".to_owned()
            )),
            "unit tab"
        );
        assert_eq!(
            label(
                &ui,
                &state,
                "ItemsBox.UnitsList/UNIT_SWORDSMAN/cell/box.Time"
            ),
            samurai,
            "selected city owns Samurai rate"
        );
        assert!(
            ui.apply_local(ManagerIntent::Select(
                "build-category".to_owned(),
                "Wonders".to_owned()
            )),
            "wonder tab"
        );
        for (id, expected) in [
            ("WONDER_PYRAMIDS", pyramids),
            ("WONDER_ARISTOTLES_LYCEUM", lyceum),
        ] {
            assert_eq!(
                label(
                    &ui,
                    &state,
                    &format!("ItemsBox.WonderList/{id}/cell/box.Time")
                ),
                expected,
                "distinct actual wonder cost at city {city}, not a shared144 placeholder"
            );
        }
    }
    let viewer = state.viewer.as_mut().expect("viewer");
    viewer.revision = 8_i64;
    for city in &mut viewer.cities {
        city.production_forecast
            .as_mut()
            .expect("forecast")
            .revision = 8_i64;
        city.facts["production_options"]["revision"] = json!(8_i64);
    }
    let mountain = viewer.cities[1_usize]
        .production_forecast
        .as_mut()
        .expect("mountain forecast");
    mountain.rate = Some(15_i64);
    mountain.turns = Some(31_u32);
    ui.reconcile(&state);
    assert!(
        ui.apply_local(ManagerIntent::Select("city".to_owned(), "m".to_owned())),
        "mountain city"
    );
    assert_eq!(
        label(
            &ui,
            &state,
            "ItemsBox.WonderList/WONDER_PYRAMIDS/cell/box.Time"
        ),
        "144",
        "equal received rates must remain authoritative; never hide a server yield gap with client terrain simulation"
    );
}

#[test]
fn build_estimates_never_reuse_missing_stale_or_stalled_rates() {
    let (ui, mut state) = fixture();
    for (status, revision, rate) in [
        ("estimated", 6_i64, Some(14_i64)),
        ("stalled", 7_i64, Some(0_i64)),
        ("unavailable", 7_i64, Some(14_i64)),
        ("estimated", 7_i64, None),
        ("estimated", 7_i64, Some(-1_i64)),
    ] {
        let forecast = state.viewer.as_mut().expect("viewer").cities[0]
            .production_forecast
            .as_mut()
            .expect("forecast");
        status.clone_into(&mut forecast.status);
        forecast.revision = revision;
        forecast.rate = rate;
        assert_eq!(
            label(&ui, &state, "ItemsBox.UnitsList/UNIT_HOPLITE/cell/box.Time"),
            "---",
            "unavailable duration is original ASCII, never an unsupported em dash glyph"
        );
        assert_eq!(
            label(
                &ui,
                &state,
                "QueueGroup.QueueList/second/cell/StaticThing.Turns"
            ),
            "---",
            "future entries require a valid current positive rate"
        );
    }
}
