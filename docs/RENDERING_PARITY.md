# 视口、材质与编辑器对照

以 [Hezhou 855b17b](https://github.com/MoonRiverHeart/hezhou/commit/855b17b549e3c18f2427a6c3f4822b3b45074eb4) 为改造前基线。本轮对照 Unity、Godot 和 Unreal 的常见编辑操作。对照依据是各引擎文档，数据来自 Hezhou 自身测试，未对三个商业或开源引擎做横向帧率测试。

## 编辑流程

1. 新建场景即显示蓝色立方体、地面和方向光。编辑器默认使用 PBR Medium，运行时隐藏编辑网格。
2. 在项目层级或视口点选。按 F 聚焦，Ctrl 点选增减选择，Shift 在树中范围选择。拖动视口环绕，Shift 拖动平移，滚轮缩放。选中视口时按 G 切换网格，Ctrl+G 循环操作轴模式。
3. 视口标题栏可切换画幅、朝向和着色模式。点「复位」回到初始机位。画幅和网格偏好随工作区保存。窄栏优先保留画幅和朝向，拉宽可显示完整工具。
4. 底栏选择模型创建实体。在属性检查器的「渲染」页改基色、透明度、自发光、金属度和粗糙度。在纹理页点击缩略图应用基色贴图，可清除、撤销和重做。纹理加载失败时保留之前的绑定。

## 功能对照

| 常用能力 | 参考入口 | 基线缺口与本轮交付 | 尚未覆盖或限制 |
| --- | --- | --- | --- |
| 场景导航 | Unity Scene View、Godot 3D 视口、Unreal Level Viewport | 统一环绕相机、相机相对平移、复位、按选中实体世界包围盒聚焦。修正 Player 初始角度与跟随相机的父级变换 | 正视、右视、俯视使用透视投影。仍需正交投影和多视口 |
| 画幅和交互 | Unity Game View 画幅、Godot 摄像机预览 | 原先预览图和指针坐标各自计算。Luma 统一自适应、16:9、4:3、1:1、留边、DPI、命中和投影。Vulkan 按当帧内容尺寸分配附件 | 暂无设备预设库和安全区域覆盖 |
| 拾取、网格和操作轴 | 三者的选择工具、平移、旋转、缩放 | 基础网格与 OBJ 共用真实三角形和世界变换。操作轴对应屏幕投影，网格按世界位置、深度和距离渐隐，支持隐藏 | 未加载网格仍有回退。旋转仍有限制，缺少完整三轴旋转环和步长吸附 |
| 调试着色 | Unreal View Modes、Unity Scene View 绘制模式、Godot Debug Draw | 新增光照、基色、世界法线、金属度、粗糙度、阴影。调试视图切到 PBR 光栅路径 | 暂无线框叠加、过绘制和着色复杂度视图。基色模式只显示材质基色 |
| 光照与后处理 | Godot Environment、Unity 光照与后处理、Unreal 光照视图 | 在已有 PBR、阴影、色调映射和 Bloom 基础上修正光向、级联分配、天空和地面。修复高画质反复切换时旧 Bloom 资源未释放的问题 | 未覆盖多光源独立阴影、完整实时 GI、SSR 和时域抗锯齿 |
| 材质与透明 | Unity Standard Shader、Godot StandardMaterial3D、Unreal Blend Modes | 静态 PBR 支持透明度分队列、深度遮挡、由远及近混合和自发光。透明实体接收阴影且不投射实心阴影 | 以实体原点排序，交叉三角形可能排序不准。蒙皮网格仍按不透明处理。无顺序无关透明 |
| 纹理与打包 | 三者的资源浏览器和材质槽 | 连接纹理页、材质组件、Vulkan 上传及已打包 Player 路径映射。相同文件复用 GPU 图像，缺失文件可在修复后重试 | 当前重点是基色槽，法线和金属粗糙度贴图还需完整接入。已加载文件原地修改不会自动刷新，GPU 纹理缓存随渲染器释放 |
| 光线追踪 | Unreal 路径追踪预览、Godot 和 Unity 的光照预览工作流 | 计算着色器使用场景几何、材质、纹理、灯光和天空。相机变化重置累积并复用 BVH，实例变化刷新场景快照 | 属于软件求交的计算管线。动态蒙皮、打包纹理和各条光栅路径的一致性还需扩展验证 |
| 项目和资产 | Unity Hierarchy / Project、Godot Scene / FileSystem、Unreal Outliner / Content Browser | 项目树补充图标、分组计数、筛选和快捷入口。停靠与浮动面板复用资产浏览器，支持缩放、搜索、滚动和七种内置模型预览 | 外部模型暂用图标，未提供后台缩略图烘焙 |
| 属性与文本 | Unity Inspector、Godot Inspector、Unreal Details | Luma 统一分组、字段校验、空选中提示、颜色编辑、字体回退、测量、换行、字素边界、命中及选区。引擎保留实体、脚本和撤销语义 | 字形逐字符栅格化，未实现完整复杂文字塑形与双向排版。脚本和对话框仍由 Hezhou 组合 |

## 验证与性能

从 `engine/` 执行。平台工具和依赖见[构建指南](LUMA_UI.md)。

```sh
python3 scripts/verify.py contract rust gpu
python3 scripts/verify.py intent visual
python3 scripts/verify.py text
cargo run --release -p hezhou-ui --example text_profile
cargo run --release -p hezhou-ui --example panel_profile
```

- [文本基准](../engine/ui/examples/text_profile.rs)在 1280×720、16 像素、HarmonyOS Sans SC 条件下，使用 10 种中英文标签组成 100 项。预热 20 轮，统计 200 轮的测量及顶点生成时间。冷启动含新图集、字体解析和这组字形的准备，不含读文件、整套编辑器启动或 GPU 上传。
- [面板基准](../engine/ui/examples/panel_profile.rs)测量固定视口的布局、字形准备、绘制命令和顶点生成。分别比较 50 与 10,000 项，断言屏外数据增长时顶点和批次数不变。不计创建节点、全量筛选、重新导入和 Vulkan 提交。
- [文本回归](../engine/ui/tests/luma_typography.rs)检查相同文本共享布局、第二帧图集版本不变、其他字号未被提前光栅化，以及长文档只提交可见行。可用 `python3 scripts/verify.py text --text-budget-us 1000` 在固定机器上执行 P95 门禁。数值是可调整的微秒预算，跨设备默认只检查结构约束。
- [画面检查](../engine/scripts/check_visual.py)校验 38 张截图的完整性、关键操作差异，并检查最后五帧的蓝色物体、4:3 留白、橙色材质、网格切换和世界法线。另有 GPU 回读测试，覆盖混色、遮挡、纹理重试、光追累积、当前帧预览和图集合成。
- 自动化模式在隔离工程中执行启动自检。普通打开、单次截图和热重载跳过模板创建与样例导出。验证工具按套件保存原始日志和 `results.json`。测试异常计入失败。

## Linux 复测记录

测试机为四核配额的 Linux 云环境。使用 Xvfb、Mesa Lavapipe 和 Mono。Cargo 仅为本机非标准 Mono 安装目录适配了 `wrapped_mono` 的构建路径，Luma 从仓库固定提交获取。以下数值取三次独立运行各统计量的中位数，均为 CPU 微秒。Dev 对照使用同一测试负载和构建配置，前一版直接使用 fontdue，新版使用 Luma 和布局缓存。Release 只列出当前路径。

| 测试项 | 中位耗时 | P95 | 顶点 | 批次 |
| --- | ---: | ---: | ---: | ---: |
| 100 条文本，Dev 迁移前 | 1,494.88 | 2,006.00 | 5,640 | 1 |
| 100 条文本，Dev 迁移后 | 349.79 | 565.78 | 5,640 | 1 |
| 100 条文本，Release | 35.26 | 75.84 | 5,640 | 1 |
| 项目树 50 项，Release | 39.42 | 52.10 | 1,950 | 2 |
| 项目树 10,000 项，Release | 39.42 | 84.20 | 1,950 | 2 |
| 资产网格 50 项，Release | 40.67 | 72.20 | 5,982 | 3 |
| 资产网格 10,000 项，Release | 40.10 | 62.76 | 5,982 | 3 |

文本样本的 Dev 中位耗时下降约 76.6%。冷启动阶段从 3,103.52 毫秒降到 16.65 毫秒。这组样本首次需上传 44,676 字节，再次绘制未产生图集增量。全编辑器还会预热常用字符并加入图标和缩略图。为预览控件单独登记 ID 后，10,000 项项目树的中位耗时从 84.77 微秒降到 39.42 微秒。全量导入、节点创建和检索性能需单独评估。

同一套 38 个画面用例在调试构建下运行了 575 帧。优化截图 PNG 编码并减少控件扫描后，一轮用时 28.39 秒，平均每帧 48.92 毫秒，最慢 346.35 毫秒，有 5 帧超过 250 毫秒。此前一轮相同用例平均 76.27 毫秒，37 帧超过 250 毫秒。统计包含同步截图、切场景和脚本操作，受云环境调度影响。未在独立 GPU 或 Windows 驱动上测量持续帧率，不能据此保证 60 FPS。

## 对照资料

- Unity 6 的[场景导航](https://docs.unity3d.com/6000.0/Documentation/Manual/SceneViewNavigation.html)、[游戏视图](https://docs.unity3d.com/6000.0/Documentation/Manual/GameView.html)和[材质渲染模式](https://docs.unity3d.com/6000.0/Documentation/Manual/StandardShaderMaterialParameterRenderingMode.html)。
- Godot 官方稳定分支的[三维编辑](https://github.com/godotengine/godot-docs/blob/stable/tutorials/3d/introduction_to_3d.rst)、[标准材质](https://github.com/godotengine/godot-docs/blob/stable/tutorials/3d/standard_material_3d.rst)和[环境与后处理](https://github.com/godotengine/godot-docs/blob/stable/tutorials/3d/environment_and_post_processing.rst)。
- Unreal Engine 的[视口控制](https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine)、[视图模式](https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-modes-in-unreal-engine)和[材质混合模式](https://dev.epicgames.com/documentation/en-us/unreal-engine/material-blend-modes-in-unreal-engine)。
