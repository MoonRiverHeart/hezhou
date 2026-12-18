using System;
using System.IO;
using System.Collections.Generic;

namespace Hezhou
{
    public static partial class EditorScript
    {
        // =====================================================
        // VIEW: UI Creation and Layout Methods (SplitView-based)
        // =====================================================

        // === Helper: Map property category string to tab index ===
        // Tab indices: 0=几何, 1=位置, 2=渲染, 3=运动, 4=物理
        private static int MapCategoryToTabIndex(string category)
        {
            if (category == null || category.Length == 0) return 1; // default: 位置
            string lower = category.ToLower();
            if (lower == "geometry" || lower == "identity" || lower == "mesh" || lower == "几何") return 0;
            if (lower == "position" || lower == "transform" || lower == "位置") return 1;
            if (lower == "render" || lower == "renderable" || lower == "light" || lower == "material" || lower == "渲染") return 2;
            if (lower == "motion" || lower == "script" || lower == "运动") return 3;
            if (lower == "physics" || lower == "物理") return 4;
            return 1; // default: 位置
        }

        private static void ShowWorkingDirectoryDialog()
        {
            ulong rootId = UI.GetRootId();
            
            float dialogWidth = 500f;
            float dialogHeight = 400f;
            
            _workingDirectoryDialogId = UI.CreateDialog(rootId, "选择工作目录", dialogWidth, dialogHeight);
            UI.DialogSetOnResult(_workingDirectoryDialogId, _workingDirectoryDialogResultCallback);
            
            ulong contentId = UI.CreateVStack(_workingDirectoryDialogId, 10f);
            
            UI.CreateLabel(contentId, dialogWidth - 40f, 30f, "请选择项目工作目录:");
            
            _workingDirectoryFileBrowserId = UI.CreateFileBrowser(contentId, 10f, 10f, dialogWidth - 60f, dialogHeight - 120f, "scripts");
            UI.FileBrowserSetFilter(_workingDirectoryFileBrowserId, "*.cs;*.json;*.txt");
            UI.FileBrowserSetOnSelect(_workingDirectoryFileBrowserId, _fileBrowserSelectCallback);
            
            UI.DialogSetContent(_workingDirectoryDialogId, contentId);
            UI.DialogAddButton(_workingDirectoryDialogId, "确认", 1);
            UI.DialogAddButton(_workingDirectoryDialogId, "使用默认目录", 2);
            UI.DialogShow(_workingDirectoryDialogId);
        }

        // === Main Layout Creation: SplitView-based resizable layout ===

        private static void CreateEditorLayout()
        {
            // 热重载时从Rust全局SCENE指针恢复旧Scene(包含entity和binding)，首次初始化才创建新Scene
            IntPtr existingPtr = UI.SceneGetExistingPtr();
            Log.Info("Editor", "[CreateEditorLayout] SceneGetExistingPtr返回: " + existingPtr.ToInt64());
            if (existingPtr != IntPtr.Zero)
            {
                try
                {
                    _gameScene = new Scene(existingPtr);
                    Log.Info("Editor", "[CreateEditorLayout] 热重载恢复Scene成功: ptr=" + existingPtr.ToInt64() + ", _entities.Count=" + _gameScene.GetEntityCount() + ", ScenePtr=" + _gameScene.ScenePtr.ToInt64());
                    uint rustEntityCount = UI.SceneRootEntityCount(_gameScene.ScenePtr);
                    Log.Info("Editor", "[CreateEditorLayout] Rust侧root_entities数量: " + rustEntityCount);
                }
                catch (Exception ex)
                {
                    Log.Error("Editor", "[CreateEditorLayout] 恢复Scene失败: " + ex.Message + " — 创建新Scene");
                    _gameScene = new Scene();
                    PopulateStarterScene();
                }
            }
            else
            {
                Log.Info("Editor", "[CreateEditorLayout] 首次初始化 — 创建新Scene");
                _gameScene = new Scene();
                PopulateStarterScene();
            }
            
            float toolbarY = 0f;
            float mainY = TOOLBAR_HEIGHT;
            float mainHeight = _screenHeight - TOOLBAR_HEIGHT - STATUS_BAR_HEIGHT;
            float statusY = _screenHeight - STATUS_BAR_HEIGHT;
            
            ulong rootId = UI.GetRootId();

            // === Toolbar (fixed, top) ===
            _toolbar = new Panel(rootId, 0, toolbarY, _screenWidth, TOOLBAR_HEIGHT, ThemeRole.ToolbarBg);
            _toolbarButtons = new HStack(_toolbar.Id, 10f);
            _toolbarButtons.SetPosition(10f, 5f);

            // 工具栏底部强调线，划分工具栏与主工作区。
            new Panel(rootId, 0, TOOLBAR_HEIGHT - 2f, _screenWidth, 2f, ThemeRole.Accent);

            ulong appIcon = UI.CreateIcon(_toolbarButtons.Id, 0f, 0f, 20f, 20f, IconId.Cube);
            UI.ThemeSetIconColor(appIcon, ThemeRole.Accent);
            CreateToolbarMenus();
            
            var fileMenuLabel = _toolbarButtons.AddLabel(80f, 30f, "文件");
            UI.SetOnClick(fileMenuLabel, _newClickCallback);
            UI.ThemeSetBackground(fileMenuLabel, ThemeRole.ToolbarBg);
            UI.ThemeSetText(fileMenuLabel, ThemeRole.TextPrimary);
            _menuBarLabelIds[0] = fileMenuLabel;
            
            var openMenuLabel = _toolbarButtons.AddLabel(80f, 30f, "打开");
            UI.SetOnClick(openMenuLabel, _openClickCallback);
            UI.ThemeSetBackground(openMenuLabel, ThemeRole.ToolbarBg);
            UI.ThemeSetText(openMenuLabel, ThemeRole.TextPrimary);
            _menuBarLabelIds[1] = openMenuLabel;
            
            var saveMenuLabel = _toolbarButtons.AddLabel(80f, 30f, "保存");
            UI.SetOnClick(saveMenuLabel, _saveClickCallback);
            UI.ThemeSetBackground(saveMenuLabel, ThemeRole.ToolbarBg);
            UI.ThemeSetText(saveMenuLabel, ThemeRole.TextPrimary);
            _menuBarLabelIds[2] = saveMenuLabel;
            
            var runBtn = _toolbarButtons.AddButton(100f, 30f, "运行");
            _runButtonId = runBtn.Id;
            runBtn.SetOnClick(_runClickCallback);
            UI.ThemeSetBackground(_runButtonId, ThemeRole.Success);
            
            _pauseButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "暂停");
            UI.SetOnClick(_pauseButtonId, _pauseClickCallback);
            UI.ThemeSetBackground(_pauseButtonId, ThemeRole.Warning);
            
            _toggleEditorBtn = new Button(_toolbar.Id, 100f, 30f, "编辑器");
            _toggleEditorBtn.SetOnClick(_toggleEditorClickCallback);
            UI.ThemeSetBackground(_toggleEditorBtn.Id, ThemeRole.Accent);

            _undoButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "撤销");
            UI.SetOnClick(_undoButtonId, _undoClickCallback);
            UI.ThemeSetBackground(_undoButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_undoButtonId, ThemeRole.TextPrimary);

            _redoButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "重做");
            UI.SetOnClick(_redoButtonId, _redoClickCallback);
            UI.ThemeSetBackground(_redoButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_redoButtonId, ThemeRole.TextPrimary);

            _consoleButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "控制台");
            UI.SetOnClick(_consoleButtonId, _consoleClickCallback);
            UI.ThemeSetBackground(_consoleButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_consoleButtonId, ThemeRole.TextPrimary);

            _themeButtonId = UI.CreateButton(_toolbar.Id, 90f, 30f, Theme.IsDark ? "浅色" : "深色");
            UI.SetOnClick(_themeButtonId, _themeClickCallback);
            UI.ThemeSetBackground(_themeButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_themeButtonId, ThemeRole.TextPrimary);

            _qualityButtonId = UI.CreateButton(_toolbar.Id, 120f, 30f, "画质: " + UI.RendererQualityName(_qualityPreset));
            UI.SetOnClick(_qualityButtonId, _qualityClickCallback);
            UI.ThemeSetBackground(_qualityButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_qualityButtonId, ThemeRole.TextPrimary);

            // 0.2 音频调试按钮：播放/停止工程内第一个音频资产（无资产时内置测试音）
            _audioTestButtonId = UI.CreateButton(_toolbar.Id, 90f, 30f, "音频测试");
            UI.SetOnClick(_audioTestButtonId, _audioTestCallback);
            UI.ThemeSetBackground(_audioTestButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_audioTestButtonId, ThemeRole.TextPrimary);

            LayoutToolbar();

            // 工作区由三个可嵌套分栏组成。先固定子面板顺序，再装配各自内容。
            _outerSplitViewId = _workspace.Attach(rootId, 0, mainY, _screenWidth, mainHeight);
            _leftCenterPanel = new Panel(_outerSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            _workspace.Bind(_leftCenterPanel);
            _rightPanel = new Panel(_outerSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            _rightMaxButtonId = UI.CreateButton(_rightPanel.Id, 26f, 22f, "□");
            UpdateRightMaxButtonPosition();
            UI.SetOnClick(_rightMaxButtonId, _rightMaxClickCallback);
            UI.ThemeSetBackground(_rightMaxButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_rightMaxButtonId, ThemeRole.TextPrimary);

            _leftCenterSplitViewId = _assets.Attach(_leftCenterPanel.Id, 1);
            _topPanel = new Panel(_leftCenterSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            _assetPanel = new Panel(_leftCenterSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            _assets.Bind(_assetPanel);

            _innerHorizontalSplitViewId = _project.Attach(_topPanel.Id, 0);
            _projectPanel = new Panel(_innerHorizontalSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            _project.Bind(_projectPanel);
            CreateProjectStructureTree();

            // Second pane of Inner SplitView: Preview panel
            _previewPanel = new Panel(_innerHorizontalSplitViewId, 0, 0, 0, 0, ThemeRole.Canvas);
            CreateSceneViewport();

            _assetTabWidget = new TabWidget(_assetPanel.Id, 0f, 0f, 0, 0);
            ulong modelTabContent = BuildAssetBrowser(_assetTabWidget.Id, AssetType.EntityTemplate,
                "模型", "点击模型添加到场景");
            _modelTabContent = modelTabContent;
            ulong materialTabContent = BuildAssetBrowser(_assetTabWidget.Id, AssetType.Material,
                "材质", "点击应用到选中实体，或拖到场景中");
            ulong textureTabContent = 0;
            if (!_textureDockedRight)
            {
                textureTabContent = BuildTextureTabContent(_assetTabWidget.Id);
            }

            _assetScriptTreeId = UI.CreateTreeView(_assetTabWidget.Id, 0, 0, 0, 0);
            _assetScriptRootId = UI.TreeViewAddNode(_assetScriptTreeId, 0, "项目脚本", 0, true);
            UI.TreeNodeSetIcon(_assetScriptRootId, IconId.Console);
            _assetScriptNodes.Clear();
            RefreshScriptFiles(_assetScriptTreeId, _assetScriptRootId, _assetScriptNodes, "");
            UI.TreeViewSetOnSelect(_assetScriptTreeId, _treeNodeSelectCallback);
            UI.TreeViewExpandNode(_assetScriptTreeId, _assetScriptRootId);

            _assetSceneTreeId = UI.CreateTreeView(_assetTabWidget.Id, 0, 0, 0, 0);
            _assetSceneRootId = UI.TreeViewAddNode(_assetSceneTreeId, 0, "当前场景", 0, true);
            UI.TreeNodeSetIcon(_assetSceneRootId, IconId.Folder);
            _sceneEntityNodes.Clear();
            UI.TreeViewSetOnSelect(_assetSceneTreeId, _treeNodeSelectCallback);
            UI.TreeViewSetOnToggle(_assetSceneTreeId, _treeNodeToggleCallback);
            UI.TreeViewExpandNode(_assetSceneTreeId, _assetSceneRootId);
            RefreshProjectSearch(true);

            // 0.2 工程资产数据库面板：扫描/导入 glTF + 扫描结果摘要
            ulong projectAssetTabContentScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong projectAssetTabContent = UI.CreateVStack(projectAssetTabContentScroll, 6f);
            UI.CreateLabel(projectAssetTabContent, 460f, 24f, "工程资产");
            _assetScanButtonId = UI.CreateButton(projectAssetTabContent, 140f, 26f, "扫描工程资产");
            UI.SetOnClick(_assetScanButtonId, _assetScanCallback);
            _assetImportButtonId = UI.CreateButton(projectAssetTabContent, 140f, 26f, "导入 glTF/GLB");
            UI.SetOnClick(_assetImportButtonId, _assetImportCallback);
            _assetDbSummaryLabelId = UI.CreateLabel(projectAssetTabContent, 640f, 24f, "资产: 未初始化");
            UI.CreateLabel(projectAssetTabContent, 640f, 22f, "扫描结果同时输出到 Console；AssetId 可用 UI.AssetGetAsset(index) 查询");

            // 0.2 场景 / Prefab / Player 导出（task-21）
            UI.CreateLabel(projectAssetTabContent, 520f, 24f, "场景与预制体");
            ulong sceneSaveButton = UI.CreateButton(projectAssetTabContent, 150f, 26f, "保存当前场景");
            UI.SetOnClick(sceneSaveButton, _sceneSaveCallback);
            ulong sceneSwitchButton = UI.CreateButton(projectAssetTabContent, 130f, 26f, "切换场景");
            UI.SetOnClick(sceneSwitchButton, _sceneSwitchCallback);
            ulong sceneUnloadButton = UI.CreateButton(projectAssetTabContent, 130f, 26f, "卸载当前场景");
            UI.SetOnClick(sceneUnloadButton, _sceneUnloadCallback);
            ulong sceneLoadButton = UI.CreateButton(projectAssetTabContent, 150f, 26f, "加载场景文件");
            UI.SetOnClick(sceneLoadButton, _sceneLoadCallback);
            ulong prefabCaptureButton = UI.CreateButton(projectAssetTabContent, 170f, 26f, "捕获选中为 Prefab");
            UI.SetOnClick(prefabCaptureButton, _prefabCaptureCallback);
            ulong prefabInstantiateButton = UI.CreateButton(projectAssetTabContent, 150f, 26f, "实例化 Prefab");
            UI.SetOnClick(prefabInstantiateButton, _prefabInstantiateCallback);
            ulong playerExportButton = UI.CreateButton(projectAssetTabContent, 180f, 26f, "导出 Player（DryRun）");
            UI.SetOnClick(playerExportButton, _playerExportCallback);
            ulong playerBuildButton = UI.CreateButton(projectAssetTabContent, 180f, 26f, "导出 Player（Build）");
            UI.SetOnClick(playerBuildButton, _playerBuildCallback);
            _sceneInfoLabelId = UI.CreateLabel(projectAssetTabContent, 720f, 24f, "场景: 未保存（槽 0）");
            _exportInfoLabelId = UI.CreateLabel(projectAssetTabContent, 720f, 24f, "Player 导出: 未执行");
            UI.CreateLabel(projectAssetTabContent, 720f, 22f, "Dry-run 输出到 logs/player_dry_run（双平台 manifest/plan/file-list）");

            // 0.4 项目模板 / 新建工程（task-49）
            UI.CreateLabel(projectAssetTabContent, 520f, 24f, "项目模板");
            ulong newProjectButton = UI.CreateButton(projectAssetTabContent, 180f, 26f, "新建项目（模板）");
            UI.SetOnClick(newProjectButton, _newProjectOpenCallback);
            UI.CreateLabel(projectAssetTabContent, 720f, 22f,
                "模板目录: engine/templates（empty-3d / action-sandbox）");

            // 0.3 Profiler 面板（task-39）：CPU 帧时间 ring buffer/FPS/启动耗时/场景与资产统计
            ulong profilerTabContentIdScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            _profilerTabContentId = UI.CreateVStack(profilerTabContentIdScroll, 5f);
            UI.CreateLabel(_profilerTabContentId, 460f, 24f, "Profiler（CPU 帧，最近 120 帧）");
            _profilerListId = UI.CreateList(_profilerTabContentId, 4f, 1u);
            for (int i = 0; i < _profilerItemIds.Length; i++)
            {
                _profilerItemIds[i] = UI.CreateListItem(_profilerListId, "...", false);
            }
            ulong profilerButtonRow = UI.CreateHStack(_profilerTabContentId, 6f);
            _profilerPauseButtonId = UI.CreateButton(profilerButtonRow, 110f, 26f, "暂停刷新");
            UI.SetOnClick(_profilerPauseButtonId, _profilerPauseCallback);
            ulong profilerResetButton = UI.CreateButton(profilerButtonRow, 110f, 26f, "重置统计");
            UI.SetOnClick(profilerResetButton, _profilerResetCallback);
            _profilerStatusLabelId = UI.CreateLabel(_profilerTabContentId, 640f, 22f,
                "Profiler: 等待数据（每 30 帧刷新）");

            // 0.3 Build Settings（task-41）：项目级 build.settings.json 读取/编辑/保存/校验
            ulong buildSettingsTabContentScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong buildSettingsTabContent = UI.CreateVStack(buildSettingsTabContentScroll, 5f);
            UI.CreateLabel(buildSettingsTabContent, 460f, 24f, "Build Settings（build.settings.json）");
            string[] buildSettingLabels = new string[] {
                "产品名", "可执行名", "版本", "启动场景", "质量档",
                "窗口宽", "窗口高", "窗口模式", "目标平台", "日志目录", "必检字体"
            };
            for (int i = 0; i < buildSettingLabels.Length; i++)
            {
                ulong settingRow = UI.CreateHStack(buildSettingsTabContent, 5f);
                UI.CreateLabel(settingRow, 100f, 22f, buildSettingLabels[i]);
                _buildSettingFieldIds[i] = UI.CreateInputField(settingRow, 220f, 22f);
            }
            ulong buildSettingsButtonRow = UI.CreateHStack(buildSettingsTabContent, 6f);
            ulong buildSettingsLoadButton = UI.CreateButton(buildSettingsButtonRow, 100f, 26f, "重新读取");
            UI.SetOnClick(buildSettingsLoadButton, _buildSettingsLoadCallback);
            ulong buildSettingsSaveButton = UI.CreateButton(buildSettingsButtonRow, 100f, 26f, "保存设置");
            UI.SetOnClick(buildSettingsSaveButton, _buildSettingsSaveCallback);
            ulong buildSettingsValidateButton = UI.CreateButton(buildSettingsButtonRow, 100f, 26f, "校验");
            UI.SetOnClick(buildSettingsValidateButton, _buildSettingsValidateCallback);
            _buildSettingsPathLabelId = UI.CreateLabel(buildSettingsTabContent, 660f, 22f,
                "文件: build.settings.json（工程根目录；缺失时自动推断默认值）");
            _buildSettingsStatusLabelId = UI.CreateLabel(buildSettingsTabContent, 660f, 22f,
                "Build Settings: 未加载");
            // 启动时自动读取（新建/加载工程时 RefreshSceneTreeAfterLoad 也会刷新）。
            LoadBuildSettingsIntoFields();

            // 0.3 动画时间轴（task-43）：glTF clip/骨骼浏览 + 时间轴播放（本轮无角色渲染）
            ulong animationTabContentScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong animationTabContent = UI.CreateVStack(animationTabContentScroll, 5f);
            UI.CreateLabel(animationTabContent, 480f, 24f, "动画预览（glTF clip / skeleton）");
            ulong animPathRow = UI.CreateHStack(animationTabContent, 4f);
            UI.CreateLabel(animPathRow, 50f, 22f, "资产");
            _animPathFieldId = UI.CreateInputField(animPathRow, 300f, 22f);
            UI.InputFieldSetPlaceholder(_animPathFieldId, "assets/models/hero.gltf（或绝对路径）");
            ulong animLoadButton = UI.CreateButton(animPathRow, 70f, 24f, "加载");
            UI.SetOnClick(animLoadButton, _animLoadCallback);
            ulong animBrowseButton = UI.CreateButton(animPathRow, 70f, 24f, "浏览");
            UI.SetOnClick(animBrowseButton, _animBrowseCallback);
            _animClipDropdownId = UI.CreateDropdown(animationTabContent, 320f, 26f);
            _animSliderId = UI.CreateSlider(animationTabContent, 0f, 0f, 460f, 26f, 0f, 1f, 0f);
            UI.SliderSetStep(_animSliderId, 0.01f);
            UI.SliderSetOnChange(_animSliderId, _animSliderChangeCallback);
            _animTimeLabelId = UI.CreateLabel(animationTabContent, 640f, 22f, "时间: 0.000 / 0.000 s");
            ulong animButtonRow = UI.CreateHStack(animationTabContent, 6f);
            ulong animPlayButton = UI.CreateButton(animButtonRow, 100f, 26f, "播放");
            UI.SetOnClick(animPlayButton, _animPlayCallback);
            ulong animPauseButton = UI.CreateButton(animButtonRow, 100f, 26f, "暂停");
            UI.SetOnClick(animPauseButton, _animPauseCallback);
            ulong animResetButton = UI.CreateButton(animButtonRow, 100f, 26f, "回到起点");
            UI.SetOnClick(animResetButton, _animResetCallback);
            _animStatusLabelId = UI.CreateLabel(animationTabContent, 660f, 22f, "动画: 未加载");

            // 0.3 9 状态机（task-47）：点击切换 + 当前状态/过渡 alpha
            UI.CreateLabel(animationTabContent, 480f, 22f, "9 状态机（点击切换，需先初始化）:");
            for (int stateRowIndex = 0; stateRowIndex < 3; stateRowIndex++)
            {
                ulong stateRow = UI.CreateHStack(animationTabContent, 4f);
                for (int stateColIndex = 0; stateColIndex < 3; stateColIndex++)
                {
                    int stateIndex = stateRowIndex * 3 + stateColIndex;
                    ulong stateButton = UI.CreateButton(stateRow, 100f, 26f, _animStateNames[stateIndex]);
                    UI.SetOnClick(stateButton, _animStateButtonCallback);
                    _animStateButtonIds[stateIndex] = stateButton;
                    _animStateButtonNames[stateButton] = _animStateNames[stateIndex];
                }
            }
            ulong animGraphButtonRow = UI.CreateHStack(animationTabContent, 6f);
            ulong animInitGraphButton = UI.CreateButton(animGraphButtonRow, 130f, 26f, "初始化状态图");
            UI.SetOnClick(animInitGraphButton, _animInitGraphCallback);
            ulong animFreeGraphButton = UI.CreateButton(animGraphButtonRow, 130f, 26f, "释放状态图");
            UI.SetOnClick(animFreeGraphButton, _animFreeGraphCallback);
            _animCurrentStateLabelId = UI.CreateLabel(animationTabContent, 640f, 22f, "状态: 未初始化");
            _animTransitionLabelId = UI.CreateLabel(animationTabContent, 640f, 22f, "过渡 alpha: -");
            _animGraphStatusLabelId = UI.CreateLabel(animationTabContent, 660f, 22f,
                "状态机: 选择 glTF 后点“初始化状态图”");

            // 0.4 包管理器（task-52）：本地 registry 列表 + 已安装（lock.json）
            ulong packageTabContentScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong packageTabContent = UI.CreateVStack(packageTabContentScroll, 5f);
            UI.CreateLabel(packageTabContent, 460f, 24f, "本地包管理器（packages/registry）");
            ulong packageControlRow = UI.CreateHStack(packageTabContent, 6f);
            ulong packageRefreshButton = UI.CreateButton(packageControlRow, 130f, 26f, "刷新包列表");
            UI.SetOnClick(packageRefreshButton, _packageRefreshCallback);
            _packageStatusLabelId = UI.CreateLabel(packageTabContent, 680f, 22f, "包: 未加载");
            UI.CreateLabel(packageTabContent, 460f, 22f, "可安装（本地 registry）:");
            _packageRegistryContainerId = UI.CreateVStack(packageTabContent, 3f);
            UI.CreateLabel(packageTabContent, 460f, 22f, "已安装（packages/lock.json）:");
            _packageInstalledContainerId = UI.CreateVStack(packageTabContent, 3f);
            _packageLockLabelId = UI.CreateLabel(packageTabContent, 680f, 22f,
                "lock: packages/lock.json");
            RefreshPackageTab();

            // 0.4 声明式插件（task-55）：plugins/<id>/plugin.json + enabled.json
            ulong pluginTabContentScroll = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong pluginTabContent = UI.CreateVStack(pluginTabContentScroll, 5f);
            UI.CreateLabel(pluginTabContent, 460f, 24f, "声明式插件（plugins/）");
            ulong pluginControlRow = UI.CreateHStack(pluginTabContent, 6f);
            ulong pluginRefreshButton = UI.CreateButton(pluginControlRow, 130f, 26f, "刷新插件");
            UI.SetOnClick(pluginRefreshButton, _pluginRefreshCallback);
            _pluginStatusLabelId = UI.CreateLabel(pluginTabContent, 680f, 22f, "插件: 未加载");
            _pluginListContainerId = UI.CreateVStack(pluginTabContent, 3f);
            _pluginCommandsLabelId = UI.CreateLabel(pluginTabContent, 680f, 22f,
                "命令: 启用后出现在 Command Palette（Ctrl+Shift+P）");
            RefreshPluginTab();

            _assetTabWidget.AddTab("模型", modelTabContent, false);
            _assetTabWidget.AddTab("材质", materialTabContent, false);
            if (!_textureDockedRight)
            {
                _assetTabWidget.AddTab("纹理", textureTabContent, false);
            }
            _assetTabWidget.AddTab("脚本", _assetScriptTreeId, false);
            _assetTabWidget.AddTab("场景", _assetSceneTreeId, false);
            _assetTabWidget.AddTab("工程", projectAssetTabContentScroll, false);
            _assetTabWidget.AddTab("性能", profilerTabContentIdScroll, false);
            _assetTabWidget.AddTab("构建", buildSettingsTabContentScroll, false);
            _assetTabWidget.AddTab("动画", animationTabContentScroll, false);
            _assetTabWidget.AddTab("包库", packageTabContentScroll, false);
            _assetTabWidget.AddTab("插件", pluginTabContentScroll, false);
            _assetTabWidget.SetReorderable(true);

            // === Properties Panel: 5-tab TabWidget ===
            ulong inspectorIcon = UI.CreateIcon(_rightPanel.Id, 12f, 11f, 18f, 18f, IconId.Settings);
            UI.ThemeSetIconColor(inspectorIcon, ThemeRole.Accent);
            _inspectorTitleId = UI.CreateLabel(_rightPanel.Id, 38f, 6f, 200f, 28f, "属性检查器");
            UI.SetLabelWrapMode(_inspectorTitleId, 2);
            UpdateRightMaxButtonPosition();
            _inspectorPages.Clear();
            _propsTabWidget = new TabWidget(_rightPanel.Id, 0, 40f, 0, mainHeight - 40f);

            ulong geometry = CreateInspectorPage(out _geometryTabContentId);
            ulong transform = CreateInspectorPage(out _positionTabContentId);
            ulong render = CreateInspectorPage(out _renderTabContentId);
            ulong scripts = CreateInspectorPage(out _motionTabContentId);
            ulong physics = CreateInspectorPage(out _physicsTabContentId);
            ulong[] pages = { geometry, transform, render, scripts, physics };

            InspectorHeading(geometry, "实体信息");
            InspectorHeading(transform, "局部变换", true);
            InspectorHeading(physics, "物理组件");
            _inspectorMaterialGroup = UI.CreateVStack(render, 8f);
            InspectorHeading(_inspectorMaterialGroup, "网格渲染");
            _inspectorLightGroup = UI.CreateVStack(render, 8f);
            InspectorHeading(_inspectorLightGroup, "方向光");

            bool hasPhysics = false;
            _propertyDescriptors.Clear();
            uint propCount = UI.EntityGetPropertyCount();
            for (uint i = 0; i < propCount; i++)
            {
                string category = UI.EntityGetPropertyCategory(i);
                int tab = MapCategoryToTabIndex(category);
                if (tab == 4) hasPhysics = true;
                ulong parent = pages[tab];
                if (category == "Light") parent = _inspectorLightGroup;
                if (category == "Renderable") parent = _inspectorMaterialGroup;
                BuildSingleProperty(parent, UI.EntityGetPropertyName(i),
                    (PropertyKind)UI.EntityGetPropertyType(i), UI.EntityGetPropertyReadOnly(i));
            }

            ulong resetRow = InspectorActions(transform);
            InspectorNote(resetRow, "旋转单位为度");
            ulong reset = UI.CreateButton(resetRow, 0, 0, "重置");
            UI.SetOnClick(reset, _resetTransform);
            UI.ThemeSetBackground(reset, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(reset, ThemeRole.TextPrimary);

            BuildPbrMaterialPanel(_inspectorMaterialGroup);
            UI.SetWidgetVisible(_inspectorLightGroup, false);
            // 管线选择是全局操作，没有选择实体时仍可访问。
            BuildPipelineSelector(UI.CreateVStack(_renderTabContentId, 8f));
            BuildMotionTab(scripts);
            if (!hasPhysics) InspectorNote(InspectorActions(physics), "当前没有可编辑的物理参数");

            _propsTabWidget.AddTab("对象", _geometryTabContentId, false);
            _propsTabWidget.AddTab("变换", _positionTabContentId, false);
            _propsTabWidget.AddTab("渲染", _renderTabContentId, false);
            _propsTabWidget.AddTab("脚本", _motionTabContentId, false);
            _propsTabWidget.AddTab("物理", _physicsTabContentId, false);
            if (_textureDockedRight)
            {
                ulong rightTextureContent = BuildTextureTabContent(_propsTabWidget.Id);
                _propsTabWidget.AddTab("纹理", rightTextureContent, false);
            }
            _propsTabWidget.SetOnSelect(_tabSelectCallback);
            UpdateInspectorTitle();

            CreateStatusBar(rootId, statusY);

            // === Script Editor Panel (pre-created, initially hidden) ===
            // Created under rootId at the same level as outerSplitView, toggled via SetWidgetVisible
            float editorY = TOOLBAR_HEIGHT;
            float editorHeight = mainHeight;
            float editorWidth = _screenWidth;
            
            _scriptEditorPanel = new Panel(rootId, 0, editorY, editorWidth, editorHeight, ThemeRole.Panel);
            
            // Toolbar: Hot Reload button + label
            _scriptEditorHotReloadBtnId = UI.CreateButton(_scriptEditorPanel.Id, 100f, 30f, "Hot Reload");
            UI.SetWidgetLayout(_scriptEditorHotReloadBtnId, 10f, 10f, 100f, 30f);
            UI.SetOnClick(_scriptEditorHotReloadBtnId, _hotReloadClickCallback);
            
            _scriptEditorLabel = new Label(_scriptEditorPanel.Id, 200f, 25f, "Script Editor - NewScript.cs");
            UI.SetWidgetLayout(_scriptEditorLabel.Id, 120f, 10f, 300f, 25f);
            
            // Horizontal SplitView: TreePanel(20%) | EditPanel(80%), below toolbar
            _scriptEditorSplitViewId = UI.CreateSplitView(_scriptEditorPanel.Id, 0, 40f, editorWidth, editorHeight - 40f, 0);
            UI.SplitViewSetSplitRatio(_scriptEditorSplitViewId, 0.2f);
            UI.SplitViewSetMinRatio(_scriptEditorSplitViewId, 0.1f);
            UI.SplitViewSetMaxRatio(_scriptEditorSplitViewId, 0.5f);
            _scriptEditorSplitViewRatioCallback = new UI.SplitViewRatioChangeCallbackDelegate(OnScriptEditorSplitViewRatioChange);
            UI.SplitViewSetOnRatioChange(_scriptEditorSplitViewId, _scriptEditorSplitViewRatioCallback);
            
            // Left pane: directory tree
            _scriptEditorTreePanel = new Panel(_scriptEditorSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            
            // Right pane: TextEdit
            _scriptEditorEditPanel = new Panel(_scriptEditorSplitViewId, 0, 0, 0, 0, ThemeRole.Canvas);
            
            _scriptTextEditId = UI.CreateTextEdit(_scriptEditorEditPanel.Id, editorWidth * 0.8f - 20f, editorHeight - 90f);
            UI.SetTextEditShowLineNumbers(_scriptTextEditId, true);
            UI.SetWidgetLayout(_scriptTextEditId, 10f, 10f, editorWidth * 0.8f - 20f, editorHeight - 90f);
            UI.TextEditSetText(_scriptTextEditId, "// NewScript.cs\nusing System;\nusing Hezhou;\n\npublic class NewScript\n{\n    public void Start()\n    {\n        Console.WriteLine(\"NewScript started!\");\n    }\n    \n    public void Update(float deltaTime)\n    {\n        // Update logic here\n    }\n}");
            
            // Initially hidden — only shown when user clicks "编辑器" button
            UI.SetWidgetVisible(_scriptEditorPanel.Id, false);
        }

        private static ulong BuildTextureTabContent(ulong parentId)
        {
            _assetTextureTabContentId = BuildAssetBrowser(parentId, AssetType.Texture,
                "纹理", "选择贴图应用到选中实体");
            return _assetTextureTabContentId;
        }

        private static void BuildPipelineSelector(ulong parent)
        {
            InspectorHeading(parent, "渲染管线");
            _pipelineDropdownId = UI.CreateDropdown(InspectorActions(parent), 0, 0);
            _pipelineNames = UI.GetPipelineNames();
            if (_pipelineNames.Length == 0) _pipelineNames = new string[] { "rasterization", "ray_tracing" };
            UI.DropdownSetOptions(_pipelineDropdownId, _pipelineNames);
            _currentPipeline = UI.GetActivePipelineName();
            int index = Array.IndexOf(_pipelineNames, _currentPipeline);
            UI.DropdownSetSelected(_pipelineDropdownId, (ulong)Math.Max(0, index));
            _pipelineDropdownSelectCallback = OnPipelineSelected;
            UI.DropdownSetOnSelect(_pipelineDropdownId, _pipelineDropdownSelectCallback);
        }

        private static void InspectorHeading(ulong parent, string name, bool axes = false)
        {
            PropertyKind kind = axes ? PropertyKind.Axes : PropertyKind.Heading;
            UI.InspectorRow(parent, name, (uint)kind, false);
        }

        private static ulong InspectorActions(ulong parent)
        {
            return UI.InspectorRow(parent, "", (uint)PropertyKind.Actions, false);
        }

        private static ulong InspectorNote(ulong row, string text)
        {
            ulong note = UI.CreateLabel(row, 0, 0, text);
            UI.SetLabelWrapMode(note, 2);
            UI.ThemeSetText(note, ThemeRole.TextSecondary);
            return note;
        }

        private static string PropertyTitle(string name)
        {
            switch (name)
            {
                case "name": return "名称";
                case "id": return "实体 ID";
                case "position": return "位置";
                case "rotation": return "旋转";
                case "scale": return "缩放";
                case "mesh_path": return "网格";
                case "visible": return "可见";
                case "light_direction": return "方向";
                case "light_color": return "颜色";
                case "light_intensity": return "强度";
                default: return name.Replace('_', ' ');
            }
        }

        private static ulong CreateInspectorPage(out ulong contentId)
        {
            contentId = UI.CreateScrollView(_propsTabWidget.Id, 0, 0, 0, 0);
            ulong empty = UI.InspectorRow(contentId, "未选择实体", (uint)PropertyKind.Empty, false);
            UI.SetText(UI.WidgetGetChildId(empty, 1), "在场景或层级中点选实体");
            UI.SetText(UI.WidgetGetChildId(empty, 2), "选中后按 F 聚焦");
            ulong fields = UI.CreateVStack(contentId, 8f);
            _inspectorPages[empty] = fields;
            return fields;
        }

        private static void BuildSingleProperty(ulong parent, string name, PropertyKind kind, bool readOnly)
        {
            ulong row = UI.InspectorRow(parent, PropertyTitle(name), (uint)kind, readOnly);
            if (row == 0) return;

            // 第一个子节点为属性名，后续节点与值的各分量一一对应。
            ulong[] ids = new ulong[UI.WidgetGetChildCount(row) - 1];
            for (uint i = 0; i < ids.Length; i++)
            {
                ids[i] = UI.WidgetGetChildId(row, i + 1);
                if (readOnly) continue;
                if (kind == PropertyKind.Bool)
                    UI.CheckboxSetOnChange(ids[i], _propertyCheck);
                else
                    UI.InputFieldSetOnChange(ids[i], _propertyInput);
            }
            _propertyDescriptors.Add(new PropertyDescriptor {
                Name = name, Kind = kind, ReadOnly = readOnly, WidgetIds = ids
            });
        }

        private static ulong BuildScriptConfigField(ulong parent, ulong main, string title, float value)
        {
            ulong row = UI.InspectorRow(parent, title, (uint)PropertyKind.Float, false);
            ulong input = UI.WidgetGetChildId(row, 1);
            UI.InputFieldSetText(input, value.ToString(System.Globalization.CultureInfo.InvariantCulture));
            _scriptMinMaxInitialToMainWidgetMap[input] = main;
            UI.InputFieldSetOnChange(input, _scriptConfigInput);
            return input;
        }

        // === Build a single script property widget (Slider or InputField + Min/Max/Step/Initial) ===
        private static void BuildSingleScriptProperty(ulong parentId, ScriptPropertyDescriptor descriptor, ulong entityId, int bindingIndex, ulong instanceId, Type scriptType)
        {
            ScriptPropertyInfo info = new ScriptPropertyInfo();
            info.EntityId = entityId;
            info.BindingIndex = bindingIndex;
            info.PropertyName = descriptor.Name;
            info.ClassName = scriptType.Name;
            info.InstanceId = (long)instanceId;
            info.WidgetType = descriptor.Widget;

            // 读取.cs文件中的config值（覆盖DLL descriptor，因为Mono缓存导致descriptor可能是旧值）
            ExposeConfigValues csConfig = ReadExposeConfigFromCsFile(scriptType.Name, descriptor.Name);
            float effectiveMin = csConfig.HasMin ? csConfig.Min : descriptor.Min;
            float effectiveMax = csConfig.HasMax ? csConfig.Max : descriptor.Max;
            float effectiveStep = csConfig.HasStep ? csConfig.Step : descriptor.Step;
            float effectiveInitial = csConfig.HasInitial ? csConfig.Initial : descriptor.Initial;

            // 显示名: DisplayName优先，空则用字段名首字母大写
            string displayName = descriptor.DisplayName;
            if (displayName == null || displayName.Length == 0)
            {
                displayName = descriptor.Name.Length > 0
                    ? descriptor.Name.Substring(0, 1).ToUpper() + descriptor.Name.Substring(1)
                    : descriptor.Name;
            }

            // 读取runtime当前值
            float currentRuntimeValue = 0.0f;
            if (instanceId != 0 && scriptType != null)
            {
                IntPtr instancePtr = new IntPtr((long)instanceId);
                currentRuntimeValue = HezhouScripts.ScriptEntityHelper.GetFieldValue(instancePtr, descriptor.Name, scriptType);
            }

            PropertyKind kind = descriptor.Widget == "slider" ? PropertyKind.Slider : PropertyKind.Float;
            InspectorHeading(parentId, displayName);
            ulong row = UI.InspectorRow(parentId, "当前值", (uint)kind, false);
            ulong mainWidgetId = UI.WidgetGetChildId(row, 1);
            info.MainWidgetId = mainWidgetId;
            info.ValueLabelId = UI.WidgetGetChildId(row, 0);
            if (kind == PropertyKind.Slider)
            {
                UI.SliderSetRange(mainWidgetId, effectiveMin, effectiveMax);
                UI.SliderSetStep(mainWidgetId, effectiveStep);
                SetScriptSliderValue(info, currentRuntimeValue);
                UI.SliderSetOnChange(mainWidgetId, _scriptSlider);
            }
            else
            {
                UI.InputFieldSetText(mainWidgetId, currentRuntimeValue.ToString(System.Globalization.CultureInfo.InvariantCulture));
                UI.InputFieldSetOnChange(mainWidgetId, _scriptInput);
            }

            info.MinInputId = BuildScriptConfigField(parentId, mainWidgetId, "最小值", effectiveMin);
            info.MaxInputId = BuildScriptConfigField(parentId, mainWidgetId, "最大值", effectiveMax);
            info.StepInputId = BuildScriptConfigField(parentId, mainWidgetId, "步长", effectiveStep);
            info.InitialInputId = BuildScriptConfigField(parentId, mainWidgetId, "初始值", effectiveInitial);
            info.CurrentMin = effectiveMin;
            info.CurrentMax = effectiveMax;
            info.CurrentStep = effectiveStep;
            info.CurrentInitial = effectiveInitial;

            // 注册 mainWidget → ScriptPropertyInfo 映射（回调路由用）
            _scriptPropertyInfoMap[mainWidgetId] = info;
        }

        // === Build Motion tab: script dropdown + 绑定 button + binding list ===
        private static void BuildMotionTab(ulong motionTabContentId)
        {
            InspectorHeading(motionTabContentId, "绑定脚本");
            ulong scriptHStack = InspectorActions(motionTabContentId);
            _scriptDropdownId = UI.CreateDropdown(scriptHStack, 0, 0);
            string[] scriptOptions = _availableScripts.Count > 0 ? _availableScripts.ToArray() : new string[] { "无可用脚本" };
            UI.DropdownSetOptions(_scriptDropdownId, scriptOptions);
            UI.DropdownSetOnSelect(_scriptDropdownId, _scriptDropdownSelectCallback);
            
            _bindScriptBtnId = UI.CreateButton(scriptHStack, 0, 0, "绑定");
            UI.SetOnClick(_bindScriptBtnId, _bindScriptClickCallback);
            
            // Script bindings list container
            _scriptsListContainerId = UI.CreateVStack(motionTabContentId, 8f);
        }

        // === Resize Handling ===

        private static void CreateStatusBar(ulong root, float y)
        {
            _statusBar = new Panel(root, 0, y, _screenWidth, STATUS_BAR_HEIGHT, ThemeRole.ToolbarBg);
            _statusItems = new List(_statusBar.Id, 0f, true);
            _fpsItem = _statusItems.AddItem("FPS: 0");
            _statusItem = _statusItems.AddItem("状态: 就绪", true);
            _projectItem = _statusItems.AddItem("项目: 未命名", true);
            _selectionItem = _statusItems.AddItem("选择: 0", true);
            _themeItem = _statusItems.AddItem(Theme.IsDark ? "主题: 深色" : "主题: 浅色", true);
            _renderItem = _statusItems.AddItem("渲染: Legacy", true);
            _assetItem = _statusItems.AddItem("资产: -", true);
            _audioItem = _statusItems.AddItem("音频: -", true);
            _errorItem = _statusItems.AddItem("错误: 0", true);
            LayoutStatusBar();
        }

        private static ulong _consoleButtonId;

        // 工具栏两端从各自的边缘布局，优先保留运行控制和编辑器入口。
        private static void LayoutToolbar()
        {
            if (_toggleEditorBtn == null || _audioTestButtonId == 0) return;
            bool playing = _gameScene != null && _gameScene.GetGameState() != GameState.Editing;
            bool compact = _screenWidth < 1150f;
            float menu = compact ? 46f : 80f;
            float run = compact ? 62f : 100f;
            foreach (ulong label in _menuBarLabelIds) UI.SetWidgetLayout(label, 0, 0, menu, 30f);
            UI.SetWidgetLayout(_runButtonId, 0, 0, run, 30f);
            float left = 40f + (menu + 10f) * 3f + run + 10f;
            UI.SetWidgetVisible(_pauseButtonId, playing);
            if (playing)
            {
                UI.SetWidgetLayout(_pauseButtonId, left, 5f, 62f, 30f);
                left += 72f;
            }
            float x = _screenWidth - 12f;
            ulong[] items = { _toggleEditorBtn.Id, _consoleButtonId, _redoButtonId, _undoButtonId,
                              _themeButtonId, _qualityButtonId, _audioTestButtonId };
            float[] widths = compact ? new float[] { 72, 68, 54, 54, 54, 116, 80 }
                                     : new float[] { 100, 80, 80, 80, 90, 120, 90 };
            for (int i = 0; i < items.Length; ++i)
            {
                x -= widths[i];
                UI.SetWidgetVisible(items[i], x >= left);
                if (x >= left) UI.SetWidgetLayout(items[i], x, 5f, widths[i], 30f);
                x -= compact ? 6f : 10f;
            }
        }

        private static void LayoutStatusBar()
        {
            if (_statusItems == null) return;
            float width = Math.Max(1f, _screenWidth - 20f);
            UI.SetWidgetLayout(_statusItems.Id, 10f, 0f, width, STATUS_BAR_HEIGHT);
            ListItem[] items = { _fpsItem, _statusItem, _projectItem, _selectionItem, _themeItem,
                                 _renderItem, _assetItem, _audioItem, _errorItem };
            // 长消息、工程名和渲染摘要分配更多空间，边界由父容器宽度决定。
            float[] weights = { 7, 20, 12, 8, 9, 17, 10, 10, 7 };
            for (int i = 0; i < items.Length; ++i)
            {
                UI.SetWidgetLayout(items[i].Id, 0f, 2f, width * weights[i] / 100f, STATUS_BAR_HEIGHT - 4f);
                UI.SetListItemFontSize(items[i].Id, width < 1040 ? 12f : 14f);
            }
        }

        private static void OnResize(float width, float height)
        {
            _screenWidth = width;
            _screenHeight = height;
            
            UpdateLayout();
            LayoutCommandPalette();
        }

        private static void UpdateLayout()
        {
            float toolbarY = 0f;
            float mainY = TOOLBAR_HEIGHT;
            float mainHeight = _screenHeight - TOOLBAR_HEIGHT - STATUS_BAR_HEIGHT;
            float statusY = _screenHeight - STATUS_BAR_HEIGHT;

            // Toolbar and status bar: fixed position panels
            if (_toolbar != null)
                UI.SetWidgetLayout(_toolbar.Id, 0, toolbarY, _screenWidth, TOOLBAR_HEIGHT);
            LayoutToolbar();

            // Outer SplitView: fills the main area between toolbar and status bar
            if (_outerSplitViewId != 0)
                UI.SetWidgetLayout(_outerSplitViewId, 0, mainY, _screenWidth, mainHeight);
            
            // SplitView handles child panel sizing automatically via layout_split_view_children
            
            // Status bar
            if (_statusBar != null)
                UI.SetWidgetLayout(_statusBar.Id, 0, statusY, _screenWidth, STATUS_BAR_HEIGHT);
            
            LayoutStatusBar();
            UpdateRightMaxButtonPosition();
            UpdateProjectHeader();
            LayoutViewportTools();

            
            // Script editor overlay (if visible)
            if (_scriptEditorPanel != null && _scriptEditorVisible)
            {
                float editorWidth = _screenWidth;
                float editorHeight = mainHeight;
                UI.SetWidgetLayout(_scriptEditorPanel.Id, 0, mainY, editorWidth, editorHeight);
                // SplitView handles child panel sizing automatically
                if (_scriptEditorSplitViewId != 0)
                {
                    UI.SetWidgetLayout(_scriptEditorSplitViewId, 0, 40f, editorWidth, editorHeight - 40f);
                }
                if (_scriptEditorHotReloadBtnId != 0)
                {
                    UI.SetWidgetLayout(_scriptEditorHotReloadBtnId, 10f, 10f, 100f, 30f);
                }
                if (_scriptEditorLabel != null)
                {
                    UI.SetWidgetLayout(_scriptEditorLabel.Id, 120f, 10f, 300f, 25f);
                }
            }
        }

        private static void OnScriptEditorSplitViewRatioChange(ulong widgetId, float ratio)
        {
            // Script editor split changed: SplitView handles panel sizing automatically
            // No manual TextEdit layout update needed — layout_panel_children will handle it
        }

        // === Show/Hide Main Layout ===

        private static void ShowMainLayout()
        {
            // Simply make the outerSplitView visible again (no recreate)
            if (_outerSplitViewId != 0)
            {
                UI.SetWidgetVisible(_outerSplitViewId, true);
            }
            
            if (_toggleEditorBtn != null)
            {
                _toggleEditorBtn.Text = "编辑器";
            }
            
            if (_selectedEntityId != 0 && _gameScene != null)
            {
                UpdatePropertiesPanel(_selectedEntityId);
            }
            

        }
        
        private static void HideMainLayout()
        {
            // Simply make the outerSplitView invisible (no destroy)
            if (_outerSplitViewId != 0)
            {
                UI.SetWidgetVisible(_outerSplitViewId, false);
            }
            
            if (_toggleEditorBtn != null)
            {
                _toggleEditorBtn.Text = "预览";
            }
        }

        // === Script Editor Show/Hide ===

        private static void ShowScriptEditor()
        {
            if (_scriptEditorVisible) return;
            
            // Hide main layout (make outerSplitView invisible)
            HideMainLayout();
            
            // Show the pre-created script editor panel
            if (_scriptEditorPanel != null)
            {
                UI.SetWidgetVisible(_scriptEditorPanel.Id, true);
            }
            
            _scriptEditorVisible = true;
            
            // Refresh directory tree inside the script editor panel
            RefreshDirectoryTree();
        }
        
        private static void HideScriptEditor()
        {
            if (!_scriptEditorVisible) return;
            
            // Hide the script editor panel
            if (_scriptEditorPanel != null)
            {
                UI.SetWidgetVisible(_scriptEditorPanel.Id, false);
            }
            
            _scriptEditorVisible = false;
            
            // Show main layout (make outerSplitView visible again)
            ShowMainLayout();
        }

        // === Project Structure Tree UI Creation ===

        private static ulong ProjectTool(string text)
        {
            ulong button = UI.CreateButton(_projectPanel.Id, 50f, 26f, text);
            UI.SetOnClick(button, ProjectToolClick);
            UI.ThemeSetBackground(button, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(button, ThemeRole.TextPrimary);
            return button;
        }

        // 调整分栏或窗口大小时只移动工具，搜索框和树的宽度由面板直接分配。
        private static void UpdateProjectHeader()
        {
            if (_projectAction == 0 || _project.Collapsed) return;
            float width = _screenWidth * UI.SplitViewGetSplitRatio(_outerSplitViewId)
                * UI.SplitViewGetSplitRatio(_innerHorizontalSplitViewId);
            bool shortcuts = width >= 250f;
            bool fullTitle = shortcuts ? width >= 288f : width >= 176f;
            UI.SetText(_projectTitle, fullTitle ? "项目层级" : "项目");
            UI.SetWidgetVisible(_projectTitle, width >= 84f);
            UI.SetWidgetVisible(_projectModels, shortcuts);
            UI.SetWidgetVisible(_projectScene, shortcuts);
            UI.SetWidgetVisible(_projectAction, width >= 136f);
            float x = Math.Max(0f, width - 66f);
            if (shortcuts)
            {
                UI.SetWidgetLayout(_projectModels, x - 112f, 7f, 50f, 26f);
                UI.SetWidgetLayout(_projectScene, x - 56f, 7f, 50f, 26f);
            }
            UI.SetWidgetLayout(_projectAction, x, 7f, 50f, 26f);
            UI.InputFieldSetPlaceholder(_projectSearchInputId, width < 150f ? "搜索" : "搜索实体或脚本");
        }

        private static void CreateProjectStructureTree()
        {
            ulong panel = _projectPanel.Id;
            ulong icon = UI.CreateIcon(panel, 10f, 11f, 18f, 18f, IconId.List);
            UI.ThemeSetIconColor(icon, ThemeRole.Accent);
            _projectTitle = UI.CreateLabel(panel, 34f, 8f, 72f, 24f, "项目层级");
            _projectModels = ProjectTool("资产");
            _projectScene = ProjectTool("场景");
            _projectAction = ProjectTool("收起");

            _projectSearchInputId = UI.CreateInputField(panel, 1f, 28f);
            UI.SetWidgetLayout(_projectSearchInputId, 10f, 40f, 1f, 28f);
            UI.SetCrossAxisFill(_projectSearchInputId, true);
            UI.InputFieldSetOnChange(_projectSearchInputId, _projectSearchChangeCallback);
            UpdateProjectHeader();
            LayoutViewportTools();

            _projectTreeViewId = UI.CreateTreeView(panel, 8f, 76f, 1f, 1f);
            _entitiesNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "场景实体", 0, true);
            _scriptsNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "项目脚本", 0, true);
            UI.TreeNodeSetIcon(_entitiesNodeId, IconId.Folder);
            UI.TreeNodeSetIcon(_scriptsNodeId, IconId.Console);
            UI.TreeViewSetOnSelect(_projectTreeViewId, _treeNodeSelectCallback);
            UI.TreeViewSetOnToggle(_projectTreeViewId, _treeNodeToggleCallback);
            _projectNoResults = UI.CreateLabel(panel, 12f, 84f, 1f, 24f, "没有匹配项");
            UI.ThemeSetText(_projectNoResults, ThemeRole.TextSecondary);
            UI.SetCrossAxisFill(_projectNoResults, true);
            UI.SetWidgetVisible(_projectNoResults, false);

            _projectScriptNodes.Clear();
            _entityNodeMap.Clear();
            if (!string.IsNullOrEmpty(_projectSearchQuery))
                UI.InputFieldSetText(_projectSearchInputId, _projectSearchQuery);
        }

        // === Toolbar Menus UI Creation ===

        private static void CreateToolbarMenus()
        {
            _fileMenuId = UI.CreatePopupMenu(0);
            UI.PopupMenuAddItem(_fileMenuId, "新建场景", "Ctrl+N", 1);
            UI.PopupMenuAddItem(_fileMenuId, "新建脚本", "", 2);
            UI.PopupMenuAddSeparator(_fileMenuId);
            UI.PopupMenuAddItem(_fileMenuId, "退出", "", 3);
            UI.PopupMenuSetOnClick(_fileMenuId, _fileMenuClickCallback);
            UI.SetWidgetLayer(_fileMenuId, 2);
            
            _openMenuId = UI.CreatePopupMenu(0);
            UI.PopupMenuAddItem(_openMenuId, "打开场景", "", 1);
            UI.PopupMenuAddItem(_openMenuId, "打开项目", "", 2);
            UI.PopupMenuAddItem(_openMenuId, "打开资源", "", 3);
            UI.PopupMenuSetOnClick(_openMenuId, _openMenuClickCallback);
            UI.SetWidgetLayer(_openMenuId, 2);
            
            _saveMenuId = UI.CreatePopupMenu(0);
            UI.PopupMenuAddItem(_saveMenuId, "保存场景", "Ctrl+S", 1);
            UI.PopupMenuAddItem(_saveMenuId, "保存全部", "", 2);
            UI.PopupMenuAddItem(_saveMenuId, "另存为...", "", 3);
            UI.PopupMenuSetOnClick(_saveMenuId, _saveMenuClickCallback);
            UI.SetWidgetLayer(_saveMenuId, 2);
        }

        // === Directory Tree UI Creation ===

        private static void RefreshDirectoryTree()
        {
            // Determine parent panel: use scriptEditorPanel when in script editor mode,
            // otherwise use projectPanel (main interface)
            ulong parentPanelId = 0;
            if (_scriptEditorVisible && _scriptEditorTreePanel != null)
            {
                parentPanelId = _scriptEditorTreePanel.Id;  // TreeView goes into the SplitView's left pane
            }
            else if (_projectPanel != null)
            {
                parentPanelId = _projectPanel.Id;
            }
            
            if (parentPanelId == 0) return;
            
            if (_directoryTreeViewId != 0)
            {
                UI.RemoveWidget(_directoryTreeViewId);
                _directoryTreeViewId = 0;
            }
            
            _fileItemPaths.Clear();
            _dirItemPaths.Clear();
            
            float mainHeight = _screenHeight - TOOLBAR_HEIGHT - STATUS_BAR_HEIGHT;
            // In script editor mode, TreeView is inside treePanel (SplitView handles sizing)
            // In main interface mode, TreeView has explicit size
            float treeHeight = _scriptEditorVisible ? mainHeight - 40f : mainHeight - 50f;
            _directoryTreeViewId = UI.CreateTreeView(parentPanelId, 10, 10, 200f, treeHeight);
            
            _directoryRootNodeId = UI.TreeViewAddNode(_directoryTreeViewId, 0, _currentDirectory, 0, true);
            UI.TreeNodeSetIcon(_directoryRootNodeId, IconId.Folder);
            
            if (_currentDirectory != "scripts" && Directory.GetParent(_currentDirectory) != null)
            {
                _directoryBackNodeId = UI.TreeViewAddNode(_directoryTreeViewId, _directoryRootNodeId, "返回上级", 0, false);
                UI.TreeNodeSetIcon(_directoryBackNodeId, IconId.Undo);
                _dirItemPaths[_directoryBackNodeId] = Directory.GetParent(_currentDirectory).FullName;
            }
            
            try
            {
                if (Directory.Exists(_currentDirectory))
                {
                    AddDirectoryItems(_directoryTreeViewId, _directoryRootNodeId, _currentDirectory);
                }
            }
            catch (Exception ex)
            {
                Log.Error("Editor", "reading directory: " + ex.Message);
            }
            
            UI.TreeViewSetOnSelect(_directoryTreeViewId, _treeNodeSelectCallback);
            UI.TreeViewSetOnToggle(_directoryTreeViewId, _treeNodeToggleCallback);
            UI.TreeViewExpandNode(_directoryTreeViewId, _directoryRootNodeId);
        }
        
        private static void AddDirectoryItems(ulong treeViewId, ulong parentNodeId, string path)
        {
            try
            {
                string[] dirs = Directory.GetDirectories(path);
                foreach (string dir in dirs)
                {
                    string name = Path.GetFileName(dir);
                    ulong nodeId = UI.TreeViewAddNode(treeViewId, parentNodeId, name, 0, true);
                    UI.TreeNodeSetIcon(nodeId, IconId.Folder);
                    _dirItemPaths[nodeId] = dir;
                    
                    AddDirectoryItems(treeViewId, nodeId, dir);
                }
                
                string[] files = Directory.GetFiles(path);
                foreach (string file in files)
                {
                    if (file.EndsWith(".cs") || file.EndsWith(".txt") || file.EndsWith(".json"))
                    {
                        string name = Path.GetFileName(file);
                        ulong nodeId = UI.TreeViewAddNode(treeViewId, parentNodeId, name, 0, false);
                        UI.TreeNodeSetIcon(nodeId, IconId.File);
                        _fileItemPaths[nodeId] = file;
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("Editor", ex.Message);
            }
        }
    }
}