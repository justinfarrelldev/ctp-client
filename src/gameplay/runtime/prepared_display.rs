//! Optional bounded off-UI materialization. Raw protocol progress never waits for it.
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};
use std::{sync::{Mutex, mpsc::{self, SyncSender}}, thread};

/* Released ctp2_source/ctp2_code/ctp/civapp.cpp::CivApp::{Process,ProcessUI,
 * ProcessNet} services g_c3ui/director operations from the main application loop.
 * This server-adapter optimization moves ONLY pure owned projection conversion:
 * UI/SDL calls, current account/roster policy and acknowledgement stay there.
 * No LDL/art/control, visual rule, scaling or original game threading is copied. */
use crate::gameplay::{model::GameState, server::ServerProjection};

/// Optional derived allocation budget, not a game/map admission limit.
const MAX_PREPARED_CELLS: usize = 0x0001_0000;

/// Only immutable pure-constructor inputs; account/roster/UI policy stay on UI thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DisplayContext {
    /// Display contact catalogue size from accepted launch setup.
    pub empire_count: u8,
    /// Existing deterministic display seed, not gameplay RNG.
    pub seed: u64,
}

/// Result is data only, privately bound to one exact immutable source packet.
#[derive(Debug)]
pub(super) struct Material {
    /// Pure conversion context, checked again against current authority at adoption.
    context: DisplayContext,
    /// Exact job binding prevents accidental cross-packet result attachment.
    binding: Arc<()>,
    /// Owned display only; no SDL, UI, controller or session authority.
    state: GameState,
    /// Test-only evidence of actual construction lane.
    #[cfg(test)]
    made_on: thread::ThreadId,
}
impl Material {
    /// Wrong/currently changed context falls back to the ordinary current constructor.
    pub(super) fn into_state(self, context: DisplayContext) -> Option<GameState> {
        (self.context == context).then_some(self.state)
    }
}

/// A tiny optional-artifact slot; UI uses `try_lock` only, never waits for completion.
#[derive(Debug, Default)]
struct Ready {
    /// One owned result, consumed at most once.
    value: Mutex<Option<Material>>,
    /// Tests wait on explicit completion, never timing-based sleeps.
    #[cfg(test)]
    finished: std::sync::Condvar,
}

/// Drop of an envelope cancels only optional work, never its original receipt.
#[derive(Debug)]
struct Cancellation(Arc<AtomicBool>);
impl Drop for Cancellation {
    fn drop(&mut self) { self.0.store(true, Ordering::Relaxed); }
}

/// Immutable original response plus an optional privately bound derived model.
#[derive(Debug)]
pub(super) struct PreparedProjection {
    /// Exactly the parsed original response, not canonical/private server state.
    source: Arc<ServerProjection>,
    /// Constructor context, never current UI/account authority.
    context: DisplayContext,
    /// Private per-packet binding.
    binding: Arc<()>,
    /// No blocking receive/worker join on the UI path.
    ready: Arc<Ready>,
    /// Cancels discarded/coalesced optional work.
    cancellation: Cancellation,
}
impl PreparedProjection {
    /// Original protocol metadata remains readable before optional work completes.
    pub(super) fn projection(&self) -> &ServerProjection { self.source.as_ref() }

    /// Actual worker allocation identity, only for fileless publication work tests.
    #[cfg(test)]
    pub(super) fn ready_tile_identity_for_test(&self) -> Option<usize> {
        self.ready.value.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().map(|material| material.state.tiles.as_ptr().addr())
    }

    /// Returns original response and ready-only data; fallback belongs to the UI caller.
    pub(super) fn into_parts(self) -> (Box<ServerProjection>, Option<Material>) {
        let Self { source, context, binding, ready, cancellation } = self;
        let material = match ready.value.try_lock() {
            Ok(mut value) => value.take(),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner().take(),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }.filter(|material| material.context == context && Arc::ptr_eq(&material.binding, &binding));
        drop(cancellation);
        let source = Arc::try_unwrap(source).unwrap_or_else(|source| (*source).clone());
        (Box::new(source), material)
    }
}

/// One optional task; its raw response is still delivered independently.
#[derive(Debug)]
struct Job {
    /// Same immutable original packet, shared without a producer-side deep copy.
    source: Arc<ServerProjection>,
    /// Private per-packet identity, data binding only.
    binding: Arc<()>,
    /// Optional one-result slot; never a UI wait.
    ready: Arc<Ready>,
    /// Discarded original envelopes cancel derived work only.
    cancelled: Arc<AtomicBool>,
}

/// One pending derived task, not a second protocol/controller queue.
#[derive(Debug, Default)]
struct Jobs(Mutex<Option<Job>>);

/// Coalesced optional conversion lane, independent of HTTP/admission/receipts.
#[derive(Debug)]
pub(super) struct Preparer {
    /// Immutable launch inputs for pure conversion.
    context: DisplayContext,
    /// At most one pending optional task plus one currently running task.
    jobs: Arc<Jobs>,
    /// Coalesced wakeup; never blocks protocol producers.
    wake: SyncSender<()>,
    /// Existing network lifetime cancellation.
    stop: Arc<AtomicBool>,
    /// Tests explicitly join all spawned lanes; SDL shutdown never joins.
    #[cfg(test)]
    join: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Preparer {
    /// Creates one worker; spawn failures stay explicit and never activate a fallback AI.
    pub(super) fn start(context: DisplayContext, stop: Arc<AtomicBool>) -> Result<Arc<Self>, String> {
        Self::spawn(context, stop, || {})
    }

    /// Startup gate is private test injection only; it cannot construct/authorize models.
    fn spawn(context: DisplayContext, stop: Arc<AtomicBool>, before: impl FnOnce() + Send + 'static) -> Result<Arc<Self>, String> {
        let jobs = Arc::new(Jobs::default());
        let (wake, events) = mpsc::sync_channel(1);
        let work = Arc::clone(&jobs);
        let stopped = Arc::clone(&stop);
        let join = thread::Builder::new().name("ctp-display-prepare".to_owned()).spawn(move || {
            before();
            while !stopped.load(Ordering::Relaxed) {
                if events.recv().is_err() { break; }
                let job = { work.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() };
                let Some(job) = job else { continue; };
                if stopped.load(Ordering::Relaxed) || job.cancelled.load(Ordering::Relaxed) || !eligible(&job.source) { continue; }
                let material = build(&job.source, context, job.binding);
                drop(job.source);
                if stopped.load(Ordering::Relaxed) || job.cancelled.load(Ordering::Relaxed) { continue; }
                *job.ready.value.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(material);
                #[cfg(test)]
                job.ready.finished.notify_all();
            }
        }).map_err(|error| error.to_string())?;
        #[cfg(not(test))]
        drop(join);
        Ok(Arc::new(Self { context, jobs, wake, stop, #[cfg(test)] join: Mutex::new(Some(join)) }))
    }

    /// Wake a blocked idle lane immediately on existing network shutdown; never join SDL.
    pub(super) fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let _wake = self.wake.try_send(());
    }

    /// Coalesce only optional work. The returned raw envelope always survives independently.
    pub(super) fn submit(&self, projection: ServerProjection) -> PreparedProjection {
        let source = Arc::new(projection);
        let binding = Arc::new(());
        let ready = Arc::new(Ready::default());
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = Job { source: Arc::clone(&source), binding: Arc::clone(&binding), ready: Arc::clone(&ready), cancelled: Arc::clone(&cancelled) };
        if !self.stop.load(Ordering::Relaxed) {
            *self.jobs.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(job);
            let _wake = self.wake.try_send(());
        }
        PreparedProjection { source, context: self.context, binding, ready, cancellation: Cancellation(cancelled) }
    }
}

/// Unknown/oversized geometry bypasses optional work, never rejects raw delivery.
fn eligible(source: &ServerProjection) -> bool {
    source.interface.world.as_ref().and_then(crate::gameplay::server::v2::World::dimensions)
        .is_some_and(|(width, height)| usize::from(width).checked_mul(usize::from(height)).is_some_and(|cells| cells <= MAX_PREPARED_CELLS))
}

/// The only production material constructor is pure and sealed to the actual source.
fn build(source: &ServerProjection, context: DisplayContext, binding: Arc<()>) -> Material {
    Material { context, binding, state: GameState::from_server_projection(source, context.empire_count, context.seed), #[cfg(test)] made_on: thread::current().id() }
}

#[cfg(test)]
pub(super) mod tests;
