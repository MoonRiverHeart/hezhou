use hezhou_ui::{
    luma, theme, Button, Canvas, Checkbox, Color, DrawCommand, Event, EventData, EventType,
    InputField, Layout, Slider, Style, TouchData, Widget, WidgetState,
};

fn commands(widget: &mut dyn Widget) -> Vec<DrawCommand> {
    let mut canvas = Canvas::new();
    widget.draw(&mut canvas);
    canvas.get_commands().to_vec()
}

fn fill(command: &DrawCommand) -> u32 {
    let DrawCommand::Rect { fill_color, .. } = command else {
        panic!("预期为填充矩形")
    };
    theme::pack_rgba(*fill_color)
}

#[test]
fn button_keeps_semantic_colors_and_alpha() {
    let mut button = Button::new("运行");
    let t = theme::colors();
    button.set_style(Style::new().with_background(t.button_secondary_bg));
    button.set_state(WidgetState::Hovered);
    assert_eq!(
        fill(&commands(&mut button)[0]),
        theme::pack_rgba(t.button_secondary_hover)
    );
    button.set_state(WidgetState::Pressed);
    assert_eq!(
        fill(&commands(&mut button)[0]),
        theme::pack_rgba(t.button_secondary_pressed)
    );
    button.set_style(Style::new().with_background(Color::transparent()));
    assert_eq!(fill(&commands(&mut button)[0]) & 255, 0);
}

#[test]
fn checkmark_uses_lines_and_label_keeps_native_text() {
    let mut check = Checkbox::new("启用脚本");
    check.set_layout(Layout::new(0., 0., 300., 52.));
    check.set_content_scale(2.);
    check.set_checked(true);
    let draw = commands(&mut check);
    assert_eq!(fill(&draw[0]) >> 8, luma::theme().accent);
    assert_eq!(
        draw.iter()
            .filter(|c| matches!(c, DrawCommand::Line { width: 4., .. }))
            .count(),
        2
    );
    let DrawCommand::Text { bounds, text, .. } = draw.last().unwrap() else {
        panic!("缺少标签")
    };
    assert_eq!(bounds.x, luma::controls::CHECK_LABEL_OFFSET * 2.);
    assert_eq!(text, "启用脚本".as_bytes());
}

#[test]
fn slider_draw_and_drag_use_same_scaled_track_and_respect_steps() {
    let mut slider = Slider::new(0., 10., 5.);
    slider.set_layout(Layout::new(0., 0., 400., 56.));
    slider.set_content_scale(2.);
    slider.set_step(2.);
    let touch = |x| {
        Event::new(EventType::TouchBegin, 0).with_data(EventData::Touch(TouchData::new(x, 28., 0)))
    };
    slider.on_event(&touch(292.));
    assert_eq!(slider.get_value(), 8.);
    let draw = commands(&mut slider);
    let Some(DrawCommand::Rect { bounds, width, .. }) = draw.last() else {
        panic!("缺少滑块")
    };
    slider.on_event(&touch(bounds.x + width / 2.));
    assert_eq!(slider.get_value(), 8.);
    slider.set_range(3., 3.);
    slider.on_event(&touch(-5.));
    assert_eq!(slider.get_value(), 3.);
}

#[test]
fn input_field_draws_themed_frame_around_native_placeholder() {
    let mut input = InputField::new();
    input.set_placeholder("搜索命令");
    let draw = commands(&mut input);
    assert_eq!(
        fill(&draw[0]),
        theme::pack_rgba(theme::colors().input_border)
    );
    assert_eq!(fill(&draw[1]), theme::pack_rgba(theme::colors().input_bg));
    // 文字受输入框裁剪，结束后必须恢复父控件的裁剪区域。
    assert!(matches!(&draw[2..], [
        DrawCommand::ClipRect { .. },
        DrawCommand::Text { text, .. },
        DrawCommand::ClearClip,
    ] if text == "搜索命令".as_bytes()));
}

#[test]
fn grid_scroll_uses_the_drawn_row_and_preserves_custom_cell_size() {
    use hezhou_ui::{GridView, WheelData};
    let mut grid = GridView::new().with_cell_size(48.);
    grid.set_content_scale(2.);
    grid.set_layout(Layout::new(0., 0., 240., 128.));
    for i in 0..6 {
        grid.add_item(format!("item {i}"), i);
    }
    grid.on_event(
        &Event::new(EventType::MouseWheel, 0)
            .with_data(EventData::Wheel(WheelData::new(32., 32., 0., -2.8))),
    );
    let commands = commands(&mut grid);
    let visible: Vec<_> = commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { text, .. } => std::str::from_utf8(text).ok(),
            _ => None,
        })
        .collect();
    assert_eq!(visible, ["item 2", "item 3"]);
    for kind in [EventType::TouchBegin, EventType::TouchEnd] {
        grid.on_event(
            &Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(32., 32., 0))),
        );
    }
    assert_eq!(grid.selected_user_data(), Some(2));
}
