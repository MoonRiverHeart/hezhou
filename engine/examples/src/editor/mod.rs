use hezhou_dfx::*;
use hezhou_rhi_vulkan::UIVulkanRenderer;
use hezhou_scripting::{
    ffi_context::{FfiContext, OnHotReloadCompleteFn, WidgetTreeHandle},
    MonoUIExecutor,
};
use hezhou_ui::ffi as ui_ffi;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub mod animation_ffi;
pub mod audio_asset_ffi;
mod automation;
mod bindings;
pub mod build_settings;
pub mod dfx_init;
pub mod ffi_impl;
pub mod hot_reload;
#[cfg(feature = "mcp")]
pub mod mcp_init;
pub mod package_ffi;
pub mod pbr_sync;
pub mod plugin_ffi;
pub mod prefab_scene_player_ffi;
pub mod profiler_ffi;
pub mod project_templates;
pub mod scene_ffi_impl;
mod session;
mod startup;

pub(crate) static HOT_RELOAD_REQUESTED: AtomicBool = AtomicBool::new(false);

// 窗口和托管委托只允许注册它们的线程访问。后台线程看到空槽，不能借用主线程资源。
thread_local! {
    static RENDERER: std::cell::Cell<Option<*mut UIVulkanRenderer>> = const { std::cell::Cell::new(None) };
    static HOT_RELOAD_COMPLETE_CALLBACK: std::cell::Cell<Option<OnHotReloadCompleteFn>> = const { std::cell::Cell::new(None) };
}

/// 资源先随会话退出，再将进程状态交给启动器。
pub fn run() {
    let start = Instant::now();
    if let Err(error) = startup::prepare_runtime_dir() {
        eprintln!("准备编辑器运行目录失败，未启动会话。{error}");
        std::process::exit(2);
    }
    startup::setup_bundled_runtime();
    let (dfx, log_path) = dfx_init::setup_dfx();
    let result = session::run(dfx.clone(), &log_path, start);
    dfx_init::save_trace(&dfx, false);
    if let Err(error) = result {
        dfx_error!("Editor", "{}", error);
        eprintln!("{error}");
        std::process::exit(2);
    }
}
