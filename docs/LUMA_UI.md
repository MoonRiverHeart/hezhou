# 在 Hezhou 中共用 Luma UI

Hezhou 继续管理工程、场景、实体、脚本、Dock 和游戏预览。编辑器沿用 C# 的
`UI.Create*` API 和 Rust 的 `WidgetTree`。Luma UI 负责可在不同宿主复用的
控件绘制和交互计算，不创建第二个窗口。

## 源码布局

这份源码使用同级路径依赖。一起解压两个目录，保留目录名。配套 Luma UI
提交为 `887f262350cfeb746a5e42727a5e0e435a42efd3`，包含新增的
`luma_ui::controls`，旧版 0.1.3 不包含此接口。

```text
workspace/
  hezhou/engine/Cargo.toml
  luma-ui/Cargo.toml
```

[工作区依赖](../engine/Cargo.toml) 关闭了 Luma 默认的 desktop 功能。
[hezhou-ui](../engine/ui/Cargo.toml) 从工作区继承依赖，其他引擎模块无需直接
依赖 Luma。两边可以独立构建和运行测试。如果只检出 Hezhou，需先将配套
Luma 源码放到同级目录。将两个提交发布到远端后，也可以把工作区的路径依赖
改为指向该提交的 Git 依赖，保留 `default-features = false`。

## 控件分工

| 控件 | Luma 复用范围 | Hezhou 保留的行为 |
| --- | --- | --- |
| Button | 常态、悬停和按下的颜色选择 | 主次按钮、透明度、自定义背景、文本和点击回调 |
| Checkbox | 方框、勾线和标签区域 | 状态、文字排版和变更回调 |
| Slider | 轨道、圆形滑块、拖动位置映射 | 取值范围、步长、拖动捕获、滚轮和变更回调 |
| InputField | 焦点、悬停和常态边框及底色 | 字体、选区、光标、编辑及输入回调 |
| ScrollView | 滚动条轨道、抓取位置、拖动换算和绘制 | 子控件排列、裁剪、事件路由和偏移回调 |

[适配层](../engine/ui/src/luma.rs) 把 Hezhou 语义色转换为 Luma 的 sRGB 颜色。
控件用局部逻辑坐标计算，`ScaledCanvas` 把圆角矩形和线段写入 Hezhou
Canvas，父级偏移由 WidgetTree 添加。文字继续使用 Hezhou 的字体图集。
Vulkan 优先使用 UNORM 交换链，窗口截图按实际图像格式处理红蓝通道。
场景预览仍使用原来的离屏纹理。

扩展控件时，共用的几何、绘制和交互计算放入 Luma 的 `src/controls.rs`，
避免在两套画布中分别维护。Hezhou 特有的布局、焦点、脚本状态与命令保留在
`engine/ui` 和 `engine/scripts`。C# 变更通知通过待处理队列在树锁释放后触发。

## 验证

遵循 [平台依赖说明](PLATFORM_SUPPORT_1_0.md) 安装 Rust、Mono、Vulkan 和
窗口系统依赖。从上述 workspace 目录执行以下命令。

```sh
cd luma-ui
cargo test --locked --no-default-features
cd ../hezhou/engine
cargo test -p hezhou-ui -p hezhou-rhi-vulkan
python3 scripts/check_ffi_contract.py
cargo build -p hezhou-dfx
cargo build --features mono --bin mono_editor_demo
```

按仓库的 [Mono 构建脚本](../engine/scripts/build_mono.ps1) 用 mcs 编译
`scripts/bin/Mono/EditorScript.dll`。运行开发版时，在可执行文件旁放置
`fonts/HarmonyOS_Sans_SC.ttf`，并确保系统能加载 hezhou_dfx 动态库。
安装包仍通过原有启动器打开。

- 编辑器中按 Ctrl+Shift+P，滚动到底部后搜索「纹理页停靠」。匹配项应出现在
  列表顶部。清空输入后应恢复所有命令。Esc 关闭面板。
- 在命令面板中选择「控件画廊」，切换深浅主题，检查输入框、滑块和复选框。
- 滚动资产列表时相机应保持不动。拖动滑块移出控件后松开，移动鼠标不应再改值。
- 通过 `scripts/run_autotest.ps1 -Mode intent` 和 `-Mode visual` 运行完整编辑器检查。
  视觉脚本自动校验截图数量、格式和尺寸，颜色和布局需要查看截图确认。
