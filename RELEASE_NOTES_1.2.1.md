# Hezhou 1.2.1

## Luma UI 工作区

- 编辑器和 Player 共用同一版 Luma UI。树、停靠、检查器、菜单、文字编辑、文件浏览器和对话框使用 [Luma Retained](https://github.com/MoonRiverHeart/luma-ui/tree/7e9e56babb4569816f3bf73246033298c90df2d9/retained) 控件。
- 顶部集中放置运行和暂停按钮。窗口变窄时次要操作可从「命令」进入。按 Ctrl+Shift+P 可直接搜索，只有一项匹配时按 Enter 执行，Esc 退出。
- 新工作区给场景更多空间，状态栏单独占位。像素关卡与体素检查器中的同级操作等宽，窄栏会自动换行。已有工程保留原停靠比例，可从命令面板选择「重置 Dock 布局」查看新布局。
- Luma 在绘制前就地平移命令，缩略图按需解码。编辑器的 Vulkan 后端共用圆角填充与描边的弧线采样。

## 安装

Windows x64 请从开发构建的 `hezhou-editor-windows-msi` 下载并解压 `HezhouEditor-1.2.1.msi`。开发用 MSIX 是自签名包，未配置信任的电脑可能出现 0x800B010A。MSI 使用独立的安装路径，不要求导入 MSIX 证书。此版本扩展了脚本接口，请同时更新原生程序和随包的 EditorScript.dll。

像素闯关的关卡编辑和试玩步骤见 [1.2.0 说明](RELEASE_NOTES_1.2.0.md)。
