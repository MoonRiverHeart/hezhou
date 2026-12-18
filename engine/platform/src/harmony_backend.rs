use crate::event::*;
use crate::traits::*;
use crate::window::*;
use std::collections::VecDeque;
use std::time::Instant;

// 只使用回调的宿主可能从不轮询，限制待取事件占用的内存。
const MAX_PENDING_EVENTS: usize = 4096;

#[repr(C)]
pub struct OH_NativeWindow {
    _private: [u8; 0],
}

pub struct HarmonyPlatform {
    window_ctx: NativeWindowContext,
    event_bus: EventBus,
    started: Instant,
    pending_events: VecDeque<PlatformEvent>,
    running: bool,
    event_callbacks: Vec<EventCallback>,
}

pub struct NativeWindowContext {
    window: *mut OH_NativeWindow,
    width: i32,
    height: i32,
}

pub struct EventBus {
    handlers: Vec<(String, EventCallbackWithContext, usize)>,
}

pub type EventCallbackWithContext = extern "C" fn(PlatformEvent, usize);

impl NativeWindowContext {
    pub fn new() -> Self {
        Self {
            window: std::ptr::null_mut(),
            width: 0,
            height: 0,
        }
    }

    pub fn get_window(&self) -> *mut OH_NativeWindow {
        self.window
    }

    pub fn get_size(&self) -> (i32, i32) {
        (self.width, self.height)
    }
}

impl Default for NativeWindowContext {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            handlers: Vec::new(),
        }
    }

    pub fn register_event_handler(
        &mut self,
        name: &str,
        callback: EventCallbackWithContext,
        context: usize,
    ) {
        self.handlers.push((name.to_string(), callback, context));
    }

    pub fn dispatch(&self, event: PlatformEvent) {
        for (_, handler, context) in &self.handlers {
            handler(event, *context);
        }
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl HarmonyPlatform {
    pub fn new() -> Self {
        Self {
            window_ctx: NativeWindowContext::new(),
            event_bus: EventBus::new(),
            started: Instant::now(),
            pending_events: VecDeque::new(),
            running: false,
            event_callbacks: Vec::new(),
        }
    }

    // XComponent 在平台线程主动投递事件。回调即时触发，轮询只取走已投递的事件。
    fn emit(&mut self, event: PlatformEvent) {
        if self.pending_events.len() == MAX_PENDING_EVENTS {
            self.pending_events.pop_front();
        }
        self.pending_events.push_back(event);
        self.event_bus.dispatch(event);
        for callback in &self.event_callbacks {
            callback(&event);
        }
    }

    fn timestamp_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn on_surface_created(&mut self, window: *mut OH_NativeWindow, width: i32, height: i32) {
        if window.is_null() {
            return;
        }
        self.window_ctx.window = window;
        self.running = true;
        self.on_surface_resize(width, height);
    }

    pub fn on_surface_resize(&mut self, width: i32, height: i32) {
        if self.window_ctx.window.is_null() {
            return;
        }
        self.window_ctx.width = width;
        self.window_ctx.height = height;
        self.emit(PlatformEvent {
            kind: PlatformEventKind::WindowResize,
            timestamp: self.timestamp_ms(),
            data: PlatformEventData {
                window: WindowEvent { width, height },
            },
        });
    }

    pub fn on_surface_destroyed(&mut self) {
        self.running = false;
        if !self.window_ctx.window.is_null() {
            let (width, height) = self.window_ctx.get_size();
            self.window_ctx = NativeWindowContext::new();
            self.emit(PlatformEvent {
                kind: PlatformEventKind::WindowClose,
                timestamp: self.timestamp_ms(),
                data: PlatformEventData {
                    window: WindowEvent { width, height },
                },
            });
        }
    }

    pub fn on_touch_event(&mut self, touch: TouchEvent) {
        self.on_touch_event_at(touch, self.timestamp_ms());
    }

    fn on_touch_event_at(&mut self, touch: TouchEvent, timestamp: u64) {
        self.emit(PlatformEvent {
            kind: PlatformEventKind::Touch,
            timestamp,
            data: PlatformEventData { touch },
        });
    }

    pub fn on_key_event(&mut self, key: KeyEvent) {
        self.emit(PlatformEvent {
            kind: PlatformEventKind::Key,
            timestamp: self.timestamp_ms(),
            data: PlatformEventData { key },
        });
    }
}

impl Default for HarmonyPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for HarmonyPlatform {
    fn name(&self) -> &'static str {
        "HarmonyOS"
    }

    fn init(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn shutdown(&mut self) {
        self.running = false;
        self.window_ctx = NativeWindowContext::new();
        self.pending_events.clear();
    }

    fn create_window(
        &mut self,
        _title: &str,
        _width: i32,
        _height: i32,
    ) -> Result<WindowHandle, String> {
        self.get_window_handle()
            .ok_or_else(|| "HarmonyOS 窗口尚未就绪".into())
    }

    fn destroy_window(&mut self, _window: &WindowHandle) {
        self.on_surface_destroyed();
    }

    fn get_window_handle(&self) -> Option<WindowHandle> {
        let ctx = &self.window_ctx;
        if ctx.window.is_null() {
            None
        } else {
            Some(WindowHandle::new(
                NativeWindowType::HarmonyOHNativeWindow,
                ctx.window as usize,
                ctx.width,
                ctx.height,
            ))
        }
    }

    fn set_window_title(&mut self, _window: &WindowHandle, _title: &str) {}

    fn set_window_size(&mut self, _window: &WindowHandle, width: i32, height: i32) {
        self.on_surface_resize(width, height);
    }

    fn get_window_size(&self, _window: &WindowHandle) -> (i32, i32) {
        self.window_ctx.get_size()
    }

    fn poll_events(&mut self) -> Vec<PlatformEvent> {
        self.pending_events.drain(..).collect()
    }

    fn wait_events(&mut self) -> Vec<PlatformEvent> {
        // 阻塞会阻止同一线程的 XComponent 继续投递。
        self.poll_events()
    }

    fn register_event_callback(&mut self, callback: EventCallback) {
        self.event_callbacks.push(callback);
    }

    fn get_time(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn sleep(&self, seconds: f64) {
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    }

    fn is_running(&self) -> bool {
        self.running
    }

    fn request_quit(&mut self) {
        self.running = false;
    }

    fn get_native_display(&self) -> Option<usize> {
        None
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_init() -> *mut HarmonyPlatform {
    let platform = Box::new(HarmonyPlatform::new());
    Box::into_raw(platform)
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_shutdown(platform: *mut HarmonyPlatform) {
    if !platform.is_null() {
        unsafe {
            let _ = Box::from_raw(platform);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_on_surface_created(
    platform: *mut HarmonyPlatform,
    window: *mut OH_NativeWindow,
    width: i32,
    height: i32,
) {
    if !platform.is_null() {
        unsafe {
            (*platform).on_surface_created(window, width, height);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_on_surface_resize(
    platform: *mut HarmonyPlatform,
    width: i32,
    height: i32,
) {
    if !platform.is_null() {
        unsafe {
            (*platform).on_surface_resize(width, height);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_on_surface_destroyed(platform: *mut HarmonyPlatform) {
    if !platform.is_null() {
        unsafe {
            (*platform).on_surface_destroyed();
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_on_touch_event(
    platform: *mut HarmonyPlatform,
    action: i32,
    x: f32,
    y: f32,
    pointer_id: i32,
    timestamp: u64,
) {
    if !platform.is_null() {
        unsafe {
            let touch_action = match action {
                0 => TouchAction::Begin,
                1 => TouchAction::Move,
                2 => TouchAction::End,
                _ => TouchAction::Cancel,
            };

            let touch = TouchEvent {
                action: touch_action,
                x,
                y,
                pointer_id,
            };

            (*platform).on_touch_event_at(touch, timestamp);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_platform_get_window_handle(
    platform: *mut HarmonyPlatform,
) -> WindowHandle {
    if platform.is_null() {
        return WindowHandle::null();
    }

    unsafe {
        (*platform)
            .get_window_handle()
            .unwrap_or(WindowHandle::null())
    }
}

unsafe impl Send for OH_NativeWindow {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn unpolled_input_keeps_only_recent_events() {
        let mut platform = HarmonyPlatform::new();
        for timestamp in 0..=MAX_PENDING_EVENTS as u64 {
            harmony_platform_on_touch_event(&mut platform, 1, 0.0, 0.0, 0, timestamp);
        }
        let events = platform.poll_events();
        assert_eq!(events.len(), MAX_PENDING_EVENTS);
        assert_eq!(events[0].timestamp, 1);
        assert_eq!(events.last().unwrap().timestamp, MAX_PENDING_EVENTS as u64);
    }

    #[test]
    fn surface_events_carry_actual_dimensions_and_close_once() {
        let mut platform = HarmonyPlatform::new();
        assert!(platform.create_window("test", 1, 1).is_err());
        let window = std::ptr::dangling_mut::<OH_NativeWindow>();
        platform.on_surface_created(window, 800, 600);
        platform.on_surface_resize(1024, 768);
        assert!(platform.is_running());
        let handle = platform.create_window("test", 1, 1).unwrap();
        assert_eq!(handle.ptr, window as usize);
        assert_eq!(handle.get_size(), (1024, 768));
        platform.on_surface_destroyed();
        platform.on_surface_destroyed();
        assert!(!platform.is_running());
        assert!(platform.get_window_handle().is_none());
        let events = platform.poll_events();
        assert_eq!(events.len(), 3);
        for (event, (kind, expected)) in events.iter().zip([
            (PlatformEventKind::WindowResize, (800, 600)),
            (PlatformEventKind::WindowResize, (1024, 768)),
            (PlatformEventKind::WindowClose, (1024, 768)),
        ]) {
            assert_eq!(event.kind, kind);
            let size = unsafe { event.data.window };
            assert_eq!((size.width, size.height), expected);
        }
        assert!(platform.poll_events().is_empty());
    }

    #[test]
    fn ffi_touch_and_key_keep_payloads_and_callback_context() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn count(_: &PlatformEvent) {
            CALLS.fetch_add(1, Ordering::Relaxed);
        }
        extern "C" fn record(_: PlatformEvent, context: usize) {
            CALLS.fetch_add(context, Ordering::Relaxed);
        }
        let mut platform = HarmonyPlatform::new();
        platform.register_event_callback(count);
        platform
            .event_bus
            .register_event_handler("input", record, 3);
        let timestamp = u32::MAX as u64 + 42;
        harmony_platform_on_touch_event(&mut platform, 1, 12.5, 24.75, 7, timestamp);
        platform.on_key_event(KeyEvent {
            action: KeyAction::Press,
            keycode: KeyCode::Space,
            modifiers: KeyModifiers {
                ctrl: true,
                ..KeyModifiers::default()
            },
        });
        let events = platform.poll_events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, PlatformEventKind::Touch);
        assert_eq!(events[0].timestamp, timestamp);
        let touch = unsafe { events[0].data.touch };
        assert_eq!(touch.action, TouchAction::Move);
        assert_eq!((touch.x, touch.y, touch.pointer_id), (12.5, 24.75, 7));
        assert_eq!(events[1].kind, PlatformEventKind::Key);
        let key = unsafe { events[1].data.key };
        assert_eq!(key.keycode, KeyCode::Space);
        assert_eq!(key.action, KeyAction::Press);
        assert!(key.modifiers.ctrl);
        assert_eq!(CALLS.load(Ordering::Relaxed), 8);
        assert!(platform.wait_events().is_empty());
    }
}
