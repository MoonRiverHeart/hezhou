using System;

namespace Hezhou
{
    // 同一编辑器动作同时服务即时断言和延迟截图。
    internal static class EditorTestActions
    {
        public static ulong NewSelectedCube()
        {
            EditorScript.TestNewScene();
            ulong cube = EditorScript.TestCreateMeshEntity(0);
            TestCheck.Require(cube != 0 && EditorScript.TestSelectEntity(cube), "创建或选择 Cube 失败");
            return cube;
        }

        public static ulong BindRotation()
        {
            ulong cube = NewSelectedCube();
            EditorScript.TestSetPropertyTab(3);
            EditorScript.TestSelectScript("RotationScript.cs");
            EditorScript.TestClickBindButton();
            return cube;
        }

        public static void DragChild(out ulong parent, out ulong child)
        {
            EditorScript.TestNewScene();
            parent = EditorScript.TestCreateMeshEntity(0);
            child = EditorScript.TestCreateMeshEntity(0);
            TestCheck.Require(parent != 0 && child != 0, "创建父子实体失败");
            EditorScript.TestHierarchyDrop(child, parent);
            TestCheck.Equal(parent, EditorScript.TestGetParent(child), "层级拖拽未挂载子实体");
        }

        public static void SelectRange(bool spread)
        {
            EditorScript.TestNewScene();
            ulong a = EditorScript.TestCreateMeshEntity(0);
            ulong b = EditorScript.TestCreateMeshEntity(0);
            ulong c = EditorScript.TestCreateMeshEntity(0);
            if (spread)
            {
                EditorScript.TestSetPosition(a, -2f, 0.5f, 0f);
                EditorScript.TestSetPosition(b, 0f, 0.5f, 0f);
                EditorScript.TestSetPosition(c, 2f, 0.5f, 0f);
            }
            EditorScript.TestSelectEntity(a);
            EditorScript.TestShiftRangeSelect(a, c);
            TestCheck.Equal(3, EditorScript.TestGetSelectedCount(), "范围选择数量");
        }
    }

    public static class IntentTestRunner
    {
        public static void RunAll()
        {
            var plan = new UITestPlan();
            plan.Add("intent.new_scene_defaults", NewSceneDefaults);
            plan.Add("intent.create_select_delete_entity", CreateSelectDeleteEntity);
            plan.Add("intent.parent_child_hierarchy", ParentChildHierarchy);
            plan.Add("intent.undo_redo_property", UndoRedoProperty);
            plan.Add("intent.multi_select_batch", MultiSelectBatch);
            plan.Add("intent.bind_rotation_script", BindRotationScript);
            plan.Add("intent.icon_system", IconSystem);
            plan.Add("intent.shift_range_select", ShiftRangeSelect);
            plan.Add("intent.command_palette", CommandPalette);
            plan.Add("intent.console_source_location", ConsoleSourceLocation);
            plan.Add("intent.hierarchy_drag", HierarchyDrag);
            plan.Add("intent.material_browser", MaterialBrowser);
            plan.Add("intent.gizmo_translate", GizmoTranslate);
            plan.Add("intent.material_assign", MaterialAssign);
            plan.Add("intent.gizmo_scale", GizmoScale);
            plan.Add("intent.tab_reorder", TabReorder);
            plan.Add("intent.dock_collapse", DockCollapse);
            plan.Add("intent.floating_panel", FloatingPanel);
            plan.Add("intent.floating_move", FloatingMove);
            plan.Add("intent.texture_browser", TextureBrowser);
            plan.Add("intent.texture_dock", TextureDock);
            plan.Add("intent.texture_bmp", TextureBmp);
            plan.Add("intent.texture_drag_dock", TextureDragDock);
            plan.Add("intent.texture_png", TexturePng);
            plan.Add("intent.asset_grid", AssetGrid);
            plan.Add("intent.console_open_close", ConsoleOpenClose);
            plan.Add("intent.running_paused_editing", RunningPausedEditing);
            WidgetTestCases.Register(plan);
            plan.Add("intent.pbr_scene", RenderingTestCases.PbrScene);
            plan.Add("intent.viewport_pick", RenderingTestCases.ViewportPick);
            plan.Add("intent.material_color", RenderingTestCases.MaterialColor);

            for (int i = 0; i < plan.Count; i++)
                UITestRunner.RecordCase(plan[i].Execute());
        }

        private static string NewSceneDefaults()
        {
            EditorScript.TestNewScene();
            int count = EditorScript.TestGetEntityCount();
            TestCheck.Equal(3, count, "默认实体数量");
            TestCheck.Equal(0, EditorScript.TestGetGameState(), "new scene should be in Editing state");
            TestCheck.Require(!EditorScript.TestProjectScriptsExpanded(), "项目脚本组应默认折叠");
            int total = EditorScript.TestProjectMatchCount();
            try
            {
                EditorScript.TestProjectAction();
                EditorScript.TestProjectAction();
                TestCheck.Require(EditorScript.TestProjectScriptsExpanded(), "工具栏展开未打开脚本组");
                EditorScript.TestSetProjectSearch("RotationScript.cs");
                TestCheck.Equal(1, EditorScript.TestProjectMatchCount(), "脚本搜索结果数量");
                EditorScript.TestToggleProjectScripts();
                TestCheck.Require(!EditorScript.TestProjectScriptsExpanded(), "分组标题应支持整行折叠");
                EditorScript.TestSetProjectSearch("__missing_project_node__");
                TestCheck.Equal(0, EditorScript.TestProjectMatchCount(), "应显示空结果");
                EditorScript.TestProjectAction();
                TestCheck.Equal(total, EditorScript.TestProjectMatchCount(), "清除搜索未恢复完整项目");
                TestCheck.Require(EditorScript.TestProjectScriptsExpanded(), "筛选期间的折叠不应覆盖原状态");
                EditorScript.TestToggleProjectScripts();
                EditorScript.TestSetProjectSearch("rotationscript.cs");
                TestCheck.Require(EditorScript.TestProjectScriptsExpanded(), "搜索匹配脚本应展开脚本组");
            }
            finally
            {
                EditorScript.TestSetProjectSearch("");
            }
            TestCheck.Require(!EditorScript.TestProjectScriptsExpanded(), "搜索结束后未恢复折叠状态");
            return "entities=3, state=Editing, script search restored";
        }

        private static string CreateSelectDeleteEntity()
        {
            int before = EditorScript.TestGetEntityCount();
            ulong entityId = EditorScript.TestCreateMeshEntity(0);
            TestCheck.Require(entityId != 0, "CreateMeshEntity returned 0");
            TestCheck.Equal(before + 1, EditorScript.TestGetEntityCount(), "entity count did not increase");
            TestCheck.Require(EditorScript.TestSelectSceneTabEntity(entityId), "场景页实体未同步到项目树");
            TestCheck.Require(EditorScript.TestSelectEntity(entityId), "entity selection failed");
            TestCheck.Equal(entityId, EditorScript.TestGetSelectedEntityId(), "selected id mismatch");
            TestCheck.Require(EditorScript.TestDeleteSelectedEntity(), "delete selected entity failed");
            TestCheck.Equal(before, EditorScript.TestGetEntityCount(), "delete did not restore entity count");
            return "created, selected and deleted entity " + entityId;
        }

        private static string ParentChildHierarchy()
        {
            EditorScript.TestNewScene();
            ulong parent = EditorScript.TestCreateMeshEntity(0);
            ulong child = EditorScript.TestCreateMeshEntity(0);
            TestCheck.Require(parent != 0 && child != 0, "failed to create parent/child entities");

            TestCheck.Require(EditorScript.TestSetParent(child, parent), "failed to set parent");
            TestCheck.Equal(parent, EditorScript.TestGetParent(child), "parent id mismatch");
            TestCheck.Equal(1, EditorScript.TestGetChildCount(parent), "child count mismatch");

            // 自环/祖先环必须被拒绝。
            TestCheck.Require(!EditorScript.TestSetParent(parent, child), "cycle was accepted");

            TestCheck.Require(EditorScript.TestSetParent(child, 0), "failed to detach child");
            return "parent/child attached, cycle rejected, child detached";
        }

        private static string UndoRedoProperty()
        {
            ulong entityId = EditorTestActions.NewSelectedCube();
            EditorScript.TestCaptureUndo();
            TestCheck.Require(EditorScript.TestSetPosition(entityId, 7f, 8f, 9f), "failed to set position");

            EditorScript.TestUndo();
            float[] afterUndo = EditorScript.TestGetPosition(entityId);
            TestCheck.Require(Math.Abs(afterUndo[0] - 7f) >= 0.001f, "undo did not restore position");

            EditorScript.TestRedo();
            float[] afterRedo = EditorScript.TestGetPosition(entityId);
            TestCheck.Near(7f, afterRedo[0], "重做后位置 X");
            TestCheck.Near(8f, afterRedo[1], "重做后位置 Y");
            TestCheck.Near(9f, afterRedo[2], "重做后位置 Z");

            return "position 7,8,9 -> undo -> redo";
        }

        private static string MultiSelectBatch()
        {
            EditorScript.TestNewScene();
            ulong first = EditorScript.TestCreateMeshEntity(0);
            ulong second = EditorScript.TestCreateMeshEntity(0);
            TestCheck.Require(first != 0 && second != 0, "failed to create entities");

            EditorScript.TestSelectEntity(first);
            EditorScript.TestToggleEntitySelection(second);
            TestCheck.Equal(2, EditorScript.TestGetSelectionCount(), "multi-select count mismatch");
            EditorScript.TestToggleEntitySelection(second);
            TestCheck.Equal(1, EditorScript.TestGetSelectionCount(), "取消多选项后数量");
            TestCheck.Equal(first, EditorScript.TestGetSelectedEntityId(), "取消主选项后未恢复上一个实体");
            EditorScript.TestToggleEntitySelection(second);

            EditorScript.TestBatchSetPositionX(42f);
            float[] p1 = EditorScript.TestGetPosition(first);
            float[] p2 = EditorScript.TestGetPosition(second);
            TestCheck.Near(42f, p1[0], "批量修改实体 1 的 X");
            TestCheck.Near(42f, p2[0], "批量修改实体 2 的 X");

            int beforeDelete = EditorScript.TestGetEntityCount();
            TestCheck.Require(EditorScript.TestDeleteSelectedEntity(), "multi-select delete failed");
            TestCheck.Equal(beforeDelete - 2, EditorScript.TestGetEntityCount(), "multi-select delete did not remove both entities");
            return "2 entities selected, batch edit + multi-delete passed";
        }

        private static string AssetGrid()
        {
            try
            {
                EditorScript.TestSetAssetSearch("sphere");
                TestCheck.Equal(1, EditorScript.TestAssetResultCount(), "按名称检索球体");
                EditorScript.TestSetAssetSearch("__none__");
                TestCheck.Equal(0, EditorScript.TestAssetResultCount(), "无匹配时资产面板应为空");
                EditorScript.TestSetAssetSearch("");
                TestCheck.Require(EditorScript.TestAssetResultCount() >= 5, "清空搜索后未恢复全部模型");
                TestCheck.Require(EditorScript.TestSetAssetCellSize(112f), "模型缩略图放大失败");
                TestCheck.Require(!EditorScript.TestSetAssetCellSize(0f), "接受了无效网格尺寸");
            }
            finally
            {
                EditorScript.TestSetAssetSearch("");
                EditorScript.TestSetAssetCellSize(80f);
            }
            return "模型名称检索、空结果、恢复列表及缩略图尺寸";
        }

        private static string TexturePng()
        {
            TestCheck.Require(EditorScript.TestHasPngTexture(), "spectrum.png texture not loaded");
            EditorScript.TestSelectAssetTab(2);
            return "png texture decoded and uploaded";
        }

        private static string TextureDragDock()
        {
            EditorScript.TestDragTextureTabToRight();
            TestCheck.Require(EditorScript.TestIsTextureDockedRight(), "drag dock right failed");
            EditorScript.TestDragTextureTabBack();
            TestCheck.Require(!EditorScript.TestIsTextureDockedRight(), "drag dock back failed");
            return "drag dock right/back";
        }

        private static string TextureBmp()
        {
            TestCheck.Require(EditorScript.TestHasGradientTexture(), "gradient.bmp texture not loaded");
            EditorScript.TestSelectAssetTab(2);
            return "bmp texture loaded";
        }

        private static string TextureDock()
        {
            EditorScript.TestToggleTextureDock();
            TestCheck.Require(EditorScript.TestIsTextureDockedRight(), "texture dock did not move right");
            EditorScript.TestToggleTextureDock();
            TestCheck.Require(!EditorScript.TestIsTextureDockedRight(), "texture dock did not restore");
            return "texture dock right/restore";
        }

        private static string TextureBrowser()
        {
            int count = EditorScript.TestTextureCount();
            TestCheck.Require(count > 0, "texture library is empty");
            EditorScript.TestSelectAssetTab(2);
            TestCheck.Equal(2UL, EditorScript.TestGetAssetTab(), "texture tab did not activate");
            return "textures=" + count;
        }

        private static string FloatingMove()
        {
            EditorScript.TestShowFloatingPanel();
            EditorScript.TestMoveFloatingPanel(80f, 40f);
            EditorScript.TestHideFloatingPanel();
            return "floating panel moved";
        }

        private static string FloatingPanel()
        {
            EditorScript.TestShowFloatingPanel();
            TestCheck.Require(EditorScript.IsFloatingPanelOpen, "floating panel did not open");
            EditorScript.TestHideFloatingPanel();
            TestCheck.Require(!EditorScript.IsFloatingPanelOpen, "floating panel did not close");
            return "floating panel open/close";
        }

        private static string DockCollapse()
        {
            EditorScript.TestToggleAssetPanel();
            TestCheck.Require(EditorScript.TestIsAssetCollapsed(), "asset panel did not collapse");
            EditorScript.TestToggleAssetPanel();
            TestCheck.Require(!EditorScript.TestIsAssetCollapsed(), "asset panel did not restore");
            return "dock collapse/restore";
        }

        private static string TabReorder()
        {
            EditorScript.TestSelectAssetTab(0);
            EditorScript.TestMoveAssetTab(0, 1);
            TestCheck.Equal(1UL, EditorScript.TestGetAssetTab(), "tab reorder did not update active tab");
            EditorScript.TestProjectTab(true);
            TestCheck.Equal(4UL, EditorScript.TestGetAssetTab(), "项目场景入口未切换到场景");
            EditorScript.TestToggleAssetPanel();
            EditorScript.TestProjectTab(false);
            TestCheck.Require(!EditorScript.TestIsAssetCollapsed(), "项目入口未恢复已收起的资产面板");
            TestCheck.Equal(1UL, EditorScript.TestGetAssetTab(), "资产入口应跟随重排后的模型页");
            return "tab reordered, project shortcuts followed content";
        }

        private static string GizmoScale()
        {
            ulong cube = EditorTestActions.NewSelectedCube();
            float[] s0 = EditorScript.TestGetScale(cube);
            EditorScript.TestGizmoScale(1.5f);
            float[] s1 = EditorScript.TestGetScale(cube);
            TestCheck.Near(s0[0] * 1.5f, s1[0], "Gizmo 缩放", 0.05f);
            return "gizmo scaled";
        }

        private static string MaterialAssign()
        {
            ulong cube = EditorTestActions.NewSelectedCube();
            EditorScript.TestAssignMaterial("Default Material");
            string material = EditorScript.TestGetEntityMaterial(cube);
            TestCheck.Equal("Default Material", material, "材质名称");
            return "material assigned";
        }

        private static string GizmoTranslate()
        {
            ulong cube = EditorTestActions.NewSelectedCube();
            float[] p0 = EditorScript.TestGetPosition(cube);
            EditorScript.TestGizmoNudge(1.5f, 0.8f);
            float[] p1 = EditorScript.TestGetPosition(cube);
            TestCheck.Require(Math.Abs(p1[0] - p0[0]) >= 1.0f && Math.Abs(p1[1] - p0[1]) >= 0.5f, "gizmo did not translate entity");
            TestCheck.Require(EditorScript.TestGizmoVisible(), "gizmo overlay not visible");
            return "gizmo translated";
        }

        private static string MaterialBrowser()
        {
            int count = EditorScript.TestMaterialCount();
            TestCheck.Require(count > 0, "material library is empty");
            EditorScript.TestSelectAssetTab(1);
            TestCheck.Equal(1UL, EditorScript.TestGetAssetTab(), "material tab did not activate");
            return "materials=" + count + ", tab=1";
        }

        private static string HierarchyDrag()
        {
            ulong parent, child;
            EditorTestActions.DragChild(out parent, out child);
            EditorScript.TestHierarchyDrop(parent, child);
            TestCheck.Require(EditorScript.TestGetParent(parent) != child, "hierarchy drag created a cycle");
            return "drag reparent + cycle rejected";
        }

        private static string ConsoleSourceLocation()
        {
            const string message = "console source probe";
            Log.Error("IntentTest", message);
            string file;
            int line;
            bool ok = TestTelemetry.GetLastErrorLocation(out file, out line);
            TestCheck.Require(TestTelemetry.RemoveExpectedError("IntentTest", message), "未采集到控制台探测日志");
            TestCheck.Require(ok && !string.IsNullOrEmpty(file) && line > 0, "console source location missing");
            return System.IO.Path.GetFileName(file) + ":" + line;
        }

        private static string CommandPalette()
        {
            EditorScript.TestShowCommandPalette();
            try
            {
                TestCheck.Require(EditorScript.IsCommandPaletteOpen, "命令面板未打开");
                TestCheck.Require(EditorScript.TestCommandPaletteScrollable(), "命令行未放入滚动区域");
                int count = EditorScript.TestFilterCommandPalette("");
                TestCheck.Require(count >= 15, "内置命令不完整");
                TestCheck.Require(EditorScript.TestFilterCommandPalette("  cTrL+n  ") >= 1, "快捷键搜索未忽略大小写或前后空格");
                TestCheck.Require(EditorScript.TestFilterCommandPalette("纹理页停靠") >= 1, "末尾命令无法检索");
                TestCheck.Equal(0, EditorScript.TestFilterCommandPalette("__hezhou_no_such_command__"), "应显示空结果");
                TestCheck.Equal(count, EditorScript.TestFilterCommandPalette(" "), "清空搜索后未恢复全部命令");
            }
            finally
            {
                EditorScript.TestHideCommandPalette();
            }
            TestCheck.Require(!EditorScript.IsCommandPaletteOpen, "命令面板未关闭");
            return "命令面板打开、滚动容器、搜索、空结果、恢复和关闭";
        }

        private static string ShiftRangeSelect()
        {
            EditorTestActions.SelectRange(false);
            return "range selected 3 entities";
        }

        private static string IconSystem()
        {
            uint count = UI.IconCount();
            TestCheck.Require(count >= 20, "expected icon set, actual=" + count);
            return "icon count=" + count;
        }

        private static string BindRotationScript()
        {
            ulong entityId = EditorTestActions.BindRotation();
            string className = EditorScript.TestGetLastBindingClass();
            TestCheck.Equal("RotationScript", className, "绑定脚本类型");
            string content = EditorScript.TestReadAssetScript("RotationScript.cs");
            string source = System.IO.File.ReadAllText(System.IO.Path.Combine("scripts", "RotationScript.cs"));
            TestCheck.Require(content.Replace("\r\n", "\n") == source.Replace("\r\n", "\n"),
                "脚本页选中后未读入对应源文件");
            return "RotationScript bound to entity " + entityId + ", source opened";
        }

        private static string ConsoleOpenClose()
        {
            TestCheck.Require(EditorScript.TestOpenConsole(), "console dialog did not open");
            EditorScript.TestCloseConsole();
            return "console opened and closed";
        }

        private static string RunningPausedEditing()
        {
            TestCheck.Require(EditorScript.TestSetGameState(1) && EditorScript.TestGetGameState() == 1, "failed to enter Running");
            TestCheck.Require(EditorScript.TestSetGameState(2) && EditorScript.TestGetGameState() == 2, "failed to enter Paused");
            TestCheck.Require(EditorScript.TestSetGameState(0) && EditorScript.TestGetGameState() == 0, "failed to return to Editing");
            return "Editing -> Running -> Paused -> Editing";
        }
    }
}
