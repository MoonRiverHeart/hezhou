use hezhou_ui::{
    get_font_atlas, thunk, Event, EventData, EventDispatcher, EventType, Layout, Panel, Point,
    SplitOrientation, SplitView, TabWidget, TouchData, Widget, WidgetId, WidgetTree,
};
use parking_lot::Mutex;
use std::{ffi::CStr, sync::Arc};

fn touch(dispatcher: &mut EventDispatcher, kind: EventType, x: f32, y: f32) -> WidgetId {
    let mut event = Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 4)));
    dispatcher.dispatch_event(&mut event);
    event.target
}

#[test]
fn split_uses_logical_grab_offset_and_captures_release_outside() {
    let mut tree = WidgetTree::new();
    let mut split = SplitView::new(400., 240., SplitOrientation::Horizontal);
    split.set_layout(Layout::new(12., 24., 400., 240.));
    split.set_content_scale(2.);
    let root = split.id();
    tree.set_root(Box::new(split));
    let [left, right] = std::array::from_fn(|_| Panel::new());
    let (a, b) = (left.id(), right.id());
    tree.add_widget(Box::new(left), root);
    tree.add_widget(Box::new(right), root);
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(tree.clone());
    let sizes = || {
        let mut tree = tree.lock();
        tree.perform_layout(&get_font_atlas().lock());
        let x = tree.get_widget(a).unwrap().layout();
        let y = tree.get_widget(b).unwrap().layout();
        (x.width, y.x, y.width)
    };
    assert_eq!(sizes(), (196., 204., 196.));
    assert_eq!(
        touch(&mut dispatcher, EventType::TouchBegin, 215., 100.),
        root
    );
    assert_eq!(
        touch(&mut dispatcher, EventType::TouchMove, 315., 400.),
        root
    );
    assert_eq!(sizes(), (296., 304., 96.));
    assert_eq!(
        touch(&mut dispatcher, EventType::TouchEnd, 700., 100.),
        root
    );
    assert_eq!(sizes(), (356., 364., 36.));
    assert_eq!(touch(&mut dispatcher, EventType::TouchBegin, 55., 100.), a);
    assert!(!touch(&mut dispatcher, EventType::TouchEnd, 800., 100.).is_valid());
    assert_eq!(sizes(), (356., 364., 36.));
}

#[test]
fn click_reorder_and_external_drop_use_page_identity_and_defer_callbacks() {
    static DROPS: Mutex<Vec<(usize, f32, f32, String)>> = Mutex::new(Vec::new());
    extern "C" fn on_drop(_: u64, index: usize, x: f32, y: f32, title: *const std::ffi::c_char) {
        let title = unsafe { CStr::from_ptr(title) }
            .to_string_lossy()
            .into_owned();
        DROPS.lock().push((index, x, y, title));
    }
    thunk::ui_register_tab_drag_end_callback(on_drop);
    let mut tree = WidgetTree::new();
    let mut tabs = TabWidget::new().with_layout(40., 25., 420., 260.);
    tabs.set_content_scale(2.);
    tabs.set_reorderable(true);
    let [one, two] = std::array::from_fn(|_| Panel::new());
    let (root, a, b) = (tabs.id(), one.id(), two.id());
    tabs.add_tab("几何", a, false);
    tabs.add_tab("位置", b, false);
    tree.set_root(Box::new(tabs));
    tree.add_widget(Box::new(one), root);
    tree.add_widget(Box::new(two), root);
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(tree.clone());
    let check = |page: WidgetId, hidden: WidgetId| {
        let mut tree = tree.lock();
        let atlas = get_font_atlas().lock();
        tree.perform_layout(&atlas);
        assert_eq!(tree.hit_test(Point::new(100., 84.)), Some(root));
        assert_eq!(tree.hit_test(Point::new(100., 85.)), Some(page));
        let render = tree.generate_render_data(&atlas);
        assert!(render.iter().any(|data| data.widget_id == page.id));
        assert!(!render.iter().any(|data| data.widget_id == hidden.id));
    };
    check(a, b);
    touch(&mut dispatcher, EventType::TouchBegin, 275., 65.);
    touch(&mut dispatcher, EventType::TouchEnd, 275., 65.);
    check(b, a);
    touch(&mut dispatcher, EventType::TouchBegin, 275., 65.);
    touch(&mut dispatcher, EventType::TouchMove, 100., 65.);
    touch(&mut dispatcher, EventType::TouchEnd, 100., 65.);
    check(b, a);
    {
        let mut guard = tree.lock();
        assert_eq!(guard.get_children(root), [b, a]);
        let tabs = guard
            .get_widget_mut(root)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<TabWidget>()
            .unwrap();
        assert_eq!(tabs.children(), [b, a]);
        assert_eq!(tabs.active_index(), 0);
        tabs.set_reorderable(false);
    }
    touch(&mut dispatcher, EventType::TouchBegin, 100., 65.);
    assert_eq!(
        touch(&mut dispatcher, EventType::TouchEnd, 700., 465.),
        root
    );
    assert!(DROPS.lock().is_empty());
    thunk::flush_pending_callbacks();
    assert_eq!(&*DROPS.lock(), &[(0, 660., 440., "位置".into())]);
    tree.lock().remove_widget(b);
    check(a, b);
    assert_eq!(tree.lock().get_widget(root).unwrap().children(), [a]);
}
