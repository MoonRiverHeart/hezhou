use hezhou_ui::widget::Widget;
use hezhou_ui::widgets::{Button, Panel};
use hezhou_ui::{Layout, Point, WidgetTree};

#[test]
fn hit_test_returns_child_button_and_none_outside() {
    let mut tree = WidgetTree::new();

    let mut root = Box::new(Panel::new());
    root.set_layout(Layout::new(0.0, 0.0, 800.0, 600.0));
    let root_id = root.id();
    tree.set_root(root);

    let mut button = Box::new(Button::new("Test"));
    let button_id = button.id();
    button.set_layout(Layout::new(20.0, 20.0, 120.0, 40.0));
    tree.add_widget(button, root_id);

    assert_eq!(
        tree.hit_test(Point::new(30.0, 30.0)).map(|id| id.id),
        Some(button_id.id)
    );
    assert_eq!(tree.hit_test(Point::new(5.0, 5.0)).map(|id| id.id), Some(root_id.id));
    assert_eq!(tree.hit_test(Point::new(900.0, 700.0)), None);
}

#[test]
fn only_the_top_visible_dialog_and_its_children_receive_pointer_input() {
    use hezhou_ui::{Dialog, RenderLayer};
    let mut tree = WidgetTree::new();
    let mut panel = Panel::new();
    panel.set_layout(Layout::new(10., 5., 800., 600.));
    let root = panel.id();
    tree.set_root(Box::new(panel));
    let mut behind = Button::new("Behind");
    let button = behind.id();
    behind.set_layout(Layout::new(0., 0., 70., 70.));
    tree.add_widget(Box::new(behind), root);
    let outside = Point::new(20., 20.);
    let mut dialogs = Vec::new();
    for _ in 0..2 {
        let mut dialog = Dialog::new();
        dialog.set_layout(Layout::new(100., 100., 300., 200.));
        dialog.show();
        let id = dialog.id();
        tree.add_widget(Box::new(dialog), root);
        tree.set_widget_layer(id, RenderLayer::Overlay);
        dialogs.push(id);
        assert_eq!(tree.hit_test(outside), Some(id));
        assert_eq!(tree.hit_test(Point::new(150., 150.)), Some(id));
    }
    let mut child = Button::new("Confirm");
    let confirm = child.id();
    child.set_layout(Layout::new(5., 5., 10., 10.));
    tree.add_widget(Box::new(child), dialogs[1]);
    assert_eq!(tree.hit_test(Point::new(118., 111.)), Some(confirm));
    tree.remove_widget(dialogs[1]);
    assert_eq!(tree.hit_test(outside), Some(dialogs[0]));
    tree.get_widget_mut(dialogs[0]).unwrap().as_any_mut()
        .downcast_mut::<Dialog>().unwrap().hide();
    assert_eq!(tree.hit_test(outside), Some(button));
}

#[test]
fn escape_only_dismisses_the_visible_modal_and_removal_releases_its_callback() {
    use hezhou_platform::{KeyAction, KeyCode, KeyEvent};
    use hezhou_ui::{thunk, Dialog, EventDispatcher, RenderLayer, UIInputHandler};
    use parking_lot::Mutex;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicI32, Ordering};

    static RESULT: AtomicI32 = AtomicI32::new(10);
    static SHORTCUTS: AtomicI32 = AtomicI32::new(0);
    extern "C" fn dismissed(_: u64, result: i32) {
        RESULT.store(result, Ordering::Relaxed);
    }
    extern "C" fn shortcut(_: u32, pressed: bool, _: u32) {
        if pressed { SHORTCUTS.fetch_add(1, Ordering::Relaxed); }
    }

    let mut tree = WidgetTree::new();
    let panel = Panel::new();
    let root = panel.id();
    tree.set_root(Box::new(panel));
    let mut dialog = Dialog::new();
    dialog.show();
    let id = dialog.id();
    tree.add_widget(Box::new(dialog), root);
    tree.set_widget_layer(id, RenderLayer::Overlay);
    thunk::ui_register_dialog_result_callback(id.id, dismissed);
    thunk::ui_register_key_callback(shortcut);

    let tree = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::default();
    dispatcher.set_widget_tree(tree.clone());
    let mut input = UIInputHandler::new(Arc::new(Mutex::new(dispatcher)));
    let mut press = |keycode| {
        input.on_key_event(&KeyEvent {
            action: KeyAction::Press,
            keycode,
            modifiers: Default::default(),
        }, 0);
        thunk::flush_pending_callbacks();
    };
    press(KeyCode::Delete);
    press(KeyCode::Escape);
    assert_eq!(SHORTCUTS.load(Ordering::Relaxed), 0);
    assert_eq!(RESULT.load(Ordering::Relaxed), -1);
    tree.lock().set_widget_layer(id, RenderLayer::Popup);
    press(KeyCode::Delete);
    assert_eq!(SHORTCUTS.load(Ordering::Relaxed), 1);
    tree.lock().remove_widget(id);
    assert!(!thunk::has_dialog_result_callback(id.id));
}
