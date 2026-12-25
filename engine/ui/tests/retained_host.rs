use hezhou_platform::KeyCode;
use hezhou_ui::{ffi::*, *};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn text_keys_retain_platform_identity() {
    macro_rules! compare {
        ($($key:ident),+) => {
            $(assert_eq!(EditKey::$key as u32, KeyCode::$key as u32);)+
        }
    }
    compare!(A, C, V, X, Enter, Backspace, Left, Right, Up, Down, Delete, Home, End);
}

#[test]
fn button_icon_is_part_of_the_hit_target_and_callback_runs_after_dispatch() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn clicked(_: u64) {
        CALLS.fetch_add(1, Ordering::SeqCst);
    }
    let mut ui = UISystem::new();
    let mut tree = ui.get_widget_tree();
    let mut root = Panel::new();
    root.set_layout(Layout::new(0., 0., 400., 200.));
    let parent = root.id();
    tree.lock().set_root(Box::new(root));
    let mut button = Button::new("打开");
    let id = button.id();
    button.set_layout(Layout::new(10., 10., 100., 30.));
    tree.lock().add_widget(Box::new(button), parent);
    let handle: WidgetTreeHandle = &raw mut tree;
    let folder = ICONS.iter().position(|icon| icon.name == "folder").unwrap();
    unsafe { ui_button_set_icon(handle.cast(), id.id, folder as u32) };
    ui_button_set_on_click(handle, id.id, clicked);
    let data = tree.lock().generate_render_data(&get_font_atlas().lock());
    let drawn = data.iter().find(|item| item.widget_id == id.id).unwrap();
    assert!(drawn
        .draw_commands
        .iter()
        .any(|cmd| matches!(cmd, DrawCommand::Line { .. })));
    for (ts, kind) in [(10, EventType::TouchBegin), (30, EventType::TouchEnd)] {
        ui.get_event_dispatcher().lock().dispatch_event(
            &mut Event::new(kind, ts).with_data(EventData::Touch(TouchData::new(40., 25., 1))),
        );
    }
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    ui.update(0.016);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    let input = ui_create_input_field(handle, parent.id, 200., 28.);
    unsafe { ui_input_field_focus(handle.cast(), input) };
    assert_eq!(ui_get_focused_input_field(), input);
    tree.lock().remove_widget(WidgetId::from_raw(input));
    assert_eq!(ui_get_focused_input_field(), 0);
}
