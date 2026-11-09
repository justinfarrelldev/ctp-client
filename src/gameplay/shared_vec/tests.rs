//! Pure array/serde ownership; no services, files, native state or mutable globals.
use super::SharedVec;
use alloc::sync::Arc;
use core::sync::atomic::{AtomicUsize,Ordering};
use serde_json::json;

/// Explicit owned value reports actual element copies, never timings/pointer guesses.
#[derive(Debug)]
struct Value {
    /// Inert payload used to observe independent mutation/history.
    number:u8,
    /// Per-test copy count with no process-global state.
    copies:Arc<AtomicUsize>,
}
impl Clone for Value {
    fn clone(&self)->Self {self.copies.fetch_add(1_usize,Ordering::Relaxed);Self {number:self.number,copies:Arc::clone(&self.copies)}}
}

/// Equality instrumentation observes actual immutable-value comparisons.
#[derive(Clone,Debug)]
struct Compared {
    /// Exact semantic payload.
    number:u16,
    /// Inert per-test count; not part of semantic equality.
    comparisons:Arc<AtomicUsize>,
}
impl PartialEq for Compared {
    fn eq(&self,other:&Self)->bool {self.comparisons.fetch_add(1_usize,Ordering::Relaxed);self.number==other.number}
}
impl Eq for Compared {}

/// Immutable shared identity is safe only because all mutation first detaches.
#[test]
fn shared_array_equality_skips_shared_values_but_checks_independent_ordered_data() {
    let comparisons=Arc::new(AtomicUsize::new(0_usize));
    let first=(0_u16..16_u16).map(|number|Compared {number,comparisons:Arc::clone(&comparisons)}).collect::<SharedVec<_>>();
    let shared=first.clone();assert_eq!(first,shared,"one actual immutable allocation");
    assert_eq!(comparisons.load(Ordering::Relaxed),0_usize,"shared immutable arrays do not rescan each element");
    assert_eq!(shared.into_iter().count(),16_usize,"the separate live snapshot also owns a consumable array");
    let mut independent=first.iter().cloned().collect::<SharedVec<_>>();assert_eq!(first,independent,"independent owners compare values");
    assert_eq!(comparisons.load(Ordering::Relaxed),16_usize,"no pointer-only equality for independent allocations");
    independent[7_usize].number=99_u16;assert_ne!(first,independent,"same length/revision cannot conceal changed data");
    assert_eq!(first[7_usize].number,7_u16,"history remains immutable");
}

/// All ordinary Vec mutators and mutable iteration detach before exposing writes.
#[test]
fn shared_array_readers_clone_zero_values_and_one_mutable_owner_detaches_once() {
    let copies=Arc::new(AtomicUsize::new(0_usize));
    let original=SharedVec::from((0_u8..3_u8).map(|number|Value {number,copies:Arc::clone(&copies)}).collect::<Vec<_>>());
    let mut changed=original.clone();let reader=original.clone();
    assert_eq!(copies.load(Ordering::Relaxed),0_usize,"immutable clones never clone payloads");
    assert_eq!(reader.iter().map(|value|u32::from(value.number)).sum::<u32>(),3_u32,"ordinary dereference/borrowed iteration is unchanged");
    changed.push(Value {number:4_u8,copies:Arc::clone(&copies)});changed.reverse();
    for value in &mut changed {value.number=value.number.saturating_add(1_u8);}
    assert_eq!(copies.load(Ordering::Relaxed),3_usize,"first writable access detaches; later unique writes do not copy again");
    assert_eq!(original.iter().map(|value|value.number).collect::<Vec<_>>(),vec![0_u8,1_u8,2_u8],"both old owners retain the exact original order/values");
    assert_eq!((&reader).into_iter().count(),3_usize,"shared borrowed iteration owns no new payloads");
    assert_eq!(changed.into_iter().map(|value|value.number).collect::<Vec<_>>(),vec![5_u8,3_u8,2_u8,1_u8],"unique consuming iteration moves values");
    assert_eq!(copies.load(Ordering::Relaxed),3_usize,"unique consumption does not clone");
    assert_eq!(reader.into_iter().map(|value|value.number).collect::<Vec<_>>(),vec![0_u8,1_u8,2_u8],"shared consuming iteration preserves another reader");
    assert_eq!(copies.load(Ordering::Relaxed),6_usize,"shared consumption clones precisely its remaining payload");
}

/// A weak witness never retains values or falsely survives weak-only writable access.
#[test]
fn shared_array_weak_witness_breaks_before_all_writes_without_retaining_source_values() {
    let mut only=SharedVec::from(vec![1_u16,2_u16]);let before=only.stamp();
    assert!(before.matches(&only),"current immutable owner");only[0_usize]=9_u16;
    assert!(!before.matches(&only),"even one strong owner must dissociate a weak render witness before indexing");
    let old=only.clone();let shared=old.stamp();for value in &mut only {*value=value.saturating_add(1_u16);}
    assert!(shared.matches(&old)&&!shared.matches(&only),"shared mutable iteration preserves frozen readers and retires writable proof");
    assert_eq!(old.as_slice(),[9_u16,2_u16],"actual immutable values remain exact");
    let element=Arc::new(AtomicUsize::new(0_usize));let rows=SharedVec::from(vec![Arc::clone(&element)]);let stamp=rows.stamp();
    assert!(stamp.matches(&rows),"live array witnessed");drop(rows);
    assert_eq!(Arc::strong_count(&element),1_usize,"weak cache witnesses do not keep any tile/observation values alive");
    let replacement=SharedVec::from(vec![element]);assert!(!stamp.matches(&replacement),"expired allocation cannot ABA-match a new array");
}

/// Mutation through slices, mutable getters and indexes uses the same boundary as Vec methods.
#[test]
fn shared_array_all_mutable_views_preserve_ordered_snapshot_values() {
    let original=SharedVec::from(vec![1_u16,2_u16,3_u16]);let mut indexed=original.clone();indexed[0_usize]=9_u16;
    let mut sliced=original.clone();sliced.as_mut_slice().reverse();
    let mut borrowed=original.clone();*borrowed.get_mut(1_usize).expect("known element")=8_u16;
    assert_eq!(original.as_slice(),[1_u16,2_u16,3_u16],"all published readers remain immutable");
    assert_eq!(indexed.as_slice(),[9_u16,2_u16,3_u16],"indexing detaches");
    assert_eq!(sliced.as_slice(),[3_u16,2_u16,1_u16],"mutable slice detaches");
    assert_eq!(borrowed.as_slice(),[1_u16,8_u16,3_u16],"mutable getter detaches");
    assert_ne!(sliced,original,"order is an exact dependency, not a set/hash");
}

/// Serde remains an ordinary unwrapped ordered wire array, including unknown values.
#[test]
fn shared_array_wire_and_independent_parses_preserve_exact_values_and_errors() {
    let raw=json!([null,{"future":[1_u8,2_u8]},"opaque"]);
    let first:SharedVec<serde_json::Value>=serde_json::from_value(raw.clone()).expect("array");
    let independent:SharedVec<serde_json::Value>=serde_json::from_value(raw.clone()).expect("independent array");
    assert_eq!(first,independent,"actual equal values across different allocations");
    assert_eq!(serde_json::to_value(&first).expect("plain array serialization"),raw,"no Arc/wrapper wire fields");
    assert!(serde_json::from_value::<SharedVec<u16>>(json!({"not":"an array"})).is_err(),"malformed containers remain errors");
    assert!(serde_json::from_value::<SharedVec<u16>>(json!(["bad element"])).is_err(),"malformed elements remain errors");
    let collected=(0_u8..3_u8).collect::<SharedVec<_>>();assert_eq!(collected.as_slice(),[0_u8,1_u8,2_u8],"ordinary iterator collection");
    assert!(SharedVec::<u8>::default().is_empty(),"empty default contains no fabricated values");
}
