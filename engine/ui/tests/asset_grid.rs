//! 脚本侧的拖入命中应与实际可见页、DPI 和缩放后的网格相同。
use hezhou_ui::{
    ffi::{ui_grid_view_hit_test, ui_grid_view_set_cell_size},
    get_font_atlas, Event, EventData, EventType, GridView, Layout, TabWidget, WheelData, Widget,
    WidgetTree,
};
use parking_lot::Mutex;
use std::{ffi::c_void, sync::Arc};

#[test]
fn grid_ffi_follows_scale_scroll_zoom_and_active_tab() {
    let mut tree = WidgetTree::new();
    let mut tabs = TabWidget::new();
    tabs.set_layout(Layout::new(12., 21., 240., 158.));
    let root = tabs.id();
    let mut grid = GridView::new().with_cell_size(48.);
    grid.set_content_scale(2.);
    for n in 0..6 {
        grid.add_item(format!("grid {n}"), n);
    }
    let id = grid.id();
    let other = GridView::new();
    tabs.add_tab("模型", id, false);
    tabs.add_tab("材质", other.id(), false);
    tree.set_root(Box::new(tabs));
    tree.add_widget(Box::new(grid), root);
    tree.add_widget(Box::new(other), root);
    tree.perform_layout(&get_font_atlas().lock());
    let rect = tree.get_absolute_layout(id).unwrap();
    let mut shared = Arc::new(Mutex::new(tree));
    let handle = std::ptr::from_mut(&mut shared).cast::<c_void>();
    let hit = |x: f32| unsafe { ui_grid_view_hit_test(handle, id.id, rect.x + x, rect.y + 28.) };
    assert_eq!(hit(20.), 0);
    assert_eq!(hit(118.), -1);
    assert_eq!(hit(140.), 1);
    shared.lock().get_widget_mut(id).unwrap().on_event(
        &Event::new(EventType::MouseWheel, 0)
            .with_data(EventData::Wheel(WheelData::new(32., 32., 0., -2.8))),
    );
    assert_eq!(hit(20.), 2);
    assert!(!unsafe { ui_grid_view_set_cell_size(handle, id.id, f32::NAN) });
    assert!(unsafe { ui_grid_view_set_cell_size(handle, id.id, 96.) });
    // 缩放后第一列覆盖旧间隙，原来的第一可见项仍在视口内。
    assert_eq!(hit(118.), 2);
    shared
        .lock()
        .get_widget_mut(root)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<TabWidget>()
        .unwrap()
        .set_active(1);
    assert_eq!(hit(20.), -1);
}
