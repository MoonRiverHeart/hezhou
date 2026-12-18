use hezhou_ui::{
    Event, EventData, EventDispatcher, EventType, Layout, MouseButton, MouseData, Panel, Point,
    TouchData, TreeNode, TreeView, WheelData, Widget, WidgetId, WidgetTree, ffi::tree::*,
    get_font_atlas, thunk,
};
use parking_lot::Mutex;
use std::sync::Arc;

fn ui_tree() -> Arc<Mutex<WidgetTree>> {
    let mut widgets = WidgetTree::new();
    let mut panel = Panel::new();
    panel.set_layout(Layout::new(0., 0., 192., 80.));
    widgets.set_root(Box::new(panel));
    Arc::new(Mutex::new(widgets))
}

fn node(tree: &WidgetTree, id: u64) -> &TreeNode {
    tree.get_widget(WidgetId::from_raw(id))
        .unwrap()
        .as_any()
        .downcast_ref()
        .unwrap()
}

fn pointer(dispatcher: &mut EventDispatcher, kind: EventType, x: f32, y: f32) {
    dispatcher.dispatch_event(
        &mut Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 0))),
    );
}

#[test]
fn shared_model_validates_ownership_and_removes_hidden_descendants() {
    let mut tree = ui_tree();
    let handle = &raw mut tree;
    let view = ui_create_tree_view(handle, 0, 0., 0., 180., 80.);
    let other = ui_create_tree_view(handle, 0, 0., 0., 180., 80.);
    let root = ui_tree_view_add_node(handle, view, 0, c"场景".as_ptr(), 0, false);
    let child = ui_tree_view_add_node(handle, view, root, c"实体".as_ptr(), 21, false);
    let leaf = ui_tree_view_add_node(handle, view, child, c"模型".as_ptr(), 22, false);
    assert_eq!(ui_tree_node_get_user_data(handle, leaf), 22);
    assert_eq!(node(&tree.lock(), leaf).depth(), 2);
    assert!(node(&tree.lock(), root).has_children());
    // Shift 范围按展开顺序计算，无需先渲染。未展开、跨树和容量不足都不能写越界。
    let mut buffer = [99; 3];
    let range =
        |view, out, cap| unsafe { ui_tree_view_range(handle.cast(), view, leaf, root, out, cap) };
    assert_eq!(range(view, buffer.as_mut_ptr(), 3), 0);
    ui_tree_view_expand_node(handle, view, root);
    ui_tree_view_expand_node(handle, view, child);
    assert_eq!(range(other, buffer.as_mut_ptr(), 3), 0);
    assert_eq!(range(view, std::ptr::null_mut(), 0), 3);
    assert_eq!(range(view, buffer.as_mut_ptr(), 2), 3);
    assert_eq!(buffer, [99; 3]);
    assert_eq!(range(view, buffer.as_mut_ptr(), 3), 3);
    assert_eq!(buffer, [0, 21, 22]);
    ui_tree_view_collapse_node(handle, view, root);
    ui_tree_node_set_text(handle, leaf, c"mesh".as_ptr());
    assert_eq!(node(&tree.lock(), leaf).get_text(), "mesh");
    assert_eq!(
        ui_tree_view_add_node(handle, other, root, c"x".as_ptr(), 0, false),
        0
    );
    assert_eq!(
        ui_tree_view_add_node(handle, leaf, 0, c"x".as_ptr(), 0, false),
        0
    );
    ui_tree_view_expand_node(handle, other, root);
    assert!(!ui_tree_view_is_node_expanded(handle, view, root));
    ui_tree_view_set_selected(handle, other, leaf);
    assert_eq!(ui_tree_view_get_selected(handle, other), 0);
    assert!(!node(&tree.lock(), leaf).is_selected());
    ui_tree_view_set_selected(handle, view, leaf);
    ui_tree_node_set_selected(handle, child, true);
    assert!(node(&tree.lock(), child).is_selected());
    assert!(node(&tree.lock(), leaf).is_selected());
    ui_tree_view_clear_selection(handle, view);
    assert!(!node(&tree.lock(), child).is_selected());
    assert!(!node(&tree.lock(), leaf).is_selected());
    ui_tree_view_set_selected(handle, view, leaf);
    ui_tree_view_remove_node(handle, other, child);
    assert_eq!(ui_tree_view_get_selected(handle, view), leaf);
    assert_eq!(tree.lock().node_count(), 6);
    ui_tree_view_remove_node(handle, view, child);
    assert_eq!(ui_tree_view_get_selected(handle, view), 0);
    assert_eq!(tree.lock().node_count(), 4);
    assert_eq!(ui_tree_node_get_user_data(handle, leaf), 0);
    assert!(!node(&tree.lock(), root).has_children());
}

#[test]
fn viewport_scrolling_picking_and_deferred_script_callbacks_agree() {
    static SELECTED: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
    static TOGGLED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    static MENU: Mutex<Vec<(u64, f32, f32)>> = Mutex::new(Vec::new());
    extern "C" fn select(id: u64, data: u64) {
        SELECTED.lock().push((id, data));
    }
    extern "C" fn toggle(id: u64) {
        TOGGLED.lock().push(id);
    }
    extern "C" fn menu(id: u64, x: f32, y: f32) {
        MENU.lock().push((id, x, y));
    }
    let mut tree = ui_tree();
    let handle = &raw mut tree;
    let view = ui_create_tree_view(handle, 0, 12., 8., 180., 72.);
    let root = ui_tree_view_add_node(handle, view, 0, c"项目".as_ptr(), 0, true);
    let children: Vec<_> = (1..=7)
        .map(|i| ui_tree_view_add_node(handle, view, root, c"目录".as_ptr(), i, false))
        .collect();
    thunk::ui_register_tree_node_select_callback(view, select);
    thunk::ui_register_tree_node_toggle_callback(view, toggle);
    thunk::ui_register_tree_node_right_click_callback(menu);
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(tree.clone());
    let layout = || tree.lock().perform_layout(&get_font_atlas().lock());
    let hit = |x, y| tree.lock().hit_test(Point::new(x, y)).unwrap().id;
    layout();
    assert_eq!(hit(55., 42.), view);
    pointer(&mut dispatcher, EventType::TouchBegin, 20., 18.);
    pointer(&mut dispatcher, EventType::TouchEnd, 20., 18.);
    assert!(ui_tree_view_is_node_expanded(handle, view, root));
    assert!(TOGGLED.lock().is_empty());
    thunk::flush_pending_callbacks();
    assert_eq!(*TOGGLED.lock(), [root]);
    layout();
    assert_eq!(hit(55., 42.), children[0]);
    assert_eq!(hit(186., 42.), view);
    let mut wheel = Event::new(EventType::MouseWheel, 0)
        .with_data(EventData::Wheel(WheelData::new(55., 42., 0., -1.)));
    dispatcher.dispatch_event(&mut wheel);
    assert!(wheel.stopped);
    layout();
    assert_eq!(hit(55., 42.), children[3]);
    assert_eq!(
        ui_tree_view_hit_test(handle.cast(), view, 55., 42.),
        children[3]
    );
    assert_eq!(ui_tree_view_hit_test(handle.cast(), view, 186., 42.), 0);
    assert_eq!(ui_tree_view_hit_test(handle.cast(), root, 55., 42.), 0);
    assert!(
        tree.lock()
            .get_absolute_layout(WidgetId::from_raw(root))
            .is_none()
    );
    {
        let mut widgets = tree.lock();
        let data = widgets.generate_render_data(&get_font_atlas().lock());
        let row = data.iter().find(|r| r.widget_id == children[3]).unwrap();
        assert_eq!(
            (row.bounds.x, row.bounds.y, row.bounds.width),
            (32., 32., 148.)
        );
        assert!(!data.iter().any(|r| r.widget_id == root));
        assert_eq!(
            widgets
                .get_widget(WidgetId::from_raw(view))
                .unwrap()
                .layout()
                .height,
            72.
        );
    }
    pointer(&mut dispatcher, EventType::TouchBegin, 64., 42.);
    pointer(&mut dispatcher, EventType::TouchEnd, 64., 42.);
    let mut menu_event = Event::new(EventType::RightClick, 0).with_data(EventData::Mouse(
        MouseData::new(64., 42., MouseButton::Right),
    ));
    dispatcher.dispatch_event(&mut menu_event);
    assert_eq!(ui_tree_view_get_selected(handle, view), children[3]);
    assert!(SELECTED.lock().is_empty());
    thunk::flush_pending_callbacks();
    assert_eq!(*SELECTED.lock(), [(children[3], 4)]);
    assert_eq!(*MENU.lock(), [(children[3], 64., 42.)]);
    // 两帧间完成越界拖动，捕获仍属于滚动条。
    pointer(&mut dispatcher, EventType::TouchBegin, 186., 44.);
    pointer(&mut dispatcher, EventType::TouchMove, 300., 150.);
    pointer(&mut dispatcher, EventType::TouchEnd, 300., 150.);
    layout();
    assert_eq!(hit(55., 68.), children[6]);
    ui_tree_view_collapse_node(handle, view, root);
    layout();
    assert_eq!(hit(186., 18.), root);
    assert_eq!(ui_tree_view_hit_test(handle.cast(), view, 55., 42.), 0);
    assert_eq!(ui_tree_view_hit_test(handle.cast(), view, 186., 18.), root);
    assert_eq!(hit(55., 42.), view);
    assert_eq!(ui_tree_view_get_selected(handle, view), children[3]);
}

#[test]
fn rust_host_binds_detached_nodes_and_lays_out_at_physical_scale() {
    let mut tree = WidgetTree::new();
    let mut view = TreeView::new()
        .with_content_scale(2.)
        .with_layout(0., 0., 300., 96.);
    let id = view.id();
    let mut root = TreeNode::new("工程");
    root.set_expanded(true);
    let leaf = TreeNode::new("组件");
    let leaf_id = leaf.id();
    view.add_root_node(root.id());
    view.add_child_node(root.id(), leaf_id);
    tree.set_root(Box::new(view));
    tree.add_widget(Box::new(root), id);
    tree.add_widget(Box::new(leaf), id);
    tree.perform_layout(&get_font_atlas().lock());
    let rect = node(&tree, leaf_id.id).layout();
    assert_eq!((rect.x, rect.y, rect.height), (40., 48., 48.));
    assert_eq!(tree.hit_test(Point::new(45., 52.)), Some(leaf_id));
    assert_eq!(node(&tree, leaf_id.id).indent_width(), 40.);
    let mut shared = Arc::new(Mutex::new(tree));
    let handle = (&raw mut shared).cast();
    assert_eq!(ui_tree_view_hit_test(handle, id.id, 45., 52.), leaf_id.id);
    assert_eq!(ui_tree_view_hit_test(handle, id.id, 30., 52.), 0);
}

#[test]
fn panel_search_resizes_and_icons_never_modify_node_text() {
    use hezhou_ui::{DrawCommand, ICONS, InputField, ffi::ui_widget_set_cross_axis_fill};
    let mut tree = ui_tree();
    let handle = &raw mut tree;
    let panel = tree.lock().root().unwrap();
    let mut search = InputField::new();
    let search_id = search.id();
    search.set_layout(Layout::new(10., 4., 1., 24.));
    tree.lock().add_widget(Box::new(search), panel);
    ui_widget_set_cross_axis_fill(handle, search_id.id, 1);
    let view = ui_create_tree_view(handle, 0, 8., 32., 1., 1.);
    let node_id = ui_tree_view_add_node(handle, view, 0, c"Cube".as_ptr(), 31, false);
    let cube = ICONS.iter().position(|i| i.name == "cube").unwrap() as u32;
    for (width, icon, show_icon) in [
        (192., cube, true),
        (72., cube, false),
        (285., u32::MAX, false),
        (285., cube, true),
    ] {
        unsafe {
            ui_tree_node_set_icon(handle.cast(), node_id, icon);
        }
        let mut widgets = tree.lock();
        widgets
            .get_widget_mut(panel)
            .unwrap()
            .set_layout(Layout::new(0., 0., width, 80.));
        let atlas = get_font_atlas().lock();
        widgets.perform_layout(&atlas);
        let search = widgets.get_widget(search_id).unwrap().layout();
        assert_eq!(
            (search.x, search.width, search.height),
            (10., width - 20., 24.)
        );
        assert_eq!(node(&widgets, node_id).get_text(), "Cube");
        let data = widgets.generate_render_data(&atlas);
        let row = data.iter().find(|r| r.widget_id == node_id).unwrap();
        assert_eq!(row.bounds.width, width - 8.);
        assert_eq!(
            row.draw_commands
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::Line { .. })),
            show_icon
        );
    }
}

#[test]
fn tab_shortcuts_target_content_after_reordering() {
    use hezhou_ui::ffi::tab::*;
    let mut tree = ui_tree();
    let handle = &raw mut tree;
    let tabs = ui_create_tab_widget(handle, 0, 0., 0., 190., 80.);
    let files = ui_create_tree_view(handle, tabs, 0., 0., 1., 1.);
    let scene = ui_create_tree_view(handle, tabs, 0., 0., 1., 1.);
    ui_tab_widget_add_tab(handle, tabs, c"文件".as_ptr(), files, false);
    ui_tab_widget_add_tab(handle, tabs, c"场景".as_ptr(), scene, false);
    ui_tab_widget_set_reorderable(handle, tabs, true);
    let select = |content| unsafe { ui_tab_widget_select_content(handle.cast(), tabs, content) };
    assert!(select(scene));
    assert_eq!(ui_tab_widget_get_active(handle, tabs), 1);
    ui_tab_widget_move_tab(handle, tabs, 1, 0);
    assert!(select(files));
    assert!(!select(tabs));
    assert!(!select(0));
    assert_eq!(ui_tab_widget_get_active(handle, tabs), 1);
    assert!(select(scene));
    assert_eq!(ui_tab_widget_get_active(handle, tabs), 0);
}
