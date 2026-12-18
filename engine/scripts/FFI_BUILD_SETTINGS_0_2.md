# 编辑器 Build Settings 与 Player 导出配置（0.3 task-41）

项目级构建设置 `build.settings.json`：编辑器 UI 读写/校验，Player 导出（dry-run/build）优先使用。
配套：`FFI_PREFAF_SCENE_PLAYER_0_2.md`（导出链路）、`FFI_PROFILER_0_2.md`（Profiler）。

| 层 | 文件 |
|---|---|
| 设置模型/校验/FFI | `engine/examples/src/editor/build_settings.rs`（新增） |
| 导出集成 | `engine/examples/src/editor/prefab_scene_player_ffi.rs`（request 缺失字段从设置取） |
| FfiContext | `engine/scripting/src/ffi_context/{renderer.rs,mod.rs}`（tail，基线 **322**） |
| C# UI | `engine/scripts/{UI.cs,UI.Scene.cs,EditorScript*.cs,TestRunner.cs}`（资产面板「Build」Tab） |
| 契约 | `engine/scripts/check_ffi_contract.py`（`EXPECTED_FIELD_COUNT = 322`） |

## 1. 文件格式（`<project_root>/build.settings.json`）

```json
{
  "product_name": "My Game",
  "executable_name": "my-game",
  "start_scene": "scenes/main.scene",
  "quality": "high",
  "window": { "width": 1280, "height": 720, "mode": "windowed" },
  "targets": ["windows", "linux"],
  "version": "1.2.3",
  "log_dir": "logs",
  "required_font": "fonts/HarmonyOS_Sans_SC.ttf"
}
```

- 所有字段 `serde(default)`；缺字段/旧文件自动补默认值，未知字段忽略。
- `quality`：`low`/`medium`/`high`/`ultra`；`window.mode`：`windowed`/`borderless_fullscreen`/`fullscreen`；
  `targets` 仅 `windows`/`linux`。
- `start_scene`/`required_font` 相对 `assets/`；`required_font` 为 `null` 表示不检查字体。
- 缺少配置文件时，`product_name` 优先读 `project.json` 的 `name`。
  默认启动场景优先使用 `scenes/main.scene`，其次按路径排序选择 `.scene` 或 `.hzscene`。
  工程没有可用的场景时保留空值，请先保存场景再导出。

## 2. 校验规则（错误=拒绝保存）

- `product_name` 非空且 ≤64 字符；
- `executable_name` 1~64 个 ASCII 字母数字/`-`/`_`；
- `version` 为 `major.minor.patch`（允许 `-`/`+` 后缀）；
- `quality` 在支持列表内；
- `window.width` 320..=7680、`window.height` 240..=4320、`window.mode` 合法；
- `targets` 非空且只含 `windows`/`linux`；
- `start_scene` 为安全相对路径，指向 `assets/` 下已有的 `.scene` 或 `.hzscene` 文件；
- `log_dir` 非空安全相对路径；`required_font` 若给出须为安全相对路径（存在性由导出时告警处理）。

## 3. FFI（新增 3，FfiContext 322）

| FFI | 签名 | 语义 |
|---|---|---|
| `build_settings_snapshot_json` | `fn(buf, len) -> usize` | 读取当前工程设置（缺失时推断默认值），返回字节数 |
| `build_settings_save_json` | `fn(json) -> i32` | 0=成功，-1=解析失败，-2=校验失败，-3=写盘失败 |
| `build_settings_validate_json` | `fn(json, errors_buf, errors_len) -> i32` | 0=通过，-1=解析失败，-2=校验失败；错误文本写入 buffers |

C# 包装：`UI.BuildSettingsSnapshotJson()`、`UI.BuildSettingsSaveJson(json)`、
`UI.BuildSettingsValidateJson(json, out errors)`。

## 4. 编辑器 UI（资产面板 →「Build」Tab）

字段（InputField）：产品名、可执行名、版本、启动场景、质量档、窗口宽/高/模式、目标平台
（逗号分隔）、日志目录、必检字体。

- **重新读取**：从 `build.settings.json` 重新加载面板（启动时自动读取；工程/场景加载后
  通过 `RefreshSceneTreeAfterLoad` 自动重新读取）；
- **保存设置**：先校验，通过后写 `build.settings.json`；失败只写 Console/状态栏；
- **校验**：显示通过/失败原因；
- 状态栏：文件路径 + 最近一次读取/校验/保存结果。

## 5. Player 导出使用设置

- C# 导出请求的产品名/版本/启动场景/必检字体来自 Build Settings 面板字段；未填字段由 Rust
  侧从 `build.settings.json` 补齐（request 显式字段优先）。
- 输出目录留空时默认使用 `<project_root>/exports/<product_name>/`。预演更新 `plans/<platform>/`，
  真实构建通过启动校验后再发布 `<platform>/` 和 `cooked/`。
- `quality/window/executable_name/log_dir/third_person_demo` 映射到 `hezhou_player::PlayerBuildConfig`。
- 真实构建前校验 `targets` 是否包含当前平台。
- 启动场景必须通过工程场景解析，允许 0 个实体。缺失的字体会触发警告并关闭字体必检。

## 6. 回归测试

- Rust 单测覆盖配置读写、默认推断、无场景工程和校验失败路径。
- 编辑器启动自检使用独立临时工程，校验并保存配置，随后通过预演确认
  产品名、版本和启动场景 `scenes/main.scene` 来自该工程。
- 可用 `cargo test -p hezhou-examples --bin mono_editor_demo -- build_settings` 复查配置，
  用 `cargo test -p hezhou-examples --bin mono_editor_demo -- prefab_scene_player_ffi` 复查导出。

## 7. 限制 / 后续

1. 只支持单一项目配置，未做多 profile / 命令行覆盖（后续可加 `--settings <file>`）。
2. `targets` 目前只用于校验/提示，跨平台真实构建仍需在对应平台执行（PlayerBuilder 限制）。
3. Build Settings 与 Project 文件分离，设置随活动工程切换。
4. `required_font` 存在性未作为保存错误（构建时告警），避免新工程必须已有字体资产。
5. 未把窗口标题独立于 product_name；未支持自定义图标/启动参数。
