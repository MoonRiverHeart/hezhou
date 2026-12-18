pub type SetGamePreviewExtentFn = extern "C" fn(u32, u32);
pub type SetEditorGridVisibleFn = extern "C" fn(bool);
pub type SetSceneViewModeFn = extern "C" fn(u32) -> bool;
pub type SetCameraParamsFn = extern "C" fn(f32, f32, f32, f32, f32);
pub type SetRendererGameStateFn = extern "C" fn(i32);
pub type GetRendererGameStateFn = extern "C" fn() -> i32;
pub type SetEntityTransformFn = extern "C" fn(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32);
pub type SetEntityAngleFn = extern "C" fn(f32);
pub type GetEntityAngleFn = extern "C" fn() -> f32;

// === 0.2 渲染质量 / PBR（FFI ↔ 编辑器画质切换） ===

/// 切换渲染质量档
///
/// FFI 契约: `renderer_set_quality_preset(preset)` → i32
/// - `preset`: 0=Low, 1=Medium, 2=High, 3=Legacy（默认，Blinn-Phong 回退）
/// - 返回: 0=成功, -1=renderer 未初始化, -2=非法档位
pub type RendererSetQualityPresetFn = extern "C" fn(i32) -> i32;

/// 查询 PBR draw path 是否激活
///
/// FFI 契约: `renderer_pbr_active()` → i32（1=激活, 0=未激活/legacy）
pub type RendererPbrActiveFn = extern "C" fn() -> i32;

/// 读取 PBR/质量档摘要（状态栏展示）
///
/// FFI 契约: `renderer_get_pbr_summary(buffer, buffer_size)` → usize
/// 返回实际写入的字节数（不含末尾 `\0`），0 表示失败/缓冲区不可用。
pub type RendererGetPbrSummaryFn = extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

// === 0.2 每实体 PBR 材质（core ↔ renderer） ===

/// 设置/清除实体 PBR 材质（JSON 字符串，null/空串=清除）。
///
/// FFI 契约: `scene_set_entity_pbr_material_json(scene, entity_id, json)` → i32
/// 返回 0=成功，-1=实体无渲染组件/场景为空，-2=JSON 解析失败。
pub type SceneSetEntityPbrMaterialJsonFn =
    extern "C" fn(*mut std::ffi::c_void, u64, *const std::ffi::c_char) -> i32;

/// 读取实体 PBR 材质 JSON（无材质时写空串），返回写入字节数。
pub type SceneGetEntityPbrMaterialJsonFn =
    extern "C" fn(*const std::ffi::c_void, u64, *mut std::ffi::c_char, usize) -> usize;

/// 立即把场景中所有 PBR 材质同步到 renderer，返回 renderer 覆盖数。
///
/// FFI 契约: `editor_sync_pbr_materials_now()` → i32
pub type EditorSyncPbrMaterialsNowFn = extern "C" fn() -> i32;
pub type EditorPreparePbrTextureFn = unsafe extern "C" fn(*const std::ffi::c_char) -> bool;

// === 0.3 编辑器 Profiler（task-39） ===

/// 写入 Profiler 快照 JSON（帧时间 ring buffer/FPS/启动耗时/场景与资产统计）。
///
/// FFI 契约: `profiler_snapshot_json(buffer, buffer_size)` → usize
/// 返回写入字节数（0=失败/空缓冲区）。
pub type ProfilerSnapshotJsonFn =
    extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

/// 重置帧统计（保留启动耗时）。
///
/// FFI 契约: `profiler_reset()` → i32（0=成功）
pub type ProfilerResetFn = extern "C" fn() -> i32;

/// 累计记录帧数。
///
/// FFI 契约: `profiler_frame_count()` → i32
pub type ProfilerFrameCountFn = extern "C" fn() -> i32;

// === 0.3 Build Settings（task-41） ===

/// 读取当前工程 Build Settings JSON（缺失时返回推断默认值）。
///
/// FFI 契约: `build_settings_snapshot_json(buffer, buffer_size)` → usize
pub type BuildSettingsSnapshotJsonFn =
    extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

/// 保存 Build Settings JSON（0=成功，-1=解析失败，-2=校验失败，-3=写盘失败）。
pub type BuildSettingsSaveJsonFn = extern "C" fn(*const std::ffi::c_char) -> i32;

/// 校验 Build Settings JSON（0=通过，-1=解析失败，-2=校验失败；错误文本写入 buffer）。
pub type BuildSettingsValidateJsonFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> i32;

// === 0.3 动画时间轴（task-43） ===

/// 查询 glTF 资产动画/骨骼摘要 JSON（失败返回 error JSON）。
pub type AnimationAssetSummaryFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> usize;

/// 每帧驱动预览时间（dt 秒；playing>=0 时设置播放状态），返回当前时间。
pub type AnimationPreviewTickFn = extern "C" fn(f32, i32) -> f64;

/// 选择 clip（越界 -1），返回 0=成功。
pub type AnimationPreviewSetClipFn = extern "C" fn(i32) -> i32;

/// 设置预览时间（clamp 到 [0,duration]），返回实际时间。
pub type AnimationPreviewSetTimeFn = extern "C" fn(f32) -> f64;

/// 开始播放。
pub type AnimationPreviewPlayFn = extern "C" fn() -> i32;

/// 暂停播放。
pub type AnimationPreviewPauseFn = extern "C" fn() -> i32;

/// 预览状态快照 JSON。
pub type AnimationPreviewSnapshotFn =
    extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

// === 0.3 动画状态机（task-47） ===

/// 从 glTF 初始化 9 状态图（clip_index>=0 作为 Idle 兜底）。
pub type AnimationPreviewInitGraphFn = extern "C" fn(*const std::ffi::c_char, i32) -> i32;

/// 请求切换状态（名称大小写不敏感）。
pub type AnimationPreviewSetStateFn = extern "C" fn(*const std::ffi::c_char) -> i32;

/// 状态机快照 JSON（current/transitioning/alpha/states[]/event_count）。
pub type AnimationPreviewStateSnapshotFn =
    extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

/// 释放状态图。
pub type AnimationPreviewGraphFreeFn = extern "C" fn() -> i32;


// === 0.4 项目模板（task-49） ===

/// 列出可用项目模板（JSON：count/templates[]）。
pub type TemplateListJsonFn = extern "C" fn(*mut std::ffi::c_char, usize) -> usize;

/// 从模板创建工程（0=成功，-1 参数/模板无效，-2 目标非空，-3 IO 失败）。
pub type TemplateCreateFn =
    extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char, *const std::ffi::c_char) -> i32;

// === 0.4 包管理器（task-52） ===

/// 列出本地 registry 包 + 已安装状态（JSON）。
pub type PackageRegistryListJsonFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> usize;

/// 安装包（含依赖闭包）并写 lockfile；返回 0=成功，-1=失败（JSON 写入 buffer）。
pub type PackageInstallJsonFn = extern "C" fn(
    *const std::ffi::c_char,
    *const std::ffi::c_char,
    *const std::ffi::c_char,
    *mut std::ffi::c_char,
    usize,
) -> i32;

/// 读取已安装列表（lockfile JSON）。
pub type PackageInstalledJsonFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> usize;

/// 卸载包；0=成功，-1=失败。
pub type PackageUninstallFn =
    extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char) -> i32;

// === 0.4 声明式插件（task-55） ===

/// 插件列表 JSON（含启用状态/命令数）。
pub type PluginListJsonFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> usize;

/// 启用/禁用插件（enabled=0/1）；0=成功。
pub type PluginSetEnabledFn =
    extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char, i32) -> i32;

/// 启用插件的命令 JSON。
pub type PluginCommandsJsonFn =
    extern "C" fn(*const std::ffi::c_char, *mut std::ffi::c_char, usize) -> usize;
