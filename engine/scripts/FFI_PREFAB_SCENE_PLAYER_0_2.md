# 0.2 Prefab / SceneManager / Player 导出编辑器 FFI（task-21）

本文档记录编辑器侧的 **Prefab 捕获/实例化**、**场景槽切换（SceneManager）**、
**Player 导出 dry-run** 的 FFI 契约与 UI 用法。与 `FFI_RENDER_0_2.md`（task-15）、
`FFI_AUDIO_ASSET_0_2.md`（task-16）配套：所有 FFI 以 **FfiContext tail 追加**，
`engine/scripts/check_ffi_contract.py` 的 `EXPECTED_FIELD_COUNT = 313` 做字段数守卫。

| 层 | 文件 |
|---|---|
| Rust 类型别名 | `engine/scripting/src/ffi_context/prefab_scene_player.rs` |
| Rust FFI 实现 | `engine/examples/src/editor/prefab_scene_player_ffi.rs` |
| Rust 装配/启动 | `engine/examples/src/editor/mod.rs` |
| C# delegate + IntPtr + static 包装 | `engine/scripts/UI.cs` |
| C# UI（资产面板「工程」Tab） | `engine/scripts/EditorScript.{View,State}.cs`、`EditorScript.cs` |
| 契约校验 | `engine/scripts/check_ffi_contract.py` |
| 依赖 | `core`（Prefab/SceneManager/Project）、`hezhou-player`（PlayerBuilder/CookManifest） |

## 1. Prefab FFI（2）

| FFI | 签名 | 语义 |
|---|---|---|
| `prefab_capture_from_scene` | `fn(scene, entity_id, name, path) -> i32` | `Prefab::capture_from_scene` + `save_file`；0=成功，-1=实体/场景无效，-2=保存失败 |
| `prefab_instantiate` | `fn(scene, path, parent_id, x, y, z) -> u64` | `Prefab::load_file` + `Scene::instantiate_prefab_with`（位置覆盖）；返回新根实体 ID，0=失败 |

- 捕获会展开嵌套实例为普通实体（0.2 语义，来源信息不写入工程文件）。
- 实例化后由 C# 刷新层级树/属性面板并选中新根实体；不修改 Project 格式。

## 2. SceneManager FFI（7）

| FFI | 签名 | 语义 |
|---|---|---|
| `scene_manager_save_current` | `fn(name) -> i32` | 当前编辑场景快照写入命名场景槽（不存在创建/存在替换）；0 成功 |
| `scene_manager_load_file` | `fn(name, path) -> i32` | 读取 Project JSON 文件注册为场景槽（不切换） |
| `scene_manager_switch` | `fn(name) -> i32` | 先把当前编辑状态写回当前槽，再把目标槽恢复到编辑场景；0 成功，-2=当前场景尚未保存为槽 |
| `scene_manager_unload` | `fn(name) -> i32` | 卸载场景槽；0 成功，-1 未找到 |
| `scene_manager_count` | `fn() -> i32` | 场景槽数量 |
| `scene_manager_current_name` | `fn(buf, len) -> usize` | 当前槽名（空串表示无） |
| `scene_manager_names` | `fn(buf, len) -> usize` | 全部槽名（NUL 分隔、排序） |

实现要点（`SceneManager` 与编辑器指针稳定）：

- 编辑器始终编辑同一个 `Scene` 对象（`SCENE` 指针不变）；场景槽内容通过
  `Project::snapshot_to_json` / `restore_from_json` 在**同一对象内替换**，
  因此渲染器/C# 不需要更新场景指针；
- 切走前自动把当前编辑状态写回当前槽（`snapshot_to_json` 重新注册）；
- 首次切换要求先「保存当前场景」（避免丢失未保存编辑），`-2` 时 UI 会提示。

## 3. Player 导出 FFI（dry-run + 真实构建，3）

| FFI | 签名 | 语义 |
|---|---|---|
| `player_export_dry_run` | `fn(request_json) -> i32` | 生成 Windows + Linux 双平台 dry-run 计划；0 成功，-1 失败（失败原因写入摘要） |
| `player_export_summary` | `fn(buf, len) -> usize` | 最近一次导出摘要（多行文本） |

请求 JSON（编辑器自动构造）：

```json
{
  "project_root": "<工程/工作目录>",
  "output_dir": "",
  "product_name": "<Project.GetName() 或 HezhouGame>",
  "version": "0.1.0",
  "start_scene": "scenes/main.scene",
  "scripts_dir": "<root>/scripts/bin/Mono",
  "runtime_dir": "<root>/runtime",
  "required_font": "fonts/HarmonyOS_Sans_SC.ttf"
}
```

构建链：`AssetDatabase` 文件资产 → `hezhou_player::CookManifest`（相对 `assets/` 路径 +
size/checksum/asset_id）→ `PlayerBuildInput`（脚本目录 + 运行时目录）→
`PlayerBuilder::plan_both_targets()` → 每平台 `PlayerBuildPlan::write_plan`。

输出布局（dry-run 不复制二进制）：

```text
<output_dir>/plans/
├── export_summary.txt
├── windows/
│   ├── manifest.json     # PlayerManifest（启动场景/窗口/质量档/资产清单）
│   ├── plan.json         # PlayerBuildPlan（文件清单/警告/fingerprint）
│   └── file-list.txt
└── linux/
    └── ...（同上）
```

- 预演和真实构建都从请求的工程读取资产，校验启动场景类型并解析 Project JSON。
  有效的空场景可以导出，丢失的文件和无效场景会使预检失败。
- 缺失字体时会关闭字体必检并告警。摘要中还会显示 `runtime_payload_empty`、
  `scripts_empty` 和 `linux_rpath_required` 等警告码。
- 计划只在 `plans/` 下更新，已发布包内的 `manifest.json` 保持不变。

### 3.1 真实构建 `player_export_build`（task-25，新增）

| FFI | 签名 | 语义 |
|---|---|---|
| `player_export_build` | `fn(request_json) -> i32` | Cooker + `PlayerBuilder::build` 复制当前平台产物并跑 `--validate`；0 成功（validate 通过），-1 失败（摘要含原因，半成品已清理） |

请求 JSON 与 dry-run 相同，额外字段：

```json
{ "executable_path": "<hezhou-player 可执行文件；空=自动查找编辑器同目录>" }
```

构建链（真实复制）：

1. 打开 `project_root` 的资产数据库。请求未指定工程时采用活动工程。
2. 启动场景优先使用请求的 `start_scene`，未指定时读取构建设置。无设置文件时优先使用
   `assets/scenes/main.scene`，其次按路径排序选择场景。
3. 校验启动场景、平台与构建配置，查找 Player 可执行文件。
4. 在输出目录的独立暂存区内烘焙资产，再调用 `PlayerBuilder::build` 复制当前平台的交付文件。
5. 用暂存包内的可执行文件执行 `--validate --player-root <pkg> --manifest <manifest>`。
   失败时丢弃暂存区，保留原有包和烘焙目录。
6. 验证通过后，依次替换 `cooked/` 和平台目录。只替换空目录或可识别的旧产物。
   提交失败时按相反顺序还原，若无法还原，错误信息会给出保留的备份路径。

输出布局

```text
<output_dir>/                     # 默认 <工程>/exports/<product_name>
├── cooked/                       # Cooker 输出（cook_manifest.json + imported/ + assets/）
└── windows/ 或 linux/            # 仅当前平台（TargetPlatform::host()）
    ├── <executable>.exe / 无后缀
    ├── manifest.json
    ├── assets/（cook 产物 + cook_manifest.json）
    ├── scripts/（预编译 C# DLL）
    └── runtime/（存在时复制）
```

限制：

- **只构建当前平台**：另一平台需在对应平台运行构建（`BuildError::CrossPlatformBuildUnsupported`），
  摘要中会注明；
- 安装版从编辑器同目录读取 `hezhou-player[.exe]`，也可以显式指定 `executable_path`。
  开发环境可运行 `cargo build -p hezhou-player --bin hezhou-player --features mono-host`。
- 编辑器优先选用工程中的 `scripts/bin/Mono` 程序集和 `runtime/` 目录，
  缺失时可使用宿主的程序集与安装目录中的运行时。`runtime_dir` 指向 `runtime/`，
  整个 `mono/` 子目录会随包保留。缺少运行时的包依赖系统 Mono。
- 真实构建同步执行（fixture 约 1~2 秒），构建期间编辑器 UI 不刷新；大工程可后续搬到后台线程。

## 4. 编辑器 UI 用法

资产面板 →「工程」Tab 新增：

| 按钮 | 行为 | 成功提示 |
|---|---|---|
| 保存当前场景 | 保存为当前槽名；首次为 `main` | 状态栏「场景已保存: main」 |
| 切换场景 | 按名字排序循环切换到下一个槽 | 层级/属性面板刷新，状态栏「切换场景: xxx」 |
| 卸载当前场景 | 卸载当前槽（编辑内容保留，提示已卸载） | 「已卸载场景槽: xxx」 |
| 加载场景文件 | FileBrowser 选择 Project JSON → 注册槽并切换（首次自动把当前场景存为 `main`） | 「加载并切换场景: xxx」 |
| 捕获选中为 Prefab | 当前选中实体 → `assets/prefabs/prefab_<id>_<hhmmss>.prefab.json` | 「Prefab 已保存: …」 |
| 实例化 Prefab | FileBrowser 选择 `.prefab.json` → 实例化到根/位置 (0,0,0) 并选中 | 「Prefab 实例化: root=…」 |
| 导出 Player（DryRun） | 生成双平台计划到 `exports/<product_name>/plans/` | 「Player dry-run 完成」 |
| 导出 Player（Build） | 真实构建当前平台到 `exports/<product_name>/<platform>/`（Cooker + build + validate） | 「Player 真实构建 完成」/「失败（详见 Console）」 |

- 场景槽状态标签：`场景: <当前槽>  槽=N`；导出摘要显示在「Player 导出: …」标签。
- 所有失败只写 Console 日志 + 状态栏提示，不崩溃。

## 5. 启动自检

`TestRunner.TestPrefabScenePlayerFfi()` 覆盖 Prefab 捕获、实例化、场景切换和双平台预演。
`TestPlayerBuildFfi()` 在编辑器同目录存在 Player 时构建当前平台包，
检查清单和包内可执行文件的 `--validate` 返回结果。两个自检分别使用
`logs/` 下独立的临时工程，以实时场景快照生成有效的 `assets/scenes/main.scene`，
完成后清除自己的测试目录。

## 6. 剩余 TODO

1. **Player 真实构建的平台/CI 固化**：在 Windows/Linux CI 各自构建 `hezhou-player` 产物并跑
   `player_export_build` + `--validate`；编辑器侧可加构建配置面板（目标平台/质量档/启动场景选择）。
2. **Player runtime host 集成**：导出后“运行 Player”冒烟（当前 validate 只做启动检查，不进游戏循环）。
3. **Prefab 嵌套/覆盖 UI**：`PrefabRegistry` 已由 core 提供，编辑器需要注册表加载嵌套 Prefab
   与 override（位置/名称/可见性）编辑面板。
4. **场景槽下拉/快捷键**：当前为循环切换按钮，后续用 Dropdown（UI.ComplexWidgets）与
   Ctrl+Shift+S 等快捷键；场景槽持久化（当前仅运行时内存）。
5. **Prefab 资产入库**：捕获的 Prefab JSON 目前写到 `assets/prefabs/`，尚未自动注册到
   AssetDatabase（可调用 `asset_scan` 后作为普通 JSON 资产）。
6. **真实构建后台化**：大工程同步构建会阻塞 UI；可把 `player_export_build` 放到后台线程 + 进度轮询
   （FFI 只发起/查询，参考 FFI_AUDIO_ASSET_0_2.md 的 build 接入点）。

新增 FFI 时必须沿用 tail 追加顺序、同步 C# delegate/IntPtr、更新
`check_ffi_contract.py` 的 `EXPECTED_FIELD_COUNT`，并跑
`cargo test -p hezhou-core`、`check_ffi_contract.py`、`build_mono.ps1`、
`ci_local.ps1 -SkipBuild` 与编辑器启动冒烟。


