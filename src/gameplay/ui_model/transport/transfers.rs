//! Explicit source multi-cargo intention; no optimistic membership or atomic fiction.
use super::{cargo, carrier, unload_actions};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus},
    server::{ServerProjection, ServerUnitProjection},
    ui_model::management::ManagerCommand,
};

/// Game/session/account identities contain no credentials and cannot cross a handoff.
pub(in crate::gameplay) type SessionKey = (i64, i64, i64);

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * GetSelectedCargo/UnsetCargoButtons and controlpanelwindow.cpp::
 * OrderDeliveryClick select temporary cargo flags, not a first passenger.
 * ArmyData.cpp::ExecuteUnloadOrder/FinishUnloadOrder delivers selected/all
 * passengers to ONE map cell, preserving source TransportSelect.Cargo0..4.
 * Current server http/http.go supports only disembark(unit_id,tile_id), so this
 * explicit whole user intention is serialized, NOT represented as atomic.
 * Fresh current offers authorize UNSENT exact IDs/payloads after OWN receipts;
 * rejected/already-sent commands are never retried/rebased. Stream, enqueue,
 * partial success and queued planning never mutate canonical membership here.
 */
/// Only known vacancy or one fresh public city owner can establish target scope.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TargetOwner {
    /// No city is present in the current projection at this exact target.
    Vacant,
    /// One unique public city owner; no fallback for stale/ambiguous records.
    Player(String),
}
/// Immutable selected/all cargo delivery to one explicitly chosen destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Source revision before any subcommand is prepared.
    revision: i64,
    /// No deferred order can cross an end-turn boundary.
    turn: u32,
    /// Exact initial rules interpretation, including legacy absence.
    pin: Option<String>,
    /// Current viewer identity, never inferred from display color.
    owner: String,
    /// Complete original own transport facts and source cell.
    carrier: ServerUnitProjection,
    /// Exact originally selected passengers in received display order.
    passengers: Vec<ServerUnitProjection>,
    /// One exact initially offered body per selected passenger at that cell.
    commands: Vec<ManagerCommand>,
    /// Explicit canonical target, never another refreshed candidate.
    tile: String,
    /// Exact public map position, not only an opaque ID that could relocate.
    point: MapPoint,
    /// Original public city owner; own capture is the only permitted owner change.
    target_owner: TargetOwner,
    /// Bound before approval so a dialog cannot cross game/session/account.
    session: Option<SessionKey>,
}
impl Plan {
    /// Capture complete user-selected source facts, never a fabricated group body.
    pub(super) fn capture(
        state: &GameState,
        transport: &ServerUnitProjection,
        passengers: Vec<ServerUnitProjection>,
        commands: Vec<ManagerCommand>,
    ) -> Option<Self> {
        let viewer = state.viewer.as_ref()?;
        let owner = state.roster.viewer()?;
        if passengers.is_empty() || passengers.len() > 5_usize || commands.len() != passengers.len()
        {
            return None;
        }
        let tile = commands.first()?.payload["tile_id"].as_str()?.to_owned();
        let point = position(viewer, &tile)?;
        if commands.iter().zip(&passengers).any(|(command, unit)| {
            command.route != "disembark"
                || command.payload["unit_id"].as_str() != Some(unit.id.as_str())
                || command.payload["tile_id"].as_str() != Some(tile.as_str())
                || !command.valid_for(state)
        }) {
            return None;
        }
        Some(Self {
            revision: viewer.revision,
            turn: state.turn,
            pin: pin(viewer).map(str::to_owned),
            owner: owner.to_owned(),
            carrier: transport.clone(),
            passengers,
            commands,
            target_owner: city_owner(viewer, &tile)?,
            tile,
            point,
            session: None,
        })
    }
    /// Source first step is an execution order within the captured whole intent.
    pub(in crate::gameplay) fn first(&self) -> Option<&ManagerCommand> {
        self.commands.as_slice().first()
    }
    /// Number of explicitly captured passengers, not an inferred capacity.
    #[must_use]
    pub fn len(&self) -> usize {
        self.passengers.len()
    }
    /// Whether this intention contains no passenger.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.passengers.is_empty()
    }
    /// Bind once before a source approval dialog or first enqueue.
    pub(in crate::gameplay) fn bind(&mut self, session: SessionKey) -> bool {
        if self.session.is_some_and(|current| current != session) {
            return false;
        }
        self.session = Some(session);
        true
    }
    /// Current context must not silently reinterpret already selected IDs/target.
    fn context(&self, state: &GameState, session: SessionKey, start: usize) -> bool {
        let Some(viewer) = state.viewer.as_ref() else {
            return false;
        };
        if self.session != Some(session)
            || self.turn != state.turn
            || self.pin.as_deref() != pin(viewer)
            || state.roster.viewer() != Some(self.owner.as_str())
            || carrier(state) != Some(&self.carrier)
            || position(viewer, &self.tile) != Some(self.point)
        {
            return false;
        }
        let Some(current_owner) = city_owner(viewer, &self.tile) else {
            return false;
        };
        if current_owner != self.target_owner
            && !matches!(current_owner,TargetOwner::Player(owner) if owner==self.owner)
        {
            return false;
        }
        let carried = cargo(state, &self.carrier.id);
        self.passengers
            .iter()
            .skip(start)
            .all(|unit| carried.iter().any(|current| *current == unit))
    }
    /// A receipt may confirm actual landing or explicit accepted planning only.
    fn confirmed(&self, state: &GameState, index: usize) -> bool {
        let (Some(viewer), Some(original)) = (state.viewer.as_ref(), self.passengers.get(index))
        else {
            return false;
        };
        let mut units = viewer.units.iter().filter(|unit| unit.id == original.id);
        let Some(unit) = units.next() else {
            return false;
        };
        if units.next().is_some() || unit.owner_id != self.owner || unit.type_id != original.type_id
        {
            return false;
        }
        let landed = unit.tile_id == self.tile
            && unit
                .facts
                .get("transport_id")
                .is_none_or(|value| value.as_str() == Some(""));
        landed || (viewer.interface.planning_status == "queued" && unit == original)
    }
    /// A new envelope is allowed only for this UNSENT exact current offered body.
    fn command(&self, state: &GameState, index: usize) -> Option<ManagerCommand> {
        let original = self.commands.get(index)?;
        let actions = unload_actions(state);
        let mut matches = actions
            .into_iter()
            .filter(|action| action.payload == original.payload && action.route == original.route);
        let action = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        ManagerCommand::advertised(state, action)
    }
}
/// Local sequencing state; flight is immutable and canonical state remains received.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    /// Whole explicitly approved intention.
    plan: Option<Plan>,
    /// Next unsent selected passenger, never a fresh arbitrary candidate.
    next: usize,
    /// One accepted immutable command waits for its own ordered receipt.
    flight: Option<ManagerCommand>,
}
impl Queue {
    /// Whether one explicit intention still has accepted/unsent work.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.plan.is_some()
    }
    /// No unrelated operation can replace an in-flight or unsent intention.
    pub(in crate::gameplay) fn capture(
        &mut self,
        state: &GameState,
        session: SessionKey,
        mut plan: Plan,
    ) -> bool {
        if self.plan.is_some()
            || state.network != NetworkStatus::Ready
            || state
                .viewer
                .as_ref()
                .is_none_or(|viewer| viewer.revision != plan.revision)
            || !plan.bind(session)
            || !plan.context(state, session, 0_usize)
            || !plan.commands.iter().all(|command| command.valid_for(state))
        {
            return false;
        }
        self.plan = Some(plan);
        self.next = 0_usize;
        self.flight = None;
        true
    }
    /// Discard only unsent local intention; cannot roll back the actual flight.
    pub(in crate::gameplay) fn cancel(&mut self) {
        *self = Self::default();
    }
    /// A stream cannot call this handshake; an own receipt must establish outcome.
    pub(in crate::gameplay) fn received(&mut self, state: &GameState) -> Result<(), &'static str> {
        let Some(flight) = self.flight.as_ref() else {
            return Ok(());
        };
        if state
            .viewer
            .as_ref()
            .is_none_or(|viewer| viewer.revision <= flight.revision)
            || !self
                .plan
                .as_ref()
                .is_some_and(|plan| plan.confirmed(state, self.next))
        {
            self.cancel();
            return Err(
                "Remaining cargo orders canceled: receipt did not confirm the exact passenger outcome",
            );
        }
        self.flight = None;
        self.next = self.next.saturating_add(1_usize);
        if self
            .plan
            .as_ref()
            .is_some_and(|plan| self.next >= plan.len())
        {
            self.cancel();
        }
        Ok(())
    }
    /// Prepare at most one freshly authorized UNSENT passenger after acknowledgement.
    pub(in crate::gameplay) fn prepare(
        &mut self,
        state: &GameState,
        session: SessionKey,
    ) -> Result<Option<ManagerCommand>, &'static str> {
        let Some(plan) = self.plan.as_ref() else {
            return Ok(None);
        };
        if state.network == NetworkStatus::Resynchronizing
            || !plan.context(
                state,
                session,
                self.next.saturating_add(usize::from(self.flight.is_some())),
            )
        {
            self.cancel();
            return Err(
                "Remaining cargo orders canceled after a session, turn, rules, transport or passenger change",
            );
        }
        if self.flight.is_some() || state.network != NetworkStatus::Ready {
            return Ok(None);
        }
        let Some(command) = plan.command(state, self.next) else {
            self.cancel();
            return Err(
                "Remaining cargo orders canceled: exact current passenger/destination offer is unavailable",
            );
        };
        self.flight = Some(command.clone());
        Ok(Some(command))
    }
}
/// Only a unique fresh canonical tile at the original position can own delivery.
fn position(viewer: &ServerProjection, id: &str) -> Option<MapPoint> {
    let mut tiles = viewer.tiles.iter().filter(|tile| tile.id == id);
    let tile = tiles.next()?;
    (tiles.next().is_none() && !tile.stale).then_some(MapPoint::new(tile.x, tile.y))
}
/// Rules identity is a comparison token, never locally executable game data.
fn pin(viewer: &ServerProjection) -> Option<&str> {
    viewer.interface.rules.as_ref()?["content_hash"].as_str()
}
/// Only unique current public city facts establish a foreign destination owner.
fn city_owner(viewer: &ServerProjection, tile: &str) -> Option<TargetOwner> {
    let mut cities = viewer.cities.iter().filter(|city| city.tile_id == tile);
    let Some(first) = cities.next() else {
        return Some(TargetOwner::Vacant);
    };
    (cities.next().is_none() && !first.stale && !first.owner_id.is_empty())
        .then(|| TargetOwner::Player(first.owner_id.clone()))
}
