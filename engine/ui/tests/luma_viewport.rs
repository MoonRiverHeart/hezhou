use hezhou_ui::{
    get_font_atlas, Button, DrawCommand, Event, EventData, EventDispatcher, EventType, Layout,
    Panel, Point, PreviewWindow, RenderLayer, SplitOrientation, SplitView, TouchData, WheelData,
    Widget, WidgetId, WidgetTree,
};
use parking_lot::Mutex;
use std::sync::Arc;

fn panel(x: f32, y: f32, w: f32, h: f32) -> Panel {
    let mut p = Panel::new();
    p.set_layout(Layout::new(x, y, w, h));
    p
}

fn preview(tree: &mut WidgetTree, parent: WidgetId, mode: u32) -> WidgetId {
    let mut preview = PreviewWindow::new(1);
    preview.set_layout(Layout::new(10., 40., 600., 300.));
    assert!(preview.set_aspect_mode(mode));
    assert!(!preview.set_aspect_mode(99));
    let id = preview.id();
    tree.add_widget(Box::new(preview), parent);
    id
}

#[test]
fn nested_preview_shares_bounds_with_image_and_skips_obscured_or_unavailable_pixels() {
    let mut tree = WidgetTree::new();
    let root = panel(20., 30., 900., 600.);
    let id = root.id();
    tree.set_root(Box::new(root));
    let nested = panel(80., 50., 500., 320.);
    let parent = nested.id();
    tree.add_widget(Box::new(nested), id);
    let preview = preview(&mut tree, parent, 3);
    let atlas = get_font_atlas().lock();
    tree.perform_layout(&atlas);
    let rect = tree.preview_bounds(preview).unwrap();
    assert_eq!(
        (rect.x, rect.y, rect.width, rect.height),
        (215., 120., 270., 270.)
    );
    let data = tree.generate_render_data(&atlas);
    let drawn = data.iter().find(|r| r.widget_id == preview.id).unwrap();
    let image = drawn.draw_commands.iter().find_map(|cmd| match cmd {
        DrawCommand::Image {
            bounds,
            width,
            height,
            ..
        } => Some((bounds.x, bounds.y, *width, *height)),
        _ => None,
    });
    assert_eq!(image, Some((rect.x, rect.y, rect.width, rect.height)));
    assert_eq!(tree.find_preview_window_extent(), Some((270., 270.)));
    for point in [
        Point::new(160., 125.),
        Point::new(485., 240.),
        Point::new(325., 390.),
        Point::new(f32::NAN, 160.),
    ] {
        assert_eq!(tree.preview_pick(preview, point), None);
        assert_ne!(tree.hit_test(point), Some(preview));
    }
    let center = Point::new(350., 255.);
    assert_eq!(tree.preview_pick(preview, center), Some([0.5, 0.5]));
    let mut popup = Button::new("menu");
    popup.set_layout(Layout::new(310., 210., 120., 32.));
    let popup_id = popup.id();
    tree.add_widget(Box::new(popup), id);
    tree.set_widget_layer(popup_id, RenderLayer::Popup);
    assert_eq!(tree.hit_test(center), Some(popup_id));
    assert_eq!(tree.preview_pick(preview, center), None);
    let nested = tree.get_widget_mut(parent).unwrap();
    let mut flags = nested.flags();
    flags.visible = false;
    nested.set_flags(flags);
    assert!(tree.preview_bounds(preview).is_none());
    assert!(tree.find_preview_window_extent().is_none());
}

#[test]
fn collapsing_maximizing_and_restoring_dock_recompute_the_preview_without_a_second_layout() {
    let mut tree = WidgetTree::new();
    let mut split = SplitView::new(960., 480., SplitOrientation::Horizontal);
    split.set_min_ratio(0.);
    split.set_max_ratio(1.);
    let root = split.id();
    tree.set_root(Box::new(split));
    let left = panel(0., 0., 0., 0.);
    let left_id = left.id();
    tree.add_widget(Box::new(left), root);
    tree.add_widget(Box::new(panel(0., 0., 0., 0.)), root);
    let id = preview(&mut tree, left_id, 0);
    let atlas = get_font_atlas().lock();
    for (ratio, width) in [(0.5, 458.), (1., 936.), (0., 0.), (0.5, 458.)] {
        tree.get_widget_mut(root)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<SplitView>()
            .unwrap()
            .set_split_ratio(ratio);
        tree.perform_layout(&atlas);
        if ratio == 0. {
            assert!(tree.preview_bounds(id).is_none());
            assert!(tree.find_preview_window_extent().is_none());
            assert!(!tree
                .generate_render_data(&atlas)
                .iter()
                .any(|r| r.widget_id == id.id));
        } else {
            assert_eq!(tree.find_preview_window_extent(), Some((width, 430.)));
            let b = tree.preview_bounds(id).unwrap();
            assert_eq!((b.x, b.y), (10., 40.));
        }
    }
    tree.get_widget_mut(root)
        .unwrap()
        .set_layout(Layout::new(0., 0., 42., 28.));
    tree.perform_layout(&atlas);
    assert!(tree.find_preview_window_extent().is_none());
}

#[test]
fn preview_margins_are_not_selectable_and_wheel_does_not_reach_the_camera() {
    let mut tree = WidgetTree::new();
    let root = panel(20., 10., 500., 320.);
    let parent = root.id();
    tree.set_root(Box::new(root));
    let id = preview(&mut tree, parent, 3);
    tree.perform_layout(&get_font_atlas().lock());
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(tree.clone());
    for (x, inside) in [(250., true), (80., false)] {
        for kind in [EventType::TouchBegin, EventType::TouchEnd] {
            let mut event =
                Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, 100., 1)));
            dispatcher.dispatch_event(&mut event);
            assert_eq!(event.target == id, inside);
        }
        let selected = tree
            .lock()
            .get_widget(id)
            .unwrap()
            .as_any()
            .downcast_ref::<PreviewWindow>()
            .unwrap()
            .is_selected();
        assert_eq!(selected, inside);
        let mut wheel = Event::new(EventType::MouseWheel, 0)
            .with_data(EventData::Wheel(WheelData::new(x, 100., 0., 1.)));
        dispatcher.dispatch_event(&mut wheel);
        assert_eq!(wheel.stopped, !inside);
    }
}

#[test]
fn viewport_index_tracks_root_removal_subtree_removal_and_clear() {
    let mut tree = WidgetTree::new();
    let root = panel(0., 0., 800., 600.);
    let root_id = root.id();
    tree.set_root(Box::new(root));
    let nested = panel(10., 10., 500., 400.);
    let child = nested.id();
    tree.add_widget(Box::new(nested), root_id);
    preview(&mut tree, child, 0);
    let atlas = get_font_atlas().lock();
    tree.perform_layout(&atlas);
    assert!(tree.find_preview_window_extent().is_some());
    tree.remove_widget(child);
    assert_eq!(tree.find_preview_window_extent(), None);
    preview(&mut tree, root_id, 0);
    tree.perform_layout(&atlas);
    assert!(tree.find_preview_window_extent().is_some());
    tree.clear();
    assert_eq!(tree.find_preview_window_extent(), None);
    let mut root = PreviewWindow::new(1);
    root.set_layout(Layout::new(0., 0., 320., 240.));
    let id = root.id();
    tree.set_root(Box::new(root));
    assert_eq!(tree.find_preview_window_extent(), Some((320., 240.)));
    tree.remove_widget(id);
    assert_eq!(tree.find_preview_window_extent(), None);
}
