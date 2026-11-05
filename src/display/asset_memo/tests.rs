//! Inert factories prove reuse, negative admission, bounds and session isolation.
use super::{Memo,MAX_BYTES,MAX_ENTRIES};
use core::cell::Cell;
use alloc::rc::Rc;

#[test]
fn asset_memo_reuses_success_and_failure_without_reopening_sources() {
    let calls=Cell::new(0_u16);
    let mut cache=Memo::<Vec<u8>,String>::default();
    let mut previous=None;
    for _frame in 0_u8..5_u8 {
        let asset=cache.get("archive/a.rim:no-key".to_owned(),|| {calls.set(calls.get()+1_u16);Ok(vec![1_u8;16_usize])},Vec::len).expect("synthetic image");
        if let Some(old)=previous.as_ref() {assert!(Rc::ptr_eq(old,&asset),"same actual decoded/uploaded allocation across frames");}
        previous=Some(asset);
        let error=cache.get("archive/missing.rim".to_owned(),|| {calls.set(calls.get()+1_u16);Err("missing asset".to_owned())},Vec::len);
        assert_eq!(error,Err("missing asset".to_owned()),"same typed error, no blank success");
    }
    assert_eq!(calls.get(),2_u16,"exactly one success load and one failed load, not one per frame");
    let mut next_session=Memo::<Vec<u8>,String>::default();
    next_session.get("archive/a.rim:no-key".to_owned(),||{calls.set(calls.get()+1_u16);Ok(vec![2_u8])},Vec::len).expect("new owner");
    assert_eq!(calls.get(),3_u16,"new installation/session must not inherit an old result");
}

#[test]
fn asset_memo_has_bounded_lru_and_does_not_cache_oversized_images() {
    let mut cache=Memo::<u8,String>::default();
    for index in 0_usize..MAX_ENTRIES {cache.get(index.to_string(),||Ok(1_u8),|_|1_usize).expect("entry");}
    cache.get("0".to_owned(),||Err("must be warm".to_owned()),|_|1_usize).expect("touch oldest");
    cache.get("new".to_owned(),||Ok(2_u8),|_|1_usize).expect("eviction");
    assert_eq!(cache.entries.len(),MAX_ENTRIES,"bounded key count including errors");
    assert!(cache.entries.iter().any(|entry|entry.key=="0"),"recently used source retained");
    assert!(!cache.entries.iter().any(|entry|entry.key=="1"),"oldest source evicted");
    cache.get("large".to_owned(),||Ok(3_u8),|_|MAX_BYTES).expect("large admitted");
    assert_eq!(cache.bytes,MAX_BYTES,"aggregate bytes bounded");
    let calls=Cell::new(0_u8);
    for _frame in 0_u8..2_u8 {cache.get("oversize".to_owned(),|| {calls.set(calls.get()+1_u8);Ok(4_u8)},|_|MAX_BYTES+1_usize).expect("oversized retains ordinary load");}
    assert_eq!(calls.get(),2_u8,"oversized results render but cannot grow the memo");
}
