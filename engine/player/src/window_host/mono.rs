//! Mono 脚本的生命周期限定在一次 Player 会话内。
use super::runtime::Runtime;
use crate::{
    csharp_context::PlayerCSharpContext,
    host::PlayerHostContext,
    logging::LogLevel,
    mono_host::{find_script_entry, PlayerGameScript},
};

pub(super) struct Scripts {
    // 先释放脚本，再释放 ABI 上下文。Box 保证 Initialize 收到的地址在移动 Scripts 后仍有效。
    game: Option<PlayerGameScript>,
    bridge: Box<PlayerCSharpContext>,
    previous_demo: Option<Option<std::ffi::OsString>>,
}

impl Scripts {
    pub(super) fn load(context: &mut PlayerHostContext<'_>, runtime: &mut Runtime) -> Self {
        let setup = crate::runtime_setup::setup_mono_runtime(context.root);
        context.log.host_log(LogLevel::Info, &setup.summary());
        let mut scripts = Self {
            game: None,
            bridge: Box::new(runtime.bridge(context.start_scene)),
            previous_demo: None,
        };
        if runtime.third_person {
            scripts.previous_demo = Some(std::env::var_os("HEZHOU_PLAYER_DEMO"));
            std::env::set_var("HEZHOU_PLAYER_DEMO", "third_person");
        }
        match initialize(context, &scripts.bridge) {
            Ok(game) => scripts.game = game,
            Err(error) => context.log.host_log(
                LogLevel::Warn,
                &format!("mono-host：{error}，继续纯 Rust 渲染"),
            ),
        }
        scripts
    }

    pub(super) fn update(&mut self, context: &mut PlayerHostContext<'_>, index: u64, dt: f32) {
        let Some(game) = &mut self.game else { return };
        if let Err(error) = game.update(dt) {
            game.record_error();
            context.log.host_log(
                LogLevel::Warn,
                &format!(
                    "第 {index} 帧 mono-host Update 失败：{error}，停止 C# 调用，继续纯 Rust 渲染"
                ),
            );
            self.shutdown(context);
        }
    }

    pub(super) fn shutdown(&mut self, context: &mut PlayerHostContext<'_>) {
        let Some(mut game) = self.game.take() else {
            return;
        };
        game.shutdown();
        let stats = game.stats();
        context.log.host_log(LogLevel::Info,&format!(
            "mono-host：Shutdown 完成（Initialize {} 次，Update {} 次，Shutdown {} 次，错误 {} 次，DLL {}）；C# Shutdown 后 Scene 实体 {}",
            stats.initialize_calls,stats.update_calls,stats.shutdown_calls,stats.errors,
            game.dll_path().display(),context.start_scene.get_all_entities().len()
        ));
    }
}

impl Drop for Scripts {
    fn drop(&mut self) {
        // 异常路径由 PlayerGameScript::drop 关闭 Mono。
        drop(self.game.take());
        match self.previous_demo.take() {
            Some(Some(value)) => std::env::set_var("HEZHOU_PLAYER_DEMO", value),
            Some(None) => std::env::remove_var("HEZHOU_PLAYER_DEMO"),
            None => {}
        }
    }
}

fn initialize(
    context: &mut PlayerHostContext<'_>,
    bridge: &PlayerCSharpContext,
) -> Result<Option<PlayerGameScript>, String> {
    // The built-in EditorScript demo creates test cubes and a controller.
    // Keep explicitly supplied game scripts active in sandbox packages.
    let native = context.start_scene.voxel().is_some() || context.start_scene.pixel.is_some();
    let Some((name, path)) = find_script_entry(context.manifest, context.root, native)
        .map_err(|error| format!("解析脚本路径失败：{error}"))?
    else {
        if native {
            context.log.host_log(LogLevel::Info, "场景使用原生角色，跳过内置脚本示例");
            return Ok(None);
        }
        return Err("manifest.scripts 没有 .dll，跳过 C# 入口".to_owned());
    };
    if !path.is_file() {
        return Err(format!("脚本 DLL 不存在 {}", path.display()));
    }
    context.log.host_log(
        LogLevel::Info,
        &format!("mono-host：加载 C# 入口 `{}`（{}）", name, path.display()),
    );
    context.log.host_log(
        LogLevel::Info,
        &format!(
            "mono-host：Scene context 已提供（初始 {} 实体，ABI v{}，scene={:?}）",
            context.start_scene.get_all_entities().len(),
            bridge.version,
            bridge.scene
        ),
    );
    let pointer = if bridge.is_supported() {
        bridge.as_ptr() as usize
    } else {
        0
    };
    let mut script =
        PlayerGameScript::load(&path).map_err(|error| format!("加载 C# DLL 失败：{error}"))?;
    if let Err(error) = script.initialize(pointer) {
        script.record_error();
        return Err(format!("Initialize 失败：{error}"));
    }
    context.log.host_log(LogLevel::Info,&format!(
        "mono-host：Hezhou.PlayerGame.Initialize(context={pointer:#x}) 成功（assembly {}）；C# Initialize 后 Scene 实体 {}",
        script.assembly(),context.start_scene.get_all_entities().len()
    ));
    Ok(Some(script))
}
