# Hezhou 1.1.0

本版将 Luma UI 接入编辑器工作区，加入「层岩谷」体素沙盒模板，并开放本机 MCP 操作接口。你可以在编辑器中搭建场景、试玩、撤销修改，再把工程导出为独立游戏。

## 安装

- **Windows x64** 推荐下载 [MSI 安装包](https://github.com/MoonRiverHeart/hezhou/releases/download/v1.1.0/HezhouEditor-1.1.0.msi)。安装后从开始菜单启动 **Hezhou Editor**。
- **Windows MSIX** 可选用 [MSIX 安装包](https://github.com/MoonRiverHeart/hezhou/releases/download/v1.1.0/HezhouEditor-1.1.0.msix)。该包使用自签名证书。选择此方式时，请先核实并信任同一发布页的 `HezhouEditor.cer`。使用 MSI 无需此证书。
- **Linux amd64** 下载 [DEB 安装包](https://github.com/MoonRiverHeart/hezhou/releases/download/v1.1.0/hezhou-editor_1.1.0_amd64.deb)，运行 `sudo apt install ./hezhou-editor_1.1.0_amd64.deb`，然后执行 `hezhou-editor`。

需要支持 Vulkan 的显卡驱动。附件中的两个 third-person-player 压缩包是独立的第三人称示例。另有[层岩谷 Windows 游戏](https://github.com/MoonRiverHeart/hezhou/releases/tag/strata-valley-v1.0.0)可供试玩。

## 从新建工程到导出

1. 选择「新建项目」中的「层岩谷 · 体素沙盒」，点击方块并按 F 聚焦。
2. 在属性检查器中选择材料，使用「贴面搭建」或「移除」。Ctrl+Z 和 Ctrl+Y 可撤销和重做。
3. 点击运行进入第一人称，按 Esc 返回编辑状态。按 Ctrl+S 保存，然后点击「保存并构建」。

## 主要变化

- 工作区共用 Luma UI 的文字排版、树视图、停靠布局、属性检查器和素材网格。编辑器与 Player 共用场景渲染逻辑。
- 体素世界采用区块增量网格，支持采集、合成、碰撞、搭建和存读档。当前模板为 64 × 32 × 64 的单人世界，尚无无限区块流送或多人同步。
- MCP 默认关闭。使用 `--ai` 可在本机查询场景、检查编辑冲突、批量搭建、截图、试玩和导出。只连接可信客户端，先在独立工作区测试。
- 修复工程重开、脚本实例回收、撤销历史、相机状态和 Linux Player 加载随包 Mono 等问题。

## 从 1.0.x 升级

建议先备份工程。项目文件可包含新的可选 `voxel` 数据，体素工程请使用 1.1.0 或更高版本保存。自定义原生或 C# 绑定应按本版 360 字段的 FFI 契约一起重新编译。使用旧版 MSIX 时，请核对本版证书。

[体素与 AI 操作指南](https://github.com/MoonRiverHeart/hezhou/blob/v1.1.0/docs/VOXEL_WORKFLOW.md) · [Luma UI 与验证指南](https://github.com/MoonRiverHeart/hezhou/blob/v1.1.0/docs/LUMA_UI.md) · [查看完整变更](https://github.com/MoonRiverHeart/hezhou/compare/v1.0.2...v1.1.0)
