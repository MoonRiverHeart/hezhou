use hezhou_platform::{MouseAction, MouseButton, MouseEvent};
use hezhou_ui::{
    thunk, Button, Event, EventData, EventDispatcher, EventType, Layout, Panel, PreviewWindow,
    RenderLayer, ScrollView, SplitOrientation, SplitView, TouchData, UIInputHandler, WheelData,
    Widget, WidgetId, WidgetTree,
};
use parking_lot::Mutex;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

fn dispatcher(tree: &Arc<Mutex<WidgetTree>>) -> EventDispatcher {
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(Arc::clone(tree));
    dispatcher
}

fn offset(tree: &Arc<Mutex<WidgetTree>>, id: WidgetId) -> f32 {
    tree.lock()
        .get_widget(id)
        .unwrap()
        .as_any()
        .downcast_ref::<ScrollView>()
        .unwrap()
        .get_scroll_offset_y()
}

#[test]
fn wheel_scrolls_once_and_keeps_preview_zoom_separate() {
    static ZOOMS: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn zoom(_: f32, _: f32) {
        ZOOMS.fetch_add(1, Ordering::Relaxed);
    }
    thunk::ui_register_mouse_wheel_callback(zoom);
    let mut tree = WidgetTree::new();
    let mut split = SplitView::new(500., 280., SplitOrientation::Horizontal);
    split.set_layout(Layout::new(40., 30., 500., 280.));
    let root = split.id();
    tree.set_root(Box::new(split));
    let mut list = ScrollView::new(200., 100.);
    list.set_layout(Layout::new(20., 20., 200., 100.));
    list.set_content_size(200., 400.);
    let id = list.id();
    tree.add_widget(Box::new(list), root);
    let mut button = Button::new("保存");
    button.set_layout(Layout::new(0., 0., 180., 30.));
    tree.add_widget(Box::new(button), id);
    let mut preview = PreviewWindow::new(1);
    preview.set_layout(Layout::new(260., 0., 230., 240.));
    tree.add_widget(Box::new(preview), root);
    let tree = Arc::new(Mutex::new(tree));
    let mut input = UIInputHandler::new(Arc::new(Mutex::new(dispatcher(&tree))));
    let mut wheel = |x, dy| {
        input.on_mouse_event(
            &MouseEvent {
                action: MouseAction::Scroll,
                button: MouseButton::None,
                x,
                y: 65.,
                dx: 0.,
                dy,
            },
            0,
        );
    };
    wheel(75., -1.);
    assert_eq!(offset(&tree, id), 30.);
    wheel(75., -100.);
    wheel(75., -1.);
    assert_eq!(offset(&tree, id), 300.);
    assert_eq!(ZOOMS.load(Ordering::Relaxed), 0);

    wheel(400., 1.);
    assert_eq!(ZOOMS.load(Ordering::Relaxed), 1);
    let ratio = || {
        tree.lock()
            .get_widget(root)
            .unwrap()
            .as_any()
            .downcast_ref::<SplitView>()
            .unwrap()
            .get_split_ratio()
    };
    assert_eq!(ratio(), 0.5);
    wheel(290., -1.);
    assert!(ratio() > 0.5);
    assert_eq!(ZOOMS.load(Ordering::Relaxed), 1);

    // 即使命令面板筛选后没有滚动范围，也不能缩放其下方的预览。
    let mut overlay = Panel::new();
    overlay.set_layout(Layout::new(0., 0., 500., 280.));
    let panel = overlay.id();
    tree.lock().add_widget(Box::new(overlay), root);
    tree.lock().set_widget_layer(panel, RenderLayer::Overlay);
    wheel(400., -1.);
    assert_eq!(ZOOMS.load(Ordering::Relaxed), 1);
}

#[test]
fn nested_list_only_scrolls_nearest_scrollable_viewport() {
    let mut tree = WidgetTree::new();
    let mut outer = ScrollView::new(300., 200.);
    outer.set_content_size(300., 500.);
    let outer_id = outer.id();
    tree.set_root(Box::new(outer));
    let mut inner = ScrollView::new(180., 100.);
    inner.set_content_size(180., 300.);
    let inner_id = inner.id();
    tree.add_widget(Box::new(inner), outer_id);
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = dispatcher(&tree);
    let mut wheel = || {
        let mut event = Event::new(EventType::MouseWheel, 0)
            .with_data(EventData::Wheel(WheelData::new(20., 20., 0., -1.)));
        dispatcher.dispatch_event(&mut event);
        assert!(event.stopped);
    };
    wheel();
    assert_eq!(offset(&tree, inner_id), 30.);
    assert_eq!(offset(&tree, outer_id), 0.);
    tree.lock()
        .get_widget_mut(inner_id)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<ScrollView>()
        .unwrap()
        .set_content_size(180., 50.);
    wheel();
    assert_eq!(offset(&tree, outer_id), 30.);
}

#[test]
fn scroll_drag_captures_local_pointer_until_release_or_cancel() {
    let mut tree = WidgetTree::new();
    let mut list = ScrollView::new(200., 100.);
    list.set_layout(Layout::new(20., 30., 200., 100.));
    list.set_content_size(200., 400.);
    let id = list.id();
    tree.set_root(Box::new(list));
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = dispatcher(&tree);
    let mut touch = |kind, x, y| {
        let mut event = Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 2)));
        dispatcher.dispatch_event(&mut event);
        event.target
    };
    touch(EventType::TouchBegin, 215., 40.);
    assert_eq!(touch(EventType::TouchMove, 500., 500.), id);
    assert_eq!(offset(&tree, id), 300.);
    assert_eq!(touch(EventType::TouchEnd, 500., 500.), id);
    assert!(!touch(EventType::TouchMove, 500., -20.).is_valid());
    touch(EventType::TouchBegin, 215., 120.);
    assert_eq!(touch(EventType::TouchMove, -100., -100.), id);
    assert_eq!(offset(&tree, id), 0.);
    assert_eq!(touch(EventType::TouchCancel, -100., -100.), id);
    assert!(!touch(EventType::TouchMove, 500., 500.).is_valid());
}

#[test]
fn slider_drag_uses_local_coordinates_and_releases_outside() {
    use hezhou_ui::{Slider, WidgetState};
    let mut tree = WidgetTree::new();
    let mut outer = ScrollView::new(300., 120.);
    outer.set_content_size(300., 400.);
    let root = outer.id();
    tree.set_root(Box::new(outer));
    let mut slider = Slider::new(0., 100., 0.);
    slider.set_layout(Layout::new(25., 20., 200., 28.));
    let id = slider.id();
    tree.add_widget(Box::new(slider), root);
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = dispatcher(&tree);
    let mut touch = |kind, x, y| {
        let mut event = Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 0)));
        dispatcher.dispatch_event(&mut event);
        event.target
    };
    let current = || {
        let guard = tree.lock();
        let widget = guard.get_widget(id).unwrap();
        (
            widget
                .as_any()
                .downcast_ref::<Slider>()
                .unwrap()
                .get_value(),
            widget.state(),
        )
    };
    for end in [EventType::TouchEnd, EventType::TouchCancel] {
        assert_eq!(touch(EventType::TouchBegin, 125., 30.), id);
        assert_eq!(current(), (50., WidgetState::Pressed));
        assert_eq!(touch(EventType::TouchMove, 500., 500.), id);
        assert_eq!(current(), (100., WidgetState::Pressed));
        assert_eq!(touch(end, 500., 500.), id);
        assert_eq!(current(), (100., WidgetState::Normal));
        assert_eq!(touch(EventType::TouchMove, 10., 100.), root);
        assert_eq!(current(), (100., WidgetState::Normal));
    }
    assert_eq!(offset(&tree, root), 0.);
}
