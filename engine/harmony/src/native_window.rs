use parking_lot::Mutex;

#[repr(C)]
pub struct OH_NativeWindow {
    _private: [u8; 0],
}

pub type SurfaceCallback = extern "C" fn(*mut OH_NativeWindow, i32, i32);

#[derive(Default)]
struct SurfaceState {
    // 原生窗口归 XComponent 所有，桥接层仅保存并传递句柄。
    window: usize,
    width: i32,
    height: i32,
    callbacks: Vec<SurfaceCallback>,
}

#[derive(Default)]
pub struct NativeWindowContext {
    state: Mutex<SurfaceState>,
}

impl NativeWindowContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_surface_callback(&self, callback: SurfaceCallback) {
        self.state.lock().callbacks.push(callback);
    }

    pub fn get_window(&self) -> *mut OH_NativeWindow {
        self.state.lock().window as *mut OH_NativeWindow
    }

    pub fn get_size(&self) -> (i32, i32) {
        let state = self.state.lock();
        (state.width, state.height)
    }

    fn update(&self, window: Option<*mut OH_NativeWindow>, width: i32, height: i32) {
        let (window, callbacks) = {
            let mut state = self.state.lock();
            if let Some(window) = window {
                state.window = window as usize;
            }
            if state.window == 0 {
                return;
            }
            state.width = width;
            state.height = height;
            (
                state.window as *mut OH_NativeWindow,
                state.callbacks.clone(),
            )
        };
        // 允许回调读取窗口尺寸或注册下一个回调。
        for callback in callbacks {
            callback(window, width, height);
        }
    }
}

/// # Safety
/// 非空 ctx 须为当前引擎借出的有效窗口上下文，window 由 XComponent 管理。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_surface_created(
    ctx: *mut NativeWindowContext,
    window: *mut OH_NativeWindow,
    width: i32,
    height: i32,
) {
    if let Some(context) = unsafe { ctx.as_ref() } {
        if !window.is_null() {
            context.update(Some(window), width, height);
        }
    }
}

/// # Safety
/// 非空 ctx 须在调用期间指向有效窗口上下文。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_surface_resize(
    ctx: *mut NativeWindowContext,
    width: i32,
    height: i32,
) {
    if let Some(context) = unsafe { ctx.as_ref() } {
        context.update(None, width, height);
    }
}

/// # Safety
/// 非空 ctx 须在调用期间指向有效窗口上下文。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn harmony_on_surface_destroyed(ctx: *mut NativeWindowContext) {
    if let Some(context) = unsafe { ctx.as_ref() } {
        let mut state = context.state.lock();
        state.window = 0;
        state.width = 0;
        state.height = 0;
    }
}
