using System;
using System.IO;

namespace Hezhou
{
    // 截图顺序、文件名和等待帧数与 check_visual.py 的基线配套。
    internal static class VisualTestRunner
    {
        private static UITestPlan _plan;
        private static int _next;
        private static int _waitFrames;
        private static TestStep _pending;
        private static string _directory;

        private static UITestPlan BuildPlan()
        {
            var plan = new UITestPlan();
            // 首步等待脚本绑定后的热重载。
            plan.Capture("01_rotation_script_binding", () => EditorTestActions.BindRotation(), 180);
            plan.Capture("02_console", () => TestCheck.Require(EditorScript.TestOpenConsole(), "控制台未打开"));
            plan.Capture("03_asset_search", () => {
                EditorScript.TestCloseConsole();
                EditorScript.TestSetAssetSearch("Cube");
            });
            plan.Capture("04_project_search", () => {
                EditorScript.TestSetAssetSearch("");
                EditorScript.TestSetProjectSearch("Cube");
            });
            plan.Capture("05_multi_select", MultiSelect);
            plan.Capture("06_theme_light", EditorScript.TestClickThemeButton, 20);
            plan.Capture("07_theme_dark", EditorScript.TestClickThemeButton, 20);
            plan.Capture("08_widget_gallery_dark", EditorScript.TestShowWidgetGallery, 10);
            plan.Capture("09_widget_gallery_light", () => {
                EditorScript.TestClickThemeButton();
                EditorScript.TestShowWidgetGallery();
            }, 10);
            plan.Capture("10_editor_restored", () => {
                EditorScript.TestHideWidgetGallery();
                EditorScript.TestSetTheme(ThemeMode.Dark);
            }, 10);
            plan.Capture("11_right_panel_max", EditorScript.TestToggleRightPanelMax, 10);
            plan.Capture("12_dock_restored", EditorScript.TestToggleRightPanelMax, 10);
            plan.Capture("13_shift_range_select", () => EditorTestActions.SelectRange(true), 10);
            plan.Capture("14_command_palette", EditorScript.TestShowCommandPalette, 10);
            plan.Capture("15_palette_closed", EditorScript.TestHideCommandPalette, 10);
            plan.Capture("16_inspector_rows", () => {
                EditorTestActions.NewSelectedCube();
                EditorScript.TestSetPropertyTab(1);
            }, 10);
            plan.Capture("17_hierarchy_drag", () => {
                ulong parent, child;
                EditorTestActions.DragChild(out parent, out child);
                EditorScript.TestExpandHierarchy();
            }, 10);
            plan.Capture("18_material_tab", () => EditorScript.TestSelectAssetTab(1), 10);
            plan.Capture("19_gizmo_translate", () => {
                EditorTestActions.NewSelectedCube();
                EditorScript.TestGizmoNudge(-2f, -0.5f);
            }, 10);
            plan.Capture("20_material_assign", () => {
                EditorTestActions.NewSelectedCube();
                EditorScript.TestAssignMaterial("Default Material");
            }, 10);
            plan.Capture("21_gizmo_scale", () => {
                EditorTestActions.NewSelectedCube();
                EditorScript.TestGizmoCycleMode();
                EditorScript.TestGizmoScale(1.6f);
            }, 10);
            plan.Capture("22_tab_reorder", () => {
                EditorScript.TestSelectAssetTab(1);
                EditorScript.TestMoveAssetTab(1, 0);
            }, 10);
            plan.Capture("23_asset_collapsed", EditorScript.TestToggleAssetPanel, 10);
            plan.Capture("24_dock_restored_2", EditorScript.TestToggleAssetPanel, 10);
            plan.Capture("25_floating_panel", EditorScript.TestShowFloatingPanel, 10);
            plan.Capture("26_floating_moved", () => EditorScript.TestMoveFloatingPanel(80f, 40f), 10);
            plan.Capture("27_floating_closed", EditorScript.TestHideFloatingPanel, 10);
            plan.Capture("28_texture_tab", () => EditorScript.TestSelectAssetTab(2), 10);
            plan.Capture("29_texture_docked_right", EditorScript.TestToggleTextureDock, 10);
            plan.Capture("30_texture_dock_restored", EditorScript.TestToggleTextureDock, 10);
            plan.Capture("31_texture_bmp", () => EditorScript.TestSelectAssetTab(2), 10);
            plan.Capture("32_drag_dock_right", EditorScript.TestDragTextureTabToRight, 10);
            plan.Capture("33_drag_dock_back", EditorScript.TestDragTextureTabBack, 10);
            plan.Capture("34_pbr_scene", RenderingTestCases.PrepareScene, 10, RenderingTestCases.VerifyPbrFrame);
            plan.Capture("35_viewport_4_3", RenderingTestCases.UseFourThree, 10, RenderingTestCases.VerifyFourThreeFrame);
            plan.Capture("36_material_color", RenderingTestCases.ApplyOrange, 10, RenderingTestCases.VerifyFourThreeFrame);
            plan.Capture("37_pbr_no_grid", () => EditorScript.TestSetGridVisible(false), 10, RenderingTestCases.VerifyFourThreeFrame);
            plan.Capture("38_world_normals", () =>
                TestCheck.Require(EditorScript.TestSetSceneViewMode(2), "切换世界法线失败"),
                10, RenderingTestCases.VerifyFourThreeFrame);
            return plan;
        }

        private static void MultiSelect()
        {
            EditorScript.TestSetProjectSearch("");
            EditorScript.TestNewScene();
            ulong first = EditorScript.TestCreateMeshEntity(0);
            ulong second = EditorScript.TestCreateMeshEntity(0);
            EditorScript.TestSetPosition(first, -2f, 0.5f, 0f);
            EditorScript.TestSetPosition(second, 2f, 0.5f, 0f);
            EditorScript.TestSelectEntity(first);
            EditorScript.TestToggleEntitySelection(second);
        }

        public static void Start(string reportDir)
        {
            _directory = Path.Combine(reportDir, "visual");
            Directory.CreateDirectory(_directory);
            _plan = BuildPlan();
            _next = 0;
            StartNext();
        }

        private static void StartNext()
        {
            while (_next < _plan.Count)
            {
                var scenario = _plan[_next++];
                _pending = scenario.Execute();
                if (_pending.Success)
                {
                    _waitFrames = scenario.CaptureAfterFrames.Value;
                    return;
                }
                // 准备场景失败也要保留原用例名，避免截图掩盖错误或卡住后续用例。
                UITestRunner.RecordCase(_pending);
            }
            _pending = null;
        }

        public static bool Update()
        {
            if (_pending == null) return true;
            if (_waitFrames > 0)
            {
                _waitFrames--;
                return false;
            }

            _pending.Capture(Path.Combine(_directory, _pending.WidgetPath + ".png"), _plan[_next - 1].VerifyFrame);
            UITestRunner.RecordCase(_pending);
            StartNext();
            return _pending == null;
        }
    }
}
