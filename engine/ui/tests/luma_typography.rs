use hezhou_ui::{render_plan::UiRenderPlan, *};
use luma_ui::typography::{Align, LayoutOptions};

fn prepare(atlas: &mut FontAtlas, text: &str) {
    for c in text.chars().filter(|c| !c.is_control()) {
        atlas.rasterize_char_with_fallback(0, c, 16.);
    }
}

#[test]
fn gpu_geometry_and_editor_share_mixed_text_alignment_and_uvs() {
    let text = "A文\r\ng";
    let mut atlas = get_font_atlas().lock();
    prepare(&mut atlas, text);
    let mut plan = UiRenderPlan::default();
    let mut canvas = Canvas::with_font_atlas(&*atlas, 0);
    let bounds = Rect::new(3., 5., 91., 70.);
    for (horizontal, h) in [
        (HorizontalAlignment::Left, Align::Start),
        (HorizontalAlignment::Center, Align::Center),
        (HorizontalAlignment::Right, Align::End),
    ] {
        for (vertical, v) in [
            (VerticalAlignment::Top, Align::Start),
            (VerticalAlignment::Center, Align::Center),
            (VerticalAlignment::Bottom, Align::End),
        ] {
            let options = LayoutOptions {
                bounds: luma_ui::Rect::new(bounds.x, bounds.y, bounds.width, bounds.height),
                horizontal: h,
                vertical: v,
                ..Default::default()
            };
            let layout = atlas.layout_text(0, text, 16., options);
            assert_eq!(layout.lines.len(), 2);
            assert_eq!(layout.glyphs.len(), 3);
            assert_eq!(
                atlas.measure_text(0, text, 16.),
                (layout.width, layout.height)
            );
            let style = TextStyle::new()
                .with_size(16.)
                .with_alignment(TextAlignment {
                    horizontal,
                    vertical,
                });
            canvas.clear();
            canvas.draw_text(bounds, text, &style);
            let data = RenderData {
                draw_commands: canvas.get_commands().to_vec(),
                bounds,
                z_index: 0,
                layer: RenderLayer::Content,
                widget_id: 0,
            };
            plan.compile(&[data], &atlas, [100, 90]);
            assert_eq!(plan.vertices().len(), layout.glyphs.len() * 6);
            for (quad, glyph) in plan.vertices().chunks_exact(6).zip(&layout.glyphs) {
                assert_eq!(quad[0][..2], [glyph.x.round(), glyph.y.round()]);
                assert_eq!(quad[0][6..], [glyph.uv_x, glyph.uv_y]);
                assert!(quad[0][1] >= bounds.y && quad[4][1] <= bounds.y + bounds.height);
            }
        }
    }
}

#[test]
fn wrapping_scroll_and_hit_testing_use_one_grapheme_map() {
    let text = "e\u{301} 文\r\nA";
    let mut atlas = get_font_atlas().lock();
    prepare(&mut atlas, text);
    let canvas = Canvas::with_font_atlas(&*atlas, 0);
    let mut presenter = TextLayoutPresenter::new();
    presenter.set_text(text, 16.);
    presenter.update_layout(&atlas, 0, None);
    assert_eq!(presenter.get_model().get_lines().len(), 2);
    presenter.set_container(20., 10.);
    presenter.set_scroll_offset_x(7.);
    presenter.set_scroll_offset_y(5.);
    presenter.update_layout(&atlas, 0, Some(1.));
    let model = presenter.get_model();
    assert_eq!(model.get_lines().len(), 4);
    let graphemes = canvas.layout_text_for_cursor_with_wrap(text, 16., 20., 10., Some(1.));
    assert_eq!(graphemes.len(), 5);
    assert_eq!(graphemes[0].5, "e\u{301}".len());
    assert_eq!(graphemes[3].5 - graphemes[3].4, 2);
    for (x, baseline_y, _, index, _, _) in graphemes {
        assert_eq!(model.get_cursor_position(index), (x, baseline_y));
        let (cx, cy) = presenter.grapheme_to_pixel(index);
        assert_eq!((cx, cy), ((x - 7.).round(), (baseline_y - 5.).round()));
        assert_eq!(presenter.pixel_to_grapheme(cx, cy), index);
    }
    let first = model.get_glyphs()[0];
    presenter.set_clip_rect(Rect::new(first.x - 6., first.y - 5., 1., first.height));
    let visible = presenter.get_visible_glyphs();
    assert!(!visible.is_empty());
    assert_eq!((visible[0].x, visible[0].y), (first.x - 7., first.y - 5.));
}

#[test]
fn pointer_capture_mixed_selection_and_keyboard_focus_follow_the_painted_text() {
    use hezhou_platform::KeyCode;
    use parking_lot::Mutex;
    use std::sync::Arc;

    let mut atlas = get_font_atlas().lock();
    let input_text = "A👩‍💻文";
    let document = "A文\r\ne\u{301}B\n终";
    for size in [14., 16.] {
        for ch in format!("{input_text}{document}")
            .chars()
            .filter(|c| !c.is_control())
        {
            atlas.rasterize_char_with_fallback(0, ch, size);
        }
    }
    let input_line = atlas.layout_text(0, input_text, 14., Default::default());
    let doc = atlas.layout_text(0, document, 16., Default::default());
    let mut tree = WidgetTree::new();
    let mut panel = Panel::new();
    panel.set_layout(Layout::new(10., 5., 400., 320.));
    let root = panel.id();
    tree.set_root(Box::new(panel));
    let mut input = InputField::new();
    input.set_layout(Layout::new(30., 20., 200., 30.));
    input.set_text(input_text);
    let input_id = input.id();
    let mut editor = TextEdit::with_size(340., 200.);
    editor.set_layout(Layout::new(30., 90., 340., 200.));
    editor.set_font_size(16.);
    editor.set_text(document);
    editor.set_show_line_numbers(true);
    let editor_id = editor.id();
    let mut canvas = Canvas::with_font_atlas(&*atlas, 0);
    input.draw(&mut canvas);
    editor.draw(&mut canvas);
    tree.add_widget(Box::new(input), root);
    tree.add_widget(Box::new(editor), root);
    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(Arc::clone(&tree));
    let touch =
        |kind, x, y| Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, y, 1)));
    let key = |code: KeyCode, modifiers, c: char| {
        Event::new(EventType::KeyDown, 0).with_data(EventData::Key(
            KeyData::new(code as u32, modifiers).with_unicode(c as u32),
        ))
    };
    let selected = || {
        tree.lock()
            .get_widget(input_id)
            .unwrap()
            .as_any()
            .downcast_ref::<InputField>()
            .unwrap()
            .get_selected_text()
            .map(str::to_owned)
    };
    let document_text = || {
        tree.lock()
            .get_widget(editor_id)
            .unwrap()
            .as_any()
            .downcast_ref::<TextEdit>()
            .unwrap()
            .get_text()
            .to_owned()
    };
    let x = 10. + 30. + 8. + input_line.cursor(1).0;
    dispatcher.dispatch_event(&mut touch(EventType::TouchBegin, x, 40.));
    dispatcher.dispatch_event(&mut touch(EventType::TouchMove, 600., 40.));
    dispatcher.dispatch_event(&mut touch(EventType::TouchEnd, 600., 40.));
    assert_eq!(selected().as_deref(), Some("👩‍💻文"));
    dispatcher.dispatch_event(&mut key(KeyCode::Left, 1, '\0'));
    assert_eq!(selected().as_deref(), Some("👩‍💻"));
    dispatcher.dispatch_event(&mut key(KeyCode::Unknown, 0, '中'));
    assert_eq!(
        tree.lock()
            .get_widget(input_id)
            .unwrap()
            .as_any()
            .downcast_ref::<InputField>()
            .unwrap()
            .text(),
        "A中文"
    );

    let x = 10. + 30. + 60. + doc.cursor(4).0;
    let y = 5. + 90. + 10. + doc.cursor(4).1 - doc.ascent * 0.5;
    dispatcher.dispatch_event(&mut touch(EventType::TouchBegin, x, y));
    dispatcher.dispatch_event(&mut touch(EventType::TouchEnd, x, y));
    dispatcher.dispatch_event(&mut key(KeyCode::Backspace, 0, '\0'));
    assert_eq!(document_text(), "A文\r\nB\n终");

    dispatcher.dispatch_event(&mut touch(EventType::TouchBegin, 52., 40.));
    dispatcher.dispatch_event(&mut touch(EventType::TouchEnd, 52., 40.));
    dispatcher.dispatch_event(&mut key(KeyCode::Unknown, 0, 'X'));
    assert_eq!(document_text(), "A文\r\nB\n终");
    thunk::ui_clear_focused_input_field();
}

#[test]
fn large_document_sends_only_visible_lines_after_scrolling_to_the_end() {
    let mut atlas = get_font_atlas().lock();
    prepare(&mut atlas, "测试0123456789");
    let mut canvas = Canvas::with_font_atlas(&*atlas, 0);
    let mut editor = TextEdit::with_size(200., 92.);
    editor.set_font_size(16.);
    let content = (0..1000)
        .map(|n| format!("测试{n}"))
        .collect::<Vec<_>>()
        .join("\r\n");
    editor.set_text(&content);
    editor.draw(&mut canvas);
    let labels = |c: &Canvas| {
        c.get_commands()
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Text { text, .. } => String::from_utf8(text.clone()).ok(),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let first = labels(&canvas);
    assert!(first.len() < 10);
    assert_eq!(first.first().unwrap(), "测试0");
    canvas.clear();
    editor.on_event(
        &Event::new(EventType::MouseWheel, 0)
            .with_data(EventData::Wheel(WheelData::new(20., 20., 0., -2000.))),
    );
    editor.draw(&mut canvas);
    let last = labels(&canvas);
    assert!(last.len() < 10);
    assert_eq!(last.last().unwrap(), "测试999");
}

#[test]
fn stable_labels_reuse_layout_and_atlas_and_submit_one_batch() {
    let mut atlas = get_font_atlas().lock();
    let mut tree = WidgetTree::new();
    let mut panel = Panel::new();
    panel.set_layout(Layout::new(0., 0., 1280., 720.));
    let root = panel.id();
    tree.set_root(Box::new(panel));
    let mut plan = UiRenderPlan::default();
    plan.prepare(&mut tree, &mut atlas, [1280, 720]);
    let panel_vertices = plan.vertices().len();
    let text = "帧 A";
    for i in 0..100 {
        let mut label = Label::new(text);
        label.set_font_size(16.);
        label.set_layout(Layout::new(
            (i % 4) as f32 * 300.,
            (i / 4) as f32 * 28.,
            290.,
            26.,
        ));
        tree.add_widget(Box::new(label), root);
    }
    plan.prepare(&mut tree, &mut atlas, [1280, 720]);
    assert!(atlas.get_char_info(0, '帧', 16.).is_some());
    assert!(atlas.get_char_info(0, '帧', 48.).is_none());
    let rev = atlas.revision();
    let layout = atlas.layout_text(0, text, 16., Default::default());
    let first = plan.vertices().to_vec();
    assert_eq!(first.len() - panel_vertices, 2 * 6 * 100);
    plan.prepare(&mut tree, &mut atlas, [1280, 720]);
    let warm = atlas.layout_text(0, text, 16., Default::default());
    assert!(std::sync::Arc::ptr_eq(&layout, &warm));
    assert_eq!(atlas.revision(), rev);
    assert_eq!(atlas.changes_since(Some(rev)), None);
    assert_eq!(plan.vertices(), first);
    assert_eq!(plan.batches().len(), 1);
}
