//! UI invalidation snapshots share immutable resolved definitions, not deep cloned trees.
use super::ManagementUi;
use alloc::sync::Arc;
#[test]
fn cloned_ui_shares_all_resolved_trees_and_metrics_with_exact_copy_on_write() {
    let original=ManagementUi::default();let mut copied=original.clone();
    assert!(Arc::ptr_eq(&original.panel,&copied.panel),"panel definition must not deep clone on every pan");
    assert!(Arc::ptr_eq(&original.chart,&copied.chart),"chart definition must share immutable data");
    assert!(Arc::ptr_eq(&original.row_templates,&copied.row_templates),"runtime row definitions must not deep clone on queue clicks");
    assert!(Arc::ptr_eq(&original.font_metrics,&copied.font_metrics),"font measurements must survive snapshot clones");
    assert!(Arc::ptr_eq(&original.text_widths,&copied.text_widths),"article widths must share immutable measurements");
    Arc::make_mut(&mut copied.text_widths).insert("new label".to_owned(),12_u32);
    assert!(!original.text_widths.contains_key("new label"),"new measurements must not mutate old snapshots");
    Arc::make_mut(&mut copied.panel).children.push(crate::gameplay::assets::layout::LayoutNode::default());
    assert!(original.panel.children.is_empty(),"changed tree detaches from older snapshot");
    assert_ne!(original,copied,"same-origin changed values still invalidate exact UI keys");
}
