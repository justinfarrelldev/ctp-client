//! Draw-only descriptor normalization never substitutes stale input/quote bodies.
use super::Widget;
use crate::gameplay::{assets::layout::LayoutNode,ui_model::{MenuRect,management::{ManagerWidget,ManagerIntent}}};

/// A private current control's exact intent/revision and reason remain outside visual keys.
#[test]
fn widget_draw_inputs_ignore_id_payload_and_quote_metadata_but_keep_actual_dispatch_flags() {
    let mut first=ManagerWidget {id:"cargo/old-owned-id".to_owned(),label:"same visible label".to_owned(),rect:MenuRect {x:1_i32,y:2_i32,width:32_u32,height:24_u32},node:LayoutNode::default(),intent:Some(ManagerIntent::SetValue("current control".to_owned(),3_i32,7_i64)),unavailable:Some("old unavailable reason".to_owned()),selected:true};
    first.node.fields.insert("transport-unit-id".to_owned(),"old-owned-id".to_owned());first.node.fields.insert("transport-unit-name".to_owned(),"old accessible name".to_owned());
    let mut current=first.clone();current.node.fields.insert("transport-unit-id".to_owned(),"new-owned-id".to_owned());current.node.fields.insert("transport-unit-name".to_owned(),"new accessible name".to_owned());current.id="cargo/new-owned-id".to_owned();current.intent=Some(ManagerIntent::SetValue("new current control".to_owned(),4_i32,8_i64));current.unavailable=Some("new current reason".to_owned());
    let old=Widget::from(first);let same=Widget::from(current.clone());
    assert!(old==same,"actual dispatch reads row/PopupClose identity flags and intent/reason PRESENCE, never stale payload/revision/reason text");
    assert_eq!(current.node.field("transport-unit-id"),Some("new-owned-id"),"visual normalization cannot strip current input descriptors");
    assert!(matches!(current.intent,Some(ManagerIntent::SetValue(_,4_i32,8_i64))),"new exact input body/revision remains current, never replaced by the retained pixel key");
    current.id="PopupClose".to_owned();let close=Widget::from(current.clone());assert!(old!=close,"source close art/selected-row dispatch differs");
    current.id="ordinary-control".to_owned();let ordinary=Widget::from(current.clone());assert!(old!=ordinary&&close!=ordinary,"all mutually exclusive source ID-driven paint classes stay distinct");
    current.id="cargo/new-owned-id".to_owned();current.intent=None;let disabled=Widget::from(current.clone());assert!(old!=disabled,"actual source enabled art differs");
    current.intent=Some(ManagerIntent::Close);current.unavailable=None;assert!(old!=Widget::from(current),"disabled text color/shadow availability differs");
}
