use super::{FfiContext, MonoUIExecutor};
use hezhou_dfx::*;

/// 启动和热重载使用同一份源文件清单。未随包分发编译器时可直接加载预编译 DLL。
pub fn compile_editor_script() -> bool {
    use std::path::PathBuf;
    use std::process::Command;

    let compiler = if cfg!(windows) { "mcs.bat" } else { "mcs" };
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("runtime/mono/bin").join(compiler)));
    let sdk = PathBuf::from(r"C:\Program Files\Mono\bin\mcs.bat");
    let Some(mcs) = bundled
        .filter(|path| path.is_file())
        .or_else(|| sdk.is_file().then_some(sdk))
    else {
        dfx_info!(
            "HotReload",
            "未找到内置 Mono 编译器，使用预编译 EditorScript.dll"
        );
        return true;
    };

    let result = Command::new(mcs)
        .current_dir("scripts")
        .args([
            "-target:library",
            "-define:MONO",
            "-out:bin/Mono/EditorScript.dll",
            "@editor-sources.rsp",
        ])
        .output();

    match result {
        Ok(output) if output.status.success() => {
            dfx_info!("HotReload", "EditorScript.dll 编译成功");
            true
        }
        Ok(output) => {
            dfx_error!(
                "HotReload",
                "编译失败:\n{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            false
        }
        Err(error) => {
            dfx_error!("HotReload", "无法运行 mcs: {}", error);
            false
        }
    }
}

pub(super) fn reload(executor: &mut MonoUIExecutor, ffi: &FfiContext) -> Result<(), String> {
    // 先完成编译，失败时保留原程序集及其全部回调。
    dfx_info!("HotReload", "正在热更新脚本");
    if !compile_editor_script() {
        dfx_error!("HotReload", "热更新失败，已保留原脚本");
        return Ok(());
    }
    // 场景持有绑定，程序集只持有实例。卸载前撤下旧委托，禁止跨代调用。
    hezhou_ui::thunk::ui_clear_callbacks();
    super::HOT_RELOAD_COMPLETE_CALLBACK.set(None);
    if let Some(scene) = super::scene_ffi_impl::current() {
        unsafe {
            (*scene).reset_script_instance_ids();
        }
    }
    executor.unload_current();
    executor
        .reload()
        .map_err(|e| format!("重新加载脚本失败 {e:?}"))?;
    super::session::initialize(executor, ffi)?;
    if let Some(callback) = super::HOT_RELOAD_COMPLETE_CALLBACK.get() {
        callback();
    }
    dfx_info!("HotReload", "热更新完成");
    Ok(())
}
