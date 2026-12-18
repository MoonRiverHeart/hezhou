//! 在同一 Mono 域中重新加载两版脚本，校验同一输入下的实际运行结果。
use hezhou_scripting::MonoUIExecutor;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

fn compile(dir: &Path, version: &str, speed: u32) -> Result<PathBuf, String> {
    let source = format!(
        "public static class RotationController {{
            public static float UpdateRotation(float dt) {{ return dt * {speed}.0f; }}
        }}"
    );
    let cs = format!("{version}.cs");
    let dll = format!("{version}.dll");
    fs::write(dir.join(&cs), source).map_err(|e| format!("写入临时脚本失败 {e}"))?;

    let compiler = if cfg!(windows) { "mcs.bat" } else { "mcs" };
    let status = Command::new(compiler)
        .current_dir(dir)
        .args(["-target:library", &format!("-out:{dll}"), &cs])
        .status()
        .map_err(|e| format!("无法启动 {compiler}，请安装 Mono SDK 并检查 PATH。{e}"))?;
    let path = dir.join(dll);
    if !status.success() || !path.is_file() {
        return Err(format!("{version} 编译失败（{status}）"));
    }
    Ok(path)
}

fn verify(executor: &MonoUIExecutor, expected: f32) -> Result<(), String> {
    let actual = executor
        .call_static_with_args("RotationController", "UpdateRotation", &[], &[0.5])
        .map_err(|e| e.to_string())?
        .get_float()
        .ok_or("UpdateRotation 未返回浮点数")?;
    if actual != expected {
        return Err(format!("预期旋转 {expected}°，实际旋转 {actual}°"));
    }
    println!("UpdateRotation(0.5) = {actual}°");
    Ok(())
}

// 独立示例没有编辑器的启动器，Linux 上从 mcs 所在的 Mono SDK 找基础程序集。
#[cfg(target_os = "linux")]
fn setup_mono_path() {
    if env::var_os("MONO_PATH").is_some() {
        return;
    }
    let Some(path) = env::var_os("PATH") else {
        return;
    };
    for bin in env::split_paths(&path) {
        if !bin.join("mcs").is_file() {
            continue;
        }
        let assemblies = bin.join("../lib/mono/4.5");
        if assemblies.join("mscorlib.dll").is_file() {
            env::set_var("MONO_PATH", assemblies);
            return;
        }
    }
}

fn run() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    setup_mono_path();
    let temp = tempfile::tempdir().map_err(|e| format!("创建临时目录失败 {e}"))?;
    let root = temp.path();
    // ScriptManager 热重载时还会复制一份 DLL，令副本也随本次测试清理。
    env::set_var(if cfg!(windows) { "TMP" } else { "TMPDIR" }, root);
    let first = compile(root, "RotationV1", 90)?;
    let second = compile(root, "RotationV2", 180)?;
    let mut executor = MonoUIExecutor::new(first.to_str().ok_or("临时路径不是 UTF-8")?)
        .map_err(|e| format!("加载第一版失败 {e}"))?;
    verify(&executor, 45.0)?;
    executor.unload_current();
    executor
        .reload_from(second.to_str().ok_or("临时路径不是 UTF-8")?)
        .map_err(|e| format!("热重载第二版失败 {e}"))?;
    verify(&executor, 90.0)?;
    executor.shutdown();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => {
            println!("Mono 热重载测试通过");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Mono 热重载测试失败，{error}");
            ExitCode::FAILURE
        }
    }
}
