//! 单行标题的测量、绘制与命中均使用同一套物理像素尺寸。
use hezhou_ui::*;

struct Caption {
    rect: Rect,
    text: String,
    size: f32,
    alignment: TextAlignment,
}

fn captions(widget: &mut dyn Widget, atlas: &FontAtlas) -> Vec<Caption> {
    let mut canvas = Canvas::with_font_atlas(atlas, 0);
    widget.draw(&mut canvas);
    canvas
        .get_commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text {
                bounds,
                width,
                height,
                text,
                font_size,
                alignment,
                ..
            } => Some(Caption {
                rect: Rect::new(bounds.x, bounds.y, *width, *height),
                text: String::from_utf8(text.clone()).unwrap(),
                size: *font_size,
                alignment: *alignment,
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn compact_controls_measure_proportional_text_at_the_display_scale() {
    let atlas = get_font_atlas().lock();
    for s in [1., 1.5, 2.] {
        let mut tabs = TabWidget::new().with_layout(0., 0., 220. * s, 120. * s);
        tabs.set_content_scale(s);
        tabs.add_tab("iiiiiiii", WidgetId::new(), false);
        tabs.add_tab("WWWWWWWWWWWWWWWWWW", WidgetId::new(), false);
        let labels = captions(&mut tabs, &atlas);
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].size, 15. * s);
        assert_eq!(labels[0].text, "iiiiiiii");
        assert!(labels[1].text.ends_with("..."));

        let mut dropdown = Dropdown::new();
        dropdown.set_content_scale(s);
        dropdown.set_layout(Layout::new(0., 0., 100. * s, 30. * s));
        dropdown.set_options(vec![
            "长名称 ABCDEFGHIJKLMNOPQRSTUVWXYZ".into(),
            "短".into(),
        ]);
        dropdown.toggle();
        let options = captions(&mut dropdown, &atlas);
        assert_eq!(options.len(), 3);
        assert!(options[0].text.ends_with("..."));
        assert_eq!(options[0].rect.x, 8. * s);
        assert_eq!(options[0].rect.width, 70. * s);
        assert_eq!(options[1].rect.width, 84. * s);
        assert_eq!(options[2].text, "短");
        let mut button = Button::new("确定 WWWWWWWWWWWWWWWWWWWWW");
        button.set_layout(Layout::new(0., 0., 80. * s, 30. * s));
        button.set_font_size(16. * s);
        let mut checkbox = Checkbox::new("切换 WWWWWWWWWWWWWWWWWWWWW");
        checkbox.set_layout(Layout::new(0., 0., 100. * s, 30. * s));
        checkbox.set_content_scale(s);
        let button = captions(&mut button, &atlas);
        let checkbox = captions(&mut checkbox, &atlas);
        assert!(button[0].text.ends_with("..."));
        assert!(checkbox[0].text.ends_with("..."));
        for caption in labels
            .iter()
            .chain(&options)
            .chain(&button)
            .chain(&checkbox)
        {
            let measured = atlas.measure_text(0, &caption.text, caption.size).0;
            assert!(measured <= caption.rect.width + 0.01);
        }
    }
}

#[test]
fn wrapping_and_truncation_share_grapheme_boundaries_and_keep_alignment() {
    let atlas = get_font_atlas().lock();
    let text = "界e\u{301}e\u{301}e\u{301}界\r\nabc";
    let mut label = Label::new(text);
    label.set_text_style(
        TextStyle::new()
            .with_size(16.)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Center,
                vertical: VerticalAlignment::Center,
            }),
    );
    let width = atlas.measure_text(0, "界e\u{301}", 16.).0 + 0.25;
    label.set_layout(Layout::new(0., 0., width, 0.));
    label.set_wrap_mode(WrapMode::Wrap);
    let (w, h) = label.measure(&atlas);
    assert_eq!(w, width);
    label.set_layout(Layout::new(0., 0., w, h));
    let wrapped = captions(&mut label, &atlas);
    let result = &wrapped[0].text;
    assert!(result.starts_with("界e\u{301}\n"));
    assert!(!result.contains("\n\u{301}"));
    assert_eq!(result.replace('\n', ""), text.replace("\r\n", ""));
    assert_eq!(atlas.measure_text(0, result, 16.).1, h);
    assert_eq!(wrapped[0].alignment.horizontal, HorizontalAlignment::Center);
    label.set_wrap_mode(WrapMode::Truncate);
    let caption = captions(&mut label, &atlas);
    assert!(caption[0].text.ends_with("..."));
    assert_eq!(label.measure(&atlas).0, width);
}

#[test]
fn file_browser_keeps_unicode_path_tail_without_slicing_a_utf8_codepoint() {
    let mut browser = FileBrowser::new();
    browser.set_layout(Layout::new(0., 0., 180., 150.));
    browser.set_path(&format!("/{}{}/目录", "路径".repeat(22), "档案".repeat(4)));
    let atlas = get_font_atlas().lock();
    let labels = captions(&mut browser, &atlas);
    let path = labels.iter().find(|l| l.text.ends_with("/目录")).unwrap();
    assert!(path.text.starts_with("..."));
    assert!(atlas.measure_text(0, &path.text, path.size).0 <= path.rect.width);
}

#[test]
fn dialog_hits_the_same_scaled_and_constrained_buttons_that_it_draws() {
    let atlas = get_font_atlas().lock();
    let mut dialog = Dialog::new().with_title("操作");
    dialog.set_layout(Layout::new(0., 0., 365., 300.));
    dialog.set_content_scale(1.5);
    dialog.add_button("保存 WWWWWWWWWWWWWWWWWWWWWWWWWWWW", DialogAction::Yes);
    dialog.add_button("取消", DialogAction::Cancel);
    dialog.show();
    let labels = captions(&mut dialog, &atlas);
    assert_eq!(labels.len(), 3);
    assert!(labels[1].text.ends_with("..."));
    assert_eq!(labels[2].text, "取消");
    let cancel = labels[2].rect;
    assert!(labels[1].rect.x + labels[1].rect.width < cancel.x);
    assert!(cancel.x + cancel.width <= dialog.layout().width);
    for ty in [EventType::TouchBegin, EventType::TouchEnd] {
        dialog.on_event(
            &Event::new(ty, 0).with_data(EventData::Touch(TouchData::new(
                cancel.x + cancel.width / 2.,
                cancel.y + cancel.height / 2.,
                0,
            ))),
        );
    }
    assert_eq!(dialog.result(), Some(DialogAction::Cancel as i32));
}

#[test]
fn menu_has_separate_caption_and_shortcut_bounds() {
    let mut menu = PopupMenu::new();
    menu.set_content_scale(1.5);
    menu.add_item(
        "保存全部文档和导入的资源".to_owned(),
        Some("Ctrl+Shift+S".to_owned()),
        1,
    );
    let atlas = get_font_atlas().lock();
    // 弹出菜单时宿主已经持有图集，尺寸由本次布局传入的图集计算。
    menu.show(0., 0.);
    assert!(menu.measure(&atlas).0 >= 300.);
    let labels = captions(&mut menu, &atlas);
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].text, "保存全部文档和导入的资源");
    assert_eq!(labels[1].text, "Ctrl+Shift+S");
    assert!(labels[0].rect.x + labels[0].rect.width < labels[1].rect.x);
}

#[test]
fn high_dpi_asset_pages_keep_captions_readable_and_selectable() {
    let mut atlas = get_font_atlas().lock();
    let titles = [
        "模型", "材质", "纹理", "脚本", "场景", "工程", "性能", "构建", "动画", "包库", "插件",
    ];
    for scale in [1., 1.5, 2.] {
        for ch in titles.concat().chars() {
            atlas.rasterize_char_with_fallback(0, ch, 15. * scale);
        }
        let mut tabs = TabWidget::new().with_layout(0., 0., 496., 220.);
        tabs.set_content_scale(scale);
        for title in titles {
            tabs.add_tab(title, WidgetId::new(), false);
        }
        let labels = captions(&mut tabs, &atlas);
        assert!(!labels.is_empty());
        assert!(
            labels.iter().all(|c| titles.contains(&c.text.as_str())),
            "scale={scale} labels={:?}",
            labels
                .iter()
                .map(|c| (&c.text, c.rect.width, c.size))
                .collect::<Vec<_>>()
        );
        if scale == 2. {
            assert!(labels.len() < titles.len());
            for ty in [EventType::TouchBegin, EventType::TouchEnd] {
                tabs.on_event(
                    &Event::new(ty, 0).with_data(EventData::Touch(TouchData::new(480., 24., 0))),
                );
            }
            assert_eq!(tabs.active_index(), labels.len());
        }
        tabs.set_active(10);
        assert_eq!(captions(&mut tabs, &atlas).last().unwrap().text, "插件");
    }
}

#[test]
fn sole_text_editor_tracks_its_split_pane() {
    let mut tree = WidgetTree::new();
    let mut split = SplitView::new(1280., 600., SplitOrientation::Horizontal);
    split.set_split_ratio(0.5);
    let root = split.id();
    tree.set_root(Box::new(split));
    tree.add_widget(Box::new(Panel::new()), root);
    let panel = Panel::new();
    let pane = panel.id();
    tree.add_widget(Box::new(panel), root);
    let mut editor = TextEdit::with_size(1004., 550.);
    editor.set_layout(Layout::new(10., 10., 1004., 550.));
    let id = editor.id();
    tree.add_widget(Box::new(editor), pane);
    tree.perform_layout(&get_font_atlas().lock());
    let p = tree.get_absolute_layout(pane).unwrap();
    let e = tree.get_absolute_layout(id).unwrap();
    assert_eq!((e.width, e.height), (p.width - 20., p.height - 20.));
}
