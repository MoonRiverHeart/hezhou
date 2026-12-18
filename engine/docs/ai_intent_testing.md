# AI 意图测试与自动化点击测试

## 1. 分层

| 层 | 入口 | 目标 |
|----|------|------|
| UT | `cargo test -p hezhou-core -p hezhou-dfx -p hezhou-ui` | 纯 Rust 逻辑、解析、属性反射、场景 |
| FUZZ | `cargo +nightly fuzz run project_json` + `project_fuzz_smoke` | 任意 JSON 输入不 panic |
| 接口 | `python scripts/check_ffi_contract.py` | Rust 与 C# 的字段名称和顺序一致，编辑器和 Mono thunk 均完成装配 |
| 集成 | `project_roundtrip`、`project_ffi_contract` | 工程保存/加载、FFI 往返 |
| E2E | `scripts/run_autotest.ps1` | 真实编辑器进程、UI 点击、截图、性能、错误采集 |
| 意图 | `HEZHOU_AUTOTEST_MODE=intent` | 用户意图级功能，不依赖具体 widget id |

## 2. 端到端自动点击

```powershell
cd engine
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode random -Steps 30 -Duration 10 -Seed 42 -ReportDir test-results/random
```

产物：

```text
test-results/random/
├── report.json       # 结构化报告（步骤/指标/错误）
├── summary.txt       # 人类可读摘要
├── ui_tree.txt       # 完整 UI 树
├── final.png         # 最终截图
└── DONE              # 给 Rust 主循环的退出信号
```

同时 `traces/trace_*.json` 保存 DFX trace，`screenshots/step_*.png` 保存定期截图。

### 指标

- `frames`、`avg_frame_ms`、`min_frame_ms`、`max_frame_ms`
- `max_frame_gap_ms`、`stalls_over_250ms`
- `telemetry.warnings/errors/fatal`
- 每步 `success`、`error`、`screenshot`、`path`、`x/y`
- 单帧 >3s 自动记录 `Engine Freeze` 失败步骤

### 模式

| Mode | 行为 |
|------|------|
| `sequential` | 按 UI 树顺序点击所有可交互控件 |
| `random` | 固定 seed 随机点击 |
| `stress` | 持续随机点击直到 duration |
| `intent` | 运行 `IntentTestRunner` 的意图用例 |
| `visual` | 关键 UI 状态截图（脚本绑定/Console/搜索/多选） |

可交互类型过滤在 `UITestRunner.TraverseWidgetTree`，排除了 Panel/VStack 等纯容器。

## 3. 意图测试

`scripts/UITestPlan.cs` 定义命名用例、共享断言和结果计数。用例按注册顺序执行，同一个计划禁止重名。`intent` 包含 27 个编辑器场景、3 个控件场景和 3 个渲染场景。

| 入口 | 验证范围 |
|---|---|
| `IntentTestRunner.cs` | 场景、实体、层级、撤销重做、多选、脚本、图标、命令面板、Console、材质、Gizmo、纹理、模型检索与缩略图尺寸、标签停靠和运行状态 |
| `WidgetTestCases.cs` 的 `intent.tree_view` | 展开、折叠、清空选择、可见区间、64 位实体 ID 和分支删除 |
| `intent.dock_transfer` | 跨区域移动标签、拒绝无效来源、恢复输入框 ID 与输入内容，重排后按内容 ID 选中 |
| `intent.inspector_row` | 三分量输入、只读模式、布尔开关和无效字段类型 |
| `RenderingTestCases.cs` 的 `intent.pbr_scene` | 默认立方体、平面和方向光，材质同步及六种着色视图 |
| `intent.viewport_pick` | 三种固定画幅、世界空间包围盒、聚焦后中心射线拾取和留白区域排除 |
| `intent.material_color` | 场景颜色回读、滑块同步、撤销重做、HDR 自发光与非法值拒绝 |

控件用例通过 C# 桥接操作原生控件树，在临时面板中运行。结束时回收子树并检查控件总数。视觉与意图用例复用 `EditorTestActions` 的场景操作。报告保留 `hezhou.autotest.v1` 的步骤字段，`path` 是用例名，`success` 是判定结果，失败时 `error` 给出具体原因。

运行：

```powershell
$env:HEZHOU_AUTOTEST='1'
$env:HEZHOU_AUTOTEST_MODE='intent'
$env:HEZHOU_AUTOTEST_DIR='test-results/intent'
engine\target\release\mono_editor_demo.exe --auto-test
```

或者：

```powershell
cd engine
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 -Mode intent -ReportDir test-results/intent
```

### 视觉截图检查

```powershell
cd engine
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode visual -ReportDir test-results/visual

python scripts/check_visual.py test-results/visual
```

产物：

```text
test-results/visual/visual/
├── 01_rotation_script_binding.png
├── 02_console.png
├── 03_asset_search.png
├── 04_project_search.png
├── 05_multi_select.png
├── 06_theme_light.png
├── 07_theme_dark.png
├── 08_widget_gallery_dark.png
├── 09_widget_gallery_light.png
├── 10_editor_restored.png
├── …
├── 16_inspector_rows.png
├── 17_hierarchy_drag.png
├── …
├── 32_drag_dock_right.png
├── 33_drag_dock_back.png
├── 34_pbr_scene.png
├── 35_viewport_4_3.png
├── 36_material_color.png
├── 37_pbr_no_grid.png
└── 38_world_normals.png
```

`visual` 模式通过真实编辑器渲染截图，适合验证：

- 脚本绑定后运动标签页是否出现绑定行
- Console 对话框是否越界/被裁剪
- 搜索框是否被 ScrollView 拉伸
- 属性面板 tab / Min-Max 配置行是否溢出
- 多选 Entity 是否同时出现 outline
- 预览是否经过 PBR 实际绘制，切换 4:3 后画幅是否正确
- 修改颜色、隐藏网格、显示世界法线后画面是否按预期变化

`check_visual.py` 校验截图存在、1280x720 尺寸和非空；进一步的人工/AI 检查直接读取 PNG。

### 注册用例

1. 在 `IntentTestRunner.RunAll()` 中调用 `plan.Add("intent.xxx", Method)`。方法返回成功说明，失败时由 `TestCheck.Require`、`TestCheck.Equal` 或 `TestCheck.Near` 抛出异常，执行器记录该步骤并继续运行。
2. 编辑器场景通过 `EditorScript.Test*` 操作。独立控件测试在 `WidgetTestCases.Register` 中复用 `InPanel`，避免写死控件 ID。
3. 需要截图时在 `VisualTestRunner.BuildPlan()` 中调用 `plan.Capture("39_xxx", Setup, 10, VerifyFrame)`，第三个参数是等待帧数，第四个参数可选，用于渲染后校验。同步更新 `check_visual.py` 的文件清单。准备失败或截图出错均记为失败。
4. 增加 C# 文件时，在 `scripts/editor-sources.rsp` 中逐行填写相对 `scripts/` 的文件名。完整编译、热重载和打包使用同一份清单。
5. 运行对应模式，核对 `report.json`、`summary.txt`。故障定位可结合 `errors[]`、`ui_tree.txt`、`final.png` 和 `traces/`。

## 4. DFX 关联

- `TestTelemetry` 采集 C# `Warn/Error/Fatal`，写入 report。
- `Log.Error` 同时写入 DFX 文件日志和测试报告。
- `UI.DebugDumpTree()` 输出完整 UI 树，供失败定位。
- `UI.CaptureScreenshotToFile()` 采集步骤/最终截图。
- `ui_simulate_click_at` 走完整 TouchBegin → hit_test → gesture → TouchEnd 事件链。
- Rust 主循环检测 `DONE` 后退出并保存 trace。
