using System;

namespace Hezhou
{
    // 意图与视觉回归使用同一套场景准备和校验。材质从场景读回，避免只验证面板显示。
    internal static class RenderingTestCases
    {
        private static readonly float[] Orange = { 1f, 0.18f, 0.035f, 1f };

        public static void PrepareScene()
        {
            EditorScript.TestNewScene();
            TestCheck.Require(EditorScript.TestSetViewportAspect(0), "预览未恢复自适应画幅");
            TestCheck.Require(EditorScript.TestSetSceneViewMode(0), "预览未恢复场景着色");
            EditorScript.TestSetGridVisible(true);
        }

        private static ulong Cube()
        {
            ulong cube = EditorScript.TestDefaultCubeId();
            TestCheck.Require(cube != 0, "默认场景缺少立方体");
            return cube;
        }

        public static string PbrScene()
        {
            PrepareScene();
            TestCheck.Equal(3, EditorScript.TestGetEntityCount(), "立方体、平面和方向光");
            float[] rgba = ReadColor(Cube(), false);
            TestCheck.Require(rgba[2] > rgba[0] && rgba[1] > rgba[0], "默认蓝青色材质不符");
            TestCheck.Require(UI.EditorSyncPbrMaterialsNow() >= 1, "场景材质未同步到渲染器");
            for (int mode = 1; mode <= 5; ++mode)
                TestCheck.Require(EditorScript.TestSetSceneViewMode(mode), "切换材质预览模式 " + mode);
            TestCheck.Require(!UI.SetSceneViewMode(99), "无效预览模式被接受");
            TestCheck.Require(EditorScript.TestSetSceneViewMode(0), "恢复场景着色失败");
            return "默认场景材质、渲染器同步和六种着色模式";
        }

        public static void VerifyPbrFrame()
        {
            TestCheck.Require(UI.RendererPbrActive(), "实际画面未启用 PBR " + UI.RendererGetPbrSummary());
        }

        public static void UseFourThree()
        {
            TestCheck.Require(EditorScript.TestSetViewportAspect(2), "无法切换 4:3 画幅");
        }

        public static void VerifyFourThreeFrame()
        {
            VerifyPbrFrame();
            CheckAspect(4f / 3f);
        }

        private static float[] CheckAspect(float ratio)
        {
            ulong view = EditorScript.TestGetPreviewId();
            float[] b = UI.PreviewBounds(view);
            TestCheck.Require(b[2] > 0 && b[3] > 0, "预览无可见区域");
            TestCheck.Near(b[3] * ratio, b[2], "图像画幅", 1.5f);
            float u, v;
            float x = b[0] + b[2] / 2, y = b[1] + b[3] / 2;
            TestCheck.Require(UI.PreviewPick(view, x, y, out u, out v), "图像中心未命中");
            TestCheck.Near(0.5f, u, "图像中心 U");
            TestCheck.Near(0.5f, v, "图像中心 V");
            TestCheck.Require(!UI.PreviewPick(view, b[0] - 1, y, out u, out v), "误选图像左侧留白");
            TestCheck.Require(!UI.PreviewPick(view, x, b[1] - 1, out u, out v), "误选图像上方留白");
            return b;
        }

        public static string ViewportPick()
        {
            PrepareScene();
            ulong cube = Cube();
            TestCheck.Require(EditorScript.TestSelectEntity(cube), "选择立方体失败");
            TestCheck.Require(EditorScript.TestSetPosition(cube, 1.5f, 1f, 0f), "移动立方体失败");
            IntPtr scene = EditorScript.TestGetScenePtr();
            float[] box = UI.SceneWorldBounds(scene, cube);
            TestCheck.Require(box != null && box.Length == 6, "缺少立方体世界范围");
            TestCheck.Near(1.5f, (box[0] + box[3]) / 2, "世界范围中心 X");
            TestCheck.Near(1f, (box[1] + box[4]) / 2, "世界范围中心 Y");
            TestCheck.Require(UI.SceneWorldBounds(scene, 0) == null, "无效实体不应返回几何范围");
            EditorScript.TestFrameSelection();
            EditorScript.TestSetGridVisible(false);
            try
            {
                float[] ratios = { 16f / 9f, 4f / 3f, 1f };
                for (int i = 0; i < ratios.Length; ++i)
                {
                    TestCheck.Require(EditorScript.TestSetViewportAspect(i + 1), "设置画幅失败");
                    float[] b = CheckAspect(ratios[i]);
                    float x = b[0] + b[2] / 2, y = b[1] + b[3] / 2;
                    TestCheck.Equal(cube, EditorScript.TestPickPreview(x, y), "聚焦后中心拾取实体");
                    TestCheck.Equal(0UL, EditorScript.TestPickPreview(b[0] - 1, y), "画幅外误选实体");
                }
                TestCheck.Require(!UI.SetPreviewAspect(EditorScript.TestGetPreviewId(), 99), "无效画幅被接受");
                CheckAspect(1f);
            }
            finally
            {
                EditorScript.TestSetViewportAspect(0);
                EditorScript.TestSetGridVisible(true);
            }
            return "三种画幅、场景聚焦、中心射线与留白排除";
        }

        private static float[] ReadColor(ulong cube, bool emissive)
        {
            string json = UI.SceneGetEntityPbrMaterial(EditorScript.TestGetScenePtr(), cube);
            string key = emissive ? "emissive" : "albedo";
            int channels = emissive ? 3 : 4;
            var fallback = new float[] { -1f, -1f, -1f, -1f };
            float[] color = EditorScript.ParsePbrArray(json, key, channels, fallback);
            for (int i = 0; i < channels; ++i)
                TestCheck.Require(color[i] >= 0f, "缺失材质通道 " + key + "[" + i + "]");
            return color;
        }

        private static void CheckColor(ulong cube, bool emissive, float[] expected)
        {
            TestCheck.Require(EditorScript.TestSelectEntity(cube) && EditorScript.TestOpenPbrInspector(),
                "无法打开实体材质面板");
            ulong row = EditorScript.TestPbrColorRow(emissive);
            float[] actual = ReadColor(cube, emissive);
            for (uint i = 0; i < expected.Length; ++i)
            {
                TestCheck.Near(expected[i], actual[i], "场景材质通道 " + i);
                ulong slider = UI.WidgetGetChildId(row, (uint)expected.Length + 1 + i);
                TestCheck.Equal("Slider", UI.WidgetGetType(slider), "缺少颜色滑块");
                TestCheck.Near(Math.Min(expected[i], 1f), UI.SliderGetValue(slider), "滑块通道 " + i);
            }
        }

        public static void ApplyOrange()
        {
            ulong cube = Cube();
            TestCheck.Require(EditorScript.TestSelectEntity(cube) && EditorScript.TestOpenPbrInspector(),
                "打开颜色编辑器失败");
            TestCheck.Require(EditorScript.TestSetPbrColor(Orange[0], Orange[1], Orange[2], Orange[3]),
                "修改基础色失败");
            CheckColor(cube, false, Orange);
        }

        public static string MaterialColor()
        {
            PrepareScene();
            ulong cube = Cube();
            float[] original = ReadColor(cube, false);
            ApplyOrange();
            EditorScript.TestUndo();
            CheckColor(cube, false, original);
            EditorScript.TestRedo();
            CheckColor(cube, false, Orange);
            TestCheck.Require(EditorScript.TestSetPbrColor(1.25f, 0.25f, 0f, 1f, true), "修改 HDR 自发光失败");
            CheckColor(cube, true, new float[] { 1.25f, 0.25f, 0f });
            TestCheck.Require(!EditorScript.TestSetPbrColor(float.NaN, 0, 0, 1), "无效颜色被接受");
            CheckColor(cube, false, Orange);
            CheckTextureHistory(cube);
            return "基础色、自发光、纹理绑定与清除、撤销重做和非法输入";
        }

        private static void CheckTextureHistory(ulong cube)
        {
            const string texture = "assets/textures/spectrum.png";
            IntPtr scene = EditorScript.TestGetScenePtr();
            string before = UI.SceneGetEntityPbrMaterial(scene, cube);
            TestCheck.Require(EditorScript.TestAssignPbrTexture(texture), "纹理上传与绑定失败");
            string bound = UI.SceneGetEntityPbrMaterial(scene, cube);
            TestCheck.Require(bound.Contains(texture), "场景未记录贴图");
            CheckColor(cube, true, new float[] { 1.25f, 0.25f, 0f });
            TestCheck.Require(!EditorScript.TestAssignPbrTexture("assets/__missing_albedo__.png"),
                "无效纹理路径被接受");
            TestCheck.Equal(bound, UI.SceneGetEntityPbrMaterial(scene, cube), "绑定失败破坏了原材质");
            EditorScript.TestUndo();
            TestCheck.Equal(before, UI.SceneGetEntityPbrMaterial(scene, cube), "撤销绑定失败");
            EditorScript.TestRedo();
            TestCheck.Equal(bound, UI.SceneGetEntityPbrMaterial(scene, cube), "重做绑定失败");
            TestCheck.Require(EditorScript.TestSelectEntity(cube) && EditorScript.TestAssignPbrTexture(""),
                "清除贴图失败");
            TestCheck.Equal(before, UI.SceneGetEntityPbrMaterial(scene, cube), "清除贴图改变了其他参数");
            EditorScript.TestUndo();
            TestCheck.Equal(bound, UI.SceneGetEntityPbrMaterial(scene, cube), "撤销清除失败");
            EditorScript.TestRedo();
            TestCheck.Equal(before, UI.SceneGetEntityPbrMaterial(scene, cube), "重做清除失败");
        }
    }
}
