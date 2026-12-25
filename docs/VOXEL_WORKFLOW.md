# 层岩谷 • 开发与回归

在「新建项目」中选「层岩谷 · 体素沙盒」。左键选中方块，按 F 聚焦。在「对象」页换材料，用「贴面搭建」沿法线延伸，用「写入」替换，用「移除」挖空。按 Ctrl+S 保存。点击运行试玩，Esc 恢复编辑时的世界、角色与镜头。「保存并构建」会生成独立游戏。

WASD 移动，空格跳跃，Shift 加速，Q 采集，E 放置，1 到 8 选材，C 合成木板，B 合成砖，R 重生。独立游戏还支持左右键、滚轮、F1 帮助、F5 存档和 F9 读档。详见[工程内的操作指南](../engine/templates/voxel-sandbox/README.md)。

## 接入 AI

从仓库根目录进入 `engine`。需要 Rust、Mono 开发包和支持 Vulkan 的桌面环境。Linux 可用以下命令编译，Windows 脚本构建见 [Luma UI 开发指南](LUMA_UI.md)。

```bash
cd engine
cargo build --release -p hezhou-examples --bin mono_editor_demo --features mono,mcp
cargo build --release -p hezhou-player --bin hezhou-player --features standalone,mono-host
mkdir -p scripts/bin/Mono
(cd scripts && mcs -target:library -define:MONO -out:bin/Mono/EditorScript.dll @editor-sources.rsp)
target/release/mono_editor_demo --ai --ai-port 37631 --ai-workspace "$HOME/HezhouLab"
```

把支持 Streamable HTTP 的 MCP 客户端连接到 `http://127.0.0.1:37631/mcp`。服务默认关闭。只对可信本地客户端开放，避免端口转发。工作区请选择专用目录。项目和截图使用它下面的单个名称。工程路径限制无法隔离不可信工程中的脚本。

先用 `tools/list` 发现接口，调用 `editor_status` 核对工程、能力和构建状态。下表给出 `tools/call` 的参数示例。假设刚启动的专用会话允许替换初始场景，且上次读取的修订号为 4。实际调用时必须使用最新返回值。

| 工具 | arguments | 检查 |
| --- | --- | --- |
| `project_from_template` | `{"template_id":"voxel-sandbox","name":"StrataLab","discard_changes":true}` | 新目录必须空缺。切换已有工程前先保存或征得用户允许 |
| `voxel_inspect` | `{"cells":[[0,7,-4]]}` | 读取 mode、revision、avatar 和目标格 |
| `voxel_raycast` | `{"origin":[0.5,18,-3.5],"direction":[0,-1,0]}` | 从上方看向地面，种子 117 在此命中 y=6 |
| `voxel_edit` | `{"expected_revision":4,"dry_run":true,"edits":[{"cell":[0,7,-4],"expected":0,"block":7}]}` | 检查预计变化量，再把 dry_run 改为 false 提交整批 |
| `set_camera` | `{"yaw":-0.48,"pitch":0.33,"distance":11.5,"target":[0.5,8.6,-4.5]}` | 编辑模式下设置弧度和轨道中心 |
| `capture_screenshot` | `{"path":"first-build.png"}` | 每次使用新文件名，检查结果和原场景的差别 |

每批最多写 4,096 格。0 为空气，1 到 8 与快捷栏一致。版本、坐标、材料或预期值不匹配会拒绝整批。遇到冲突或请求超时先重读目标区域，保留他人的变化。避免盲目重放写入。

- 使用 `voxel_history`，传入 `expected_revision` 和 `action`（`undo` 或 `redo`）。开发者也可以用 Ctrl+Z 和 Ctrl+Y。键盘恢复完整场景后请重新读取版本和状态。
- `voxel_play` 按 `begin`、`step`、`reset` 执行，每次传最新 `expected_revision`。一步可以传 `"ticks":6,"input":{"jump":true,"forward":1.0}`。每 tick 为 1/60 秒，范围 1 到 600，单次动作只在首 tick 触发。检查 actions、角色位置和背包。完成后 reset，即使测试失败也要退出预览。
- 用 `project_save` 保存编辑结果。可以在保存后用 `project_open` 重开同一工程并逐格比对。切换需要显式允许替换，未保存的脚本草稿会阻止切换。调用 `project_build` 后轮询 `project_build_status`，只有 succeeded 表示构建完成。导出目录为工程下的 `exports/<产品名>/<平台>`。

## 重放与定位问题

在 `engine` 目录执行。Linux 无显示器时需 Xvfb、xauth、xdotool 和 Vulkan 驱动。使用独立显示器测试键盘，避免干扰正在操作的桌面。常规桌面环境可省略 xvfb-run 和 --check-shortcuts。脚本默认用 mcs 编译托管代码，也可以传 `--dll` 指向已编译的 EditorScript.dll。

```bash
cargo test -p hezhou-voxel
cargo test -p hezhou-mcp --features full
cargo run --release -p hezhou-voxel --example measure
xvfb-run -a -s '-screen 0 1600x1000x24' python3 scripts/voxel_loop.py \
  --bin-dir target/release --check-shortcuts --out /tmp/hezhou-voxel --rounds 2
```

每轮新建隔离会话和工程。脚本驱动真实编辑器搭建驿站，检查错误批次、过期请求、撤销与重做、镜头、试玩恢复、重开、导出，再运行导出的 Player。45 帧[输入序列](../engine/player/tests/fixtures/voxel-replay.json)覆盖采集、放置、合成、存读档和移动。Linux CI 在推送及拉取请求时运行，失败后上传诊断文件。

1. 先读 `result.json`，在 `actions.jsonl` 找到出错请求。用同目录的 `tools.json` 对照字段。脚本有意发出一些非法请求，收到拒绝才算通过。
2. 对照 `workspace` 内的地形、搭建、换角度、试玩和重开截图。用 `editor.log` 定位编辑器错误，用 `logs/player.log` 和 `captures` 核对游戏帧。
3. 将故障缩小到可复现操作，在相应模块加断言，修复后用新目录重跑。截图变化检查可以发现空画面和未刷新，仍需人工评估构图、中文排版和手感。

## 组件与边界

- `hezhou-voxel` 管理确定性地形、区块网格、射线、碰撞、角色、背包与编辑命令。Scene 持有可选沙盒。工程保存种子、相对生成地形的差异和角色初始状态。独立游戏存档与工程分开。
- 编辑器和 Player 共用 Vulkan PBR 光栅化路径，区块按修订更新。合并同材质可见面，更新边界邻块。measure 只测 CPU 生成、网格与射线，不包含 GPU 上传、绘制和窗口展示。
- 编辑器检查器和 Player HUD 使用 Luma UI 文字与布局能力。编辑器负责文档、选择、撤销和构建，游戏规则保留在引擎模块。
- 当前模板为单人有限世界，X 和 Z 均为 −32 到 31，Y 为 0 到 31。尚无无限流送、联机同步、流体模拟和体素光追。新建工程和用户项目应分开测试。
