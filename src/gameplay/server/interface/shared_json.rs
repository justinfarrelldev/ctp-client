//! Exact received JSON shared by snapshot clones, with isolated copy-on-write.
use alloc::sync::Arc;
use core::ops::{Deref, DerefMut};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/* ServerInterface::rules is the public received content/pin, not a client rule
 * engine. Model/UI/receipt snapshots previously deep-cloned its large arrays;
 * live full-state HUD equality cost0.587–0.671ms/frame and ownership~1–1.7ms.
 * Share exact immutable JSON within clones, detach before ANY mutable access.
 * Arc equality remains content-based for independent parses; identical shared
 * owners cannot have different values because mutation uses Arc::make_mut.
 * This is not revision/address-only authorization or render invalidation, a
 * global intern pool, TTL, data filtering or a local rules calculation. Manual
 * serde forwards the identical JSON without requiring another dependency or
 * altering missing/null/unknown field/pin/numeric/string semantics. No UI/art,
 * geometry/scaling/backend or server change is involved.
 */
/// Content-equal received JSON with cheap immutable snapshot ownership.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedJson {
    /// Strong thread-safe immutable owner; mutable access always detaches first.
    value: Arc<Value>,
}
impl From<Value> for SharedJson {
    /// Own one exact parsed or explicitly constructed JSON value.
    fn from(value: Value) -> Self {
        Self {
            value: Arc::new(value),
        }
    }
}
impl Deref for SharedJson {
    type Target = Value;
    /// Borrow exact supplied JSON, preserving all existing read/index behavior.
    fn deref(&self) -> &Self::Target {
        self.value.as_ref()
    }
}
impl DerefMut for SharedJson {
    /// Preserve independent snapshot history even for indexed/method mutation.
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.value)
    }
}
impl Serialize for SharedJson {
    /// Serialize the original JSON, with no wrapper or ownership metadata.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.value.as_ref().serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for SharedJson {
    /// Parse exactly `serde_json::Value`, then own it once for subsequent clones.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(Self::from)
    }
}
/// Pure clone/COW/value-equality/serialization/availability regressions.
#[cfg(test)]
mod tests;
