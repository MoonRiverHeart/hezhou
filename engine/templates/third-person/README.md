# Third Person（第三人称模板，1.0）

第三人称动作/探索原型模板：20x20 地面、方向光、`Player` 角色占位、相机锚点、障碍与台阶，
并附带可直接导出的 `build.settings.json`。

## 场景内容

| 实体 | 说明 |
|---|---|
| `Ground` | 20x20 地面（Plane，y=-0.25，灰蓝 PBR，roughness 0.9） |
| `Player` | 角色占位（Cube 0.8×1.8×0.8，y=0.9，蓝色 PBR） |
| `CameraAnchor` | 角色子实体（空实体，局部 y=2.0），第三人称相机跟随点 |
| `Obstacle_Box_01/02` | 两个障碍 Cube（±4, 0.5, -2/-3） |
| `Step_01/02` | 台阶（2×0.5×1、2×0.5×1 叠高），便于测试跳跃/物理 |
| `Sun` | 方向光（direction [-0.4,-1,-0.5]、intensity 1.3、暖白） |

- 相机：`current_state.camera_position ≈ (0, 3.2, -7)`、`camera_rotation = (-12°, 0, 0)`，
  形成**角色背后略俯视**的第三人称构图；
- 环境/天空：渲染器默认天空盒 + 方向光；0.x/1.0 暂无独立天空配置文件（后续可扩展 Project 环境字段）；
- 物理/碰撞：Cube/Plane 已带 mesh bounds，可在编辑器中直接观察 Gizmo/拾取与物理接入。

## 从模板创建工程

在编辑器中选择「新建项目（模板）」→ `Third Person`，填写项目名和目标目录。打开后可在层级面板选中 `Player`，修改 Transform 或 PBR 材质，按 Ctrl+S 保存。工程名称和默认产品名称都使用创建时输入的名字。

## 导出和运行

1. 在「Build」中确认启动场景为 `scenes/main.scene`，保存设置。模板默认生成 `third-person-demo`，窗口尺寸为 1280×720，画质为 High。
2. 选择「导出 Player（Build）」，在当前平台的 `<工程>/exports/<产品名>/<平台>/` 目录找到产物。
3. 在该目录检查包，使用启用了 `window-host` 的 Player 启动窗口。以下命令适用于 Linux，Windows 可执行文件带 `.exe` 后缀。

```bash
./third-person-demo --validate --player-root . --manifest manifest.json
./third-person-demo --run --host window --player-root . --manifest manifest.json
```

`build.settings.json` 的 `third_person_demo` 默认为 `true`，由示例脚本 `PlayerGame` 创建角色并控制跟随相机。使用 WASD 或方向键移动，空格跳跃。编辑器场景内的 `Player` 和 `CameraAnchor` 是构图占位。示例控制器只处理平面地面，未给台阶和障碍物添加碰撞体，也未实现鼠标环视。

若要改用自己的玩法，在 `build.settings.json` 中将 `third_person_demo` 改为 `false` 后重新加载工程并导出。修改产品名不会切换控制器。

## 从源码验证模板

```bash
cd engine
cargo test -p hezhou-examples --bin mono_editor_demo --features mono project_templates
```
