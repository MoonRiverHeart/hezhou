//! MCP server启动模块
//!
//! 检测HEZHOU_MCP环境变量，在编辑器主线程中创建bridge，
//! 在编辑器主线程轮询服务，避免后台线程持有已释放的场景。
//!
//! Transport模式由HEZHOU_MCP_TRANSPORT决定:
//!   "stdio" → stdio transport (独立进程模式)
//!   "http" → Streamable HTTP transport (编辑器内嵌模式，默认)
//!   HEZHOU_MCP_PORT → HTTP端口(默认3000)
//!
//! Bridge模式由HEZHOU_MCP_MODE决定:
//!   "rust" → RustBridge (纯Rust路径)
//!   "ffi" → FfiBridge (C# FFI路径，默认)

use std::ffi::c_void;
use std::sync::Arc;

/// A project switch may discard a script draft. Only ask Mono when a tool
/// actually requests a switch. A weak reference keeps the server from
/// extending the lifetime of the JIT, including across script reloads.
pub(super) fn watch_editor(executor: &std::rc::Rc<std::cell::RefCell<super::MonoUIExecutor>>) {
    thread_local! {
        static EDITOR: std::cell::RefCell<std::rc::Weak<std::cell::RefCell<super::MonoUIExecutor>>> =
            const { std::cell::RefCell::new(std::rc::Weak::new()) };
    }
    EDITOR.set(std::rc::Rc::downgrade(executor));
    fn managed_status(method: &str, flush: bool) -> bool {
        EDITOR.with_borrow(|weak| {
            weak.upgrade().is_some_and(|editor| {
                editor.try_borrow().is_ok_and(|executor| {
                    if flush {
                        // Finish earlier edits in this poll while their script
                        // instances are still alive, keeping Ctrl+Z in order.
                        refresh_and_commit(&executor);
                    }
                    executor
                        .call_static_status("Hezhou", "EditorScript", method)
                        .is_ok_and(|v| v == 1)
                })
            })
        })
    }
    hezhou_mcp::set_project_switch_guard(|| managed_status("CanAgentChangeProject", false));
    hezhou_mcp::ffi_bridge::set_delete_history_hook(|commit| {
        if commit {
            managed_status("CommitAgentDelete", false)
        } else {
            managed_status("PrepareAgentDelete", true)
        }
    });
}

/// 启动MCP server
///
/// 在编辑器主线程调用，创建bridge并spawn tokio线程运行MCP server。
pub(super) fn start_mcp_server(
    scene_raw: *mut hezhou_core::Scene,
    ffi_ctx_arc: Arc<hezhou_scripting::FfiContext>,
) -> Option<tokio::runtime::Runtime> {
    let mcp_enabled = std::env::var("HEZHOU_MCP").unwrap_or_default();
    if mcp_enabled != "1" {
        hezhou_dfx::dfx_info!("MCP", "HEZHOU_MCP not set, skipping MCP server");
        return None;
    }

    let mcp_mode = std::env::var("HEZHOU_MCP_MODE").unwrap_or_else(|_| "ffi".to_string());
    let transport = std::env::var("HEZHOU_MCP_TRANSPORT").unwrap_or_else(|_| "http".to_string());
    let port: u16 = std::env::var("HEZHOU_MCP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3000);

    hezhou_dfx::dfx_info!(
        "MCP",
        "Starting MCP server (mode={}, transport={}, port={})",
        mcp_mode,
        transport,
        port
    );

    hezhou_mcp::set_project_validator(|project| {
        if super::prefab_scene_player_ffi::documents::activate_document_slots(project) {
            Ok(())
        } else {
            Err("无法加载场景槽或资产索引，未切换工程".into())
        }
    });
    hezhou_mcp::set_template_factory(|id, name, path| {
        let dest = path.to_str().ok_or("模板目录不是 UTF-8 路径")?;
        super::project_templates::create_project_from_template(id, dest, name).map(|_| ())
    });

    // 创建EngineBridge
    let bridge: Arc<dyn hezhou_mcp::EngineBridge> = match mcp_mode.as_str() {
        "rust" => {
            hezhou_dfx::dfx_info!("MCP", "Using RustBridge");
            Arc::new(unsafe {
                hezhou_mcp::RustBridge::from_runtime(
                    scene_raw,
                    std::ptr::null_mut(), // AssetLibrary暂不可用
                    std::ptr::null_mut(), // Project暂不可用
                    true,                 // renderer_available (编辑器内嵌)
                )
            })
        }
        _ => {
            hezhou_dfx::dfx_info!("MCP", "Using FfiBridge");
            Arc::new(unsafe {
                hezhou_mcp::FfiBridge::from_ffi_context(ffi_ctx_arc, scene_raw as *mut c_void)
            })
        }
    };

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("MCP runtime");
    runtime.spawn(async move {
        let result = if transport == "http" {
            hezhou_mcp::run_http(bridge, port).await
        } else {
            hezhou_mcp::run_stdio(hezhou_mcp::HezhouMcpServer::new(bridge)).await
        };
        if let Err(error) = result {
            hezhou_dfx::dfx_error!("MCP", "{}", error);
        }
    });
    Some(runtime)
}

/// A tool request can outlive the editor selection. Re-check the project
/// here, on the main thread, before handing control back to managed code.
fn build(executor: &super::MonoUIExecutor) -> Result<String, String> {
    let root = hezhou_core::project::get_project()
        .lock()
        .map_err(|_| "工程锁不可用")?
        .get_path()
        .clone();
    if !hezhou_mcp::build_allowed(&root) {
        return Err("工程已切换，请重新读取状态再构建".into());
    }
    let settings = super::build_settings::load_or_default(&root);
    let product = settings.product_name.trim();
    if product.is_empty()
        || std::path::Path::new(product).file_name() != Some(product.as_ref())
        || product.contains(['/', '\\', ':'])
    {
        return Err("产品名不能用作导出目录".into());
    }
    let out = root.join("exports");
    for path in [out.clone(), out.join(product)] {
        if path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return Err("自动构建禁止输出到符号链接目录".into());
        }
    }
    super::prefab_scene_player_ffi::take_export_summary();
    let status = executor
        .call_static_status("Hezhou", "EditorScript", "BuildForAgent")
        .map_err(|error| format!("编辑器构建失败 {error:?}"))?;
    let summary = super::prefab_scene_player_ffi::latest_export_summary()
        .ok_or("编辑器无法保存工程，请先检查脚本、试玩状态与未保存的修改")?;
    if status == 0 {
        Ok(summary)
    } else {
        Err(summary)
    }
}

thread_local! {
    static CAMERA: std::cell::Cell<Option<[f32; 6]>> = const { std::cell::Cell::new(None) };
}

pub(super) fn take_camera() -> Option<[f32; 6]> {
    CAMERA.take()
}

fn refresh_and_commit(executor: &super::MonoUIExecutor) {
    let project_changed = hezhou_mcp::take_project_refresh();
    let full = hezhou_mcp::take_scene_refresh() || project_changed;
    let voxel = hezhou_mcp::take_voxel_refresh();
    if full || voxel {
        let method = if project_changed {
            "RefreshAfterAgentOpen"
        } else if full {
            "RefreshAfterAgentScene"
        } else {
            "RefreshAfterAgentEdit"
        };
        if let Err(error) =
            executor.call_static_void_namespace("Hezhou", "EditorScript", method, &[])
        {
            hezhou_dfx::dfx_error!("MCP", "刷新编辑器失败 {error:?}");
        }
    }
    while let Some(snapshot) = hezhou_mcp::ffi_bridge::take_editor_undo() {
        // UTF-16 is unambiguous for Mono on both Windows and Linux. The
        // backing storage lives through the synchronous call only.
        let text: Vec<u16> = snapshot.encode_utf16().chain([0]).collect();
        if let Err(error) = executor.call_static_with_ptr_namespace(
            "Hezhou", "EditorScript", "CommitAgentUndo", text.as_ptr() as usize,
        ) {
            hezhou_dfx::dfx_error!("MCP", "写入撤销历史失败 {error:?}");
        }
    }
}

/// Dispatch after the MCP runtime yields, without holding a scene reference,
/// project mutex or widget lock across a managed editor callback.
pub(super) fn dispatch(executor: &super::MonoUIExecutor) {
    refresh_and_commit(executor);
    if let Some(camera) = hezhou_mcp::take_camera() {
        CAMERA.set(Some(camera));
        if let Err(error) = executor.call_static_void_namespace(
            "Hezhou",
            "EditorScript",
            "RefreshAfterAgentCamera",
            &[],
        ) {
            hezhou_dfx::dfx_error!("MCP", "相机同步失败 {error:?}");
        }
        CAMERA.set(None);
    }
    if hezhou_mcp::take_build_request() {
        match build(executor) {
            Ok(summary) => hezhou_mcp::finish_build(true, summary),
            Err(reason) => hezhou_mcp::finish_build(false, reason),
        }
    }
}
