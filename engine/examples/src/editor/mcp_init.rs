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
