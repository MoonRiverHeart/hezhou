using System;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private static readonly string[] AspectLabels = { "自适应", "16:9", "4:3", "1:1" };
        private static readonly string[] ViewLabels = { "透视", "正视", "右视", "俯视" };
        private static readonly string[] ShadingLabels = { "光照", "基色", "法线", "金属度", "粗糙度", "阴影" };
        private static ulong _shadingButton;
        private static int _shadingMode;
        private static readonly UI.WidgetCallbackDelegate ViewportClick = OnViewportClick;
        private static ulong _aspectButton, _viewButton, _gridButton, _frameButton, _homeButton;
        private static int _aspectMode, _viewMode;
        private static bool _gridVisible = true;

        // 冷启动和新建共用场景配方。打开工程、撤销和热重载保留原场景。
        private static void PopulateStarterScene()
        {
            IntPtr ptr = _gameScene.ScenePtr;
            ulong cube = _gameScene.CreateCube();
            UI.SceneSetEntityName(ptr, cube, "Cube");
            UI.SceneSetEntityPosition(ptr, cube, 0f, 0.5f, 0f);
            UI.SceneSetEntityPbrMaterial(ptr, cube,
                @"{""albedo"":[0.035,0.34,0.78,1.0],""roughness"":0.32,""metallic"":0.12}");

            ulong plane = _gameScene.CreatePlane();
            UI.SceneSetEntityName(ptr, plane, "Plane");
            UI.SceneSetEntityScale(ptr, plane, 140f, 1f, 140f);
            UI.SceneSetEntityPbrMaterial(ptr, plane,
                @"{""albedo"":[0.25,0.29,0.35,1.0],""roughness"":0.88}");
            ulong light = _gameScene.CreateDirectionalLight();
            UI.SceneSetEntityName(ptr, light, "DirectionalLight");
            UI.EditorSyncPbrMaterialsNow();
            _gameScene.SetGameState(GameState.Editing);
            ResetSceneView();
        }

        private static ulong ViewportButton(float x, float width, string text)
        {
            ulong id = UI.CreateButton(_previewPanel.Id, width, 26f, text);
            UI.SetWidgetLayout(id, x, 7f, width, 26f);
            UI.ThemeSetBackground(id, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(id, ThemeRole.TextPrimary);
            UI.SetOnClick(id, ViewportClick);
            return id;
        }

        private static void CreateSceneViewport()
        {
            ulong icon = UI.CreateIcon(_previewPanel.Id, 10f, 11f, 18f, 18f, IconId.Cube);
            UI.ThemeSetIconColor(icon, ThemeRole.Accent);
            UI.CreateLabel(_previewPanel.Id, 34f, 8f, 51f, 24f, "场景");
            _aspectButton = ViewportButton(86f, 82f, AspectLabels[_aspectMode]);
            _viewButton = ViewportButton(174f, 64f, ViewLabels[_viewMode]);
            _shadingButton = ViewportButton(244f, 74f, ShadingLabels[_shadingMode]);
            _gridButton = ViewportButton(324f, 58f, "网格");
            _frameButton = ViewportButton(388f, 72f, "聚焦 F");
            _homeButton = ViewportButton(466f, 62f, "复位");
            // Rust Panel 按左、上边距分配图像区域。Luma 同时决定 FBO、显示及拾取范围。
            _previewWindowId = UI.CreatePreviewWindow(_previewPanel.Id, 10f, 40f, 1f, 1f, 1);
            UI.SetWidgetLayer(_previewWindowId, 0);
            _voxelMarker = UI.CreateLabel(_previewPanel.Id, 0f, 0f, 16f, 20f, "+");
            UI.SetWidgetLayer(_voxelMarker, 1);
            UI.ThemeSetText(_voxelMarker, ThemeRole.TextPrimary);
            UI.SetWidgetVisible(_voxelMarker, _voxelMarkerVisible = false);
            SetViewportAspect(_aspectMode);
            SetGridVisible(_gridVisible);
            SetSceneViewMode(_shadingMode);
            ApplyOrbitCamera();
            CreateGizmoOverlay();
        }

        private static void LayoutViewportTools()
        {
            if (_aspectButton == 0 || _workspace.Collapsed) return;
            float width = _screenWidth * UI.SplitViewGetSplitRatio(_outerSplitViewId)
                * (1f - UI.SplitViewGetSplitRatio(_innerHorizontalSplitViewId)) - 16f;
            bool compact = width < 528f;
            float x = compact ? 74f : 86f;
            ulong[] ids = { _aspectButton, _viewButton, _shadingButton, _gridButton, _frameButton, _homeButton };
            float[] widths = compact ? new float[] { 68, 48, 64, 48, 62, 48 }
                                     : new float[] { 82, 64, 74, 58, 72, 62 };
            for (int i = 0; i < ids.Length; ++i)
            {
                bool fits = x + widths[i] <= width && (!_pixelActive || i == 0);
                UI.SetWidgetVisible(ids[i], fits);
                if (fits) UI.SetWidgetLayout(ids[i], x, 7f, widths[i], 26f);
                x += widths[i] + (compact ? 4f : 6f);
            }
        }

        private static void ToggleGrid()
        {
            SetGridVisible(!_gridVisible);
            SaveDockLayout();
        }

        private static void OnViewportClick(ulong id)
        {
            if (id == _aspectButton)
            {
                if (SetViewportAspect((_aspectMode + 1) % AspectLabels.Length)) SaveDockLayout();
            }
            else if (id == _gridButton) ToggleGrid();
            else if (_gameScene != null && _gameScene.GetGameState() == GameState.Editing)
            {
                if (id == _shadingButton) SetSceneViewMode((_shadingMode + 1) % ShadingLabels.Length);
                else if (id == _frameButton) FrameSelection();
                else if (id == _homeButton) ResetSceneView();
                else if (id == _viewButton) SetSceneView((_viewMode + 1) % ViewLabels.Length);
            }
        }

        private static bool SetSceneViewMode(int mode)
        {
            if (mode < 0 || mode >= ShadingLabels.Length) return false;
            if (mode != 0)
            {
                if (UI.GetActivePipelineName() == "ray_tracing" && !UI.SwitchPipeline("rasterization")) return false;
                if (_qualityPreset == 3) ApplyQualityPreset(1);
            }
            if (!UI.SetSceneViewMode((uint)mode)) return false;
            _shadingMode = mode;
            UI.SetText(_shadingButton, ShadingLabels[mode]);
            return true;
        }

        public static bool TestSetSceneViewMode(int mode) { return SetSceneViewMode(mode); }

        private static bool SetViewportAspect(int mode)
        {
            if (mode < 0 || mode >= AspectLabels.Length || !UI.SetPreviewAspect(_previewWindowId, (uint)mode)) return false;
            _aspectMode = mode;
            UI.SetText(_aspectButton, AspectLabels[mode]);
            return true;
        }

        private static void SetGridVisible(bool visible)
        {
            _gridVisible = visible;
            UI.SetEditorGridVisible(visible);
            UI.ThemeSetBackground(_gridButton, visible ? ThemeRole.AccentMuted : ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(_gridButton, ThemeRole.TextPrimary);
        }

        private static void ResetSceneView()
        {
            if (_voxelActive)
            {
                // 从山谷侧面观察出生点，视线避开前景树冠。
                _orbitTargetX = 1.35f;
                _orbitTargetY = 6.5f;
                _orbitTargetZ = -3.24f;
                _orbitDistance = 16.26f;
                _viewMode = 0;
                _orbitYaw = -0.74f;
                _orbitPitch = 0.55f;
                if (_viewButton != 0) UI.SetText(_viewButton, ViewLabels[0]);
                ApplyOrbitCamera();
                return;
            }
            _orbitTargetX = _orbitTargetZ = 0f;
            _orbitTargetY = 0.48f;
            _orbitDistance = 3.35f;
            SetSceneView(0);
        }

        private static void SetSceneView(int view)
        {
            _viewMode = view;
            _orbitYaw = view == 0 ? -0.64f : view == 2 ? (float)Math.PI / 2f : 0f;
            _orbitPitch = view == 0 ? 0.40f : view == 3 ? (float)Math.PI / 2f : 0f;
            if (_viewButton != 0) UI.SetText(_viewButton, ViewLabels[view]);
            ApplyOrbitCamera();
        }

        // MCP 与渲染器的 yaw 正方向相同，轨道相机的方位角则相反。
        public static void RefreshAfterAgentCamera()
        {
            string json;
            if (!UI.VoxelCommand("{\"op\":\"take_camera\"}", out json)) return;
            if (_agentPreview || _gameScene == null || _gameScene.GetGameState() != GameState.Editing) return;
            DismissWelcomeForAgent();
            _orbitYaw = -PbrJsonFloat(json, "yaw", -_orbitYaw);
            _orbitPitch = PbrJsonFloat(json, "pitch", _orbitPitch);
            _orbitDistance = PbrJsonFloat(json, "distance", _orbitDistance);
            _orbitTargetX = PbrJsonFloat(json, "x", _orbitTargetX);
            _orbitTargetY = PbrJsonFloat(json, "y", _orbitTargetY);
            _orbitTargetZ = PbrJsonFloat(json, "z", _orbitTargetZ);
            _viewMode = 0;
            if (_viewButton != 0) UI.SetText(_viewButton, ViewLabels[0]);
            ApplyOrbitCamera();
        }

        // 编辑、播放起点、音频监听及反投影统一使用送给 Vulkan 的眼睛位置与朝向。
        private static void ApplyOrbitCamera()
        {
            _cameraYaw = -_orbitYaw;
            _cameraPitch = _orbitPitch;
            float horizontal = _orbitDistance * (float)Math.Cos(_orbitPitch);
            _cameraX = _orbitTargetX + horizontal * (float)Math.Sin(_orbitYaw);
            _cameraY = _orbitTargetY + _orbitDistance * (float)Math.Sin(_orbitPitch);
            _cameraZ = _orbitTargetZ + horizontal * (float)Math.Cos(_orbitYaw);
            UI.SetCameraParams(_cameraYaw, _cameraPitch, _cameraX, _cameraY, _cameraZ);
        }

        private static void MoveOrbit(float dx, float dy)
        {
            if (_shiftPressed)
            {
                float[] rect = UI.PreviewBounds(_previewWindowId);
                if (rect[3] <= 0f) return;
                float units = 2f * _orbitDistance * UI.PreviewCamera.TanHalfFov / rect[3];
                UI.CurrentCamera.Offset(-dx * units, dy * units, 0f,
                    out float x, out float y, out float z);
                _orbitTargetX += x;
                _orbitTargetY += y;
                _orbitTargetZ += z;
            }
            else
            {
                _orbitYaw += dx * 0.005f;
                _orbitPitch = Math.Max(-1.57f, Math.Min(1.57f, _orbitPitch - dy * 0.005f));
                if (_viewMode != 0) UI.SetText(_viewButton, ViewLabels[_viewMode = 0]);
            }
            ApplyOrbitCamera();
        }

        private static void FrameSelection()
        {
            if (_voxelActive && _selectedEntityId == 0) { FrameVoxel(); return; }
            if (!GizmoEnabled()) return;
            GizmoOrigin(out _orbitTargetX, out _orbitTargetY, out _orbitTargetZ);
            float[] viewport = UI.PreviewBounds(_previewWindowId);
            float fit = viewport[2] > 0f ? Math.Max(1f, viewport[3] / viewport[2]) : 1f;
            float[] bounds = UI.SceneWorldBounds(_gameScene.ScenePtr, _selectedEntityId);
            float radius = 1f;
            if (bounds != null)
            {
                _orbitTargetX = (bounds[0] + bounds[3]) / 2f;
                _orbitTargetY = (bounds[1] + bounds[4]) / 2f;
                _orbitTargetZ = (bounds[2] + bounds[5]) / 2f;
                float dx = bounds[3] - bounds[0], dy = bounds[4] - bounds[1], dz = bounds[5] - bounds[2];
                radius = 0.5f * (float)Math.Sqrt(dx * dx + dy * dy + dz * dz);
            }
            float halfFov = (float)Math.Atan(UI.PreviewCamera.TanHalfFov / fit);
            _orbitDistance = Math.Max(0.3f, Math.Min(80f, 1.3f * radius / (float)Math.Sin(halfFov)));
            ApplyOrbitCamera();
        }

        private static ulong PickPreview(float x, float y)
        {
            if (_gameScene == null || !UI.PreviewPick(_previewWindowId, x, y, out float u, out float v)) return 0;
            float[] rect = UI.PreviewBounds(_previewWindowId);
            if (rect[3] <= 0f) return 0;
            UI.PreviewCamera camera = UI.CurrentCamera;
            camera.Offset((2f * u - 1f) * (rect[2] / rect[3]) * UI.PreviewCamera.TanHalfFov,
                (1f - 2f * v) * UI.PreviewCamera.TanHalfFov, 1f,
                out float dx, out float dy, out float dz);
            return _gameScene.PickEntity(camera.X, camera.Y, camera.Z, dx, dy, dz);
        }

        public static ulong TestGetPreviewId() { return _previewWindowId; }
        public static bool TestSetViewportAspect(int mode) { return SetViewportAspect(mode); }
        public static void TestFrameSelection() { FrameSelection(); }
        public static void TestSetGridVisible(bool visible) { SetGridVisible(visible); }
        public static ulong TestPickPreview(float x, float y) { return PickPreview(x, y); }
        public static ulong TestDefaultCubeId()
        {
            if (_gameScene == null) return 0;
            for (int i = 0; i < _gameScene.GetEntityCount(); i++)
            {
                ulong id = _gameScene.GetEntityId(i);
                if (UI.SceneGetEntityName(_gameScene.ScenePtr, id) == "Cube") return id;
            }
            return 0;
        }
    }
}
