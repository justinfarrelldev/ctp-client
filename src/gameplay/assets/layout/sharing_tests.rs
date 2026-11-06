//! Shared immutable dictionary ownership preserves exact independent value semantics.
use super::LayoutBook;
use alloc::sync::Arc;
#[test]
fn cloned_layouts_share_resources_but_copy_on_write_preserves_old_labels() {
    let original=LayoutBook::parse(&["Window { int width 12 }"]).expect("fileless source");
    let independent=LayoutBook::parse(&["Window { int width 12 }"]).expect("independent source");
    assert_eq!(original,independent,"equal values remain equal across independent resources");
    let mut copied=original.clone();
    assert!(Arc::ptr_eq(&original.nodes,&copied.nodes),"immutable templates share allocation");
    assert!(Arc::ptr_eq(&original.labels,&copied.labels),"immutable localization shares allocation");
    Arc::make_mut(&mut copied.labels).insert("KEY".to_owned(),"new label".to_owned());
    assert_eq!(original.label("KEY"),"KEY","old resource remains untouched");
    assert_eq!(copied.label("KEY"),"new label","changed copy resolves new label");
    assert_ne!(original,copied,"changed same-origin resources cannot compare equal");
}
