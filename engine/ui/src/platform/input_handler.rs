use crate::event::{MouseButton, WheelData};
use crate::*;
use hezhou_dfx::*;
use hezhou_platform::*;
use parking_lot::Mutex;
use std::sync::Arc;
use hezhou_platform::KeyCode;

pub struct UIInputHandler {
    event_dispatcher: Arc<Mutex<EventDispatcher>>,
    preview_start: Option<Point>,
    preview_drag: bool,
    touch_active: bool,
    active_pointer_id: i32,
    screen_width: f32,
    screen_height: f32,
    shift_pressed: bool,
    ctrl_pressed: bool,
}

impl UIInputHandler {
    pub fn new(event_dispatcher: Arc<Mutex<EventDispatcher>>) -> Self {
        Self {
            event_dispatcher,
            preview_start: None,
            preview_drag: false,
            touch_active: false,
            active_pointer_id: 0,
            screen_width: 800.0,
            screen_height: 600.0,
            shift_pressed: false,
            ctrl_pressed: false,
        }
    }
    
    pub fn set_screen_size(&mut self, width: f32, height: f32) {
        self.screen_width = width;
        self.screen_height = height;
    }

    pub fn process_platform_events(&mut self, events: &[PlatformEvent]) {
        for event in events {
            self.process_event(event);
        }
    }

    fn process_event(&mut self, event: &PlatformEvent) {
        match event.kind {
            PlatformEventKind::Touch => {
            }
            PlatformEventKind::Key => {
                unsafe {
                    let key_event = event.data.key;
                    self.on_key_event(&key_event, event.timestamp);
                }
            }
            PlatformEventKind::Char => {
                unsafe {
                    let char_event = event.data.char_event;
                    self.on_char_event(&char_event, event.timestamp);
                }
            }
            PlatformEventKind::Mouse => {
            }
            PlatformEventKind::WindowResize => {
            }
            PlatformEventKind::WindowClose => {
            }
            PlatformEventKind::Lifecycle => {
            }
        }
    }

    pub fn on_touch_event(&mut self, touch: &TouchEvent, timestamp: u64) {
        // Touch coordinates from platform layer use logical pixels (same as extent).
        // Widget layouts also use extent-space coordinates. Do NOT scale by content_scale.
        let x = touch.x;
        let y = self.screen_height - touch.y;
        
        match touch.action {
            TouchAction::Begin => {
                self.touch_active = true;
                self.active_pointer_id = touch.pointer_id;

                let mut event = Event::new(EventType::TouchBegin, timestamp).with_data(
                    EventData::Touch(TouchData::new(x, y, touch.pointer_id as u32)),
                );

                self.event_dispatcher.lock().dispatch_event(&mut event);
            }
            TouchAction::Move => {
                if !self.touch_active || touch.pointer_id != self.active_pointer_id {
                    return;
                }

                let mut event = Event::new(EventType::TouchMove, timestamp).with_data(
                    EventData::Touch(TouchData::new(x, y, touch.pointer_id as u32)),
                );

                self.event_dispatcher.lock().dispatch_event(&mut event);
            }
            TouchAction::End => {
                self.touch_active = false;

                let mut event = Event::new(EventType::TouchEnd, timestamp).with_data(
                    EventData::Touch(TouchData::new(x, y, touch.pointer_id as u32)),
                );

                self.event_dispatcher.lock().dispatch_event(&mut event);
            }
            TouchAction::Cancel => {
                self.touch_active = false;

                let mut event = Event::new(EventType::TouchCancel, timestamp).with_data(
                    EventData::Touch(TouchData::new(x, y, touch.pointer_id as u32)),
                );

                self.event_dispatcher.lock().dispatch_event(&mut event);
            }
        }
    }

    pub fn on_mouse_event(&mut self, mouse: &MouseEvent, timestamp: u64) {
        let ui_button = convert_mouse_button(mouse.button);
        // GLFW on desktop reports cursor position in logical pixels (window coordinates).
        // Widget layouts use logical pixels (matching the swapchain extent on desktop).
        // Do NOT scale by content_scale — the coordinates are already in the correct space.
        // On high-DPI displays, GLFW's get_cursor_pos() returns logical coordinates,
        // and our widget tree root uses logical-pixel dimensions (1280x720 not 1920x1080).
        let x = mouse.x;
        let y = mouse.y;
        
        let modifiers = self.get_current_modifiers();

        match mouse.action {
            MouseAction::Press => {
                if ui_button == MouseButton::Right {
                    let mut event = Event::new(EventType::RightClick, timestamp)
                        .with_data(EventData::Mouse(MouseData::new(x, y, MouseButton::Right)));
                    self.event_dispatcher.lock().dispatch_event(&mut event);
                } else {
                    self.touch_active = true;
                    let mut event = Event::new(EventType::TouchBegin, timestamp)
                        .with_data(EventData::Touch(TouchData::new(x, y, 0).with_modifiers(modifiers)));
                    self.event_dispatcher.lock().dispatch_event(&mut event);
                    // 预览窗收到的首个移动可能已跨越多个图块，保留落笔点。
                    let point = Point::new(x, y);
                    self.preview_start = (ui_button == MouseButton::Left &&
                        self.event_dispatcher.lock().preview_at(event.target, point))
                        .then_some(point);
                    self.preview_drag = false;
                }
            }
            MouseAction::Release => {
                self.touch_active = false;
                let mut event = Event::new(EventType::TouchEnd, timestamp)
                    .with_data(EventData::Touch(TouchData::new(x, y, 0)));

                self.event_dispatcher.lock().dispatch_event(&mut event);
                self.preview_start = None;
                if self.preview_drag {
                    self.preview_drag = false;
                    crate::thunk::ui_trigger_mouse_move_event(x, y, false);
                }
            }
            MouseAction::Move => {
                if self.touch_active {
                    let mut event = Event::new(EventType::TouchMove, timestamp)
                        .with_data(EventData::Touch(TouchData::new(x, y, 0)));
                    self.event_dispatcher.lock().dispatch_event(&mut event);
                    if !event.stopped && !event.immediate_stopped {
                        if let Some(start) = self.preview_start.take() {
                            self.preview_drag = true;
                            crate::thunk::ui_trigger_mouse_move_event(start.x, start.y, true);
                        }
                        crate::thunk::ui_trigger_mouse_move_event(x, y, true);
                    }
                } else {
                    let mut event = Event::new(EventType::MouseMove, timestamp).with_data(
                        EventData::Mouse(MouseData::new(x, y, ui_button)),
                    );
                    self.event_dispatcher.lock().dispatch_event(&mut event);
                    if !event.stopped && !event.immediate_stopped {
                        crate::thunk::ui_trigger_mouse_move_event(x, y, false);
                    }
                }
            }
            MouseAction::Scroll => {
                let mut event = Event::new(EventType::MouseWheel, timestamp).with_data(
                    EventData::Wheel(WheelData::new(x, y, mouse.dx, mouse.dy)),
                );
                self.event_dispatcher.lock().dispatch_event(&mut event);
                // 滚动列表时不应同时缩放后方的场景。
                if !event.stopped && !event.immediate_stopped {
                    crate::thunk::trigger_mouse_wheel_callback(mouse.dx, mouse.dy);
                }
            }
        }
    }

    pub fn on_key_event(&mut self, key: &KeyEvent, timestamp: u64) {
        let pressed = matches!(key.action, KeyAction::Press | KeyAction::Repeat);
        dfx_debug!("InputHandler", "keycode={} action={}", key.keycode as u32, key.action as u32);
        match key.keycode {
            KeyCode::Shift => self.shift_pressed = pressed,
            KeyCode::Ctrl => self.ctrl_pressed = pressed,
            _ => {}
        }
        let modifiers = convert_key_modifiers(&key.modifiers);

        // 文本编辑期间，字符、删除和方向键只交给输入控件。始终转发释放，避免相机卡住。
        let local_key = matches!(key.keycode, KeyCode::F | KeyCode::G | KeyCode::Delete
            | KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down);
        let owned_by_input = pressed && local_key && crate::thunk::ui_get_focused_input_field() != 0;
        let repeat_toggle = key.action == KeyAction::Repeat && matches!(key.keycode, KeyCode::F | KeyCode::G);
        let modal = self.event_dispatcher.lock().modal_dialog();
        if let Some(dialog) = modal {
            if pressed && key.keycode == KeyCode::Escape {
                // 关闭请求使用独立于所有按钮编号的值，不能误触确认操作。
                if key.action == KeyAction::Press {
                    crate::thunk::queue_callback(crate::thunk::PendingCallback::DialogResult {
                        dialog_id: dialog.id,
                        result: -1,
                    });
                }
                return;
            }
        }
        if !owned_by_input && !repeat_toggle && !(pressed && modal.is_some()) {
            crate::thunk::ui_trigger_key_event(key.keycode as u32, pressed, modifiers);
        }

        let mut event = if pressed {
            Event::new(EventType::KeyDown, timestamp)
                .with_data(EventData::Key(KeyData::new(key.keycode as u32, modifiers)))
        } else {
            Event::new(EventType::KeyUp, timestamp)
                .with_data(EventData::Key(KeyData::new(key.keycode as u32, modifiers)))
        };

        self.event_dispatcher.lock().dispatch_event(&mut event);
    }
    
    fn get_current_modifiers(&self) -> u32 {
        let mut flags = 0u32;
        if self.shift_pressed { flags |= 1; }
        if self.ctrl_pressed { flags |= 2; }
        flags
    }

    pub fn on_char_event(&mut self, char_event: &CharEvent, timestamp: u64) {
        let mut event = Event::new(EventType::KeyDown, timestamp)
            .with_data(EventData::Key(KeyData::new(0, 0).with_unicode(char_event.codepoint)));

        self.event_dispatcher.lock().dispatch_event(&mut event);
    }

    pub fn on_resize(&mut self, width: i32, height: i32) {
        self.screen_width = width as f32;
        self.screen_height = height as f32;
    }
}

fn convert_mouse_button(platform_button: hezhou_platform::MouseButton) -> MouseButton {
    match platform_button {
        hezhou_platform::MouseButton::Left => MouseButton::Left,
        hezhou_platform::MouseButton::Right => MouseButton::Right,
        hezhou_platform::MouseButton::Middle => MouseButton::Middle,
        hezhou_platform::MouseButton::None => MouseButton::None,
    }
}

fn convert_key_modifiers(modifiers: &KeyModifiers) -> u32 {
    let mut flags = 0u32;
    if modifiers.shift {
        flags |= 1;
    }
    if modifiers.ctrl {
        flags |= 2;
    }
    if modifiers.alt {
        flags |= 4;
    }
    flags
}

impl Default for UIInputHandler {
    fn default() -> Self {
        Self::new(Arc::new(Mutex::new(EventDispatcher::default())))
    }
}