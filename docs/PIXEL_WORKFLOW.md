# 星灯岛 · 制作像素平台游戏

本功能随当前 main 构建。已发布的 v1.1.0 编辑器和 Player 无法读取像素关卡，请使用同一次构建的编辑器与 Player。

## 从空白地面开始

1. 在「文件 → 新建项目」选择「星灯岛 · 像素 2D 闯关」。左侧「闯关地图」列出三个示例关卡，点击名称切换关卡。
2. 在右侧「对象 → 新建」插入只有地面、出生点与星门的关卡。先点「试玩本关」，向右走到星门，再按 Esc 返回。
3. 从底部「图块」选择木台，在地面上方两格拖出平台。再选星晶，点在平台上方一格。星门要求收齐本关全部星晶。用「擦除」挖坑，用「草地」填坑。选择出生点或星门笔刷后，点新位置即可移动唯一的标记。
4. 场景顶部的网格开关显示每个格子的边界，碰撞层开关标出地面、单向木台、弹簧和尖刺的作用面。拖绘可以用一次 Ctrl+Z 撤销，Ctrl+Y 重做。
5. 可为本关改名，在右侧增减两列。缩窄前先移走该处标记和地面以上的图块。在「对象」中调整所有关卡共用的移速和跳力。复制关卡、前移或后移可调整路线。用 Ctrl+S 保存，点「保存并构建」导出。独立游戏总从第一关开始，构建结果位于项目的 `exports` 目录。

## 操作

| 操作 | 效果 |
| --- | --- |
| A、D 或左右方向键 | 左右移动 |
| 空格、W 或上方向键 | 跳跃，提前松开能短跳。单向木台可从下方穿过 |
| 踩中弹簧、巡逻怪 | 借力跳高、踩怪反弹 |
| 接触复活旗 | 落水、碰刺或碰怪后回到旗帜，保留已收集星晶 |
| R | 重开本关。全部通关后从第一关重新开始 |
| Esc | 在编辑器结束试玩，恢复编辑状态 |

## 让 AI 验证修改

以 `--ai --ai-port 37631 --ai-workspace <工作区绝对路径>` 启动编辑器，连接本机 MCP。以下动作也由[端到端回归](../engine/scripts/pixel_loop.py)执行。

1. 用 `project_from_template` 创建 `pixel-quest` 项目或用 `project_open` 打开已有项目。
2. 用 `pixel_inspect` 读取 `revision` 和 `campaign.levels`。关卡序号参数从 1 开始，格子坐标从左上角 (0, 0) 开始，向下为正。文档内的 `selected` 是从 0 开始的数组索引。
3. 传入刚读取的版本号，调用 `pixel_edit`。先用 `dry_run` 校验，再去掉该选项提交。同一批最多 768 格，越界或试图擦除出生点会拒绝整批修改。撤销、重做和重开项目后重新读取版本号。

```json
{"level":1,"expected_revision":1,"dry_run":true,"edits":[{"x":2,"y":1,"tile":"="}]}
```

4. 用 `pixel_replay` 在副本上验证新路线。每秒 60 帧，每段只在第一帧触发 jump，held 表示保持按下。最多 256 段、3600 帧。返回位置、所在关卡、星晶数、复活次数和是否通关。[三关演示输入](../engine/player/tests/fixtures/pixel-replay.json)可以直接作为 moves 参数。版本号请替换为实际响应值。

```json
{"level":1,"expected_revision":2,"moves":[{"axis":1,"ticks":46},{"axis":1,"jump":true,"held":true,"ticks":62}]}
```

5. 用 `project_save` 保存，再用 `project_build` 和 `project_build_status` 导出并检查结果。

## 数据和适用范围

地图是场景文档中的 `pixel.levels`。每个项目模板包含初始场景 `assets/scenes/main.scene`。图块用单字符表示，详见[模板说明](../engine/templates/pixel-quest/README.md)。场景可含 1 至 24 关，每关 12 行、16 至 64 列。只序列化关卡、选中的关卡与移动参数，试玩状态不会写回。像素关卡与体素世界互斥。

当前使用内置 16 像素美术和网格碰撞。编辑器按整关显示，运行时镜头跟随角色。还没有自定义图集导入、多层地图、自由形状碰撞或跨会话进度保存。关卡结构校验无法证明自制关卡一定能通关，请实际试玩或使用回放验证。

## 回归测试

从 `engine` 执行。Linux 窗口回归需要 Mono、Vulkan、Xvfb 和 xdotool。

```sh
cargo test -p hezhou-core --test pixel_game
cargo test -p hezhou-ui --lib pixel
cargo build --release -p hezhou-examples --bin mono_editor_demo --features mono,mcp
cargo build --release -p hezhou-player --bin hezhou-player --features standalone,mono-host
xvfb-run -a -s '-screen 0 1600x1000x24' python3 scripts/pixel_loop.py --check-shortcuts --bin-dir target/release --out /tmp/hezhou-pixel
```

回归目录包含编辑器截图、MCP 请求和响应、导出产物、独立 Player 截图与通关记录。动作回放从第一关正常出生点出发，只提供方向和跳跃输入。
