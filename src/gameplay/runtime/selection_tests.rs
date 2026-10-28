//! Native selection regressions: only in-memory input/state, never services or writes.
use super::{Camera, MovementInputState, apply_finalized_move_path, handle_event};
use crate::gameplay::model::{
    City, CityId, FogState, GameState, MapPoint, PlayerId, TerrainKind, UnitId, UnitOrder,
};
use crate::gameplay::ui_model::{ControlPanelTab, InGameUiModel};
use sdl2::{event::Event, mouse::MouseButton};

/// One owned city and two independently orderable units on a known passable map.
fn scene() -> (GameState, InGameUiModel, Camera, MovementInputState) {
    let mut state = GameState::new(24_u16, 18_u16, 1_u8, 42_u64);
    state.popups.clear();
    for tile in &mut state.tiles {
        tile.fog = FogState::Visible;
        tile.terrain = TerrainKind::Grassland;
        tile.feature = None;
    }
    let mut first = state.selected_unit().expect("starter").clone();
    first.position = MapPoint::new(5_u16, 5_u16);
    first.movement_points = 300_i16;
    first.max_movement_points = 300_i16;
    let mut second = first.clone();
    second.id = UnitId(999_u32);
    second.position = MapPoint::new(7_u16, 5_u16);
    state.units = vec![first, second];
    state.selected_unit = None;
    state.cities = vec![City {
        id: CityId(77_u32),
        owner: PlayerId::Human,
        position: MapPoint::new(5_u16, 5_u16),
        name: "Rome".to_owned(),
        build_item: String::new(),
    }];
    let mut camera = Camera::for_test_identity();
    camera.center_on(MapPoint::new(5_u16, 5_u16));
    (
        state,
        InGameUiModel::default(),
        camera,
        MovementInputState::default(),
    )
}

/// Real SDL down/up, rather than invoking a city callback directly.
fn click(
    state: &mut GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    movement: &mut MovementInputState,
    point: MapPoint,
) {
    let (x, y) = camera.tile_click_center_to_screen(point);
    for down in [true, false] {
        let event = if down {
            Event::MouseButtonDown {
                timestamp: 0_u32,
                window_id: 0_u32,
                which: 0_u32,
                mouse_btn: MouseButton::Left,
                clicks: 1_u8,
                x,
                y,
            }
        } else {
            Event::MouseButtonUp {
                timestamp: 0_u32,
                window_id: 0_u32,
                which: 0_u32,
                mouse_btn: MouseButton::Left,
                clicks: 1_u8,
                x,
                y,
            }
        };
        assert!(
            handle_event(&event, state, ui, camera, movement, None).is_none(),
            "selection stays in game"
        );
    }
}

#[test]
fn city_selection_empty_city_and_repeated_shared_tile_clicks_use_exact_panel_identity() {
    let (mut state, mut ui, mut camera, mut movement) = scene();
    let point = state.cities[0_usize].position;
    let first = state.units[0_usize].id;
    let mut other = state.cities[0_usize].clone();
    other.id = CityId(78_u32);
    other.position = MapPoint::new(4_u16, 5_u16);
    state.cities.insert(0_usize, other);
    for city in [false, true, false, true] {
        click(&mut state, &mut ui, &mut camera, &mut movement, point);
        assert_eq!(
            state.selected_unit,
            if city { None } else { Some(first) },
            "shared tile alternates exclusive unit/city selection"
        );
        assert_eq!(
            ui.active_tab,
            if city {
                ControlPanelTab::City
            } else {
                ControlPanelTab::Unit
            },
            "selection drives the source panel"
        );
        assert_eq!(
            state.selected_city,
            city.then_some(CityId(77_u32)),
            "map reticle identity is exclusive"
        );
        if city {
            assert_eq!(
                ui.selected_city,
                Some(CityId(77_u32)),
                "exact city, not first-city fallback"
            );
            assert_eq!(
                movement.active_unit(),
                None,
                "city cannot retain an active unit path"
            );
        }
    }
    state.units.clear();
    click(&mut state, &mut ui, &mut camera, &mut movement, point);
    assert_eq!(
        ui.selected_city,
        Some(CityId(77_u32)),
        "empty city is selectable"
    );
    assert_eq!(
        state.selected_unit, None,
        "empty city never fabricates a unit"
    );
    assert!(state.popups.is_empty(), "selection submits no order");
}

#[test]
fn city_selection_empty_city_overrides_active_hover_without_moving_the_unit() {
    let (mut state, mut ui, mut camera, mut movement) = scene();
    state.cities[0_usize].position = MapPoint::new(6_u16, 5_u16);
    let origin = state.units[0_usize].position;
    click(&mut state, &mut ui, &mut camera, &mut movement, origin);
    click(
        &mut state,
        &mut ui,
        &mut camera,
        &mut movement,
        MapPoint::new(6_u16, 5_u16),
    );
    assert_eq!(
        state.units[0_usize].position, origin,
        "city selection is not a movement destination click"
    );
    assert_eq!(
        ui.active_tab,
        ControlPanelTab::City,
        "empty city selects city panel"
    );
}

#[test]
fn move_selection_success_hands_off_even_with_points_left_and_exhausted_extra_order_stays() {
    let (mut state, _ui, _camera, mut movement) = scene();
    state.cities.clear();
    let first = state.units[0_usize].id;
    let second = state.units[1_usize].id;
    assert!(state.select_unit(first), "select mover");
    apply_finalized_move_path(
        &mut state,
        &mut movement,
        None,
        first,
        &[MapPoint::new(6_u16, 5_u16)],
    );
    assert_eq!(
        state.units[0_usize].position,
        MapPoint::new(6_u16, 5_u16),
        "movement actually occurred"
    );
    assert_eq!(
        state.selected_unit,
        Some(second),
        "successful movement selects next unit needing orders"
    );
    state.units[0_usize].movement_points = 0_i16;
    assert!(state.select_unit(first), "explicit exhausted selection");
    apply_finalized_move_path(
        &mut state,
        &mut movement,
        None,
        first,
        &[MapPoint::new(6_u16, 6_u16)],
    );
    assert_eq!(
        state.selected_unit,
        Some(first),
        "additional order without movement keeps exhausted unit selected"
    );
}

#[test]
fn move_selection_skips_sleeping_dead_foreign_ordered_and_exhausted_then_deselects_last() {
    let (mut state, _ui, _camera, mut movement) = scene();
    state.cities.clear();
    let first = state.units[0_usize].id;
    for variant in 0_u8..5_u8 {
        let mut blocked = state.units[1_usize].clone();
        blocked.id = UnitId(1000_u32.saturating_add(u32::from(variant)));
        match variant {
            0_u8 => blocked.order = UnitOrder::Sentinel,
            1_u8 => blocked.alive = false,
            2_u8 => blocked.owner = PlayerId::Server("foreign".to_owned()),
            3_u8 => {
                blocked.order = UnitOrder::MoveTo {
                    path: vec![MapPoint::new(8_u16, 5_u16)],
                }
            }
            _ => blocked.movement_points = 0_i16,
        }
        state.units.push(blocked);
    }
    state.units.remove(1_usize);
    assert!(state.select_unit(first), "select last eligible");
    apply_finalized_move_path(
        &mut state,
        &mut movement,
        None,
        first,
        &[MapPoint::new(6_u16, 5_u16)],
    );
    assert_eq!(
        state.selected_unit, None,
        "no eligible next unit means no selection, never reselect mover"
    );
    assert_eq!(
        movement.active_unit(),
        None,
        "previous mover cannot retain a second reticle"
    );
}

#[test]
fn city_selection_stationary_cycle_never_replaces_a_drag_or_survives_focus_loss_or_revision_change()
{
    for cancel in 0_u8..3_u8 {
        let (mut state, mut ui, mut camera, mut movement) = scene();
        let point = state.cities[0_usize].position;
        click(&mut state, &mut ui, &mut camera, &mut movement, point);
        let (x, y) = camera.tile_click_center_to_screen(point);
        assert!(
            handle_event(
                &Event::MouseButtonDown {
                    timestamp: 0_u32,
                    window_id: 0_u32,
                    which: 0_u32,
                    mouse_btn: MouseButton::Left,
                    clicks: 1_u8,
                    x,
                    y
                },
                &mut state,
                &mut ui,
                &mut camera,
                &mut movement,
                None
            )
            .is_none(),
            "repeat press"
        );
        match cancel {
            0_u8 => {
                movement.extend_drag_to(&state, MapPoint::new(6_u16, 5_u16));
                movement.extend_drag_to(&state, point);
            }
            1_u8 => {
                assert!(
                    handle_event(
                        &Event::Window {
                            timestamp: 0_u32,
                            window_id: 0_u32,
                            win_event: sdl2::event::WindowEvent::FocusLost
                        },
                        &mut state,
                        &mut ui,
                        &mut camera,
                        &mut movement,
                        None
                    )
                    .is_none(),
                    "focus cancellation"
                );
            }
            _ => {
                state.viewer = Some(crate::gameplay::server::ServerProjection {
                    revision: 2_i64,
                    ..crate::gameplay::server::ServerProjection::default()
                });
            }
        }
        assert!(
            handle_event(
                &Event::MouseButtonUp {
                    timestamp: 0_u32,
                    window_id: 0_u32,
                    which: 0_u32,
                    mouse_btn: MouseButton::Left,
                    clicks: 1_u8,
                    x,
                    y
                },
                &mut state,
                &mut ui,
                &mut camera,
                &mut movement,
                None
            )
            .is_none(),
            "canceled release"
        );
        assert_eq!(
            state.selected_city, None,
            "drag-return/focus/stale release never cycles into city"
        );
    }
}

#[test]
fn city_selection_foreign_hidden_remembered_and_modal_clicks_never_select_city() {
    for blocked in 0_u8..4_u8 {
        let (mut state, mut ui, mut camera, mut movement) = scene();
        state.units.clear();
        let point = state.cities[0_usize].position;
        match blocked {
            0_u8 => state.cities[0_usize].owner = PlayerId::Server("foreign".to_owned()),
            1_u8 | 2_u8 => {
                state.tiles.iter_mut().for_each(|tile| {
                    tile.fog = if blocked == 1_u8 {
                        FogState::Hidden
                    } else {
                        FogState::Explored
                    }
                });
            }
            _ => ui.map_info = Some(point),
        }
        click(&mut state, &mut ui, &mut camera, &mut movement, point);
        assert_eq!(
            state.selected_city, None,
            "only unblocked current owned observations select"
        );
        assert!(
            state.units.is_empty(),
            "no selection-induced canonical actors"
        );
    }
}
