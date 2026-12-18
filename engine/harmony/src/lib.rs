mod event_bus;
mod event_types;
mod native_window;

pub use event_bus::EventBus;
pub use event_types::*;
pub use native_window::{NativeWindowContext, OH_NativeWindow};

// 引擎装箱后，两个字段的地址在引擎销毁前保持稳定。同步由字段内部负责。
#[derive(Default)]
pub struct HarmonyEngine {
    window_ctx: NativeWindowContext,
    event_bus: EventBus,
}

impl HarmonyEngine {
    pub fn new() -> Self {
        Self::default()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn harmony_engine_init() -> *mut HarmonyEngine {
    let engine = Box::new(HarmonyEngine::new());
    Box::into_raw(engine)
}

/// # Safety
/// 停止所有回调后，对初始化返回的非空引擎只允许释放一次。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_engine_shutdown(engine: *mut HarmonyEngine) {
    if !engine.is_null() {
        unsafe { drop(Box::from_raw(engine)) };
    }
}

/// # Safety
/// 非空 engine 必须有效。返回的借用句柄在引擎销毁后失效，不可单独释放。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_get_window_context(
    engine: *mut HarmonyEngine,
) -> *mut NativeWindowContext {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::addr_of_mut!((*engine).window_ctx) }
}

/// # Safety
/// 非空 engine 必须有效。返回的借用句柄在引擎销毁后失效，不可单独释放。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_get_event_bus(engine: *mut HarmonyEngine) -> *mut EventBus {
    if engine.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::addr_of_mut!((*engine).event_bus) }
}

/// # Safety
/// 非空指针必须指向有效引擎及以零结尾的字符串，回调和上下文需在调用期间有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_register_event_callback(
    engine: *mut HarmonyEngine,
    event_name: *const std::os::raw::c_char,
    callback: hezhou_scripting::SyncCallback,
    description: *const std::os::raw::c_char,
    context: usize,
) {
    if engine.is_null() || event_name.is_null() {
        return;
    }

    unsafe {
        let e = &*engine;
        let name = std::ffi::CStr::from_ptr(event_name).to_str().unwrap_or("");
        let desc = if description.is_null() {
            ""
        } else {
            std::ffi::CStr::from_ptr(description).to_str().unwrap_or("")
        };

        let descriptor = hezhou_scripting::CallbackDescriptor::new_sync(name, desc, "");
        e.event_bus
            .register_event_handler(name, callback, descriptor, context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_bus::*;
    use crate::native_window::*;
    use hezhou_scripting::ScriptValue;
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};

    #[test]
    fn surface_uses_the_engine_context_and_resets_on_destroy() {
        extern "C" fn record(window: *mut OH_NativeWindow, width: i32, height: i32) {
            // 用测试对象模拟系统句柄，回调中读取上下文，验证锁已释放。
            let probe = unsafe { &*window.cast::<Probe>() };
            let size = unsafe { &*probe.ctx }.get_size();
            probe.sizes.borrow_mut().push(((width, height), size));
        }
        #[derive(Default)]
        struct Probe {
            ctx: *mut NativeWindowContext,
            sizes: RefCell<Vec<((i32, i32), (i32, i32))>>,
        }

        unsafe {
            let engine = harmony_engine_init();
            let ctx = harmony_get_window_context(engine);
            assert_eq!(ctx.cast_const(), &raw const (*engine).window_ctx);
            let mut probe = Probe {
                ctx,
                ..Probe::default()
            };
            let window = (&raw mut probe).cast();
            (*ctx).register_surface_callback(record);
            harmony_on_surface_created(ctx, window, 800, 600);
            assert_eq!((*ctx).get_window(), window);
            harmony_on_surface_resize(ctx, 640, 480);
            harmony_on_surface_destroyed(ctx);
            harmony_on_surface_resize(ctx, 400, 300);
            assert!((*ctx).get_window().is_null());
            assert_eq!((*ctx).get_size(), (0, 0));
            assert_eq!(
                *probe.sizes.borrow(),
                [((800, 600), (800, 600)), ((640, 480), (640, 480))]
            );
            harmony_engine_shutdown(engine);
        }
    }

    #[test]
    fn borrowed_bus_dispatches_without_holding_the_registry_lock() {
        struct Probe {
            bus: *mut EventBus,
            values: RefCell<Vec<i32>>,
        }
        extern "C" fn record(value: ScriptValue, context: usize) -> ScriptValue {
            let probe = unsafe { &*(context as *const Probe) };
            let callbacks = unsafe { &*probe.bus }.callbacks();
            if callbacks.try_lock().is_some() {
                probe.values.borrow_mut().push(value.int_value);
            }
            ScriptValue::null()
        }
        unsafe {
            let engine = harmony_engine_init();
            let bus = harmony_get_event_bus(engine);
            assert_eq!(bus.cast_const(), &raw const (*engine).event_bus);
            let probe = Probe {
                bus,
                values: RefCell::default(),
            };
            for name in [c"OnTouch", c"OnKey", c"OnResize", c"OnLifecycle"] {
                harmony_register_event_callback(
                    engine,
                    name.as_ptr(),
                    record,
                    null(),
                    &raw const probe as usize,
                );
            }
            harmony_on_touch_event(
                bus,
                &TouchEvent {
                    action: TouchAction::Up,
                    x: 10.5,
                    y: 3.0,
                    timestamp: 27,
                    pointer_id: 1,
                },
            );
            harmony_on_key_event(
                bus,
                &KeyEvent {
                    action: KeyAction::Press,
                    keycode: 99,
                    modifiers: 0,
                    timestamp: 28,
                },
            );
            harmony_on_size_event(
                bus,
                &SizeEvent {
                    width: 640,
                    height: 400,
                },
            );
            harmony_on_lifecycle_event(
                bus,
                &LifecycleEvent {
                    state: LifecycleState::Resume,
                },
            );
            harmony_on_key_event(bus, null());
            assert_eq!(
                *probe.values.borrow(),
                [
                    TouchAction::Up as i32,
                    99,
                    640,
                    LifecycleState::Resume as i32
                ]
            );
            harmony_engine_shutdown(engine);
        }
    }

    #[test]
    fn null_handles_are_ignored() {
        unsafe {
            assert!(harmony_get_window_context(null_mut()).is_null());
            assert!(harmony_get_event_bus(null_mut()).is_null());
            harmony_on_surface_destroyed(null_mut());
            harmony_on_key_event(null_mut(), null());
            harmony_engine_shutdown(null_mut());
        }
    }
}
