use hezhou_ui::{
    get_font_atlas, Button, Canvas, DrawCommand, Event, EventData, EventResult, EventType,
    GridView, Layout, Point, ScrollView, TouchData, WheelData, Widget, WidgetTree,
};
use std::sync::{Arc, Mutex};

fn pointer(kind: EventType, x: f32, y: f32) -> Event {
    Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 0)))
}

#[test]
fn scaled_track_paints_and_drags_with_the_same_grab_point() {
    let mut view = ScrollView::new(400.0, 300.0);
    view.set_content_scale(2.0);
    view.set_content_size(400.0, 900.0);
    let changes = Arc::new(Mutex::new(Vec::new()));
    let output = changes.clone();
    view.set_on_scroll(Box::new(move |offset| output.lock().unwrap().push(offset)));

    // 从实际绘制结果选取滑块内的抓取点，移动半程。
    let mut canvas = Canvas::new();
    view.draw(&mut canvas);
    let Some(DrawCommand::Rect {
        bounds,
        width,
        height,
        ..
    }) = canvas.get_commands().last()
    else {
        panic!("未绘制滚动条");
    };
    let x = bounds.x + width / 2.0;
    let y = bounds.y + height / 4.0;
    assert_eq!(*height, 100.0);
    assert_eq!(
        view.on_event(&pointer(EventType::TouchBegin, x, y)),
        EventResult::Handled
    );
    view.on_event(&pointer(EventType::TouchMove, x, y + 100.0));
    assert_eq!(view.get_scroll_offset_y(), 300.0);
    view.on_event(&pointer(EventType::TouchEnd, x, y + 100.0));
    assert_eq!(
        view.on_event(&pointer(EventType::TouchMove, x, y)),
        EventResult::Ignored
    );
    assert_eq!(changes.lock().unwrap().as_slice(), &[300.0]);

    // 点击轨道、取消捕获、外部设置偏移和禁用滚动条都不应遗留拖动。
    view.on_event(&pointer(EventType::TouchBegin, x, 295.0));
    assert_eq!(view.get_scroll_offset_y(), 600.0);
    view.on_event(&pointer(EventType::TouchCancel, x, 295.0));
    view.set_scroll_offset_y(2.375);
    view.set_show_scrollbars(false, false);
    assert_eq!(
        view.on_event(&pointer(EventType::TouchBegin, x, y)),
        EventResult::Ignored
    );
    assert_eq!(view.get_scroll_offset_y(), 2.375);
    view.set_content_size(400.0, 100.0);
    assert_eq!(view.get_scroll_offset_y(), 0.0);
    let wheel = Event::new(EventType::MouseWheel, 0)
        .with_data(EventData::Wheel(WheelData::new(x, y, 0.0, -1.0)));
    assert_eq!(view.on_event(&wheel), EventResult::Ignored);
}

#[test]
fn scrolling_filtering_and_resizing_keep_visible_buttons_aligned_with_hits() {
    let atlas = get_font_atlas().lock();
    let mut tree = WidgetTree::new();
    let mut view = ScrollView::new(200.0, 64.0);
    view.set_layout(Layout::new(10.0, 12.0, 200.0, 64.0));
    let root = view.id();
    tree.set_root(Box::new(view));
    let mut buttons = Vec::new();
    for name in ["打开", "保存", "撤销", "重做"] {
        let mut button = Button::new(name);
        button.set_layout(Layout::new(0.0, 0.0, 200.0, 32.0));
        buttons.push(button.id());
        tree.add_widget(Box::new(button), root);
    }
    tree.perform_layout(&atlas);
    tree.get_widget_mut(root)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<ScrollView>()
        .unwrap()
        .set_scroll_offset_y(64.0);
    tree.perform_layout(&atlas);
    let data = tree.generate_render_data(&atlas);
    let row = data.iter().find(|r| r.widget_id == buttons[2].id).unwrap();
    assert_eq!((row.bounds.y, row.bounds.height), (12.0, 32.0));
    assert_eq!(tree.hit_test(Point::new(15.0, 15.0)), Some(buttons[2]));
    assert_eq!(tree.hit_test(Point::new(15.0, 53.0)), Some(buttons[3]));
    assert_eq!(tree.hit_test(Point::new(205.0, 53.0)), Some(root));
    assert_eq!(tree.hit_test(Point::new(15.0, 9.0)), None);

    // 缩小宽度并只保留最后一项，旧滚动量立即归零，滚动槽让出宽度。
    tree.get_widget_mut(root)
        .unwrap()
        .set_layout(Layout::new(10.0, 12.0, 120.0, 64.0));
    for &id in &buttons[..3] {
        let button = tree.get_widget_mut(id).unwrap();
        let mut flags = button.flags();
        flags.visible = false;
        button.set_flags(flags);
    }
    tree.perform_layout(&atlas);
    let last = tree.get_absolute_layout(buttons[3]).unwrap();
    assert_eq!((last.y, last.width, last.height), (12.0, 120.0, 32.0));
    assert_eq!(tree.hit_test(Point::new(125.0, 15.0)), Some(buttons[3]));
    assert_eq!(tree.hit_test(Point::new(15.0, 53.0)), Some(root));
}

#[test]
fn asset_grid_clip_intersects_and_restores_scrolled_viewport() {
    let atlas = get_font_atlas().lock();
    let mut tree = WidgetTree::new();
    let mut view = ScrollView::new(160.0, 80.0);
    view.set_layout(Layout::new(12.0, 25.0, 160.0, 80.0));
    let root = view.id();
    tree.set_root(Box::new(view));
    let mut grid = GridView::new();
    grid.set_layout(Layout::new(0.0, 0.0, 200.0, 100.0));
    let grid_id = grid.id();
    tree.add_widget(Box::new(grid), root);
    tree.add_widget(Box::new(Button::new("下一项")), root);
    tree.perform_layout(&atlas);
    tree.get_widget_mut(root)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<ScrollView>()
        .unwrap()
        .set_scroll_offset_y(40.0);
    tree.perform_layout(&atlas);
    let data = tree.generate_render_data(&atlas);
    let commands = &data
        .iter()
        .find(|r| r.widget_id == grid_id.id)
        .unwrap()
        .draw_commands;
    let Some(DrawCommand::ClipRect { rect }) = commands.first() else {
        panic!("未裁剪网格");
    };
    assert_eq!((rect.y, rect.height), (25.0, 60.0));
    let Some(DrawCommand::ClipRect { rect }) = commands.last() else {
        panic!("未恢复滚动视口");
    };
    assert_eq!((rect.y, rect.height), (25.0, 80.0));
    assert!(matches!(
        data.last().unwrap().draw_commands.last(),
        Some(DrawCommand::ClearClip)
    ));
}

#[test]
fn empty_asset_grid_fills_the_viewport_and_removing_all_rows_resets_scroll() {
    let atlas = get_font_atlas().lock();
    let mut tree = WidgetTree::new();
    let view = ScrollView::new(240.0, 80.0);
    let root = view.id();
    tree.set_root(Box::new(view));
    let grid = GridView::new();
    let grid_id = grid.id();
    tree.add_widget(Box::new(grid), root);
    let button = Button::new("下一项");
    let button_id = button.id();
    tree.add_widget(Box::new(button), root);
    tree.perform_layout(&atlas);
    assert_eq!(tree.get_absolute_layout(grid_id).unwrap().height, 80.0);
    tree.get_widget_mut(root)
        .unwrap()
        .as_any_mut()
        .downcast_mut::<ScrollView>()
        .unwrap()
        .set_scroll_offset_y(30.0);
    tree.remove_widget(button_id);
    tree.remove_widget(grid_id);
    tree.perform_layout(&atlas);
    let view = tree
        .get_widget(root)
        .unwrap()
        .as_any()
        .downcast_ref::<ScrollView>()
        .unwrap();
    assert_eq!(view.get_scroll_offset_y(), 0.0);
}
