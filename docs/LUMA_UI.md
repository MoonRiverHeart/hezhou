# Hezhou 与 Luma UI

Hezhou 管理工程、实体、组件、脚本、撤销和预览。可复用的交互和几何算法在 [Luma UI 仓库](https://github.com/MoonRiverHeart/luma-ui/tree/main) 维护。编辑器和独立的 [Luma 工作台](https://github.com/MoonRiverHeart/luma-ui/blob/7e9e56babb4569816f3bf73246033298c90df2d9/examples/workbench.rs) 使用相同的树、分栏、标签、属性行与网格模型。工作台可以在没有 Mono 和 Vulkan 的环境运行。

## 依赖和版本

[工作区清单](../engine/Cargo.toml) 固定到 Luma 提交 [7e9e56b](https://github.com/MoonRiverHeart/luma-ui/commit/7e9e56babb4569816f3bf73246033298c90df2d9)，关闭 `desktop` 默认功能，启用 `color-glyphs`。单独克隆 Hezhou 即可构建。Cargo 首次构建需要联网下载该版本。共同开发两个仓库时，可从 `hezhou/engine` 临时使用本地源码。

```sh
cargo --config 'patch."https://github.com/MoonRiverHeart/luma-ui.git".luma-ui.path="../../luma-ui"' \
      --config 'patch."https://github.com/MoonRiverHeart/luma-ui.git".luma-retained.path="../../luma-ui/retained"' \
      test -p hezhou-ui
```

新增通用接口时，先在 Luma 中实现、测试并提交到对应仓库，再修改 Hezhou 的 `rev`，验证使用 Git 版本时也能通过。工作区内只有 `hezhou-ui` 直接依赖 Luma。

## 编辑器和 Player 的分工

`hezhou-ui` 重新导出 [luma-retained](https://github.com/MoonRiverHeart/luma-ui/blob/7e9e56babb4569816f3bf73246033298c90df2d9/retained/src/lib.rs) 的保留模式 API。控件树、基础控件、树和网格、检查器、对话框、文件浏览器、输入编辑、图集缓存、语义主题、布局与分层绘制列表都由 Luma 提供。Hezhou 负责项目与场景绑定、字体和图标资源、三维模型缩略图、平台输入转换以及 Vulkan 提交。像素关卡的 HUD 使用同一提交的即时模式 API。

- `toolbar::layout` 在窗口变化时按优先级分配两端和居中的操作。主分栏的父面板扣除顶部和状态栏高度。已有布局仍按用户保存的比例恢复。
- 标题和快捷键通过制表符分栏，分别度量和截断。Ctrl+Shift+P 或工具栏的「命令」会聚焦搜索框。只有一个匹配项时可按 Enter 执行，Esc 退出。
- `WidgetTree::render_at` 以统一时钟采样 `ControlMotion`，允许关闭交互动效。每个控件的绘制命令在原向量中平移，避免重复复制文字。图块缩略图在设置时合并相邻同色像素。
- 先派发事件，再释放树锁并调用 `flush_pending_callbacks`。按钮回调、输入变化、全局点击和弹窗操作均经过延迟队列。新的 FFI 字段追加在表末，构建时同时更新原生程序和 `EditorScript.dll`。

## 两个宿主如何组合控件

| 模块 | Luma UI | Hezhou |
| --- | --- | --- |
| `moments`、`MotionMode::Expressive` | 墨水开关、翘板开关、动效调度 | [像素关卡](PIXEL_WORKFLOW.md)的网格与碰撞层、视口命中与按需重绘 |
| `controls` | 语义主题、焦点、基础控件绘制、滑块轨道和滚动条 | 平台输入转换和脚本通知 |
| `FontStack`、`typography`、`TextCache` | 字体回退、字形、测量、对齐、换行、选区和命中 | 字体打包、图集 UV、可见文字的顶点和增量上传 |
| `viewport` | 画幅留白、物理尺寸、图像与指针坐标换算 | 相机姿态、场景拾取、离屏附件和辅助轴 |
| `tree` | 层级、展开、标记、范围选择、视口行和命中 | 将节点键映射到实体、脚本路径及用户数据，同步项目树和场景页 |
| `dock`、`workspace` | 分栏、拖动捕获、折叠状态、窄栏翻页、标签重排与转移、浮窗边界 | 声明工作区，保存布局，迁移控件子树，调整预览 |
| `inspector`、`color_picker` | 分组、空状态、输入校验、只读行为、分量与颜色布局 | 将实体反射、脚本属性和材质映射为属性行，应用多选及撤销 |
| `grid` | 行列几何、可见范围、滚动后指针命中 | 图标、纹理缩略图、模型和材质操作 |

[ScaledCanvas](https://github.com/MoonRiverHeart/luma-ui/blob/7e9e56babb4569816f3bf73246033298c90df2d9/retained/src/luma.rs) 将 Luma 逻辑坐标写入保留模式 Canvas，控件树统一处理父级偏移和嵌套裁剪。复杂控件沿用稳定的控件 ID。跨面板转移纹理页会改变原页面的父节点，保留其子树、文本和回调。收起面板时只改变可见比例，展开比例单独持久化。编辑数字时，减号等中间输入仍显示在控件内，只有可解析的值才进入修改和撤销路径。

资产栏和属性栏给每个标签预留 44 个逻辑像素。宽度不足时，Luma 将标签分成多页，点击两端箭头即可切换。标题绘制、点选、关闭和排序使用同一组索引。Hezhou 以稳定的页面名称保存顺序和活动页，仍可读取旧布局的数字下标。当前只有纹理页支持跨区停靠。

## 从工程到 Player

1. 在开始窗口新建或打开工程，也可以先探索示例。另存为需要指定父目录和新目录名，写入当前场景，不会覆盖同名目录。项目脚本和外部资源需单独复制或导入。
2. 项目树、资产库、预制体、脚本和构建设置随工程目录切换。场景名使用路径区分同名文件。新文档用 `active_scene` 记录编辑文件，构建使用 `start_scene`。在构建设置里更换启动场景不会改变 Ctrl+S 的目标。
3. 在脚本编辑器用 Ctrl+S 保存当前文件，点“重新编译”后加载新程序集。打开工程时不会自动编译项目代码。编译器读取宿主清单和项目 `scripts` 根目录下的 C# 源码，编译成功后才替换工程输出。使用与类型同名的源文件，按 [脚本约定](../engine/scripts/IScriptEntity.cs) 提供实例创建、销毁和更新方法。绑定用短类名，重复名称不会进入绑定下拉框。脚本检查器的源文件修改仅支持可明确匹配的普通浮点字段和数字字面量。
4. 多选时变换栏逐分量显示混合值，写一个分量会保留每个实体的其余分量。材质、脚本和操作轴作用于主实体。停止试玩会恢复编辑快照、选区、历史和实例值。检查器跨热重载恢复的值限于 `[Expose]` 的 `float` 字段。
5. 构建前先保存场景。第三人称模板在 `build.settings.json` 中设置 `third_person_demo`，产品名只控制显示和输出名称。旧示例工程如果依赖产品名开启玩法，需要显式写入 `"third_person_demo": true`。选择“真实构建”会先对暂存包运行 Player 校验，再发布整组产物。空场景保持为空。错误的场景路径、损坏的文件和发布目标冲突会中止构建。

工程保存会检测已加载文件的外部变更。遇到冲突时，先将当前工作另存到新目录，核对两份文件后再合并。工程双文件保存和发布流程支持普通 I/O 错误回滚，尚无掉电恢复日志。升级编辑器时保留用户修改和缺少原始校验记录的文件。

## 文字与性能

编辑器窗口沿用 Hezhou 的事件循环和 Vulkan 合成。所有 Canvas 文字命令使用 Luma 的字体栈和排版。普通标签、截断标题、输入框及多行编辑器共用字素边界和度量。控件提交内容后，[绘制计划](../engine/ui/src/render_plan.rs)只准备出现的文字和字号，避免逐帧遍历所有隐藏文本。启动时保留常用 ASCII 的预热。字形首次写入会使旧布局失效，动态文本超过 256 字节时绕过 512 项的布局缓存。

[图集](https://github.com/MoonRiverHeart/luma-ui/blob/7e9e56babb4569816f3bf73246033298c90df2d9/retained/src/font_atlas/updates.rs)用版本号跟踪修改。新窗口只上传已使用区域，之后按变化范围加一像素采样边界上传。8192 × 8192 RGBA 图集仍预留 256 MiB 的逻辑空间，首次上传缩小不会改变纹理分配上限。项目树按可见行构建画面，预览和弹出控件分别登记，命中和图像分配不扫描每个项目节点。相关测量及已知限制见[视口、材质与编辑器对照](RENDERING_PARITY.md)。

## 引擎和渲染

- [组件池](../engine/core/src/ecs/storage.rs) 以 Rust 类型区分存储，数字类型编号继续用于外部契约。系统可通过 `query`、`query_mut` 和 `query_pair` 借用组件。系统在一帧内请求的增删会在下一帧生效。
- [EntityBundle](../engine/core/src/ecs/bundle.rs) 是新建实体、恢复工程和实例化预制体的共同装配入口。父子世界矩阵由场景计算，渲染、拾取和操作轴使用同一变换。角色与刚体在相同的物理固定步中更新。
- [FrameLoop](../engine/core/src/frame.rs) 按输入、更新、渲染准备、绘制和绘制后处理调度[编辑器](../engine/examples/src/editor/session.rs)与 [Player](../engine/player/src/window_host.rs)。每帧只取一次时间，仿真步长上限为 250 毫秒，性能与测试保留实际间隔。重载、关闭和渲染错误会结束当前帧。
- [UiRenderPlan](../engine/ui/src/render_plan.rs) 先解析裁剪，再按层、纹理和裁剪区组织绘制批次。每个顶点为 8 个 f32，兼容既有着色器。Vulkan 读取绘制计划，并按图集版本增量上传修改区域。光栅化和光追共用[场景提取](../engine/render-pipeline/src/scene_draw.rs)，编辑器与 Player 也共用材质同步。
- [编辑器会话](../engine/examples/src/editor/session.rs) 拥有 Mono 执行器、接口表、窗口和句柄。场景和托管回调只能在注册它们的线程访问。控件回调经待处理队列在树锁释放后调用。编译失败会保留旧程序集。

## 构建和验证

按[平台依赖说明](PLATFORM_SUPPORT_1_0.md)安装 Rust、Mono、Vulkan 和窗口系统依赖。使用 Python 3.10 或更高版本。在 `hezhou/engine` 执行以下命令。

```sh
python3 scripts/verify.py contract
python3 scripts/verify.py rust
python3 scripts/verify.py text
python3 scripts/verify.py intent visual
python3 scripts/verify.py gpu
python3 scripts/verify.py luma --luma ../../luma-ui
```

不传套件名时运行接口与 Rust 测试，`all` 会加入 Luma 自身测试、Vulkan、Player 窗口和编辑器场景。自动化测试在隔离的工作目录运行启动自检，正常启动和热重载跳过自检。只有运行 `luma` 或 `all` 需要 Luma 源码目录。图形测试需要显示环境和 Vulkan 设备，Linux 可用 Xvfb 和 Mesa Lavapipe。可通过 `--cargo-config` 指定 Cargo 配置，`--mcs` 指定 Mono 编译器。每次运行在 `test-results/run-*` 创建独立目录，包含日志与 `results.json`。编辑器用例在独立工程副本里运行，保护开发中的场景和布局。

实际窗口的 Release 验证可在有显示设备的 Linux 主机执行。没有桌面时，可在命令前加 `xvfb-run -a`，并安装 Mesa Vulkan 驱动。窗口测试需要 Mono 编译器及可用的 Vulkan 设备。

```sh
cargo test --release -p hezhou-player --features mono-host --test window_host -- --ignored --test-threads=1
cargo test --release -p hezhou-rhi-vulkan --lib ui_vulkan_renderer::window_tests -- --ignored --test-threads=1
cargo run --release -p hezhou-ui --example text_profile
```

托管脚本清单为 [editor-sources.rsp](../engine/scripts/editor-sources.rsp)。安装包、编译脚本、热重载与测试均使用这份清单。接口表有 363 个字段，更新时同时构建 Rust 程序与 `EditorScript.dll`。用例注册见 [IntentTestRunner](../engine/scripts/IntentTestRunner.cs) 和 [VisualTestRunner](../engine/scripts/VisualTestRunner.cs)。截图检查覆盖文件、尺寸、PNG 完整性、关键操作前后的变化和场景颜色、留白、网格、法线，独立的 [GPU 测试](../engine/rhi-vulkan/tests/ui_frame_gpu.rs) 会读取部分像素验证合成和颜色。没有全屏逐像素基线。

## 兼容性

C# 控件入口及旧工程文件格式保留。Rust 侧 `SplitView` 的比例、边界等状态现在由 Luma 的 `Split` 持有，外部代码请使用 `get_split_ratio`、`set_split_ratio`、`set_min_ratio`、`set_max_ratio`。构造 `RenderContext` 的完整结构体字面量时，须指定 `fallback_model` 或使用默认值。Windows Player 的 Vulkan 退出回收继续沿用原策略，需在实体设备上复测。控件树、菜单、对话框与多行编辑器由 Luma Retained 提供。C# 宿主负责装配界面，处理项目操作和脚本保存。
