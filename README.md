# Hezhou Engine

> 引擎版本见 [engine/Cargo.toml](engine/Cargo.toml) 的 `workspace.package.version`。

[下载 Hezhou 编辑器](https://github.com/MoonRiverHeart/hezhou/releases/latest) · [1.1.0 更新与升级指南](RELEASE_NOTES_1.1.0.md) · [安装与入门](docs/GETTING_STARTED_1_0.md)

Windows x64 请选择 `.msi`，安装后从开始菜单打开 **Hezhou Editor**。Linux amd64 请选择 `.deb`。两个系统均需支持 Vulkan 的显卡驱动。想直接试玩层岩谷，请下载[独立的 Windows 游戏](https://github.com/MoonRiverHeart/hezhou/releases/tag/strata-valley-v1.0.0)。

## 星灯岛与像素关卡编辑器

使用 [1.2.1 开发版](RELEASE_NOTES_1.2.1.md) 编辑器，在「文件 → 新建项目」选择「星灯岛 · 像素 2D 闯关」。从底部图块面板选择笔刷，在场景里拖绘，用右侧检查器调整跳力、排列关卡、试玩或构建独立游戏。详见[关卡制作与 AI 回放指南](docs/PIXEL_WORKFLOW.md)。已发布的 v1.1.0 安装包尚未包含此模板。

## 层岩谷与 AI 编辑器

在「新建项目」中选择「层岩谷 · 体素沙盒」。点选地形、编辑方块，按运行进入第一人称试玩。独立游戏支持采集、合成、搭建和存档。

编辑器以 `--ai --ai-port 37631 --ai-workspace <工作区绝对路径>` 启动时，可通过本机 MCP 使用同一场景和构建流程。[体素沙盒与 AI 操作指南](docs/VOXEL_WORKFLOW.md)包含工具调用、故障复现、回归命令和支持范围。

## 共用 Luma UI

编辑器使用 [Luma Retained](https://github.com/MoonRiverHeart/luma-ui/tree/main/retained) 管理控件树、主题与动效、文字排版、输入分发、停靠、属性检查器、资源浏览、菜单和对话框。Ctrl+Shift+P 打开命令面板，输入名称或快捷键即可查找操作。Cargo 会获取固定版本的 Luma UI。工程、实体、脚本和撤销由 Hezhou 管理，编辑器与 Player 共用帧调度和渲染准备逻辑。

[架构与验证指南](docs/LUMA_UI.md)介绍模块边界、版本、工作台和回归测试。在 `engine/` 中运行 `python3 scripts/verify.py contract` 即可先检查 Rust 与 C# 接口。

[视口与材质对照](docs/RENDERING_PARITY.md)列出 Unity、Godot、Unreal 常用能力、当前实现、未覆盖场景和性能复测方法。

## 文档入口

| 文档 | 内容 |
|---|---|
| [docs/GETTING_STARTED_1_0.md](docs/GETTING_STARTED_1_0.md) | 安装（MSI/MSIX/DEB）→ 启动编辑器 → 模板新建工程 → 场景/PBR/材质 → Build Settings → 导出/运行 Player → 诊断包 |
| [docs/PLATFORM_SUPPORT_1_0.md](docs/PLATFORM_SUPPORT_1_0.md) | Windows/Linux 发布支持；macOS/Android/Web 未实现；HarmonyOS 实验；构建依赖与限制 |
| [docs/API_STABILITY_1_0.md](docs/API_STABILITY_1_0.md) | `Hezhou.Engine`/UI/FFI 稳定性、FfiContext/PlayerCSharpContext 追加规则、格式版本与弃用流程 |
| [docs/1.0_RELEASE_CHECKLIST.md](docs/1.0_RELEASE_CHECKLIST.md) | 1.0 发版门禁（版本/CI/双平台安装包/Player/soak/perf/诊断/回滚/已知问题） |
| [docs/DIAGNOSTICS_1_0.md](docs/DIAGNOSTICS_1_0.md) | 诊断包导出（日志/崩溃/系统/工程/Player，脱敏 + zip） |
| [docs/SOAK_TEST_1_0.md](docs/SOAK_TEST_1_0.md) | 长时间稳定性 soak（60s/300s/1800s，RSS/帧时间报告） |
| [docs/PERF_BASELINE_0_3.md](docs/PERF_BASELINE_0_3.md) | headless 性能基线门禁（ECS/物理/动画/音频/资产） |
| [docs/PROJECT_PLAN.md](docs/PROJECT_PLAN.md) | 路线图、阶段目标、当前进度 |
| [engine/scripts/CSHARP_ENGINE_API_0_3.md](engine/scripts/CSHARP_ENGINE_API_0_3.md) | C# `Hezhou.Engine` 类型表与示例 |

## 概述

Hezhou是一个跨平台游戏引擎，支持Rust原生代码和C#脚本（通过Mono JIT或NativeAOT）。以下是所有演示程序及其功能说明。

## Demo程序列表

### 基础演示

#### `engine_demo`
基础引擎功能演示，展示核心引擎架构和初始化流程。

#### `glfw_demo`
GLFW窗口系统演示，测试窗口创建、事件处理和输入系统。

#### `triangle_demo`
基础三角形渲染演示，展示RHI抽象层的基本使用。

### Vulkan渲染演示

#### `vulkan_triangle_demo`
Vulkan原生渲染三角形，展示底层Vulkan API的使用。

#### `vulkan_render_demo`
完整的Vulkan渲染管线演示，包括：
- Swapchain创建和管理
- 渲染通道配置
- 管线状态对象
- 缓冲区管理

#### `ui_vulkan_demo`
![ui_vulkan_demo](docs/ui_vulkan_demo.png)

UI系统与Vulkan渲染集成演示，展示：
- UI布局系统
- 文本渲染
- Vulkan后端渲染

### Mono JIT脚本演示

#### `mono_rotation_demo`
**控制台模式**，测试Mono JIT脚本执行：
- 无渲染窗口，纯控制台输出
- C#脚本计算旋转角度
- 测试Mono运行时初始化

运行命令：
```bash
cd engine
cargo run --bin mono_rotation_demo --features mono
```

#### `mono_triangle_demo`
**Vulkan渲染 + Mono JIT**，展示：
- 旋转三角形渲染
- C#脚本驱动旋转逻辑
- **支持热重载**：按 `R` 键重新编译C#脚本并立即生效

运行命令：
```bash
cd engine
cargo run --bin mono_triangle_demo --features mono
```

热重载测试：
1. 运行demo
2. 修改 `engine/scripts/RotationScript.cs` 中的 `_rotationSpeed`
3. 在窗口中按 `R` 键
4. 观察旋转速度立即改变

#### `mono_hot_reload_test`

安装 Mono SDK，确保命令行能找到 `mcs`（Windows 为 `mcs.bat`），再从仓库根目录运行。

```bash
cd engine
cargo run -p hezhou-examples --bin mono_hot_reload_test --features mono
```

测试在独立临时目录编译两版 C# DLL，使用编辑器的 `MonoUIExecutor` 在同一 Mono 域中热重载。
同一方法 `UpdateRotation(0.5)` 在重载前返回 45°，重载后返回 90°。
测试保留工程中的源码和现有 DLL。缺少编译器、编译或加载失败、计算结果不符时，进程以非零状态退出。

#### `mono_ui_demo`
**UI系统 + Mono JIT**，展示：
- UI组件创建（Button、Label、Panel等）
- C#脚本驱动UI逻辑
- 基础交互功能

运行命令：
```bash
cd engine
cargo run --bin mono_ui_demo --features mono
```

#### `mono_ui_thunk_demo`
**UI系统 + Thunk回调机制**，展示：
- VStack/HStack布局容器
- C#创建widgets，Rust计算布局
- **Thunk回调**：C#按钮点击回调通过Thunk机制传递到Rust
- 窗口resize触发布局更新

运行命令：
```bash
cd engine
cargo run --bin mono_ui_thunk_demo --features mono
```

#### `mono_editor_demo`
![mono_editor_demo](docs/mono_editor_demo.png)

**游戏编辑器演示**，完整编辑器UI：
- **窗口尺寸**：1280x720
- **布局结构**：
  - 顶部工具栏（40px）：新建/打开/保存/运行/编辑器按钮
  - 左侧项目树（250px）：项目结构导航，支持双击打开文件
  - 左下资产管理（200px）：资源列表
  - 中央预览区：游戏预览窗口，支持Entity拾取
  - 右侧属性面板（250px）：属性编辑器，显示选中Entity信息
  - 底部状态栏（30px）：FPS显示
- **Entity系统**：
  - Scene管理（create/destroy/create_cube）
  - GameState切换：Editing(橙色边框), Running(蓝色边框), Paused
  - Entity Transform：position/rotation/scale
  - 运行模式下立方体自动旋转
- **Entity拾取**：
  - Editing模式：点击预览窗拾取Entity，显示橘色高亮边框
  - 属性面板显示Entity ID、位置、旋转(欧拉角)、缩放
  - ESC取消选中
- **摄像机控制**：
  - Running模式：鼠标拖拽旋转视角，方向键移动摄像机
  - 方向键基于摄像机坐标系（跟随视角旋转）
  - ESC退出控制模式
- **脚本编辑器**：
  - 点击"编辑器"按钮打开脚本编辑器
  - 显示行号（可选功能）
  - Hot Reload按钮
- **动态布局**：窗口resize自动重新计算布局
- **Trace记录**：运行时记录性能trace到 `traces/trace_latest.json`

运行命令：
```bash
cd engine
cargo run --bin mono_editor_demo --features mono --release
```

核心功能：
- Entity选中outline渲染（几何放大+背面剔除）
- 方向键摄像机移动公式：
  ```
  forward向量（摄像机前方）: (sin(yaw), 0, -cos(yaw))
  right向量（摄像机右侧）: (cos(yaw), 0, sin(yaw))
  UP前进 += forward, DOWN后退 -= forward
  LEFT左移 -= right, RIGHT右移 += right
  ```

### NativeAOT演示

#### `rotation_demo`
**NativeAOT高性能版本**，展示：
- 预编译C#为原生代码
- 直接函数指针调用（无JIT开销）
- 最高执行性能

运行命令：
```bash
cd engine
cargo run --bin rotation_demo --features native-aot
```

### 性能分析工具

#### `trace_viewer_demo`
![trace_viewer_demo](docs/trace_viewer_demo.png)

**Trace泳道图查看器**，用于分析性能：
- 加载 `traces/trace_latest.json` 文件
- 显示Frame和DrawFrame的泳道图
- 时间轴可视化
- 帮助定位性能瓶颈

运行命令：
```bash
cd engine
cargo run --bin trace_viewer_demo --release
```

### 开发工具

#### `screenshot_demo`
![screenshot_demo](docs/screenshot_demo.png)

**截图工具**，用于UI调试和问题记录：
- 按 **S键** 截取当前窗口画面
- 截图自动保存到 `screenshots/screenshot_YYYYMMDD_HHMMSS.png`
- 简洁的UI界面：标题、截图按钮、状态显示
- 实时显示截图保存路径

运行命令：
```bash
cd engine
cargo run --bin screenshot_demo --release
```

用途：
- 调试UI布局问题时快速截图记录
- 捕获渲染问题现场
- 保存测试结果对比

## 运行要求

### Mono JIT版本
需要安装Mono SDK：https://www.mono-project.com/download/stable/
- Mono编译器 `mcs` 用于编译C#脚本
- Mono运行时加载DLL

### NativeAOT版本
需要安装.NET 8 SDK：https://dotnet.microsoft.com/download
- 使用 `dotnet publish` 预编译为原生DLL

### Vulkan
需要Vulkan驱动支持，大多数现代GPU都支持。

## 测试与自动化

### 分层测试

```powershell
cd engine
powershell -ExecutionPolicy Bypass -File scripts/run_tests.ps1 -Offline
```

包含：
- Rust UT / 集成测试
- 确定性 fuzz smoke（畸形工程 JSON）
- FFI 契约检查（Rust FfiContext / C# FfiContext / 编辑器装配 261 字段）
- C# 编译
- 端到端自动点击（random / intent / stress）

### 自动点击 / 意图测试

```powershell
# 随机点击
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode random -Steps 30 -Duration 10 -Seed 42 -ReportDir test-results/random

# 意图测试（新场景/实体/层级/撤销/多选/Console/运行暂停）
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode intent -ReportDir test-results/intent

# 压力模式
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode stress -Duration 8 -Interval 0.1 -ReportDir test-results/stress

# 关键 UI 视觉截图
powershell -ExecutionPolicy Bypass -File scripts/run_autotest.ps1 `
  -Mode visual -ReportDir test-results/visual
python scripts/check_visual.py test-results/visual
```

报告产物：

```text
test-results/<mode>/
├── report.json     # 步骤/性能/错误结构化报告
├── summary.txt     # 摘要
├── ui_tree.txt     # 完整 UI 树
├── final.png       # 最终截图
└── DONE            # Rust 主循环退出信号
```

同时保存 `traces/trace_*.json` 和定期 `screenshots/step_*.png`。

### Fuzz

```powershell
cd engine/fuzz
cargo +nightly fuzz run project_json -- -max_total_time=60
```

不依赖 nightly 的快速回归：

```powershell
cd engine
cargo test -p hezhou-core --offline project_fuzz_smoke
```

### 手册

- [AI 意图测试与自动化点击](engine/docs/ai_intent_testing.md)

## DFX日志系统

所有demo使用统一的DFX日志系统：
- **日志格式**：`[时间][级别][线程ID][模块] 消息`
- **日志文件**：`logs/hezhou_YYYY-MM-DD.log`
- **日志级别**：Trace(0), Debug(1), Info(2), Warn(3), Error(4), Fatal(5)

### 运行目录
必须在 `engine/` 目录下运行，否则日志路径不正确。

## 项目结构

```
hezhou/
├── engine/
│   ├── core/           # 核心引擎
│   ├── platform/       # 平台抽象层（GLFW）
│   ├── rhi/            # 渲染硬件接口抽象
│   ├── rhi-vulkan/     # Vulkan实现
│   ├── ui/             # UI系统
│   ├── scripting/      # 脚本系统（Mono/NativeAOT）
│   ├── dfx/            # DFX日志和诊断系统
│   ├── geometry/       # 几何数学库
│   ├── scripts/        # C#脚本源码
│   │   ├── RotationScript.cs
│   │   ├── EditorScript.cs
│   │   ├── UI.cs
│   │   └── DFX.cs
│   ├── examples/       # Demo程序
│   │   └── src/
│   │       ├── mono_editor_demo.rs
│   │       ├── trace_viewer_demo.rs
│   │       └── ... (其他demo)
│   ├── logs/           # 日志输出（运行时生成）
│   └── traces/         # Trace文件（运行时生成）
└── README.md
```

## 常见问题

### Mono/.NET 8不兼容
- .NET 8编译的DLL在Mono中加载时方法数为0
- **解决方案**：使用Mono编译器 `mcs` 编译Mono版本

### wrapped_mono方法查找问题
- `mono_class_get_method_from_name` 可能返回null
- **解决方案**：遍历方法列表匹配名称

### Vulkan管线viewport固定问题
- Pipeline viewport stuck at initial size, ignoring `cmd_set_viewport()`
- **解决方案**：添加 `p_dynamic_state` for VIEWPORT and SCISSOR
- **示例**：
  ```rust
  p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
      dynamic_state_count: 2,
      p_dynamic_states: &[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR],
      ..Default::default()
  },
  ```

### 程序卡死
- Logger文件输出使用 `unwrap()` 可能导致panic
- 已修复为错误处理模式，使用append + flush防止丢失日志

### 热重载流程
1. 用户修改C#脚本
2. 在demo窗口按 `R` 键
3. Rust调用 `build_mono.ps1` 重新编译
4. Rust调用 `executor.reload()` 卸载旧assembly，加载新的
5. Rust调用 `ResetAll()` 重新初始化静态变量
6. 新配置立即生效