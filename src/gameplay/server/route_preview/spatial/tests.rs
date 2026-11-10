//! Bounded canonical indexing against an independent exhaustive adjacent-leg oracle.
use super::{Index,MapPoint,Step,AtomicBool};
#[test]
fn large_route_queries_keep_exact_original_indices_and_only_visible_chunks() {
    let mut steps=Vec::new();
    for y in 0_u16..256_u16 {for column in 0_u16..256_u16 {let x=if y.rem_euclid(2_u16)==0_u16 {column}else{255_u16.saturating_sub(column)};if x!=0_u16||y!=0_u16 {steps.push(Step {point:MapPoint::new(x,y),owner_turn_offset:u32::from(y)});}}}
    let spatial=Index::new(MapPoint::new(0_u16,0_u16),&steps,&AtomicBool::new(false)).expect("index only; no planner or files");let actual=spatial.within((33_i32,38_i32,67_i32,73_i32));let expected:Vec<_>=steps.iter().enumerate().filter_map(|(index,step)|{let from=index.checked_sub(1_usize).and_then(|index|steps.get(index)).map_or(MapPoint::new(0_u16,0_u16),|previous|previous.point);let touches=|point:MapPoint|point.x.div_euclid(16_u16)==2_u16&&point.y.div_euclid(16_u16)==4_u16;(touches(from)||touches(step.point)).then_some(index)}).collect();assert_eq!(actual,expected,"original server order, chunk edges/leg starts retained and no duplicates");assert!(actual.len()<300_usize,"no65K scan/draw/clone for one viewport chunk");assert!(spatial.within((-100_i32,-1_i32,0_i32,10_i32)).is_empty(),"off-world camera copies do no route work");assert!(spatial.within((80_i32,20_i32,0_i32,10_i32)).is_empty(),"empty inverse bounds safe");assert!(Index::new(MapPoint::new(0_u16,0_u16),&steps,&AtomicBool::new(true)).is_err(),"cancel before indexing large forecast");
}
#[test]
fn physical_wrap_leg_is_indexed_at_both_real_endpoints_not_across_the_whole_world() {
    let steps=[Step {point:MapPoint::new(0xFFFE_u16,4_u16),owner_turn_offset:1_u32}];let index=Index::new(MapPoint::new(0_u16,4_u16),&steps,&AtomicBool::new(false)).expect("seam endpoints");assert_eq!(index.within((0_i32,2_i32,0_i32,8_i32)),vec![0_usize],"left seam fragment");assert_eq!(index.within((0xFFFA_i32,0xFFFF_i32,0_i32,8_i32)),vec![0_usize],"right seam fragment");assert!(index.within((32000_i32,32005_i32,0_i32,8_i32)).is_empty(),"no artificial trans-world vector/cell index");
}
