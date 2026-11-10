//! Accessible gameplay controls shared by mouse dispatch and automation.
//!
//! Stable labels/IDs describe the same LDL rectangles used for rendering.
//! Selecting tabs or units is local view state; game orders still travel through
//! the authoritative command dispatcher. Unsupported orders never mutate state.

#![expect(
    clippy::default_numeric_fallback,
    reason = "Original order slots and LDL offsets are fixed i32 coordinates"
)]

use super::layout::{end_turn_button_rect, panel_rect};

use crate::gameplay::model::{GameState, UnitKind};
use crate::gameplay::ui_model::{ControlPanelTab, InGameAction, MenuRect, TileCategory};

/// Semantic intent produced by a labeled UI interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlIntent {
    /// A pre-existing authoritative order or local view action.
    Action(InGameAction),
    /// Switch visible panel without issuing a game command.
    Tab(ControlPanelTab),
    /// Switch the source tile palette, without constructing an improvement order.
    TileCategory(TileCategory),
    /// Toggle a local released radar preference, not a gameplay order.
    Radar(crate::gameplay::model::radar::RadarOption),
    /// Activate the selected unit's original hover/click movement mode.
    ActivateUnit,
    /// Choose an attack destination without inventing a combat quote.
    ActivateAttack,
    /// Select the next living human unit.
    NextUnit,
    /// Execute one unambiguous exact viewer-advertised order for the selection.
    SelectedOrder(&'static str),
    /// Preserve an original control whose server workflow is not yet integrated.
    Unavailable(&'static str),
}

/// One discoverable, labeled original-game control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameplayControl {
    /// Stable machine-readable identifier.
    pub id: &'static str,
    /// Human-readable accessible name.
    pub label: &'static str,
    /// Logical-frame rectangle, used by the actual pointer event path.
    pub rect: MenuRect,
    /// Semantic event dispatched by activation.
    pub intent: ControlIntent,
    /// Whether the currently selected unit can use this control.
    pub enabled: bool,
}

/// Original shortcut art, exact LDL offsets and accessible view actions.
pub(super) const SHORTCUTS: [(&str, i32, i32, &str, InGameAction); 8] = [
    (
        "upcb05u.rim",
        28,
        29,
        "City Manager",
        InGameAction::OpenCityManager,
    ),
    (
        "upcb06u.rim",
        68,
        13,
        "Empire Manager",
        InGameAction::OpenCivilizationStatus,
    ),
    (
        "upcb07u.rim",
        28,
        115,
        "Trade Summary",
        InGameAction::OpenTradeManager,
    ),
    (
        "upcb08u.rim",
        112,
        29,
        "Unit Manager",
        InGameAction::OpenUnitManager,
    ),
    (
        "upcb09u.rim",
        133,
        70,
        "Diplomacy",
        InGameAction::OpenDiplomacy,
    ),
    (
        "upcb10u.rim",
        112,
        115,
        "Science Manager",
        InGameAction::OpenScienceStatus,
    ),
    (
        "upcb11u.rim",
        13,
        70,
        "National Manager",
        InGameAction::OpenNationalManager,
    ),
    (
        "upcb60u.rim",
        68,
        137,
        "Great Library",
        InGameAction::OpenGreatLibrary,
    ),
];
/// Original panel tab order and labels.
pub(super) const TABS: [(ControlPanelTab, &str); 5] = [
    (ControlPanelTab::Domestic, "Empire"),
    (ControlPanelTab::City, "City"),
    (ControlPanelTab::Unit, "Unit"),
    (ControlPanelTab::Messages, "Msgs"),
    (ControlPanelTab::TileImprovements, "Tile"),
];

/// Returns all fixed panel controls without touching SDL, files or a server.
#[must_use]
pub fn panel_controls(state: &GameState, active_tab: ControlPanelTab) -> Vec<GameplayControl> {
    let mut controls:Vec<_> = super::radar::options::switches(state).into_iter().map(|(control,_,_)|control).collect();
    controls.push(GameplayControl {
        id: "end-turn",
        label: "End Turn",
        rect: end_turn_button_rect(),
        intent: ControlIntent::Action(InGameAction::EndTurn),
        enabled: !state.authoritative || (state.network == crate::gameplay::model::NetworkStatus::Ready && state.viewer.as_ref().is_some_and(|viewer| viewer.interface.end_turn().is_some())),
    });
    for (_, x, y, label, action) in SHORTCUTS {
        controls.push(control(
            label,
            label,
            x,
            y,
            42_u32,
            42_u32,
            ControlIntent::Action(action),
            true,
        ));
    }
    add_tab_controls(&mut controls);
    if active_tab == ControlPanelTab::TileImprovements {
        add_palette_controls(&mut controls);
    }
    if active_tab != ControlPanelTab::Unit {
        return controls;
    }
    /* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
     * constructor binds NextUnitButtonActionCallback without tying it to an army;
     * SelectedUnit(no army) -> MULTIPLE_SELECTION -> NextUnmovedUnit. Installed
     * controlpanel.ldl::UnitTab.TabPanel.UnitSelectionDisplay.UnitSelect inherits
     * UNIT_LABEL_SPINNER.Next (upsp01cu/ch/cd/cx and TOOLTIP_UNIT_NEXT_UNIT_BUTTON)
     * establishes navigation; existing client geometry/scaling remains untouched.
     * Keep this navigation usable after a boarding receipt removes selection;
     * no target, order, grouping or canonical unit is invented here.
     */
    controls.push(control(
        "next-unit",
        "Next Unit",
        329_i32,
        50_i32,
        24_u32,
        25_u32,
        ControlIntent::NextUnit,
        state.units.iter().any(|unit|unit.alive&&unit.owner==crate::gameplay::model::PlayerId::Human),
    ));
    let settler = state
        .selected_unit()
        .is_some_and(|unit| unit.kind == UnitKind::Settler);
    for index in 0_i32..12_i32 {
        let (label, intent, enabled) = match index {
            0 => ("Move", ControlIntent::ActivateUnit, true),
            3 if state.authoritative => {
                let sleeping = state.selected_unit().is_some_and(|unit| matches!(unit.order, crate::gameplay::model::UnitOrder::Sentinel));
                let route = if sleeping { "wake" } else { "sleep" };
                (if sleeping { "Wake" } else { "Sleep" }, ControlIntent::Action(InGameAction::Sentinel), legal_selected_order(state, route))
            },
            3 => ("Sleep", ControlIntent::Action(InGameAction::Sentinel), true),
            4 if settler => (
                "Settle",
                ControlIntent::Action(InGameAction::Settle),
                !state.authoritative || legal_selected_order(state, "found-city"),
            ),
            8 if settler => (
                "Add to City",
                ControlIntent::Unavailable("Server has no Add to City route"),
                false,
            ),
            9 => (
                "Board Transport",
                ControlIntent::SelectedOrder("embark"),
                !candidate_orders(state, "embark").is_empty(),
            ),
            /* Released Orders.txt::ORDER_UNLOAD(slot10/upsi03) ->
             * UnitControlPanel::GiveOrder/ControlPanelWindow::BeginOrderDelivery
             * consumes explicit cargo switches; payload actor is cargo, not ship.
             */
            10 => ("Unload",ControlIntent::SelectedOrder("disembark"),crate::gameplay::ui_model::transport::can_unload(state)),
            11 => (
                "Disband",
                ControlIntent::Action(InGameAction::Disband),
                legal_selected_order(state, "disband"),
            ),
            /* Released ArmyData.cpp::VerifyAttack and script.slc110/110b
             * guard explicit Attack too. Controlpanel orders keep their current
             * source slot/art; army-level combatActions supply exact targets.
             */
            1 if !settler => {
                ("Attack", ControlIntent::ActivateAttack, can_pick_attack_target(state))
            },
            2 if !settler => (
                "Fortify",
                ControlIntent::Action(InGameAction::Fortify),
                legal_selected_order(state, "fortify"),
            ),
            _ => (
                "Unavailable Order",
                ControlIntent::Unavailable("Unavailable Order"),
                false,
            ),
        };
        let rect = order_rect(index);
        controls.push(GameplayControl {
            id: label,
            label,
            rect,
            intent,
            enabled: enabled && state.selected_unit().is_some() && state.network == crate::gameplay::model::NetworkStatus::Ready,
        });
    }
    controls
}

/// Original five palette radios are local views, never improvement commands.
fn add_palette_controls(controls: &mut Vec<GameplayControl>) {
    for (index, category) in [TileCategory::Land, TileCategory::Ocean, TileCategory::Special, TileCategory::TerraformLand, TileCategory::TerraformOcean].into_iter().enumerate() {
        let (id, label) = category.control();
        controls.push(control(id, label, 207_i32, 62_i32.saturating_add(i32::try_from(index).unwrap_or(0_i32).saturating_mul(20_i32)), 145_u32, 15_u32, ControlIntent::TileCategory(category), true));
    }
}

/// Adds only the five source panel tabs, keeping order controls independent.
fn add_tab_controls(controls: &mut Vec<GameplayControl>) {
    for (index, (tab, label)) in TABS.into_iter().enumerate() {
        let x = 189_i32.saturating_add(
            i32::try_from(index).map_or(0_i32, |value| value.saturating_mul(65_i32)),
        );
        controls.push(control(
            label,
            label,
            x,
            17_i32,
            65_u32,
            28_u32,
            ControlIntent::Tab(tab),
            true,
        ));
    }
}

/// Uses viewer-authorized identity/route; no local capability guesses.
fn legal_selected_order(state: &GameState, route: &str) -> bool {
    selected_order(state, route).is_some()
}

/// A target chooser is required for multiple transports; never silently board the
/// first eligible one. The selected unit's exact ID is retained in the payload.
fn selected_order<'state>(
    state: &'state GameState,
    route: &str,
) -> Option<&'state crate::gameplay::server::interface::LegalAction> {
    let candidates = candidate_orders(state, route);
    (candidates.len() == 1).then(|| candidates[0])
}

/* Server visibility.go::combatActions advertises attacker ArmyID as entity_id,
 * unlike unit orders. Released ArmyData.cpp::VerifyAttack acts on that army;
 * retain the selected unit's received army, never choose another owned army.
 */
/// Exact selected-unit candidates; multiple targets require an explicit chooser.
fn candidate_orders<'state>(state: &'state GameState, route: &str) -> Vec<&'state crate::gameplay::server::interface::LegalAction> {
    let Some(unit) = state.selected_unit() else { return Vec::new(); };
    if route=="embark" {return crate::gameplay::ui_model::transport::boarding::actions(state,unit.id,None);}
    let Some(viewer) = state.viewer.as_ref() else { return Vec::new(); };
    let Some(source) = viewer.units.iter().find(|source| crate::gameplay::model::UnitId::from_server_id(&source.id) == unit.id) else { return Vec::new(); };
    viewer.interface.legal_actions.iter().filter(|action| action.route == route && (if route == "combat" { source.facts["army_id"].as_str() == Some(action.entity_id.as_str()) } else { action.entity_id == source.id }) && action.http_supported()).collect()
}

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * UpdateOrderButtons enables ORDER_TEST_NEEDS_TARGET/INVALID_TARGET/NO_MOVEMENT;
 * GiveOrder -> controlpanelwindow.cpp::ControlPanelWindow::BeginOrderDelivery
 * enters ORDER_PENDING for Orders.txt::ORDER_ATTACK (CanAttack/AttackPosition,
 * slot1/upsi27). Installed controlpanel.ldl::ControlPanelWindow.UnitTab.TabPanel.
 * UnitOrderButtonGrid.Order1 retains its original geometry and art.
 * A combat quote authorizes EXECUTION, not entering target selection. Use only
 * received own attack capability + army + current advertised movement intent,
 * or an exact current army quote, for the picker. Both origins select a map
 * cell, NEVER a defender or army-setup dialog. Player.cpp::InsertUnitReference
 * assigns retail singletons; missing legacy server assignment remains explicit
 * instead of introducing a non-retail Attack wizard.
 */
/// A capable own unit with current army authority/preparation can pick a target.
fn can_pick_attack_target(state: &GameState) -> bool {
    state.selected_unit().is_some_and(|unit| crate::gameplay::ui_model::combat::can_target(state, unit.id))
}

/// Resolves a semantic interaction by accessible label, with no coordinate clicking.
#[must_use]
pub fn intent_for_label(
    state: &GameState,
    active_tab: ControlPanelTab,
    label: &str,
) -> Option<ControlIntent> {
    panel_controls(state, active_tab)
        .into_iter()
        .find(|control| {
            control.enabled && (control.label.eq_ignore_ascii_case(label) || control.id == label)
        })
        .map(|control| control.intent)
}

/// Finds the same semantic interaction under a real SDL logical pointer position.
pub(super) fn intent_at(
    state: &GameState,
    active_tab: ControlPanelTab,
    x: i32,
    y: i32,
) -> Option<ControlIntent> {
    panel_controls(state, active_tab)
        .into_iter()
        .find(|control| control.enabled && control.rect.contains(x, y))
        .map(|control| control.intent)
}

/// Applies both accessible and pointer intents through the same runtime dispatch.
pub(super) fn apply_intent(
    intent: ControlIntent,
    state: &mut GameState,
    ui: &mut crate::gameplay::ui_model::InGameUiModel,
    camera: &mut super::Camera,
    movement: &mut super::MovementInputState,
    authority: Option<&mut super::RuntimeAuthority>,
) -> Option<crate::gameplay::GameplayOutcome> {
    if !matches!(intent, ControlIntent::Action(_) | ControlIntent::Unavailable(_) | ControlIntent::SelectedOrder(_)) { super::sound_input::click(ui); }
    match intent {
        ControlIntent::Action(action) => {
            return super::apply_ui_action(action, state, ui, camera, movement, authority);
        }
        ControlIntent::Tab(tab) => {
            ui.active_tab = tab;
            ui.status_text.clear();
        }
        ControlIntent::TileCategory(category) => {
            ui.tile_category = category;
        }
        ControlIntent::Radar(option)=>{movement.radar_switch=None;ui.radar_pressed=None;super::radar::options::activate(option,state,ui);}
        ControlIntent::ActivateUnit => {
            if let Some(position) = state.selected_unit().map(|unit| unit.position) {
                super::begin_or_activate_unit_drag(state, movement, position);
                movement.cancel_drag();
            }
        }
        ControlIntent::ActivateAttack | ControlIntent::SelectedOrder("combat") => {
            if let Some(unit) = state.selected_unit().map(|selected| selected.id) {
                super::combat::begin_targeting(state, ui, movement, unit);
            }
        }
        ControlIntent::NextUnit => {
            movement.deactivate();
            if state.selected_unit().is_none() {
                crate::gameplay::model::selection::select_next_needing_orders(state);
                ui.stack_expanded=false;
                if let Some(unit)=state.selected_unit() {camera.center_on(unit.position);}
                return None;
            }
            if !ui.stack_expanded {
                ui.stack_expanded = true;
                return None;
            }
            let ids: Vec<_> = state
                .units
                .iter()
                .filter(|unit| unit.alive && unit.owner == crate::gameplay::model::PlayerId::Human)
                .map(|unit| unit.id)
                .collect();
            if !ids.is_empty() {
                let next = ids
                    .iter()
                    .position(|id| Some(*id) == state.selected_unit)
                    .map_or(0_usize, |index| {
                        index
                            .saturating_add(1_usize)
                            .checked_rem(ids.len())
                            .unwrap_or(0_usize)
                    });
                if state.select_unit(ids[next]) {
                    *camera = super::Camera::centered_on_selected(state);
                    movement.deactivate();
                }
            }
        }
        ControlIntent::SelectedOrder("disembark") => {super::transport_input::begin(state,ui,movement);}
        ControlIntent::SelectedOrder(route) => {
            if let Some(action) = selected_order(state, route).cloned() {
                super::context_input::apply_context_intent(
                    crate::gameplay::ui_model::context::ContextIntent::Submit(action),
                    state,
                    ui,
                    movement,
                    authority,
                );
                movement.retain_selectable(state);
            } else {
                super::sound_input::click(ui);
                ui.operation = crate::gameplay::ui_model::operations::OperationDialog::actions(state, "Choose Target", candidate_orders(state, route).into_iter().cloned());
            }
        }
        ControlIntent::Unavailable(label) => {
            ui.status_text = format!("{label}: server workflow not yet integrated");
        }
    }
    None
}

/// Source 4×3 order-button geometry shared by painting and event dispatch.
pub(super) fn order_rect(index: i32) -> MenuRect {
    let x = 366_i32.saturating_add(index.rem_euclid(4_i32).saturating_mul(42_i32));
    let y = 57_i32.saturating_add(index.div_euclid(4_i32).saturating_mul(32_i32));
    let rect = panel_rect(x, y, 40_u32, 30_u32);
    MenuRect {
        x: rect.x(),
        y: rect.y(),
        width: rect.width(),
        height: rect.height(),
    }
}

/// Constructs one panel-relative descriptor with explicitly sized geometry.
#[expect(
    clippy::too_many_arguments,
    reason = "Flat source control descriptions are easier to audit against LDL coordinates"
)]
fn control(
    id: &'static str,
    label: &'static str,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    intent: ControlIntent,
    enabled: bool,
) -> GameplayControl {
    let rect = panel_rect(x, y, width, height);
    GameplayControl {
        id,
        label,
        rect: MenuRect {
            x: rect.x(),
            y: rect.y(),
            width: rect.width(),
            height: rect.height(),
        },
        intent,
        enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlIntent, apply_intent, intent_at, intent_for_label, panel_controls};
    use crate::gameplay::model::GameState;
    use crate::gameplay::runtime::{Camera, MovementInputState};
    use crate::gameplay::ui_model::InGameUiModel;
    use crate::gameplay::ui_model::{ControlPanelTab, InGameAction};

    #[test]
    fn original_controls_never_paint_unimplemented_orders_as_enabled() {
        let state = GameState::new(24, 18, 1, 42);
        for control in panel_controls(&state, ControlPanelTab::Unit) {
            if matches!(control.intent, ControlIntent::Unavailable(_)) {
                assert!(
                    !control.enabled,
                    "{} has no implemented operation and must not pretend to be enabled",
                    control.label
                );
            }
        }
    }

    #[test]
    fn boarding_requires_one_exact_selected_unit_and_transport_not_a_first_candidate() {
        let mut projection:crate::gameplay::server::ServerProjection=serde_json::from_str(r#"{"revision":1,"turn":1,"viewer_player_id":"human","tiles":[{"id":"a","x":0,"y":0,"terrain":"plains"}],"units":[{"id":"passenger","type_id":"UNIT_WARRIOR","owner_id":"human","tile_id":"a"},{"id":"carrier","type_id":"UNIT_CARGO_HELICOPTER","owner_id":"human","tile_id":"a","cargo_capacity":2,"cargo_domains":["land"]}],"legal_actions":[{"route":"embark","entity_id":"passenger","target_id":"carrier","payload":{"unit_id":"passenger","transport_id":"carrier"}}]}"#).expect("embark fixture");
        let state = GameState::from_server_projection(&projection, 1, 42);
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Board Transport"),
            Some(ControlIntent::SelectedOrder("embark")),
            "one eligible exact transport is actionable"
        );
        assert_eq!(
            super::selected_order(&state, "embark")
                .expect("exact action")
                .payload["transport_id"]
                .as_str(),
            Some("carrier"),
            "canonical transport identity"
        );
        let mut other = projection.units[1_usize].clone();
        other.id = "other-carrier".to_owned();
        projection.units.push(other);
        let mut action = projection.interface.legal_actions[0_usize].clone();
        action.target_id = "other-carrier".to_owned();
        action.payload["transport_id"] = serde_json::json!("other-carrier");
        projection.interface.legal_actions.push(action);
        let multiple = GameState::from_server_projection(&projection, 1, 42);
        assert_eq!(
            intent_for_label(&multiple, ControlPanelTab::Unit, "Board Transport"),
            Some(ControlIntent::SelectedOrder("embark")),
            "multiple targets open an explicit chooser, never a first-target shortcut"
        );
        let mut chooser_state = multiple;
        let mut ui = crate::gameplay::ui_model::InGameUiModel::default();
        let mut camera = super::super::Camera::centered_on_selected(&chooser_state);
        let mut movement = super::super::MovementInputState::default();
        super::apply_intent(ControlIntent::SelectedOrder("embark"), &mut chooser_state, &mut ui, &mut camera, &mut movement, None);
        assert_eq!(ui.operation.as_ref().map(|dialog| dialog.choices.len()), Some(2_usize), "both exact target choices retained without submitting either");
    }

    #[test]
    fn attack_availability_requires_an_exact_advertised_army_target_not_a_war_declaration() {
        for (army, entity, offered, available) in [
            ("our-army", "our-army", true, true),
            ("our-army", "our-army", false, false),
            ("", "our-army", true, false),
            ("our-army", "different-army", true, false),
            ("our-army", "our-unit", true, false),
        ] {
            let mut snapshot = serde_json::json!({"revision":7_i64,"turn":2_u32,
                "tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"plains"},{"id":"b","x":2_u16,"y":1_u16,"terrain":"plains"}],
                "units":[{"id":"our-unit","owner_id":"human","tile_id":"a","army_id":army,"type_id":"UNIT_HOPLITE"},
                    {"id":"enemy-unit","owner_id":"rival","tile_id":"b","army_id":"their-army","type_id":"UNIT_WARRIOR"}],
                "diplomacy":{"relations":[{"target_player_id":"rival","regard":"neutral"}]},
                "legal_actions":[]});
            if offered {
                snapshot["legal_actions"] = serde_json::json!([{"route":"combat","entity_id":entity,"target_id":"their-army",
                    "payload":{"attacker_army_id":entity,"defender_army_id":"their-army"}}]);
            }
            let projection: crate::gameplay::server::ServerProjection = serde_json::from_value(snapshot).expect("accurate army combat action shape");
            let mut state = GameState::from_server_projection(&projection, 2_u8, 7_u64);
            let unit = crate::gameplay::model::UnitId::from_server_id("our-unit");
            state.selected_unit = Some(unit);
            assert_eq!(intent_for_label(&state, ControlPanelTab::Unit, "Attack").is_some(), available,
                "panel requires received selected-army action, army={army:?}, entity={entity}, offered={offered}");
            let context = crate::gameplay::ui_model::context::ContextView::for_unit(&state, unit, 300_i32, 200_i32).expect("own unit context");
            assert_eq!(context.activate("Attack").is_some(), available, "context and panel share exact-army availability even at peace");
            if available {
                for network in [crate::gameplay::model::NetworkStatus::Pending, crate::gameplay::model::NetworkStatus::Resynchronizing] {
                    state.network = network;
                    assert!(intent_for_label(&state, ControlPanelTab::Unit, "Attack").is_none(), "network {network:?} blocks the order panel");
                }
            }
        }
    }

    #[test]
    fn fortify_and_sleep_never_share_an_authoritative_command() {
        let projection:crate::gameplay::server::ServerProjection=serde_json::from_str(r#"{"revision":1,"turn":1,"tiles":[{"id":"a","x":0,"y":0,"terrain":"plains"}],"units":[{"id":"guard","type_id":"UNIT_WARRIOR","owner_id":"human","tile_id":"a"}],"legal_actions":[{"route":"fortify","entity_id":"guard","payload":{"unit_id":"guard"}}]}"#).expect("legal fortify");
        let state = GameState::from_server_projection(&projection, 1, 42);
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Fortify"),
            Some(ControlIntent::Action(InGameAction::Fortify)),
            "physical fortification uses Fortify"
        );
        assert!(
            intent_for_label(&state, ControlPanelTab::Unit, "Sleep").is_none(),
            "server has no distinct sleep route"
        );
    }

    #[test]
    fn accessible_activation_and_real_pointer_dispatch_share_original_rectangles() {
        let state = GameState::new(24_u16, 18_u16, 5_u8, 42_u64);
        for label in ["End Turn", "Settle", "Move", "Great Library", "Unit"] {
            let descriptor = panel_controls(&state, ControlPanelTab::Unit)
                .into_iter()
                .find(|control| control.label == label)
                .expect("original control is discoverable");
            assert_eq!(
                intent_for_label(&state, ControlPanelTab::Unit, label),
                intent_at(
                    &state,
                    ControlPanelTab::Unit,
                    descriptor.rect.x.saturating_add(10_i32),
                    descriptor.rect.y.saturating_add(10_i32)
                ),
                "accessible and mouse paths must agree for {label}"
            );
        }
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Settle"),
            Some(ControlIntent::Action(InGameAction::Settle)),
            "Settle routes through the same authoritative action as B"
        );
    }

    #[test]
    fn labeled_buttons_drive_selection_tabs_and_nonmutating_unsupported_orders() {
        let mut state = GameState::new(24_u16, 18_u16, 5_u8, 42_u64);
        state.popups.clear();
        let initial = state.selected_unit;
        let initial_units = state.units.clone();
        let mut ui = InGameUiModel::default();
        let mut camera = Camera::centered_on_selected(&state);
        let mut movement = MovementInputState::default();
        movement.actors.speed = 9;
        for label in [
            "Move",
            "Next Unit",
            "Next Unit",
            "Next Unit",
            "Empire",
            "Unit",
            "Great Library",
        ] {
            let intent = intent_for_label(&state, ui.active_tab, label)
                .expect("original labeled control enabled");
            assert_eq!(
                apply_intent(
                    intent,
                    &mut state,
                    &mut ui,
                    &mut camera,
                    &mut movement,
                    None
                ),
                None,
                "view interaction remains in game"
            );
            match label {
                "Move" => assert_eq!(
                    movement.active_unit(),
                    initial,
                    "move activates selected unit"
                ),
                "Next Unit" => assert_eq!(
                    movement.active_unit(),
                    None,
                    "cycling clears old movement input"
                ),
                "Empire" => assert_eq!(
                    ui.active_tab,
                    ControlPanelTab::Domestic,
                    "real tab switches"
                ),
                "Unit" => assert_eq!(
                    ui.active_tab,
                    ControlPanelTab::Unit,
                    "unit controls restored"
                ),
                "Great Library" => assert!(
                    ui.great_library.is_some(),
                    "shortcut reaches existing library model"
                ),
                _ => {}
            }
        }
        assert_eq!(
            movement.actors.speed, 9_i32,
            "selection changes preserve the animation-speed profile"
        );
        assert!(
            intent_for_label(&state, ControlPanelTab::Unit, "Disband").is_none(),
            "Disband without a legal server action is disabled, not a fake usable button"
        );
        assert_eq!(
            state.selected_unit, initial,
            "next-unit cycling wraps to the first owned unit"
        );
        assert_eq!(
            state.units, initial_units,
            "view controls and unsupported Disband never mutate real units"
        );
        state.units.clear();
        state.selected_unit = None;
        for intent in [ControlIntent::NextUnit, ControlIntent::ActivateUnit] {
            assert_eq!(
                apply_intent(
                    intent,
                    &mut state,
                    &mut ui,
                    &mut camera,
                    &mut movement,
                    None
                ),
                None,
                "empty selection is safe"
            );
        }
    }

    /// A received boarding/disband can remove the selected actor; source Next
    /// remains navigation rather than a disabled control or an empty-grid trap.
    #[test]
    fn next_unit_recovers_no_selection_without_waking_ordered_units_or_sending_orders() {
        let mut state=GameState::new(24_u16,18_u16,5_u8,42_u64);
        let candidate=state.units.iter().rfind(|unit|unit.owner==crate::gameplay::model::PlayerId::Human&&unit.alive&&unit.movement_points>0_i16).expect("own eligible input").id;
        for unit in state.units.iter_mut().filter(|unit|unit.owner==crate::gameplay::model::PlayerId::Human) {if unit.id!=candidate {unit.order=crate::gameplay::model::UnitOrder::Sentinel;}}
        state.selected_unit=None;let before=state.units.clone();let mut ui=InGameUiModel::default();let mut camera=Camera::centered_on_selected(&state);let mut movement=MovementInputState::default();
        let intent=intent_for_label(&state,ControlPanelTab::Unit,"Next Unit").expect("source Next remains enabled after selected actor disappears");
        apply_intent(intent,&mut state,&mut ui,&mut camera,&mut movement,None);
        assert_eq!(state.selected_unit,Some(candidate),"one press reaches received eligible unit, not a blank grid or sleeping neighbor");assert!(!ui.stack_expanded,"no selection must not open an empty portrait grid");assert_eq!(state.units,before,"manual selection changes no unit or order");
    }
    #[test]
    fn disabled_order_slots_and_missing_selection_cannot_issue_commands() {
        let mut state = GameState::new(24_u16, 18_u16, 5_u8, 42_u64);
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Unavailable Order"),
            None,
            "blank cells are inert"
        );
        state.selected_unit = None;
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Settle"),
            None,
            "no selection cannot settle"
        );
        assert_eq!(
            intent_for_label(&state, ControlPanelTab::Unit, "Unknown"),
            None,
            "unknown labels never activate a neighbor"
        );
    }
}
