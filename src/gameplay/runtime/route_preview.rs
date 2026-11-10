//! Viewer-safe read-only route observations, independent of command/receipt authority.

/// Pure observation lifecycle shared by input/render/damage, not command state.
pub(in crate::gameplay::runtime) mod state;
/// Explicit intent/received-journey targeting, separate from forecast geometry.
pub(in crate::gameplay::runtime) mod target;
/// One lazily started independent bounded read worker and latest result slot.
mod io;
/// SDL-owner scope coalescing/cancellation/publication, never command admission.
pub(in crate::gameplay::runtime) mod service;

/// Native missing-preview regressions against actual current wire facts.
#[cfg(test)]
mod tests;
/// Actual native detour/offset/frontier pixel and cursor regressions.
#[cfg(test)]
mod native_tests;
/// Deterministic no-IO coalescing/cancellation/scope lifecycle regressions.
#[cfg(test)]
mod service_tests;
