use super::{FfiContext, MonoUIExecutor};
use hezhou_dfx::*;

use std::path::{Path, PathBuf};
use std::process::Command;

fn bundled_compiler() -> Option<PathBuf> {
    let compiler = if cfg!(windows) { "mcs.bat" } else { "mcs" };
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("runtime/mono/bin").join(compiler)))
        .filter(|path| path.is_file())
        .or_else(|| {
            let sdk = PathBuf::from(r"C:\Program Files\Mono\bin\mcs.bat");
            sdk.is_file().then_some(sdk)
        })
}

pub fn compile_editor_script() -> bool {
    let host = Path::new("scripts");
    if bundled_compiler().is_none() && host.join("bin/Mono/EditorScript.dll").is_file() {
        return true;
    }
    match compile(host, host, false) {
        Ok(_) => true,
        Err(error) => {
            dfx_error!("HotReload", "启动编译失败 {}", error);
            false
        }
    }
}

// Only explicit reloads include game sources. Opening a project must not compile
// code from disk. Each project publishes its own DLL after mcs has succeeded.
fn compile(host: &Path, scripts: &Path, game: bool) -> Result<PathBuf, String> {
    let output = scripts.join("bin/Mono");
    std::fs::create_dir_all(&output).map_err(|e| e.to_string())?;
    let output = output.canonicalize().map_err(|e| e.to_string())?;
    let host = host.canonicalize().map_err(|e| e.to_string())?;
    let scripts = scripts.canonicalize().map_err(|e| e.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix("Hezhou_")
        .suffix(".dll")
        .tempfile_in(&output)
        .map_err(|e| e.to_string())?
        .into_temp_path();
    let compiler = bundled_compiler().unwrap_or_else(|| PathBuf::from("mcs"));
    let mut command = Command::new(compiler);
    command
        .current_dir(&host)
        .args(["-target:library", "-define:MONO"]);
    command.arg(format!("-out:{}", temp.display()));
    let manifest =
        std::fs::read_to_string(host.join("editor-sources.rsp")).map_err(|e| e.to_string())?;
    let sources: Vec<_> = manifest
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    for source in &sources {
        // A game can customize the supplied example behaviours.
        let local = scripts.join(source);
        if matches!(
            *source,
            "RotationScript.cs" | "RotatingEntity.cs" | "PlayerGame.cs"
        ) && local.is_file()
        {
            command.arg(local);
        } else {
            command.arg(host.join(source));
        }
    }
    if game {
        for entry in std::fs::read_dir(&scripts).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_file()
                && path.extension().is_some_and(|s| s == "cs")
                && !sources
                    .iter()
                    .any(|s| Some(std::ffi::OsStr::new(s)) == path.file_name())
            {
                command.arg(path);
            }
        }
    }
    let result = command.output().map_err(|e| format!("无法运行 mcs {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    let dll = output.join("EditorScript.dll");
    temp.persist(&dll).map_err(|e| e.to_string())?;
    Ok(dll)
}

pub(super) fn reload(executor: &mut MonoUIExecutor, ffi: &FfiContext) -> Result<(), String> {
    // 先完成编译，失败时保留原程序集及其全部回调。
    dfx_info!("HotReload", "正在热更新脚本");
    let host = std::env::var_os("HEZHOU_INSTALL_DIR")
        .map(PathBuf::from)
        .unwrap_or_default();
    let scripts = super::audio_asset_ffi::current_project_root().join("scripts");
    let game = hezhou_core::project::get_project()
        .lock()
        .unwrap()
        .is_loaded();
    let dll = match compile(&host.join("scripts"), &scripts, game) {
        Ok(dll) => dll,
        Err(error) => {
            dfx_error!("HotReload", "热更新失败，已保留原脚本 {}", error);
            let _ = executor.call_static_void_namespace(
                "Hezhou",
                "EditorScript",
                "HotReloadFailed",
                &[],
            );
            return Ok(());
        }
    };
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
        .reload_from(&dll.to_string_lossy())
        .map_err(|e| format!("重新加载脚本失败 {e:?}"))?;
    super::session::initialize(executor, ffi)?;
    if let Some(callback) = super::HOT_RELOAD_COMPLETE_CALLBACK.get() {
        callback();
    }
    dfx_info!("HotReload", "热更新完成");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn changing_a_project_script_is_isolated_and_bad_code_keeps_last_dll() {
        if bundled_compiler().is_none() && Command::new("mcs").arg("--version").output().is_err() {
            eprintln!("mcs unavailable");
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let host = root.path().join("host");
        let game = root.path().join("game scripts");
        fs::create_dir(&host).unwrap();
        fs::create_dir(&game).unwrap();
        fs::write(host.join("editor-sources.rsp"), "Editor.cs\n").unwrap();
        fs::write(host.join("Editor.cs"), "public class Editor {}").unwrap();
        fs::write(host.join("Unrelated.cs"), "bad example").unwrap();
        let host_output = compile(&host, &host, false).unwrap();
        let original = fs::read(&host_output).unwrap();
        let source = game.join("Hero.cs");
        fs::write(&source, "public class Hero : Editor { public int Speed; }").unwrap();
        let output = compile(&host, &game, true).unwrap();
        assert_ne!(output, host_output);
        let good = fs::read(&output).unwrap();
        assert!(good.windows(4).any(|bytes| bytes == b"Hero"));
        fs::write(source, "broken C#").unwrap();
        assert!(compile(&host, &game, true).is_err());
        assert_eq!(fs::read(output).unwrap(), good);
        assert_eq!(fs::read(host_output).unwrap(), original);
    }
}
