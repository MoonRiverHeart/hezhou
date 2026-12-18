use crate::event_types::*;
use hezhou_scripting::{CallbackDescriptor, CallbackRegistry, ScriptValue, SyncCallback};
use parking_lot::Mutex;
use std::sync::Arc;

pub struct EventBus {
    callbacks: Arc<Mutex<CallbackRegistry>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            callbacks: Arc::new(Mutex::new(CallbackRegistry::new())),
        }
    }

    pub fn register_event_handler(
        &self,
        event_type: &str,
        callback: SyncCallback,
        descriptor: CallbackDescriptor,
        context: usize,
    ) {
        self.callbacks
            .lock()
            .register_sync(event_type.to_string(), callback, descriptor, context);
    }

    fn dispatch(&self, name: &str, value: i32) {
        let handler = self.callbacks.lock().sync_callback(name);
        if let Some((callback, context)) = handler {
            callback(ScriptValue::from_int(value), context);
        }
    }

    pub fn dispatch_touch_event(&self, event: &TouchEvent) {
        self.dispatch("OnTouch", event.action as i32);
    }

    pub fn dispatch_key_event(&self, event: &KeyEvent) {
        self.dispatch("OnKey", event.keycode);
    }

    pub fn dispatch_size_event(&self, event: &SizeEvent) {
        self.dispatch("OnResize", event.width);
    }

    pub fn dispatch_lifecycle_event(&self, event: &LifecycleEvent) {
        self.dispatch("OnLifecycle", event.state as i32);
    }

    pub fn callbacks(&self) -> Arc<Mutex<CallbackRegistry>> {
        self.callbacks.clone()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

/// # Safety
/// 非空指针在调用期间须指向有效事件总线及对应类型的事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_touch_event(bus: *mut EventBus, event: *const TouchEvent) {
    if bus.is_null() || event.is_null() {
        return;
    }

    let event_bus = unsafe { &*bus };
    event_bus.dispatch_touch_event(unsafe { &*event });
}

/// # Safety
/// 非空指针在调用期间须指向有效事件总线及对应类型的事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_key_event(bus: *mut EventBus, event: *const KeyEvent) {
    if bus.is_null() || event.is_null() {
        return;
    }

    let event_bus = unsafe { &*bus };
    event_bus.dispatch_key_event(unsafe { &*event });
}

/// # Safety
/// 非空指针在调用期间须指向有效事件总线及对应类型的事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_size_event(bus: *mut EventBus, event: *const SizeEvent) {
    if bus.is_null() || event.is_null() {
        return;
    }

    let event_bus = unsafe { &*bus };
    event_bus.dispatch_size_event(unsafe { &*event });
}

/// # Safety
/// 非空指针在调用期间须指向有效事件总线及对应类型的事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_lifecycle_event(
    bus: *mut EventBus,
    event: *const LifecycleEvent,
) {
    if bus.is_null() || event.is_null() {
        return;
    }

    let event_bus = unsafe { &*bus };
    event_bus.dispatch_lifecycle_event(unsafe { &*event });
}
