//! Map context actions from `controlpanelwindow.cpp:BuildCityList/BuildUnitList`.
//!
//! Visible source controls with no server operation remain explicitly disabled;
//! opening a menu cannot issue a command or mutate the authoritative game.

use super::MenuRect;
use crate::gameplay::model::{
    CityId, FogState, GameState, MapPoint, PlayerId, Unit, UnitId, UnitKind,
};
use crate::gameplay::server::interface::LegalAction;

/// Explicit intent, evaluated only after player selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextIntent {
    /// Open city management for this exact city.
    City(CityId),
    /// Open production for this exact city.
    Build(CityId),
    /// Open army composition for this exact unit.
    Army(UnitId),
    /// Activate movement for the clicked unit, not another selected unit.
    Move(UnitId),
    /// Select an enemy map cell with this exact army, never a defender member.
    Attack(UnitId),
    /// Parameterized currently authorized city operation.
    Command(Box<super::management::ManagerCommand>),
    /// Explicit input/target confirmation, without dispatch on menu open.
    Dialog(Box<super::operations::OperationDialog>),
    /// Execute a server-projected legal payload verbatim.
    Submit(LegalAction),
    /// Inspect viewer-known map information.
    MapInfo(MapPoint),
    /// Base-game operation absent from the current authoritative contract.
    Unavailable(&'static str),
}

/// Source-order menu row with a stable accessible label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextRow {
    /// Visible and accessible label.
    pub label: &'static str,
    /// Action owned by this row; disabled actions carry a reason.
    pub intent: ContextIntent,
}

impl ContextRow {
    /// Unavailable source actions are never falsely advertised as functional.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        !matches!(self.intent, ContextIntent::Unavailable(_))
    }
}

/// Weakly-modal menu clamped inside the native logical game frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextView {
    /// Exact context cell (received canonical position for an explicit actor),
    /// retained while the camera moves; never inferred from sprite overlap.
    pub point: MapPoint,
    /// Window geometry shared by SDL and semantic interaction tests.
    pub rect: MenuRect,
    /// Source-order rows.
    pub rows: Vec<ContextRow>,
    /// Keyboard-selected row; pointer motion restores hover presentation.
    pub focused: usize,
    /// Whether keyboard navigation currently owns row highlighting.
    pub keyboard_focus: bool,
}

impl ContextView {
    /// Constructs a menu only from viewer-visible context; no command is sent.
    #[must_use]
    pub fn new(state: &GameState, point: MapPoint, x: i32, y: i32) -> Option<Self> {
        Self::from_rows(point, context_at(state, point), x, y)
    }

    /// Original `ArmyContextClick` popup for one exact received owned actor,
    /// independent of selected neighbor/city priority or its displayed motion.
    #[must_use]
    pub fn for_unit(state: &GameState, id: UnitId, x: i32, y: i32) -> Option<Self> {
        let unit = state
            .units
            .iter()
            .find(|unit| unit.id == id && unit.alive && unit.owner == PlayerId::Human)?;
        Self::from_rows(
            unit.position,
            append_cell_rows(state, unit.position, unit_rows(state, unit)),
            x,
            y,
        )
    }

    /// Common source-order popup clamp; creation cannot dispatch an action.
    fn from_rows(point: MapPoint, rows: Vec<ContextRow>, x: i32, y: i32) -> Option<Self> {
        if rows.is_empty() {
            return None;
        }
        let width = rows
            .iter()
            .map(|row| {
                u32::try_from(row.label.len())
                    .unwrap_or(0)
                    .saturating_mul(7)
                    .saturating_add(14)
            })
            .max()
            .unwrap_or(100);
        let height = u32::try_from(rows.len())
            .unwrap_or(0)
            .saturating_mul(16)
            .saturating_add(4);
        Some(Self {
            point,
            rect: MenuRect {
                x: x.clamp(
                    0,
                    crate::gameplay::display::signed().0.saturating_sub(i32::try_from(width).unwrap_or(800)),
                ),
                y: y.clamp(
                    24,
                    crate::gameplay::display::signed().1
                        .saturating_sub(i32::try_from(height).unwrap_or(600))
                        .max(24),
                ),
                width,
                height,
            },
            rows,
            focused: 0,
            keyboard_focus: false,
        })
    }

    /// Moves keyboard focus through enabled rows only, with bounded wraparound.
    pub fn move_focus(&mut self, delta: i32) {
        let length = i32::try_from(self.rows.len()).unwrap_or(0_i32);
        if length == 0_i32 {
            return;
        }
        for _ in 0..self.rows.len() {
            self.focused = usize::try_from(
                i32::try_from(self.focused)
                    .unwrap_or(0_i32)
                    .saturating_add(delta)
                    .rem_euclid(length),
            )
            .unwrap_or(0_usize);
            if self.rows[self.focused].enabled() {
                break;
            }
        }
        self.keyboard_focus = true;
    }

    /// Resolves explicit Enter activation; merely focusing a row has no effect.
    #[must_use]
    pub fn focused_intent(&self) -> Option<ContextIntent> {
        self.rows
            .get(self.focused)
            .filter(|row| row.enabled())
            .map(|row| row.intent.clone())
    }

    /// Half-open menu row geometry, excluding the two-pixel frame.
    #[must_use]
    pub fn row_rect(&self, index: usize) -> Option<MenuRect> {
        self.rows.get(index)?;
        Some(MenuRect {
            x: self.rect.x.saturating_add(2),
            y: self
                .rect
                .y
                .saturating_add(2)
                .saturating_add(i32::try_from(index).ok()?.saturating_mul(16)),
            width: self.rect.width.saturating_sub(4),
            height: 16,
        })
    }

    /// Returns an enabled intent by exact semantic label.
    #[must_use]
    pub fn activate(&self, label: &str) -> Option<ContextIntent> {
        self.rows
            .iter()
            .find(|row| row.enabled() && row.label.eq_ignore_ascii_case(label))
            .map(|row| row.intent.clone())
    }

    /// Resolves the same row as semantic activation for physical pointer input.
    #[must_use]
    pub fn intent_at(&self, x: i32, y: i32) -> Option<ContextIntent> {
        self.rows
            .iter()
            .enumerate()
            .find(|&(index, row)| {
                row.enabled() && self.row_rect(index).is_some_and(|rect| rect.contains(x, y))
            })
            .map(|(_, row)| row.intent.clone())
    }
}

/// Original `BuildList`: own unit rows, then own city rows, then known Map Info.
/// A plain unknown grid cell never discloses unseen occupants.
#[must_use]
pub fn context_at(state: &GameState, point: MapPoint) -> Vec<ContextRow> {
    let Some(tile) = state
        .tile(point)
        .filter(|tile| tile.fog != FogState::Hidden)
    else {
        return Vec::new();
    };
    let unit = state
        .selected_unit()
        .filter(|unit| unit.position == point && unit.owner == PlayerId::Human)
        .or_else(|| {
            state.units.iter().find(|unit| {
                unit.alive
                    && unit.position == point
                    && unit.owner == PlayerId::Human
                    && !sheltered_in_city(state, unit)
            })
        });
    let rows = unit
        .filter(|_| tile.fog == FogState::Visible)
        .map_or_else(Vec::new, |unit| unit_rows(state, unit));
    append_cell_rows(state, point, rows)
}

/// Original city-garrison fallback omits explicitly sleeping/fortified actors
/// unless already selected; missing stance never invents a hidden army or count.
fn sheltered_in_city(state: &GameState, unit: &Unit) -> bool {
    state.city_at(unit.position).is_some()
        && state
            .viewer
            .as_ref()
            .and_then(|viewer| {
                viewer
                    .units
                    .iter()
                    .find(|source| UnitId::from_server_id(&source.id) == unit.id)
            })
            .is_some_and(|source| {
                ["fortified", "asleep"]
                    .into_iter()
                    .any(|flag| source.facts[flag].as_bool() == Some(true))
            })
}

/// Shared exact-unit actions; no implicit selection, submission or cell inference.
fn unit_rows(state: &GameState, unit: &Unit) -> Vec<ContextRow> {
    let mut rows = vec![
        ContextRow {
            label: "Army Manager",
            intent: ContextIntent::Army(unit.id),
        },
        ContextRow {
            label: "Move",
            intent: ContextIntent::Move(unit.id),
        },
    ];
    if unit.kind == UnitKind::Settler {
        let legal = legal_for_unit(state, unit.id, "found-city");
        rows.push(ContextRow {
            label: "Settle",
            intent: legal.cloned().map_or(
                ContextIntent::Unavailable("No legal settlement action for this unit"),
                ContextIntent::Submit,
            ),
        });
    }
    if unit.kind != UnitKind::Settler {
        /* Released ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
         * BuildUnitList/BeginOrderDelivery -> OrderDeliveryUpdate selects a map
         * cell for Orders.txt::ORDER_ATTACK (AttackPosition/CanAttack). Its
         * original context order is not a defender dropdown. ArmyData.cpp::
         * MoveIntoForeigner -> armyevent.cpp::BattleEvent gathers the cell;
         * VerifyAttack/SLIC alerts ask about treaties only after that choice.
         * Existing context menu geometry/fonts/scaling remain unchanged.
         */
        rows.push(ContextRow { label: "Attack", intent: if super::combat::can_target(state, unit.id) { ContextIntent::Attack(unit.id) } else { ContextIntent::Unavailable("No current server attack authority for this unit") } });
    }
    for (label, route) in [
        ("Fortify", "fortify"),
        (
            if matches!(unit.order, crate::gameplay::model::UnitOrder::Sentinel) {
                "Wake"
            } else {
                "Sentinel"
            },
            if matches!(unit.order, crate::gameplay::model::UnitOrder::Sentinel) {
                "wake"
            } else {
                "sleep"
            },
        ),
        ("Pillage", "pillage"),
        ("Pirate Trade", "pirate-trade"),
        ("Expel", "expel"),
        ("Reform City", "reform"),
        ("Cancel Movement", "cancel-movement-order"),
        ("Board Transport", "embark"),
        ("Disband Army", "disband"),
    ] {
        let legal = legal_for_unit(state, unit.id, route);
        rows.push(ContextRow {
            label,
            intent: legal
                .filter(|action| action.http_supported())
                .cloned()
                .map_or(
                    ContextIntent::Unavailable("No legal authoritative action for this unit"),
                    ContextIntent::Submit,
                ),
        });
    }
    if let Some(row) = target_row(state, unit.id) {
        rows.push(row);
    }
    rows
}

/// Only current known cells can add city or terrain rows after the exact actor.
fn append_cell_rows(
    state: &GameState,
    point: MapPoint,
    mut rows: Vec<ContextRow>,
) -> Vec<ContextRow> {
    let Some(tile) = state
        .tile(point)
        .filter(|tile| tile.fog != FogState::Hidden)
    else {
        return rows;
    };
    let info = ContextRow {
        label: "Map Info",
        intent: ContextIntent::MapInfo(point),
    };
    if let Some(city) = state
        .city_at(point)
        .filter(|city| city.owner == PlayerId::Human && tile.fog == FogState::Visible)
    {
        rows.extend(city_rows(state, city.id, info));
    } else {
        rows.push(info);
    }
    rows
}

/// Original owned-city row order, appended after any known owned garrison.
fn city_rows(state: &GameState, id: CityId, info: ContextRow) -> Vec<ContextRow> {
    vec![
        ContextRow {
            label: "City Manager",
            intent: ContextIntent::City(id),
        },
        ContextRow {
            label: "Build Manager",
            intent: ContextIntent::Build(id),
        },
        city_dialog(state, id, "Rename City", "rename-city"),
        city_dialog(state, id, "Disband City", "disband-city"),
        city_dialog(state, id, "Turn Mayor ON", "set-governor"),
        info,
    ]
}

/// Explicit target selection is separate from immediate one-payload orders.
fn target_row(state: &GameState, id: UnitId) -> Option<ContextRow> {
    let viewer = state.viewer.as_ref()?;
    let source = viewer
        .units
        .iter()
        .find(|source| UnitId::from_server_id(&source.id) == id)?;
    let dialog = super::operations::OperationDialog::actions(
        state,
        "Choose Order and Target",
        viewer
            .interface
            .legal_actions
            .iter()
            /* Released controlpanelwindow.cpp::BuildUnitList/BeginOrderDelivery
             * selects a cell for ORDER_ATTACK, never a defender from this generic
             * client-only chooser (no retail LDL counterpart). Unit/army IDs may
             * alias; combat must not leak back into Orders and Targets that way.
             */
            .filter(|action| action.entity_id == source.id && action.route != "combat")
            .cloned(),
    )?;
    Some(ContextRow {
        label: "Orders and Targets…",
        intent: ContextIntent::Dialog(Box::new(dialog)),
    })
}

/// Preserves source city priority while opening only currently authorized forms.
fn city_dialog(state: &GameState, id: CityId, label: &'static str, route: &str) -> ContextRow {
    if route == "set-governor" {
        let command = state
            .viewer
            .as_ref()
            .and_then(|viewer| {
                viewer
                    .cities
                    .iter()
                    .find(|city| CityId::from_server_id(&city.id) == id)
            })
            .and_then(|city| super::operations::OperationDialog::toggle_governor(state, &city.id));
        let caption = command.as_ref().map_or(label, |command| {
            if command.payload["enabled"].as_bool() == Some(false) {
                "Turn Mayor OFF"
            } else {
                "Turn Mayor ON"
            }
        });
        return ContextRow {
            label: caption,
            intent: command.map_or(
                ContextIntent::Unavailable("No authorized mayor toggle"),
                |command| ContextIntent::Command(Box::new(command)),
            ),
        };
    }
    let dialog = state.viewer.as_ref().and_then(|viewer| {
        let source = viewer
            .cities
            .iter()
            .find(|source| CityId::from_server_id(&source.id) == id)?;
        match route {
            "rename-city" => super::operations::OperationDialog::input(
                state,
                &source.id,
                super::operations::InputKind::Rename,
            ),
            "set-governor" => super::operations::OperationDialog::governor(state, &source.id),
            _ => super::operations::OperationDialog::actions(
                state,
                label,
                viewer
                    .interface
                    .legal_actions
                    .iter()
                    .filter(|action| action.route == route && action.entity_id == source.id)
                    .cloned(),
            ),
        }
    });
    ContextRow {
        label,
        intent: dialog.map_or(
            ContextIntent::Unavailable("No currently authorized operation for this city"),
            |dialog| ContextIntent::Dialog(Box::new(dialog)),
        ),
    }
}

/// Resolves only an unambiguous projected target; do not silently select the
/// first transport/trade target when a separate target chooser is required.
fn legal_for_unit<'viewer>(
    state: &'viewer GameState,
    id: UnitId,
    route: &str,
) -> Option<&'viewer LegalAction> {
    let viewer = state.viewer.as_ref()?;
    let source = viewer
        .units
        .iter()
        .find(|source| UnitId::from_server_id(&source.id) == id)?;
    let entity = if route == "cancel-movement-order" {
        viewer
            .interface
            .movement_orders
            .iter()
            .find(|order| order.unit_id == source.id || order.unit_ids.contains(&source.id))
            .map_or(source.id.as_str(), |order| order.unit_id.as_str())
    } else {
        source.id.as_str()
    };
    let mut actions = viewer
        .interface
        .legal_actions
        .iter()
        .filter(|action| action.entity_id == entity && action.route == route);
    let action = actions.next()?;
    if actions.next().is_some() {
        None
    } else {
        Some(action)
    }
}
