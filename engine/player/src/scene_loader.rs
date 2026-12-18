//! Player 起始场景加载：把 `manifest.start_scene` 对应的包内 Project JSON 恢复成
//! [`hezhou_core::Scene`]，供运行时/窗口 host 渲染。
//!
//! 数据来源与回退规则：
//! - 优先按资产索引（[`PlayerAssetIndex::start_scene`]）解析 cook `output`，得到
//!   `<PlayerRoot>/assets/<output>`；legacy 包没有索引时退回 `manifest.start_scene`
//!   相对 `assets/` 的路径；
//! - 读取 JSON → [`hezhou_core::Project::restore_from_json`]（替换语义，保留实体 ID/层级/
//!   Transform/组件）；
//! - 正常运行与启动校验均采用严格加载。空工程保持为空。
//! - 仅主动调用兼容接口 [`load_start_scene`] 的演示方允许回退到内置场景。

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use hezhou_core::{Project, Scene};

use crate::asset_index::PlayerAssetIndex;
use crate::manifest::PlayerManifest;
use crate::paths::to_native_path;

/// 起始场景的来源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartSceneSource {
    /// 成功从包内 Project JSON 恢复。
    Project {
        /// 实际读取的文件路径。
        path: PathBuf,
        /// 恢复出的实体数。
        entities: usize,
    },
    /// 回退到内置测试场景（cube + directional light）。
    BuiltinFallback {
        /// 回退原因（同时写入 WARN 日志）。
        reason: String,
    },
}

impl StartSceneSource {
    /// 是否使用了内置回退场景。
    pub fn is_fallback(&self) -> bool {
        matches!(self, Self::BuiltinFallback { .. })
    }

    /// 实体数（Project 来源为恢复出的实体数；回退场景为内置 cube+light = 2）。
    pub fn entity_count(&self) -> usize {
        match self {
            Self::Project { entities, .. } => *entities,
            Self::BuiltinFallback { .. } => 2,
        }
    }

    /// 单行摘要（启动日志/CLI 输出）。
    pub fn summary(&self) -> String {
        match self {
            Self::Project { path, entities } => {
                format!("Project JSON {}（{entities} 个实体）", path.display())
            }
            Self::BuiltinFallback { reason } => {
                format!("内置测试场景（cube + directional light）：{reason}")
            }
        }
    }
}

/// 起始场景加载结果。
pub struct LoadedStartScene {
    /// 已恢复的场景（回退时为内置 cube + light）。
    pub scene: Scene,
    /// 场景来源。
    pub source: StartSceneSource,
    /// 需要以 WARN 级别写入日志的说明。
    pub warnings: Vec<String>,
}

impl LoadedStartScene {
    /// 实体数。
    pub fn entity_count(&self) -> usize {
        self.scene.get_all_entities().len()
    }

    /// 单行摘要。
    pub fn summary(&self) -> String {
        self.source.summary()
    }
}

/// 内置测试场景，供演示显式使用。
pub fn builtin_test_scene() -> Scene {
    let mut scene = Scene::new();
    scene.create_cube();
    scene.create_directional_light();
    // 与工程场景一致，由窗口会话统一进入和退出 Running。
    scene
}

/// 保留原有演示接口，正式运行与校验使用 [`try_load_start_scene`]。
pub fn load_start_scene(
    root: &Path,
    manifest: &PlayerManifest,
    index: &PlayerAssetIndex,
) -> LoadedStartScene {
    try_load_start_scene(root, manifest, index).unwrap_or_else(fallback)
}

/// 解析打包后的场景资产。存在但损坏的启动场景不得以演示内容替代。
pub fn try_load_start_scene(
    root: &Path,
    manifest: &PlayerManifest,
    index: &PlayerAssetIndex,
) -> Result<LoadedStartScene, String> {
    let path = match index.start_scene() {
        Some(entry) => {
            if entry.kind != hezhou_asset::AssetKind::Scene {
                return Err(format!("启动资产 {} 的类型不是场景", entry.output));
            }
            manifest
                .assets_dir(root)
                .join(to_native_path(&entry.output, manifest.target))
        }
        None => {
            let start = manifest
                .normalized_start_scene()
                .map_err(|e| e.to_string())?;
            let asset = manifest
                .assets
                .iter()
                .find(|asset| {
                    crate::paths::normalize_logical_path(&asset.path)
                        .ok()
                        .as_ref()
                        == Some(&start)
                })
                .ok_or_else(|| format!("清单中找不到启动场景 {start}"))?;
            // 旧包允许省略 kind，此时仍必须通过下方的完整场景解析。
            if !asset.kind.eq_ignore_ascii_case("scene") && asset.kind != "other" {
                return Err(format!("启动资产 {start} 的类型不是场景"));
            }
            manifest.start_scene_path(root)
        }
    };
    let scene = load_project_scene(&path)?;
    let entities = scene.get_all_entities().len();
    Ok(LoadedStartScene {
        scene,
        source: StartSceneSource::Project { path, entities },
        warnings: Vec::new(),
    })
}

/// 编辑器导出预检与实际加载共用场景解析逻辑。
pub fn load_project_scene(path: &Path) -> Result<Scene, String> {
    let json = std::fs::read_to_string(path)
        .map_err(|error| format!("读取起始场景 {} 失败：{error}", path.display()))?;
    let mut scene = Scene::new();
    match catch_unwind(AssertUnwindSafe(|| {
        Project::restore_from_json(&json, &mut scene)
    })) {
        Ok(Ok(())) => Ok(scene),
        Ok(Err(error)) => Err(format!(
            "起始场景 {} Project JSON 解析失败：{error}",
            path.display()
        )),
        Err(_) => Err(format!("起始场景 {} Project JSON 恢复异常", path.display())),
    }
}

/// 构造回退结果（内置测试场景 + WARN）。
fn fallback(reason: String) -> LoadedStartScene {
    LoadedStartScene {
        scene: builtin_test_scene(),
        source: StartSceneSource::BuiltinFallback {
            reason: reason.clone(),
        },
        warnings: vec![format!(
            "{reason}；回退内置测试场景（cube + directional light）"
        )],
    }
}

/// 供 `RuntimeReport`/日志使用的场景摘要（可 Clone，不含 Scene 本体）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartSceneSummary {
    /// 场景来源。
    pub source: StartSceneSource,
    /// 实体数。
    pub entities: usize,
    /// WARN 说明。
    pub warnings: Vec<String>,
}

impl StartSceneSummary {
    /// 从加载结果提取摘要。
    pub fn from_loaded(loaded: &LoadedStartScene) -> Self {
        Self {
            source: loaded.source.clone(),
            entities: loaded.entity_count(),
            warnings: loaded.warnings.clone(),
        }
    }

    /// 单行摘要。
    pub fn summary(&self) -> String {
        format!("{}（{} 个实体）", self.source.summary(), self.entities)
    }
}
