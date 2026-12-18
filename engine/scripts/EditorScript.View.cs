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
            if (lower == "geometry" || lower == "mesh" || lower == "几何") return 0;
            if (lower == "position" || lower == "transform" || lower == "位置") return 1;
            if (lower == "render" || lower == "material" || lower == "渲染") return 2;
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
                    ulong lightId = _gameScene.CreateDirectionalLight();
                    UI.SceneSetEntityName(_gameScene.ScenePtr, lightId, "DirectionalLight");
                    _gameScene.SetGameState(GameState.Editing);
                }
            }
            else
            {
                Log.Info("Editor", "[CreateEditorLayout] 首次初始化 — 创建新Scene");
                _gameScene = new Scene();
                
                ulong lightId = _gameScene.CreateDirectionalLight();
                UI.SceneSetEntityName(_gameScene.ScenePtr, lightId, "DirectionalLight");
                
                _gameScene.SetGameState(GameState.Editing);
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
            UI.SetWidgetLayout(_pauseButtonId, -100f, -100f, 80f, 30f);
            UI.ThemeSetBackground(_pauseButtonId, ThemeRole.Warning);
            
            _toggleEditorBtn = new Button(_toolbar.Id, 100f, 30f, "编辑器");
            UI.SetWidgetLayout(_toggleEditorBtn.Id, _screenWidth - 120f, 5f, 100f, 30f);
            _toggleEditorBtn.SetOnClick(_toggleEditorClickCallback);
            UI.ThemeSetBackground(_toggleEditorBtn.Id, ThemeRole.Accent);

            _undoButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "撤销");
            UI.SetWidgetLayout(_undoButtonId, _screenWidth - 400f, 5f, 80f, 30f);
            UI.SetOnClick(_undoButtonId, _undoClickCallback);
            UI.ThemeSetBackground(_undoButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_undoButtonId, ThemeRole.TextPrimary);

            _redoButtonId = UI.CreateButton(_toolbar.Id, 80f, 30f, "重做");
            UI.SetWidgetLayout(_redoButtonId, _screenWidth - 310f, 5f, 80f, 30f);
            UI.SetOnClick(_redoButtonId, _redoClickCallback);
            UI.ThemeSetBackground(_redoButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_redoButtonId, ThemeRole.TextPrimary);

            ulong consoleBtnId = UI.CreateButton(_toolbar.Id, 80f, 30f, "Console");
            UI.SetWidgetLayout(consoleBtnId, _screenWidth - 220f, 5f, 80f, 30f);
            UI.SetOnClick(consoleBtnId, _consoleClickCallback);
            UI.ThemeSetBackground(consoleBtnId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(consoleBtnId, ThemeRole.TextPrimary);

            _themeButtonId = UI.CreateButton(_toolbar.Id, 90f, 30f, Theme.IsDark ? "浅色" : "深色");
            UI.SetWidgetLayout(_themeButtonId, _screenWidth - 500f, 5f, 90f, 30f);
            UI.SetOnClick(_themeButtonId, _themeClickCallback);
            UI.ThemeSetBackground(_themeButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_themeButtonId, ThemeRole.TextPrimary);

            // 0.2 画质循环按钮：Legacy → Low → Medium → High → Legacy（默认 Legacy，零回归）
            _qualityButtonId = UI.CreateButton(_toolbar.Id, 120f, 30f, "画质: Legacy");
            UI.SetWidgetLayout(_qualityButtonId, _screenWidth - 640f, 5f, 120f, 30f);
            UI.SetOnClick(_qualityButtonId, _qualityClickCallback);
            UI.ThemeSetBackground(_qualityButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_qualityButtonId, ThemeRole.TextPrimary);

            // 0.2 音频调试按钮：播放/停止工程内第一个音频资产（无资产时内置测试音）
            _audioTestButtonId = UI.CreateButton(_toolbar.Id, 90f, 30f, "音频测试");
            UI.SetWidgetLayout(_audioTestButtonId, _screenWidth - 800f, 5f, 90f, 30f);
            UI.SetOnClick(_audioTestButtonId, _audioTestCallback);
            UI.ThemeSetBackground(_audioTestButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_audioTestButtonId, ThemeRole.TextPrimary);

            // === SplitView-based Main Layout ===
            // Structure:
            //   OuterSplitView (Horizontal): LeftCenterZone | PropertiesPanel
            //     LeftCenterSplitView (Vertical): TopZone | AssetPanel
            //       InnerSplitView (Horizontal): ProjectPanel | PreviewPanel
            //     PropertiesPanel (with 5-tab TabWidget)

            // Outer Horizontal SplitView: Left+Center (75%) | Properties (25%)
            _outerSplitViewId = UI.CreateSplitView(rootId, 0, mainY, _screenWidth, mainHeight, 0);
            UI.SplitViewSetSplitRatio(_outerSplitViewId, 0.72f);
            UI.SplitViewSetMinRatio(_outerSplitViewId, 0.4f);
            UI.SplitViewSetMaxRatio(_outerSplitViewId, 0.9f);
            UI.SplitViewSetOnRatioChange(_outerSplitViewId, _outerSplitViewRatioCallback);

            // First pane of outer SplitView: LeftCenter zone
            _leftCenterPanel = new Panel(_outerSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            
            // Second pane of outer SplitView: Properties panel
            _rightPanel = new Panel(_outerSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);

            _rightMaxButtonId = UI.CreateButton(_rightPanel.Id, 26f, 22f, "□");
            UI.SetWidgetLayout(_rightMaxButtonId, _screenWidth * 0.28f - 34f, 8f, 26f, 22f);
            UI.SetOnClick(_rightMaxButtonId, _rightMaxClickCallback);
            UI.ThemeSetBackground(_rightMaxButtonId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_rightMaxButtonId, ThemeRole.TextPrimary);

            // LeftCenter Vertical SplitView: Top (70%) | Asset (30%)
            _leftCenterSplitViewId = UI.CreateSplitView(_leftCenterPanel.Id, 0, 0, 0, 0, 1);
            UI.SplitViewSetSplitRatio(_leftCenterSplitViewId, 0.7f);
            UI.SplitViewSetMinRatio(_leftCenterSplitViewId, 0.3f);
            UI.SplitViewSetMaxRatio(_leftCenterSplitViewId, 0.85f);
            UI.SplitViewSetOnRatioChange(_leftCenterSplitViewId, _leftCenterSplitViewRatioCallback);

            // First pane of LeftCenter SplitView: Top zone
            _topPanel = new Panel(_leftCenterSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);

            // Second pane of LeftCenter SplitView: Asset panel
            _assetPanel = new Panel(_leftCenterSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);

            // Inner Horizontal SplitView: Project (33%) | Preview (67%)
            _innerHorizontalSplitViewId = UI.CreateSplitView(_topPanel.Id, 0, 0, 0, 0, 0);
            UI.SplitViewSetSplitRatio(_innerHorizontalSplitViewId, 0.38f);
            UI.SplitViewSetMinRatio(_innerHorizontalSplitViewId, 0.15f);
            UI.SplitViewSetMaxRatio(_innerHorizontalSplitViewId, 0.5f);
            UI.SplitViewSetOnRatioChange(_innerHorizontalSplitViewId, _innerHorizontalSplitViewRatioCallback);

            // First pane of Inner SplitView: Project panel
            _projectPanel = new Panel(_innerHorizontalSplitViewId, 0, 0, 0, 0, ThemeRole.Panel);
            UI.CreateLabel(_projectPanel.Id, 10f, 10f, 200f, 25f, "项目结构");
            CreateProjectStructureTree();

            // Second pane of Inner SplitView: Preview panel
            _previewPanel = new Panel(_innerHorizontalSplitViewId, 0, 0, 0, 0, ThemeRole.Canvas);
            ulong previewIcon = UI.CreateIcon(_previewPanel.Id, 10f, 10f, 18f, 18f, IconId.Play);
            UI.ThemeSetIconColor(previewIcon, ThemeRole.Success);
            UI.CreateLabel(_previewPanel.Id, 34f, 10f, 200f, 25f, "游戏预览");
            
            float initialPreviewWidth = _screenWidth * 0.75f * 0.67f - 20f;
            float initialPreviewHeight = mainHeight * 0.7f - 50f;
            if (initialPreviewWidth < 100f) initialPreviewWidth = 100f;
            if (initialPreviewHeight < 100f) initialPreviewHeight = 100f;
            
            _previewWindowId = UI.CreatePreviewWindow(_previewPanel.Id, 10f, 40f, initialPreviewWidth, initialPreviewHeight, 1);
            UI.SetWidgetLayer(_previewWindowId, 0);
            UI.SetGamePreviewExtent((uint)(initialPreviewWidth * UI.GetContentScale()), (uint)(initialPreviewHeight * UI.GetContentScale()));
            CreateGizmoOverlay();

            // === Asset Panel: TabWidget spanning left+center bottom ===
            _assetTabWidget = new TabWidget(_assetPanel.Id, 5f, 5f, 0, 0);
            
            ulong modelTabContent = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            // ScrollView 会把直接子节点强制拉伸到整个视口；用 VStack 包一层，
            // 让“搜索框 + 模型网格”保持自身尺寸，而不是输入框占满面板。
            ulong modelContentStack = UI.CreateVStack(modelTabContent, 6f);
            UI.SetWidgetLayout(modelContentStack, 5f, 5f, 880f, 300f);

            _assetSearchInputId = UI.CreateInputField(modelContentStack, 320f, 24f);
            UI.SetWidgetLayout(_assetSearchInputId, 0f, 0f, 320f, 24f);
            UI.InputFieldSetPlaceholder(_assetSearchInputId, "搜索资产...");
            UI.InputFieldSetOnChange(_assetSearchInputId, _assetSearchChangeCallback);

            _assetModelGridViewId = UI.CreateGridView(modelContentStack, 0f, 0f, 860f, 240f, 64);
            _assetGridViewId = _assetModelGridViewId; // Legacy alias
            RefreshAssetGridView();
            UI.GridViewSetOnClick(_assetModelGridViewId, _gridViewClickCallback);
            
            ulong materialTabContent = UI.CreateScrollView(_assetTabWidget.Id, 0, 0, 0, 0);
            ulong materialContentStack = UI.CreateVStack(materialTabContent, 4f);
            UI.SetWidgetLayout(materialContentStack, 5f, 5f, 880f, 300f);
            UI.CreateLabel(materialContentStack, 300f, 22f, "材质库");
            int materialTotal = 0;
            int materialCategoryCount = AssetLibrary.GetCategoryCount();
            for (int mc = 0; mc < materialCategoryCount; mc++)
            {
                string materialCategory = AssetLibrary.GetCategoryName(mc);
                if (materialCategory == null) continue;
                if (materialCategory.IndexOf("Material", StringComparison.OrdinalIgnoreCase) < 0
                    && materialCategory.IndexOf("材质", StringComparison.Ordinal) < 0) continue;
                int materialCount = AssetLibrary.GetAssetCount(mc);
                for (int mi = 0; mi < materialCount; mi++)
                {
                    AssetInfo materialInfo = AssetLibrary.GetAssetInfo(mc, mi);
                    string materialName = string.IsNullOrEmpty(materialInfo.Name) ? "(unnamed)" : materialInfo.Name;
                    ulong materialButton = UI.CreateButton(materialContentStack, 300f, 26f, "🎨 " + materialName);
                    UI.SetOnClick(materialButton, _materialClickCallback);
                    _materialButtons[materialButton] = materialName;
                    materialTotal++;
                }
            }
            _materialTabItemCount = materialTotal;

            // 0.3 材质纹理编辑（task-45）：PBR albedo 纹理资产列表
            UI.CreateLabel(materialContentStack, 300f, 22f, "PBR albedo 纹理（AssetDatabase）");
            _textureCurrentLabelId = UI.CreateLabel(materialContentStack, 660f, 22f, "当前纹理: （未选择实体）");
            _textureAssetContainerId = UI.CreateVStack(materialContentStack, 3f);
            ulong textureControlRow = UI.CreateHStack(materialContentStack, 6f);
            ulong textureRefreshButton = UI.CreateButton(textureControlRow, 130f, 26f, "刷新纹理列表");
            UI.SetOnClick(textureRefreshButton, _textureRefreshCallback);
            ulong textureClearButton = UI.CreateButton(textureControlRow, 150f, 26f, "清除 albedo 纹理");
            UI.SetOnClick(textureClearButton, _textureClearCallback);
            _textureAssignStatusLabelId = UI.CreateLabel(materialContentStack, 680f, 22f, "纹理: 未加载");
            RefreshMaterialTextureList();
            
            ulong textureTabContent = 0;
            if (!_textureDockedRight)
            {
                textureTabContent = BuildTextureTabContent(_assetTabWidget.Id, false);
            }

            ulong scriptTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
            UI.CreateLabel(scriptTabContent, 200f, 25f, "脚本列表 (待实现)");
            
            ulong sceneTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
            UI.CreateLabel(sceneTabContent, 200f, 25f, "场景列表 (待实现)");

            // 0.2 工程资产数据库面板：扫描/导入 glTF + 扫描结果摘要
            ulong projectAssetTabContent = UI.CreateVStack(_assetTabWidget.Id, 6f);
            UI.CreateLabel(projectAssetTabContent, 460f, 24f, "工程资产数据库（AssetDatabase）");
            _assetScanButtonId = UI.CreateButton(projectAssetTabContent, 140f, 26f, "扫描工程资产");
            UI.SetOnClick(_assetScanButtonId, _assetScanCallback);
            _assetImportButtonId = UI.CreateButton(projectAssetTabContent, 140f, 26f, "导入 glTF/GLB");
            UI.SetOnClick(_assetImportButtonId, _assetImportCallback);
            _assetDbSummaryLabelId = UI.CreateLabel(projectAssetTabContent, 640f, 24f, "资产: 未初始化");
            UI.CreateLabel(projectAssetTabContent, 640f, 22f, "扫描结果同时输出到 Console；AssetId 可用 UI.AssetGetAsset(index) 查询");

            // 0.2 场景 / Prefab / Player 导出（task-21）
            UI.CreateLabel(projectAssetTabContent, 520f, 24f, "场景 / Prefab / Player 导出（task-21）");            ulong sceneSaveButton = UI.CreateButton(projectAssetTabContent, 150f, 26f, "保存当前场景");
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
            UI.CreateLabel(projectAssetTabContent, 520f, 24f, "项目模板（0.4）");
            ulong newProjectButton = UI.CreateButton(projectAssetTabContent, 180f, 26f, "新建项目（模板）");
            UI.SetOnClick(newProjectButton, _newProjectOpenCallback);
            UI.CreateLabel(projectAssetTabContent, 720f, 22f,
                "模板目录: engine/templates（empty-3d / action-sandbox）");

            // 0.3 Profiler 面板（task-39）：CPU 帧时间 ring buffer/FPS/启动耗时/场景与资产统计
            _profilerTabContentId = UI.CreateVStack(_assetTabWidget.Id, 5f);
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
            ulong buildSettingsTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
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
            ulong animationTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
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
            ulong packageTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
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
            ulong pluginTabContent = UI.CreateVStack(_assetTabWidget.Id, 5f);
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
            _assetTabWidget.AddTab("脚本", scriptTabContent, false);
            _assetTabWidget.AddTab("场景", sceneTabContent, false);
            _assetTabWidget.AddTab("工程", projectAssetTabContent, false);
            _assetTabWidget.AddTab("Profiler", _profilerTabContentId, false);
            _assetTabWidget.AddTab("Build", buildSettingsTabContent, false);
            _assetTabWidget.AddTab("动画", animationTabContent, false);
            _assetTabWidget.AddTab("包", packageTabContent, false);
            _assetTabWidget.AddTab("插件", pluginTabContent, false);
            _assetTabWidget.SetReorderable(true);

            // === Properties Panel: 5-tab TabWidget ===
            ulong inspectorIcon = UI.CreateIcon(_rightPanel.Id, 10f, 10f, 18f, 18f, IconId.Settings);
            UI.ThemeSetIconColor(inspectorIcon, ThemeRole.TextSecondary);
            UI.CreateLabel(_rightPanel.Id, 34f, 10f, 200f, 25f, "属性编辑");
            
            float tabWidgetY = 40f;
            float tabWidgetHeight = mainHeight - tabWidgetY - 10f;
            
            _propsTabWidget = new TabWidget(_rightPanel.Id, 5f, tabWidgetY, 0, tabWidgetHeight);
            
            // 属性页内容用 VStack 直接作为 Tab 内容。
            // ScrollView 在“隐藏 Tab 首次显示”时会保留 0 尺寸（已知布局缺陷），
            // 会导致切换主题/切 Tab 后属性行不可见；属性列表本身很短，先不套 ScrollView。
            _geometryTabContentId = UI.CreateVStack(_propsTabWidget.Id, 5f);
            ulong geometryVStack = _geometryTabContentId;
            
            _positionTabContentId = UI.CreateVStack(_propsTabWidget.Id, 5f);
            ulong positionVStack = _positionTabContentId;
            
            _renderTabContentId = UI.CreateVStack(_propsTabWidget.Id, 5f);
            ulong renderVStack = _renderTabContentId;
            
            // === 管线选择区域 (渲染tab顶部) ===
            UI.CreateLabel(renderVStack, RIGHT_PANEL_WIDTH - 40f, 20f, "管线选择:");
            
            ulong pipelineHStack = UI.CreateHStack(renderVStack, 5f);
            _pipelineDropdownId = UI.CreateDropdown(pipelineHStack, RIGHT_PANEL_WIDTH - 70f, 25f);
            
// 设置Dropdown选项 — 通过FFI获取可用管线名
            string[] names = UI.GetPipelineNames();
            if (names.Length > 0)
            {
                _pipelineNames = names;
            }
            else
            {
                // Fallback: include both rasterization and ray_tracing even if not yet registered
                _pipelineNames = new string[] { "rasterization", "ray_tracing" };
            }
            UI.DropdownSetOptions(_pipelineDropdownId, _pipelineNames);
            
            // 设置当前选中项 — 通过FFI获取当前活跃管线名
            string current = UI.GetActivePipelineName();
            _currentPipeline = current;
            int selectedIndex = 0;
            for (int i = 0; i < _pipelineNames.Length; i++)
            {
                if (_pipelineNames[i] == current) { selectedIndex = i; break; }
            }
            UI.DropdownSetSelected(_pipelineDropdownId, (ulong)selectedIndex);
            
            // 注册选择回调
            _pipelineDropdownSelectCallback = new UI.DropdownSelectCallbackDelegate(OnPipelineSelected);
            UI.DropdownSetOnSelect(_pipelineDropdownId, _pipelineDropdownSelectCallback);
            
            // 分隔Label
            UI.CreateLabel(renderVStack, RIGHT_PANEL_WIDTH - 40f, 10f, "");
            
            // 当前管线信息Label
            _pipelineInfoLabelId = UI.CreateLabel(renderVStack, RIGHT_PANEL_WIDTH - 40f, 20f, "当前管线: " + _currentPipeline);

            // 0.2 per-entity PBR 材质编辑（task-26）
            BuildPbrMaterialPanel(renderVStack);
            
            _motionTabContentId = UI.CreateVStack(_propsTabWidget.Id, 5f);
            
            _physicsTabContentId = UI.CreateVStack(_propsTabWidget.Id, 5f);
            ulong physicsVStack = _physicsTabContentId;

            // Build property panels for each category tab
            _propertyDescriptors.Clear();
            _propertyCallbacks.Clear();
            _propertyInputFieldCallbacks.Clear();
            
            uint propCount = UI.EntityGetPropertyCount();
            
            // Categorize properties into tab content containers
            for (uint i = 0; i < propCount; i++)
            {
                string name = UI.EntityGetPropertyName(i);
                uint type = UI.EntityGetPropertyType(i);
                string category = UI.EntityGetPropertyCategory(i);
                bool readOnly = UI.EntityGetPropertyReadOnly(i);
                
                int tabIndex = MapCategoryToTabIndex(category);
                ulong targetContainer;
                
                switch (tabIndex)
                {
                    case 0: targetContainer = geometryVStack; break;
                    case 1: targetContainer = positionVStack; break;
                    case 2: targetContainer = renderVStack; break;
                    case 3: targetContainer = _motionTabContentId; break;
                    case 4: targetContainer = physicsVStack; break;
                    default: targetContainer = positionVStack; break;
                }
                
                BuildSingleProperty(targetContainer, name, type, category, readOnly);
            }
            
            // Build Motion tab: script dropdown + 绑定 button + binding list
            BuildMotionTab(_motionTabContentId);
            
            // 属性页直接使用 VStack，无需 ScrollView content size。
            
            _propsTabWidget.AddTab("几何", _geometryTabContentId, false);
            _propsTabWidget.AddTab("位置", _positionTabContentId, false);
            _propsTabWidget.AddTab("渲染", _renderTabContentId, false);
            _propsTabWidget.AddTab("运动", _motionTabContentId, false);
            _propsTabWidget.AddTab("物理", _physicsTabContentId, false);
            if (_textureDockedRight)
            {
                ulong rightTextureContent = BuildTextureTabContent(_propsTabWidget.Id, true);
                _propsTabWidget.AddTab("纹理", rightTextureContent, false);
            }
            _propsTabWidget.SetOnSelect(_tabSelectCallback);

            // === Status Bar (fixed, bottom) ===
            _statusBar = new Panel(rootId, 0, statusY, _screenWidth, STATUS_BAR_HEIGHT, ThemeRole.ToolbarBg);
            _statusItems = new List(_statusBar.Id, 0f, true);
            UI.SetWidgetLayout(_statusItems.Id, 10f, 0f, _screenWidth - 20f, STATUS_BAR_HEIGHT);
            
            float fontSize = 15f;
            float itemHeight = STATUS_BAR_HEIGHT - 4f;
            
            _fpsItem = _statusItems.AddItem("FPS: 0", false);
            UI.SetWidgetLayout(_fpsItem.Id, 0f, 2f, 110f, itemHeight);
            UI.SetListItemFontSize(_fpsItem.Id, fontSize);

            _statusItem = _statusItems.AddItem("状态: 就绪", true);
            UI.SetWidgetLayout(_statusItem.Id, 120f, 2f, 130f, itemHeight);
            UI.SetListItemFontSize(_statusItem.Id, fontSize);

            _projectItem = _statusItems.AddItem("项目: 未命名", true);
            UI.SetWidgetLayout(_projectItem.Id, 260f, 2f, 130f, itemHeight);
            UI.SetListItemFontSize(_projectItem.Id, fontSize);

            _selectionItem = _statusItems.AddItem("选择: 0", true);
            UI.SetWidgetLayout(_selectionItem.Id, 400f, 2f, 110f, itemHeight);
            UI.SetListItemFontSize(_selectionItem.Id, fontSize);

            _themeItem = _statusItems.AddItem(Theme.IsDark ? "主题: 深色" : "主题: 浅色", true);
            UI.SetWidgetLayout(_themeItem.Id, 520f, 2f, 120f, itemHeight);
            UI.SetListItemFontSize(_themeItem.Id, fontSize);

            // 0.2 渲染质量/PBR 摘要（文本由 Update() 每帧刷新，见 EditorScript.cs）
            _renderItem = _statusItems.AddItem("渲染: Legacy", true);
            UI.SetWidgetLayout(_renderItem.Id, 650f, 2f, 270f, itemHeight);
            UI.SetListItemFontSize(_renderItem.Id, fontSize);

            // 0.2 资产数据库 / 音频状态摘要（task-16）
            _assetItem = _statusItems.AddItem("资产: -", true);
            UI.SetWidgetLayout(_assetItem.Id, 930f, 2f, 110f, itemHeight);
            UI.SetListItemFontSize(_assetItem.Id, fontSize);

            _audioItem = _statusItems.AddItem("音频: -", true);
            UI.SetWidgetLayout(_audioItem.Id, 1050f, 2f, 110f, itemHeight);
            UI.SetListItemFontSize(_audioItem.Id, fontSize);

            _errorItem = _statusItems.AddItem("错误: 0", true);
            UI.SetWidgetLayout(_errorItem.Id, 1170f, 2f, 100f, itemHeight);
            UI.SetListItemFontSize(_errorItem.Id, fontSize);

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

        private static ulong BuildTextureTabContent(ulong parentId, bool compact)
        {
            ulong textureTabContent = UI.CreateScrollView(parentId, 0, 0, 0, 0);
            ulong textureContentStack = UI.CreateVStack(textureTabContent, 6f);
            UI.SetWidgetLayout(textureContentStack, 5f, 5f, compact ? 320f : 880f, 300f);
            UI.CreateLabel(textureContentStack, 300f, 22f, "纹理库");
            _assetTextureGridViewId = UI.CreateGridView(textureContentStack, 0f, 0f, compact ? 300f : 860f, 240f, compact ? 48 : 64);
            RefreshTextureGridView();
            UI.GridViewSetOnClick(_assetTextureGridViewId, _textureGridClickCallback);
            _assetTextureTabContentId = textureTabContent;
            return textureTabContent;
        }

        // === Build a single property widget into a target container ===
        // 现代 Inspector 行：一行内 Label + 输入控件，避免标签/输入各占一行。
        private static ulong CreatePropertyRow(ulong parentContainerId, string displayName, out ulong labelId)
        {
            ulong rowId = UI.CreateHStack(parentContainerId, 6f);
            string labelText = displayName.Length > 10 ? displayName.Substring(0, 9) + "." : displayName;
            labelId = UI.CreateLabel(rowId, 150f, 24f, labelText + ":");
            return rowId;
        }

        private static void BuildSingleProperty(ulong parentContainerId, string name, uint type, string category, bool readOnly)
        {
            PropertyDescriptor desc = new PropertyDescriptor();
            desc.Name = name;
            desc.Type = type;
            desc.Category = category;
            desc.ReadOnly = readOnly;

            string displayName = name.Length > 0 ? name.Substring(0, 1).ToUpper() + name.Substring(1) : name;
            ulong rowId = CreatePropertyRow(parentContainerId, displayName, out desc.LabelId);

            if (type == 1) // Float3
            {
                desc.WidgetIds = new ulong[3];
                string[] axisLabels = new string[] { "X", "Y", "Z" };
                for (int j = 0; j < 3; j++)
                {
                    ulong inputId = UI.CreateInputField(rowId, 52f, 24f);
                    UI.InputFieldSetPlaceholder(inputId, axisLabels[j]);

                    string propName = name;
                    int compIdx = j;

                    PropertyChangeCallback pcb = delegate(ulong wid, string txt) {
                        HandleFloat3ComponentChange(propName, compIdx, wid, txt);
                    };
                    _propertyCallbacks[inputId] = pcb;

                    UI.InputFieldChangeCallbackDelegate ifcb = delegate(ulong wid, string txt) {
                        HandleFloat3ComponentChange(propName, compIdx, wid, txt);
                    };
                    _propertyInputFieldCallbacks[inputId] = ifcb;
                    UI.InputFieldSetOnChange(inputId, ifcb);

                    desc.WidgetIds[j] = inputId;
                }
            }
            else if (type == 2) // String
            {
                if (readOnly)
                {
                    ulong valueLabelId = UI.CreateLabel(rowId, 155f, 22f, "");
                    desc.WidgetIds = new ulong[] { valueLabelId };
                }
                else
                {
                    ulong inputId = UI.CreateInputField(rowId, 155f, 24f);
                    UI.InputFieldSetPlaceholder(inputId, displayName);

                    string propName = name;

                    PropertyChangeCallback pcb = delegate(ulong wid, string txt) {
                        HandleStringPropertyChange(propName, wid, txt);
                    };
                    _propertyCallbacks[inputId] = pcb;

                    UI.InputFieldChangeCallbackDelegate ifcb = delegate(ulong wid, string txt) {
                        pcb(wid, txt);
                    };
                    _propertyInputFieldCallbacks[inputId] = ifcb;
                    UI.InputFieldSetOnChange(inputId, ifcb);

                    desc.WidgetIds = new ulong[] { inputId };
                }
            }
            else if (type == 4) // Int
            {
                if (readOnly)
                {
                    ulong valueLabelId = UI.CreateLabel(rowId, 155f, 22f, "");
                    desc.WidgetIds = new ulong[] { valueLabelId };
                }
                else
                {
                    ulong inputId = UI.CreateInputField(rowId, 155f, 24f);
                    UI.InputFieldSetPlaceholder(inputId, "0");

                    string propName = name;

                    PropertyChangeCallback pcb = delegate(ulong wid, string txt) {
                        HandleIntPropertyChange(propName, wid, txt);
                    };
                    _propertyCallbacks[inputId] = pcb;

                    UI.InputFieldChangeCallbackDelegate ifcb = delegate(ulong wid, string txt) {
                        pcb(wid, txt);
                    };
                    _propertyInputFieldCallbacks[inputId] = ifcb;
                    UI.InputFieldSetOnChange(inputId, ifcb);

                    desc.WidgetIds = new ulong[] { inputId };
                }
            }
            else if (type == 0) // Float
            {
                if (readOnly)
                {
                    ulong valueLabelId = UI.CreateLabel(rowId, 155f, 22f, "");
                    desc.WidgetIds = new ulong[] { valueLabelId };
                }
                else
                {
                    ulong inputId = UI.CreateInputField(rowId, 155f, 24f);
                    UI.InputFieldSetPlaceholder(inputId, "0");

                    string propName = name;

                    PropertyChangeCallback pcb = delegate(ulong wid, string txt) {
                        HandleFloatPropertyChange(propName, wid, txt);
                    };
                    _propertyCallbacks[inputId] = pcb;

                    UI.InputFieldChangeCallbackDelegate ifcb = delegate(ulong wid, string txt) {
                        pcb(wid, txt);
                    };
                    _propertyInputFieldCallbacks[inputId] = ifcb;
                    UI.InputFieldSetOnChange(inputId, ifcb);

                    desc.WidgetIds = new ulong[] { inputId };
                }
            }
            else if (type == 3) // Bool
            {
                if (readOnly)
                {
                    ulong valueLabelId = UI.CreateLabel(rowId, 155f, 22f, "");
                    desc.WidgetIds = new ulong[] { valueLabelId };
                }
                else
                {
                    ulong inputId = UI.CreateInputField(rowId, 155f, 24f);
                    UI.InputFieldSetPlaceholder(inputId, "true/false");

                    string propName = name;

                    PropertyChangeCallback pcb = delegate(ulong wid, string txt) {
                        HandleBoolPropertyChange(propName, wid, txt);
                    };
                    _propertyCallbacks[inputId] = pcb;

                    UI.InputFieldChangeCallbackDelegate ifcb = delegate(ulong wid, string txt) {
                        pcb(wid, txt);
                    };
                    _propertyInputFieldCallbacks[inputId] = ifcb;
                    UI.InputFieldSetOnChange(inputId, ifcb);

                    desc.WidgetIds = new ulong[] { inputId };
                }
            }
            else
            {
                desc.LabelId = 0;
                desc.WidgetIds = new ulong[0];
            }

            _propertyDescriptors.Add(desc);
        }

        // === Build a single script property widget (Slider or InputField + Min/Max/Step/Initial) ===
        private static ScriptPropertyInfo BuildSingleScriptProperty(ulong parentId, ScriptPropertyDescriptor descriptor, ulong entityId, int bindingIndex, ulong instanceId, Type scriptType)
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

            // === Label (Wrap模式) ===
            ulong labelId = UI.CreateLabel(parentId, 0, 20f, displayName + ":");
            UI.SetLabelWrapMode(labelId, 1);

            // === 主控件: Slider 或 InputField ===
            ulong mainWidgetId = 0;
            if (descriptor.Widget == "slider")
            {
                mainWidgetId = UI.CreateSlider(parentId, 150f, 24f);
                UI.SliderSetRange(mainWidgetId, effectiveMin, effectiveMax);
                UI.SliderSetStep(mainWidgetId, effectiveStep);
                UI.SliderSetValue(mainWidgetId, currentRuntimeValue);
            }
            else
            {
                // "input" 或其他 → InputField
                mainWidgetId = UI.CreateInputField(parentId, 150f, 24f);
                UI.InputFieldSetText(mainWidgetId, currentRuntimeValue.ToString());
                UI.InputFieldSetPlaceholder(mainWidgetId, displayName);
            }
            info.MainWidgetId = mainWidgetId;

            // === Min/Max/Step/Initial: 两行布局，避免窄属性面板横向溢出 ===
            ulong configVStack = UI.CreateVStack(parentId, 3f);

            ulong configRow1 = UI.CreateHStack(configVStack, 6f);
            // Min
            ulong minLabelId = UI.CreateLabel(configRow1, 40f, 20f, "Min");
            ulong minInputId = UI.CreateInputField(configRow1, 70f, 24f);
            UI.InputFieldSetText(minInputId, effectiveMin.ToString());
            UI.InputFieldSetPlaceholder(minInputId, "Min");
            info.MinInputId = minInputId;
            info.CurrentMin = effectiveMin;

            // Max
            ulong maxLabelId = UI.CreateLabel(configRow1, 40f, 20f, "Max");
            ulong maxInputId = UI.CreateInputField(configRow1, 70f, 24f);
            UI.InputFieldSetText(maxInputId, effectiveMax.ToString());
            UI.InputFieldSetPlaceholder(maxInputId, "Max");
            info.MaxInputId = maxInputId;
            info.CurrentMax = effectiveMax;

            ulong configRow2 = UI.CreateHStack(configVStack, 6f);
            // Step
            ulong stepLabelId = UI.CreateLabel(configRow2, 40f, 20f, "Step");
            ulong stepInputId = UI.CreateInputField(configRow2, 70f, 24f);
            UI.InputFieldSetText(stepInputId, effectiveStep.ToString());
            UI.InputFieldSetPlaceholder(stepInputId, "Step");
            info.StepInputId = stepInputId;
            info.CurrentStep = effectiveStep;

            // Init
            ulong initLabelId = UI.CreateLabel(configRow2, 40f, 20f, "Init");
            ulong initInputId = UI.CreateInputField(configRow2, 70f, 24f);
            UI.InputFieldSetText(initInputId, effectiveInitial.ToString());
            UI.InputFieldSetPlaceholder(initInputId, "Init");
            info.InitialInputId = initInputId;
            info.CurrentInitial = effectiveInitial;

            // 注册 Min/Max/Step/Initial input → mainWidget 映射（回调路由用）
            _scriptMinMaxInitialToMainWidgetMap[minInputId] = mainWidgetId;
            _scriptMinMaxInitialToMainWidgetMap[maxInputId] = mainWidgetId;
            _scriptMinMaxInitialToMainWidgetMap[stepInputId] = mainWidgetId;
            _scriptMinMaxInitialToMainWidgetMap[initInputId] = mainWidgetId;

            // 注册 mainWidget → ScriptPropertyInfo 映射（回调路由用）
            _scriptPropertyInfoMap[mainWidgetId] = info;

            return info;
        }

        // === Build Motion tab: script dropdown + 绑定 button + binding list ===
        private static void BuildMotionTab(ulong motionTabContentId)
        {
            // Script selection section
            UI.CreateLabel(motionTabContentId, RIGHT_PANEL_WIDTH - 40f, 20f, "脚本绑定:");
            
            ulong scriptHStack = UI.CreateHStack(motionTabContentId, 5f);
            _scriptDropdownId = UI.CreateDropdown(scriptHStack, 220f, 25f);
            string[] scriptOptions = _availableScripts.Count > 0 ? _availableScripts.ToArray() : new string[] { "无可用脚本" };
            UI.DropdownSetOptions(_scriptDropdownId, scriptOptions);
            UI.DropdownSetOnSelect(_scriptDropdownId, _scriptDropdownSelectCallback);
            
            _bindScriptBtnId = UI.CreateButton(scriptHStack, 50f, 25f, "绑定");
            UI.SetOnClick(_bindScriptBtnId, _bindScriptClickCallback);
            
            // Script bindings list container
            _scriptsListContainerId = UI.CreateVStack(motionTabContentId, 5f);
        }

        // === Update ScrollView content size based on child count ===
        private static void UpdatePropertyScrollViewContentSize(ulong scrollViewId, ulong contentVStackId)
        {
            uint childCount = UI.WidgetGetChildCount(contentVStackId);
            float estimatedHeight = childCount * 30f; // rough estimate per property row
            UI.ScrollViewSetContentSize(scrollViewId, RIGHT_PANEL_WIDTH - 20f, estimatedHeight);
        }

        // === Resize Handling ===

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
            if (_toggleEditorBtn != null)
                UI.SetWidgetLayout(_toggleEditorBtn.Id, _screenWidth - 100f, 5f, 80f, 30f);
            
            // Outer SplitView: fills the main area between toolbar and status bar
            if (_outerSplitViewId != 0)
                UI.SetWidgetLayout(_outerSplitViewId, 0, mainY, _screenWidth, mainHeight);
            
            // SplitView handles child panel sizing automatically via layout_split_view_children
            
            // Status bar
            if (_statusBar != null)
                UI.SetWidgetLayout(_statusBar.Id, 0, statusY, _screenWidth, STATUS_BAR_HEIGHT);
            
            // Update preview window extent after layout pass
            UpdatePreviewExtent();
            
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

        // === Update preview window extent based on actual preview panel layout ===
        private static void UpdatePreviewExtent()
        {
            if (_previewWindowId == 0 || _previewPanel == null || _scriptEditorVisible) return;
            
            float[] previewLayout = UI.WidgetGetLayout(_previewPanel.Id);
            if (previewLayout != null && previewLayout.Length >= 4)
            {
                float previewWidth = previewLayout[2] - 20f;
                float previewHeight = previewLayout[3] - 50f;
                if (previewWidth < 50f) previewWidth = 50f;
                if (previewHeight < 50f) previewHeight = 50f;
                
                UI.SetWidgetLayout(_previewWindowId, 10f, 40f, previewWidth, previewHeight);
                // Scale logical dimensions by content_scale to match physical pixel FBO size
                uint physWidth = (uint)(previewWidth * UI.GetContentScale());
                uint physHeight = (uint)(previewHeight * UI.GetContentScale());
                UI.SetGamePreviewExtent(physWidth, physHeight);
            }
        }

        // === SplitView Ratio Change Callbacks ===

        private static void OnOuterSplitViewRatioChange(ulong widgetId, float ratio)
        {
            // Outer split changed: update preview extent + dock layout
            UpdatePreviewExtent();
            SaveDockLayout();
        }

        private static void OnLeftCenterSplitViewRatioChange(ulong widgetId, float ratio)
        {
            // LeftCenter vertical split changed: update preview extent + dock layout
            UpdatePreviewExtent();
            SaveDockLayout();
        }

        private static void OnInnerHorizontalSplitViewRatioChange(ulong widgetId, float ratio)
        {
            // Inner horizontal split changed: update preview extent + dock layout
            UpdatePreviewExtent();
            SaveDockLayout();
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
            
            // Restore preview extent after main layout is visible again
            UpdatePreviewExtent();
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

        private static void CreateProjectStructureTree()
        {
            float mainHeight = _screenHeight - TOOLBAR_HEIGHT - STATUS_BAR_HEIGHT;
            float estimatedProjectHeight = mainHeight * 0.7f * 0.67f - 50f;
            if (estimatedProjectHeight < 100f) estimatedProjectHeight = 100f;
            
            _projectSearchInputId = UI.CreateInputField(_projectPanel.Id, 240f, 26f);
            UI.SetWidgetLayout(_projectSearchInputId, 10f, 8f, 240f, 26f);
            UI.InputFieldSetPlaceholder(_projectSearchInputId, "搜索实体...");
            UI.InputFieldSetOnChange(_projectSearchInputId, _projectSearchChangeCallback);

            _projectTreeViewId = UI.CreateTreeView(_projectPanel.Id, 10, 40, 340f, estimatedProjectHeight);
            
            _assetsNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "📦 Assets", 0, true);
            _scenesNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "🎬 Scenes", 0, true);
            _scriptsNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "📜 Scripts", 0, true);
            _entitiesNodeId = UI.TreeViewAddNode(_projectTreeViewId, 0, "🧩 Entities", 0, true);
            
            _nodeIdToName[_assetsNodeId] = "Assets";
            _nodeIdToName[_scenesNodeId] = "Scenes";
            _nodeIdToName[_scriptsNodeId] = "Scripts";
            _nodeIdToName[_entitiesNodeId] = "Entities";
            
            foreach (var script in _availableScripts)
            {
                ulong scriptNodeId = UI.TreeViewAddNode(_projectTreeViewId, _scriptsNodeId, "📝 " + script, 0, false);
                _nodeIdToName[scriptNodeId] = script;
            }
            
            if (_gameScene != null)
            {
                int entityCount = _gameScene.GetEntityCount();
                for (int i = 0; i < entityCount; i++)
                {
                    ulong entityId = _gameScene.GetEntityId(i);
                    string name = UI.SceneGetEntityName(_gameScene.ScenePtr, entityId);
                    ulong nodeId = UI.TreeViewAddNode(_projectTreeViewId, _entitiesNodeId, "🔷 " + name, entityId, false);
                    _entityNodeMap[entityId] = nodeId;
                    _nodeIdToName[nodeId] = name;
                }
            }
            
            UI.TreeViewSetOnSelect(_projectTreeViewId, _treeNodeSelectCallback);
            UI.TreeViewSetOnToggle(_projectTreeViewId, _treeNodeToggleCallback);
            
            // Restore expansion state
            if (_expandedNodeNames.Count > 0)
            {
                if (_expandedNodeNames.Contains("Assets")) UI.TreeViewExpandNode(_projectTreeViewId, _assetsNodeId);
                else UI.TreeViewCollapseNode(_projectTreeViewId, _assetsNodeId);
                if (_expandedNodeNames.Contains("Scenes")) UI.TreeViewExpandNode(_projectTreeViewId, _scenesNodeId);
                else UI.TreeViewCollapseNode(_projectTreeViewId, _scenesNodeId);
                if (_expandedNodeNames.Contains("Scripts")) UI.TreeViewExpandNode(_projectTreeViewId, _scriptsNodeId);
                else UI.TreeViewCollapseNode(_projectTreeViewId, _scriptsNodeId);
                if (_expandedNodeNames.Contains("Entities")) UI.TreeViewExpandNode(_projectTreeViewId, _entitiesNodeId);
                else UI.TreeViewCollapseNode(_projectTreeViewId, _entitiesNodeId);
            }
            else
            {
                UI.TreeViewExpandNode(_projectTreeViewId, _assetsNodeId);
                UI.TreeViewExpandNode(_projectTreeViewId, _scenesNodeId);
                UI.TreeViewExpandNode(_projectTreeViewId, _scriptsNodeId);
                UI.TreeViewExpandNode(_projectTreeViewId, _entitiesNodeId);
                _expandedNodeNames.Add("Assets");
                _expandedNodeNames.Add("Scenes");
                _expandedNodeNames.Add("Scripts");
                _expandedNodeNames.Add("Entities");
            }
        }

        // === Asset Grid View UI Creation ===

        private static void CreateAssetGridView()
        {
            // Legacy method - now assets are in TabWidget
            // This method is kept for backward compatibility but creates in the model tab
            if (_assetModelGridViewId != 0) return;
            
            _assetModelGridViewId = UI.CreateGridView(_assetPanel.Id, 10, 40, 200f, 150f, 64);
            RefreshAssetGridView();
            UI.GridViewSetOnClick(_assetModelGridViewId, _gridViewClickCallback);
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
            
            _directoryRootNodeId = UI.TreeViewAddNode(_directoryTreeViewId, 0, "📁 " + _currentDirectory, 0, true);
            
            if (_currentDirectory != "scripts" && Directory.GetParent(_currentDirectory) != null)
            {
                _directoryBackNodeId = UI.TreeViewAddNode(_directoryTreeViewId, _directoryRootNodeId, "⬆️ 返回上级", 0, false);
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
                    ulong nodeId = UI.TreeViewAddNode(treeViewId, parentNodeId, "📁 " + name, 0, true);
                    _dirItemPaths[nodeId] = dir;
                    
                    AddDirectoryItems(treeViewId, nodeId, dir);
                }
                
                string[] files = Directory.GetFiles(path);
                foreach (string file in files)
                {
                    if (file.EndsWith(".cs") || file.EndsWith(".txt") || file.EndsWith(".json"))
                    {
                        string name = Path.GetFileName(file);
                        ulong nodeId = UI.TreeViewAddNode(treeViewId, parentNodeId, "📄 " + name, 0, false);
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