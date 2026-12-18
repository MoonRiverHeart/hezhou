//! 0.2 Prefab / SceneManager / Player 导出 dry-run 编辑器 FFI（task-21）。
//!
//! 设计要点：
//! - **场景槽**：`SceneManager` 保存命名场景快照（Scene 值）；编辑器始终编辑同一个
//!   `Scene` 对象（`SCENE` 指针稳定），切换时把目标槽快照 `Project::restore_from_json`
//!   恢复到该对象，因此渲染器/C# 侧指针不需要更新；
//! - 切走前先把当前编辑状态写回当前场景槽（`Project::snapshot_to_json` + 重新注册）；
//! - Prefab 直接使用 `core::Prefab::{capture_from_scene, save_file, load_file}` 与
//!   `Scene::instantiate_prefab_with`；
//! - Player 导出在工程根校验启动场景，实际构建在独立暂存区完成验证后才替换旧包。
//! 所有失败只写日志并返回错误码，不 panic。

pub(super) mod documents;
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};

use hezhou_asset::cook::{COOK_MANIFEST_FILE, Cooker};
use hezhou_asset::{AssetDatabase, AssetKind, LogicalPath};
use hezhou_core::{
    Entity, Prefab, PrefabInstantiateOptions, PrefabOverrides, Scene, SceneManager, Vec3,
};
use hezhou_dfx::*;
use hezhou_player::{
    BuildSources, CookManifest as PlayerCookManifest, CookedAssets, ManifestAsset,
    PlayerBuildConfig, PlayerBuildInput, PlayerBuilder, QualityTier, RuntimePayload,
    ScriptAssembly, TargetPlatform, WindowConfig, WindowMode,
};
use serde::Deserialize;

use super::build_settings::{self, BuildSettings};

#[cfg(feature = "mcp")]
pub(super) fn take_export_summary() {
    LAST_EXPORT_SUMMARY.lock().unwrap_or_else(|e| e.into_inner()).take();
}

#[cfg(feature = "mcp")]
pub(super) fn latest_export_summary() -> Option<String> {
    LAST_EXPORT_SUMMARY.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

static LAST_EXPORT_SUMMARY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub(crate) fn startup_init() {
    documents::reset();
}

fn editor_scene_mut() -> Option<&'static mut Scene> {
    unsafe { super::scene_ffi_impl::current().map(|ptr| &mut *ptr) }
}

fn read_c_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr).to_str().ok().map(str::to_string) }
}

fn write_c_string(buffer: *mut c_char, buffer_size: usize, text: &str) -> usize {
    if buffer.is_null() || buffer_size == 0 {
        return 0;
    }
    let bytes = text.as_bytes();
    let copy_len = std::cmp::min(bytes.len(), buffer_size - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr() as *const c_char, buffer, copy_len);
        *buffer.add(copy_len) = 0;
    }
    copy_len
}

// === Prefab ===

fn prefab_capture_impl(scene_ptr: *mut c_void, entity_id: u64, name: &str, path: &str) -> i32 {
    let scene: &mut Scene = if scene_ptr.is_null() {
        match editor_scene_mut() {
            Some(scene) => scene,
            None => {
                dfx_error!("Prefab", "捕获失败: 场景未初始化");
                return -1;
            }
        }
    } else {
        unsafe { &mut *(scene_ptr as *mut Scene) }
    };

    let prefab = match Prefab::capture_from_scene(scene, Entity::new(entity_id), name) {
        Ok(prefab) => prefab,
        Err(error) => {
            dfx_error!("Prefab", "捕获失败: entity={} name={}: {}", entity_id, name, error);
            return -1;
        }
    };
    if let Err(error) = prefab.save_file(path) {
        dfx_error!("Prefab", "保存失败（{}）: {}", path, error);
        return -2;
    }
    dfx_info!(
        "Prefab",
        "捕获 Prefab 成功: {}（entity={}）-> {}",
        name,
        entity_id,
        path
    );
    0
}

fn prefab_instantiate_impl(
    scene_ptr: *mut c_void,
    path: &str,
    parent_id: u64,
    x: f32,
    y: f32,
    z: f32,
) -> u64 {
    let scene: &mut Scene = if scene_ptr.is_null() {
        match editor_scene_mut() {
            Some(scene) => scene,
            None => {
                dfx_error!("Prefab", "实例化失败: 场景未初始化");
                return 0;
            }
        }
    } else {
        unsafe { &mut *(scene_ptr as *mut Scene) }
    };

    let prefab = match Prefab::load_file(path) {
        Ok(prefab) => prefab,
        Err(error) => {
            dfx_error!("Prefab", "实例化失败，读取 Prefab 失败（{}）: {}", path, error);
            return 0;
        }
    };

    let overrides = PrefabOverrides::default().with_position(Vec3::new(x, y, z));
    let mut options = PrefabInstantiateOptions::new().with_overrides(&overrides);
    if parent_id != 0 {
        options = options.with_parent(Entity::new(parent_id));
    }

    match scene.instantiate_prefab_with(&prefab, &options) {
        Ok(instance) => {
            dfx_info!(
                "Prefab",
                "实例化 Prefab 成功: {}（root={}, entities={}, parent={}）",
                path,
                instance.root.id,
                instance.len(),
                parent_id
            );
            instance.root.id
        }
        Err(error) => {
            dfx_error!("Prefab", "实例化失败（{}）: {}", path, error);
            0
        }
    }
}

// === Player 导出 dry-run ===

use hezhou_player::{builder::StagedBuild, PlayerBuildPlan};

#[derive(Debug, Deserialize)]
struct PlayerExportRequest {
    #[serde(default)]
    project_root: String,
    #[serde(default)]
    output_dir: String,
    #[serde(default)]
    product_name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    start_scene: String,
    #[serde(default)]
    scripts_dir: String,
    #[serde(default)]
    runtime_dir: String,
    #[serde(default)]
    required_font: Option<String>,
    /// 真实构建：Player 可执行文件路径（空=自动查找编辑器同目录的 hezhou-player）。
    #[serde(default)]
    executable_path: String,
}

/// 请求中的路径默认值解析（dry-run 与真实构建共用；Build Settings 优先）。
struct ResolvedExportPaths {
    project_root: PathBuf,
    output_dir: PathBuf,
    product_name: String,
    version: String,
    start_scene: String,
    scripts_dir: PathBuf,
    runtime_dir: PathBuf,
    /// 最终必检字体（请求显式值优先，否则 Build Settings）。
    required_font: Option<String>,
    /// 已加载的 Build Settings（quality/window/targets/log_dir 映射用）。
    settings: BuildSettings,
}

fn quality_tier(quality: &str) -> QualityTier {
    match quality.trim().to_ascii_lowercase().as_str() {
        "low" => QualityTier::Low,
        "medium" => QualityTier::Medium,
        "ultra" => QualityTier::Ultra,
        _ => QualityTier::High,
    }
}

fn window_mode(mode: &str) -> WindowMode {
    match mode.trim().to_ascii_lowercase().as_str() {
        "borderless_fullscreen" => WindowMode::BorderlessFullscreen,
        "fullscreen" => WindowMode::Fullscreen,
        _ => WindowMode::Windowed,
    }
}

fn window_config(settings: &BuildSettings, title: &str) -> WindowConfig {
    WindowConfig::new(title)
        .with_size(settings.window.width.max(1), settings.window.height.max(1))
        .with_mode(window_mode(&settings.window.mode))
}

/// 把 Build Settings 映射到 PlayerBuildConfig（quality/window/executable/log_dir）。
fn apply_build_settings(
    config: PlayerBuildConfig,
    settings: &BuildSettings,
    product_name: &str,
) -> PlayerBuildConfig {
    let mut config = config
        .with_executable_name(settings.sanitized_executable_name())
        .with_quality(quality_tier(&settings.quality))
        .with_window(window_config(settings, product_name));
    config.log_dir = settings.log_dir.clone();
    config.third_person_demo = settings.third_person_demo;
    config
}

/// Build Settings 的 targets 是否包含当前平台。
fn target_allowed(settings: &BuildSettings, target: TargetPlatform) -> bool {
    settings
        .targets
        .iter()
        .any(|candidate| candidate.trim().eq_ignore_ascii_case(target.as_str()))
}

/// 安装版在用户目录工作。Player 和捆绑运行时只从编辑器所在目录解析。
fn editor_directory() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|error| format!("获取编辑器路径失败：{error}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "无法确定编辑器安装目录".to_string())
}

/// 工程可提供自己的运行时和程序集。兼容直接放在 scripts 下的旧版 DLL。
fn default_payload_paths(project: &Path, install: &Path) -> (PathBuf, PathBuf) {
    let scripts = project.join("scripts");
    let compiled = scripts.join("bin/Mono");
    let bundled = install.join("scripts/bin/Mono");
    let scripts = if compiled.is_dir() {
        compiled
    } else if !bundled.is_dir() || std::fs::read_dir(&scripts).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
        })
    }) {
        scripts
    } else {
        bundled
    };
    let runtime = project.join("runtime");
    let runtime = if runtime.is_dir() { runtime } else { install.join("runtime") };
    (scripts, runtime)
}

fn resolve_export_paths(request: &PlayerExportRequest) -> Result<ResolvedExportPaths, String> {
    let project_root = if request.project_root.trim().is_empty() {
        super::audio_asset_ffi::current_project_root()
    } else {
        PathBuf::from(&request.project_root)
    };
    // Build Settings 优先：缺失字段从设置取；无文件时从工程推断默认值。
    let settings = build_settings::load_or_default(&project_root);

    let product_name = if request.product_name.trim().is_empty() {
        if settings.product_name.trim().is_empty() {
            "HezhouGame".to_string()
        } else {
            settings.product_name.trim().to_string()
        }
    } else {
        request.product_name.clone()
    };
    // 默认输出到 <project>/exports/<product>/<platform>。
    let output_dir = if request.output_dir.trim().is_empty() {
        if Path::new(&product_name).file_name() != Some(product_name.as_ref())
            || product_name.contains(['\\', ':'])
        {
            return Err("产品名不能用作导出目录".to_string());
        }
        project_root.join("exports").join(&product_name)
    } else {
        PathBuf::from(&request.output_dir)
    };
    let version = if request.version.trim().is_empty() {
        if settings.version.trim().is_empty() {
            env!("CARGO_PKG_VERSION").to_string()
        } else {
            settings.version.trim().to_string()
        }
    } else {
        request.version.clone()
    };
    let start_scene = if request.start_scene.trim().is_empty() {
        settings.start_scene.trim()
    } else {
        request.start_scene.trim()
    };
    let start_scene = hezhou_player::normalize_asset_relative(start_scene)
        .map_err(|error| format!("请选择有效的启动场景：{error}"))?;
    let (mut scripts_dir, mut runtime_dir) = default_payload_paths(&project_root, &editor_directory()?);
    if !request.scripts_dir.trim().is_empty() {
        scripts_dir = PathBuf::from(&request.scripts_dir);
    }
    if !request.runtime_dir.trim().is_empty() {
        runtime_dir = PathBuf::from(&request.runtime_dir);
    }
    let required_font = request
        .required_font
        .clone()
        .filter(|font| !font.trim().is_empty())
        .or_else(|| {
            settings
                .required_font
                .clone()
                .filter(|font| !font.trim().is_empty())
        });
    Ok(ResolvedExportPaths {
        project_root,
        output_dir,
        product_name,
        version,
        start_scene,
        scripts_dir,
        runtime_dir,
        required_font,
        settings,
    })
}

/// 预演与实际构建均以请求的工程为准，不从另一个工程的全局数据库合成启动场景。
fn export_database(paths: &ResolvedExportPaths) -> Result<AssetDatabase, String> {
    let locator = LogicalPath::new(format!("assets/{}", paths.start_scene))
        .map_err(|error| format!("启动场景路径非法：{error}"))?;
    let scene_file = locator.to_fs_path(&paths.project_root);
    if !scene_file.is_file() {
        return Err(format!("启动场景不存在：{}", scene_file.display()));
    }
    let db = AssetDatabase::open(&paths.project_root)
        .map_err(|error| format!("打开资产数据库失败（{}）：{error}", paths.project_root.display()))?;
    if !matches!(db.entry_by_path(&locator), Some(entry) if entry.kind == AssetKind::Scene) {
        return Err(format!("请选择工程中的场景资产：{}", locator.as_str()));
    }
    hezhou_player::scene_loader::load_project_scene(&scene_file)?;
    Ok(db)
}

fn export_font(paths: &ResolvedExportPaths, db: &AssetDatabase) -> Result<Option<String>, String> {
    let Some(font) = paths.required_font.as_deref() else { return Ok(None) };
    let font = hezhou_player::normalize_asset_relative(font)
        .map_err(|error| format!("字体路径非法：{error}"))?;
    let locator = LogicalPath::new(format!("assets/{font}"))
        .map_err(|error| format!("字体路径非法：{error}"))?;
    if db.id_of(&locator).is_some() {
        return Ok(Some(font));
    }
    dfx_warn!("Player", "字体资产不存在，关闭字体必检：{}", locator.as_str());
    Ok(None)
}

fn plans_directory(dir: &Path) -> bool {
    dir.join("export_summary.txt").symlink_metadata().is_ok_and(|meta| meta.is_file())
        && std::fs::read_dir(dir).is_ok_and(|entries| entries.count() == 3)
        && PlayerBuildPlan::is_plan_directory(&dir.join("windows"))
        && PlayerBuildPlan::is_plan_directory(&dir.join("linux"))
}

/// 预演与真实打包使用完全相同的配置、脚本和运行时目录。
fn prepare_build_input(
    paths: &ResolvedExportPaths,
    db: &AssetDatabase,
    target: TargetPlatform,
    assets: PlayerCookManifest,
) -> Result<PlayerBuildInput, String> {
    let config = PlayerBuildConfig::new(
        paths.product_name.clone(),
        paths.version.clone(),
        paths.start_scene.clone(),
        target,
    )
    .with_required_font(export_font(paths, db)?);
    let config = apply_build_settings(config, &paths.settings, &paths.product_name);
    config.validate().map_err(|errors| format!("Player 构建配置校验失败：{}", errors.summary()))?;
    let mut input = PlayerBuildInput::new(config, assets);
    if paths.scripts_dir.is_dir() {
        input.scripts = ScriptAssembly::from_dir(&paths.scripts_dir)
            .map_err(|error| format!("读取脚本目录 {} 失败：{error}", paths.scripts_dir.display()))?;
    }
    if paths.runtime_dir.is_dir() {
        input.runtime = RuntimePayload::from_dir(&paths.runtime_dir)
            .map_err(|error| format!("读取运行时目录 {} 失败：{error}", paths.runtime_dir.display()))?;
    }
    // A voxel HUD needs the same Luma font when the Player is moved away
    // from the editor. Do not duplicate it for headless/ordinary projects.
    let scene = paths.project_root.join("assets").join(&paths.start_scene);
    let needs_font = std::fs::read(scene).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|doc| doc["voxel"].is_object());
    let key = "fonts/HarmonyOS_Sans_SC.ttf";
    if needs_font && !input.runtime.files.iter().any(|file| file.relative_path == key) {
        let installed = editor_directory()?.join(key);
        let font = if installed.is_file() { installed } else { PathBuf::from(key) };
        let size_bytes = font.metadata().map_err(|error| format!("缺少体素界面字体 {key} {error}"))?.len();
        input.runtime.files.push(hezhou_player::RuntimeFileSource {
            relative_path: key.into(),
            source: font,
            size_bytes,
        });
        input.runtime.files.sort_by(|a,b| a.relative_path.cmp(&b.relative_path));
    }
    Ok(input)
}

fn player_export_impl(request_json: &str) -> Result<String, String> {
    let request: PlayerExportRequest =
        serde_json::from_str(request_json).map_err(|error| format!("请求 JSON 解析失败: {error}"))?;

    let resolved = resolve_export_paths(&request)?;
    let db = export_database(&resolved)?;
    // 仅包含工程中实际存在的资产。
    let rows = super::audio_asset_ffi::export_asset_rows(&db);
    let assets: Vec<ManifestAsset> = rows
        .iter()
        .map(|row| {
            let mut asset = ManifestAsset::new(&row.path, &row.kind);
            asset.size_bytes = row.size_bytes;
            asset.checksum = row.checksum.clone();
            asset.asset_id = Some(row.asset_id.clone());
            asset
        })
        .collect();
    let input = prepare_build_input(&resolved, &db, TargetPlatform::Windows, PlayerCookManifest::new(assets))?;
    let ResolvedExportPaths { settings, output_dir, product_name, version, start_scene, .. } = resolved;
    let script_count = input.scripts.len();
    let runtime_empty = input.runtime.is_empty();

    // 双平台 dry-run 计划。
    let plans = PlayerBuilder::new(input)
        .plan_both_targets()
        .map_err(|error| format!("生成双平台计划失败: {error}"))?;

    // 预演只更新 plans，不能写入已发布包中的 manifest.json。
    let stage = StagedBuild::new(&output_dir)
        .map_err(|error| format!("创建计划暂存区失败：{error}"))?;
    let output_dir = output_dir.join("plans");
    let plans_dir = stage.path().join("plans");

    let mut summary = String::new();
    summary.push_str("Player 导出 dry-run（不复制二进制）\n");
    summary.push_str(&format!("  输出目录: {}\n", output_dir.display()));
    summary.push_str(&format!("  产品: {}  版本: {}\n", product_name, version));
    summary.push_str(&format!("  启动场景: assets/{}\n", start_scene));
    summary.push_str(&format!(
        "  Build Settings: executable={} quality={} window={}x{} {} targets=[{}] mode={}\n",
        settings.sanitized_executable_name(),
        settings.quality,
        settings.window.width,
        settings.window.height,
        settings.window.mode,
        settings.targets.join(","),
        settings.window.mode
    ));
    summary.push_str(&format!(
        "  资产: {}  脚本: {}  运行时: {}\n",
        rows.len(),
        script_count,
        if runtime_empty {
            "空（warnings 会提示）".to_string()
        } else {
            "已收集".to_string()
        }
    ));

    let mut total_known = 0u64;
    for plan in &plans {
        let target_dir = output_dir.join(plan.target.as_str());
        plan.write_plan(&plans_dir.join(plan.target.as_str()))
            .map_err(|error| format!("写计划失败（{}）: {error}", target_dir.display()))?;
        let warning_codes: Vec<&str> = plan.warnings.iter().map(|warning| warning.code()).collect();
        total_known += plan.total_known_size();
        summary.push_str(&format!(
            "  [{}] 文件 {}  已知大小 {} B  警告 [{}]  计划: {}\n",
            plan.target.as_str(),
            plan.files.len(),
            plan.total_known_size(),
            if warning_codes.is_empty() {
                "-".to_string()
            } else {
                warning_codes.join(",")
            },
            target_dir.join("plan.json").display()
        ));
    }
    summary.push_str(&format!("  已知总大小: {} B\n", total_known));

    let summary_path = output_dir.join("export_summary.txt");
    std::fs::write(plans_dir.join("export_summary.txt"), &summary)
        .map_err(|error| format!("写摘要失败（{}）: {error}", summary_path.display()))?;
    stage.publish(&["plans".as_ref()], plans_directory)
        .map_err(|error| format!("提交双平台计划失败：{error}"))?;
    summary.push_str(&format!("  摘要文件: {}\n", summary_path.display()));

    dfx_info!("Player", "Player 导出 dry-run 完成:\n{}", summary);
    Ok(summary)
}

// === Player 真实构建（Cooker + PlayerBuilder::build + validate） ===

/// 解析真实构建使用的 Player 可执行文件。
///
/// 优先使用请求中的 `executable_path`；否则查找编辑器可执行文件同目录的
/// `hezhou-player[.exe]`（`cargo build -p hezhou-player` 产物）。
fn resolve_player_executable(request: &PlayerExportRequest) -> Result<PathBuf, String> {
    if !request.executable_path.trim().is_empty() {
        let path = PathBuf::from(request.executable_path.trim());
        if !path.is_file() {
            return Err(format!("指定的 Player 可执行文件不存在: {}", path.display()));
        }
        return Ok(path);
    }

    bundled_player(&editor_directory()?)
}

fn bundled_player(exe_dir: &Path) -> Result<PathBuf, String> {
    let candidate = exe_dir.join(format!("hezhou-player{}", std::env::consts::EXE_SUFFIX));
    if candidate.is_file() {
        return Ok(candidate);
    }
    Err(format!(
        "编辑器同目录缺少 Player（{}）。请修复安装包，开发环境可运行 `cargo build -p hezhou-player --bin hezhou-player --features mono-host`，或提供 executable_path",
        candidate.display()
    ))
}

/// 预检、烘焙、构建或启动校验失败均不得碰触上一次的交付结果。
fn player_export_build_impl(request_json: &str) -> Result<String, String> {
    let request: PlayerExportRequest =
        serde_json::from_str(request_json).map_err(|error| format!("请求 JSON 解析失败: {error}"))?;
    let parsed = resolve_export_paths(&request)?;
    let target = TargetPlatform::host();
    let db = export_database(&parsed)?;
    // 缺少可执行文件或配置无效时，尽早返回，避免烘焙整个工程。
    let executable = resolve_player_executable(&request)?;
    if !target_allowed(&parsed.settings, target) {
        return Err(format!(
            "Build Settings targets 不包含当前平台 {}（targets: {}）",
            target.as_str(),
            parsed.settings.targets.join(",")
        ));
    }
    let mut input = prepare_build_input(&parsed, &db, target, PlayerCookManifest::default())?;
    let script_count = input.scripts.len();
    let roots: Vec<hezhou_asset::AssetId> = db
        .entries()
        .filter(|entry| !entry.is_sub_asset())
        .map(|entry| entry.id)
        .collect();

    // 同一暂存区内完成 cook、打包与真实 Player 启动校验。
    let stage = StagedBuild::new(&parsed.output_dir)
        .map_err(|error| format!("创建构建暂存区失败：{error}"))?;
    let target_dir = stage.path().join(target.as_str());
    let cook_dir = stage.path().join("cooked");
    let cooker = Cooker::new(&db);
    let manifest = cooker
        .plan(&roots)
        .map_err(|error| format!("cook 计划失败: {error}"))?;
    if manifest.entries.is_empty() {
        return Err("cook 计划为空（没有被引用资产）".to_string());
    }
    cooker
        .cook_to_dir(&manifest, &cook_dir)
        .map_err(|error| format!("cook 输出失败: {error}"))?;
    let cooked = CookedAssets::load(&cook_dir.join(COOK_MANIFEST_FILE))
        .map_err(|error| format!("读取 cook 清单失败: {error}"))?;
    dfx_info!(
        "Player",
        "cook 完成: entries={} 输出={}",
        manifest.entries.len(),
        cook_dir.display()
    );

    input.cooked = Some(cooked);

    // 当前平台的实际构建。
    let sources = BuildSources::new(executable, parsed.project_root.join("assets"));
    let mut output = PlayerBuilder::new(input)
        .build(target, &sources, &target_dir)
        .map_err(|error| format!("Player 真实构建失败: {error}"))?;
    dfx_info!(
        "Player",
        "临时产物已生成: {} 个文件，{} B -> {}",
        output.files.len(),
        output.total_bytes,
        output.output_dir.display()
    );

    // 用产物内可执行文件做 `--validate` 启动检查（含资产索引）。
    let packaged_exe = output
        .files
        .iter()
        .find(|file| file.executable)
        .map(|file| target_dir.join(file.relative_path.replace('/', std::path::MAIN_SEPARATOR_STR)))
        .ok_or_else(|| "构建产物中没有可执行文件".to_string())?;
    let validate = std::process::Command::new(&packaged_exe)
        .arg("--validate")
        .arg("--player-root")
        .arg(&target_dir)
        .arg("--manifest")
        .arg(&output.manifest_path)
        .output()
        .map_err(|error| format!("执行 Player --validate 失败（{}）: {error}", packaged_exe.display()))?;
    let validate_stdout = String::from_utf8_lossy(&validate.stdout).to_string();
    let validate_stderr = String::from_utf8_lossy(&validate.stderr).to_string();
    if !validate.status.success() {
        return Err(format!(
            "Player 包 validate 失败（{}，exit={:?}）\nstdout:\n{}\nstderr:\n{}",
            packaged_exe.display(),
            validate.status.code(),
            validate_stdout,
            validate_stderr
        ));
    }

    // 两个目录都已验证，按事务发布。旧版仍可识别，其他用户目录一律拒绝替换。
    let validate_stdout = validate_stdout.replace(
        stage.path().to_string_lossy().as_ref(), parsed.output_dir.to_string_lossy().as_ref(),
    );
    stage.publish(&["cooked".as_ref(), target.as_str().as_ref()], |dir| {
        if dir.ends_with("cooked") {
            let manifest = dir.join(COOK_MANIFEST_FILE);
            manifest.symlink_metadata().is_ok_and(|meta| meta.is_file())
                && CookedAssets::load(&manifest).is_ok()
        } else {
            PlayerBuilder::is_output_directory(dir)
        }
    }).map_err(|error| format!("提交构建结果失败：{error}"))?;
    output.output_dir = parsed.output_dir.join(target.as_str());
    output.manifest_path = output.output_dir.join("manifest.json");
    let cook_dir = parsed.output_dir.join("cooked");

    // 摘要。
    let mut summary = String::new();
    summary.push_str(&output.report());
    summary.push_str(&format!("  源工程  : {}\n", parsed.project_root.display()));
    summary.push_str(&format!("  cook    : {}（{} 条 entries）\n", cook_dir.display(), manifest.entries.len()));
    summary.push_str(&format!("  脚本    : {} 个程序集\n", script_count));
    summary.push_str(&format!(
        "  跨平台  : 仅构建当前平台 {}；其他平台需在对应平台构建\n",
        target.as_str()
    ));
    summary.push_str(&format!(
        "  validate: 通过（{} --validate）\n{}",
        packaged_exe.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        validate_stdout
    ));
    if !validate_stderr.trim().is_empty() {
        summary.push_str(&format!("  validate stderr:\n{}\n", validate_stderr));
    }
    dfx_info!("Player", "Player 真实构建成功:\n{}", summary);
    Ok(summary)
}

// === extern "C" FFI（注册到 FfiContext；见 scripting/src/ffi_context/prefab_scene_player.rs） ===

#[unsafe(no_mangle)]
pub extern "C" fn prefab_capture_from_scene(
    scene: *mut c_void,
    entity_id: u64,
    name: *const c_char,
    path: *const c_char,
) -> i32 {
    let (Some(name), Some(path)) = (read_c_string(name), read_c_string(path)) else {
        dfx_error!("Prefab", "捕获失败: name/path 为空");
        return -1;
    };
    prefab_capture_impl(scene, entity_id, &name, &path)
}

#[unsafe(no_mangle)]
pub extern "C" fn prefab_instantiate(
    scene: *mut c_void,
    path: *const c_char,
    parent_id: u64,
    x: f32,
    y: f32,
    z: f32,
) -> u64 {
    let Some(path) = read_c_string(path) else {
        dfx_error!("Prefab", "实例化失败: path 为空");
        return 0;
    };
    prefab_instantiate_impl(scene, &path, parent_id, x, y, z)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_save_current(name: *const c_char) -> i32 {
    let Some(name) = read_c_string(name) else {
        return -1;
    };
    if name.trim().is_empty() {
        return -1;
    }
    documents::save_current(&name)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_load_file(name: *const c_char, path: *const c_char) -> i32 {
    let (Some(name), Some(path)) = (read_c_string(name), read_c_string(path)) else {
        return -1;
    };
    documents::load_file(&name, &path)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_switch(name: *const c_char) -> i32 {
    let Some(name) = read_c_string(name) else {
        return -1;
    };
    documents::switch(&name)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_unload(name: *const c_char) -> i32 {
    let Some(name) = read_c_string(name) else {
        return -1;
    };
    documents::unload(&name)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_count() -> i32 {
    documents::read(|mgr| mgr.scene_count() as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_current_name(buffer: *mut c_char, buffer_size: usize) -> usize {
    let name = documents::read(|mgr| mgr.current_name().unwrap_or_default().to_owned());
    write_c_string(buffer, buffer_size, &name)
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_manager_names(buffer: *mut c_char, buffer_size: usize) -> usize {
    let names = documents::read(|mgr| mgr.scene_names().join("\u{0}"));
    write_c_string(buffer, buffer_size, &names)
}

fn run_export(
    request_json: *const c_char,
    action: &str,
    export: fn(&str) -> Result<String, String>,
) -> i32 {
    let result = read_c_string(request_json)
        .ok_or_else(|| "请求 JSON 为空或编码非法".to_string())
        .and_then(|json| export(&json));
    let (status, summary) = match result {
        Ok(summary) => (0, summary),
        Err(error) => {
            let text = format!("Player {action}失败: {error}");
            dfx_error!("Player", "{}", text);
            (-1, text)
        }
    };
    *LAST_EXPORT_SUMMARY.lock().unwrap_or_else(|error| error.into_inner()) = Some(summary);
    status
}

#[unsafe(no_mangle)]
pub extern "C" fn player_export_dry_run(request_json: *const c_char) -> i32 {
    run_export(request_json, "导出", player_export_impl)
}

#[unsafe(no_mangle)]
pub extern "C" fn player_export_build(request_json: *const c_char) -> i32 {
    run_export(request_json, "真实构建", player_export_build_impl)
}

#[unsafe(no_mangle)]
pub extern "C" fn player_export_summary(buffer: *mut c_char, buffer_size: usize) -> usize {
    let summary = LAST_EXPORT_SUMMARY.lock().unwrap_or_else(|error| error.into_inner());
    write_c_string(buffer, buffer_size, summary.as_deref().unwrap_or("尚未执行 Player 导出"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_export_request_defaults_parse() {
        let request: PlayerExportRequest = serde_json::from_str("{}").unwrap();
        assert!(request.project_root.is_empty());
        assert!(request.required_font.is_none());
    }

    #[test]
    fn write_c_string_truncates_and_terminates() {
        let mut buffer = [9i8; 8];
        let text = "hello world";
        let written = write_c_string(buffer.as_mut_ptr(), buffer.len(), text);
        assert_eq!(written, 7);
        assert_eq!(buffer[7], 0);
    }

    #[test]
    fn installed_player_and_dependencies_follow_the_editor_location() {
        use std::fs;
        let temp = StagedBuild::new(&std::env::temp_dir()).unwrap();
        let install = temp.path().join("安装目录");
        let project = temp.path().join("工程目录");
        let player = install.join(format!("hezhou-player{}", std::env::consts::EXE_SUFFIX));
        let runtime = install.join("runtime");
        let scripts = install.join("scripts/bin/Mono");
        fs::create_dir_all(&scripts).unwrap();
        fs::create_dir_all(runtime.join("mono")).unwrap();
        fs::create_dir_all(project.join("scripts")).unwrap();
        fs::write(project.join(player.file_name().unwrap()), b"project").unwrap();
        assert!(bundled_player(&install).is_err());
        fs::write(&player, b"installed").unwrap();
        assert_eq!(bundled_player(&install).unwrap(), player);
        assert_eq!(default_payload_paths(&project, &install), (scripts, runtime));

        fs::write(project.join("scripts/Game.dll"), b"legacy").unwrap();
        assert_eq!(default_payload_paths(&project, &install).0, project.join("scripts"));
        fs::create_dir_all(project.join("scripts/bin/Mono")).unwrap();
        fs::create_dir_all(project.join("runtime/mono")).unwrap();
        assert_eq!(default_payload_paths(&project, &install),
                   (project.join("scripts/bin/Mono"), project.join("runtime")));
    }

    #[test]
    fn export_rejects_non_scenes_and_preserves_existing_outputs() {
        use std::fs;
        let temp = StagedBuild::new(&std::env::temp_dir()).unwrap();
        let root = temp.path();
        let assets = root.join("assets");
        let out = root.join("build");
        let target = out.join(TargetPlatform::host().as_str());
        let cooked = out.join("cooked");
        for path in [&assets, &target, &cooked] {
            fs::create_dir_all(path).unwrap();
        }
        let previous = target.join("manifest.json");
        let previous_cook = cooked.join(COOK_MANIFEST_FILE);
        fs::write(&previous, b"original player").unwrap();
        fs::write(&previous_cook, b"original cook").unwrap();
        fs::write(assets.join("broken.scene"), "{}").unwrap();
        let scene = hezhou_core::Project::snapshot_to_json(&Scene::new()).unwrap();
        fs::write(assets.join("icon.svg"), &scene).unwrap();
        fs::write(assets.join("empty.scene"), &scene).unwrap();

        let mut request = serde_json::json!({
            "project_root": root,
            "output_dir": out,
            "product_name": "SelfTest",
            "version": "1.0.0",
            "executable_path": std::env::current_exe().unwrap()
        });
        for bad in ["missing.scene", "broken.scene", "icon.svg"] {
            request["start_scene"] = bad.into();
            assert!(player_export_impl(&request.to_string()).is_err(), "{bad}");
            assert!(player_export_build_impl(&request.to_string()).is_err(), "{bad}");
        }

        request["start_scene"] = "empty.scene".into();
        let json = request.to_string();
        player_export_impl(&json).expect("空场景应可预演");
        player_export_impl(&json).expect("可更新原计划");
        assert!(out.join("plans/linux/plan.json").is_file());
        assert!(out.join("plans/windows/plan.json").is_file());
        // 测试程序会拒绝 --validate。已完成的烘焙和构建都应被丢弃。
        let error = player_export_build_impl(&json).unwrap_err();
        assert!(error.contains("validate"), "{error}");
        assert_eq!(fs::read(&previous).unwrap(), b"original player");
        assert_eq!(fs::read(&previous_cook).unwrap(), b"original cook");
        assert_eq!(fs::read_dir(&out).unwrap().count(), 3);
    }

}

