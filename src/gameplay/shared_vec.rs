//! Immutable shared array ownership with explicit value-preserving copy-on-write.
use alloc::{sync::{Arc,Weak},vec::Vec};
use core::{fmt,ops::{Deref,DerefMut}};
use serde::{Deserialize,Deserializer,Serialize,Serializer};

/* Render/model/projection snapshots retain exact arrays, not a revision/hash or
 * partial canonical DTO. MapTile and ServerTileProjection are plain owned values
 * with no interior mutation. Every mutable Vec/index/slice/iterator operation
 * must pass DerefMut and Arc::make_mut BEFORE receiving a writable reference.
 * Shared immutable allocations may use Arc's ordinary equality fast path;
 * independently parsed allocations still compare actual ordered values. This
 * changes ownership only: no source art/geometry/knowledge/rules/wire fields or
 * authority decisions, and no unbounded interning/history/global state.
 * Generic callers retain ordinary element semantics: this container does not
 * promise to freeze a T that itself exposes shared interior mutability.
 */
/// Cheap immutable array clones; writable access detaches only the current owner.
pub struct SharedVec<T> {
    /// Private strong ownership; no mutable Arc or weak alias escapes this API.
    #[expect(clippy::rc_buffer,reason="Copy-on-write preserves the full Vec mutation/capacity API; Arc slices cannot expose push/retain")]
    values:Arc<Vec<T>>,
}
/// Non-owning non-ABA witness of one immutable array allocation, not its contents.
/// A writable Arc boundary dissociates weak aliases even with only one strong owner.
#[derive(Debug)]
pub struct Stamp<T> {
    /// Weak identity cannot keep tile/observation values alive or expose writable data.
    values:Weak<Vec<T>>,
}
impl<T> Stamp<T> {
    /// Whether the current immutable array is the witnessed exact allocation.
    /// Only plain owned element values can treat this as a proof of unchanged values;
    /// it cannot freeze a T exposing its own interior mutation.
    #[must_use]
    pub fn matches(&self,current:&SharedVec<T>)->bool {Weak::ptr_eq(&self.values,&Arc::downgrade(&current.values))}
}
impl<T> SharedVec<T> {
    /// Observe immutable ownership without retaining any of the source values.
    #[must_use]
    pub fn stamp(&self)->Stamp<T> {Stamp {values:Arc::downgrade(&self.values)}}
}
impl<T> Clone for SharedVec<T> {
    fn clone(&self)->Self {Self {values:Arc::clone(&self.values)}}
}
impl<T> Default for SharedVec<T> {
    fn default()->Self {Self::from(Vec::new())}
}
impl<T> From<Vec<T>> for SharedVec<T> {
    fn from(values:Vec<T>)->Self {Self {values:Arc::new(values)}}
}
impl<T> FromIterator<T> for SharedVec<T> {
    fn from_iter<Values:IntoIterator<Item=T>>(iter:Values)->Self {Self::from(iter.into_iter().collect::<Vec<_>>())}
}
impl<T> Deref for SharedVec<T> {
    type Target=Vec<T>;
    fn deref(&self)->&Self::Target {&self.values}
}
impl<T:Clone> DerefMut for SharedVec<T> {
    fn deref_mut(&mut self)->&mut Self::Target {Arc::make_mut(&mut self.values)}
}
impl<T:fmt::Debug> fmt::Debug for SharedVec<T> {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {self.values.fmt(f)}
}
impl<T:PartialEq> PartialEq for SharedVec<T> {
    fn eq(&self,other:&Self)->bool {self.values==other.values}
}
impl<T:Eq> Eq for SharedVec<T> {}
impl<T:Serialize> Serialize for SharedVec<T> {
    fn serialize<S:Serializer>(&self,serializer:S)->Result<S::Ok,S::Error> {self.values.as_ref().serialize(serializer)}
}
impl<'de,T:Deserialize<'de>> Deserialize<'de> for SharedVec<T> {
    fn deserialize<D:Deserializer<'de>>(deserializer:D)->Result<Self,D::Error> {Vec::<T>::deserialize(deserializer).map(Self::from)}
}
impl<'value,T> IntoIterator for &'value SharedVec<T> {
    type Item=&'value T;
    type IntoIter=core::slice::Iter<'value,T>;
    fn into_iter(self)->Self::IntoIter {self.values.iter()}
}
impl<'value,T:Clone> IntoIterator for &'value mut SharedVec<T> {
    type Item=&'value mut T;
    type IntoIter=core::slice::IterMut<'value,T>;
    fn into_iter(self)->Self::IntoIter {Arc::make_mut(&mut self.values).iter_mut()}
}
impl<T:Clone> IntoIterator for SharedVec<T> {
    type Item=T;
    type IntoIter=alloc::vec::IntoIter<T>;
    fn into_iter(self)->Self::IntoIter {
        match Arc::try_unwrap(self.values) {Ok(values)=>values.into_iter(),Err(shared)=>shared.as_ref().clone().into_iter()}
    }
}

/// Preserve the server's existing Go nil-slice and missing/empty-array semantics.
/// # Errors
/// Returns the ordinary element/array deserialization error for malformed input.
pub fn nullable<'de,T:Deserialize<'de>,D:Deserializer<'de>>(deserializer:D)->Result<SharedVec<T>,D::Error> {
    Option::<Vec<T>>::deserialize(deserializer).map(|values|SharedVec::from(values.unwrap_or_default()))
}

/// In-memory ownership, iteration, serialization and negative workflow tests.
#[cfg(test)]
mod tests;
