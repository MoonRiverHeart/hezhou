using System;
using System.Globalization;
using System.IO;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private const string DockLayoutPath = ".hezhou_layout";
        private const uint DockSplit = 0, DockHit = 1, DockMove = 2;

        // 这里只声明工作区的组成。Luma 负责比例约束、折叠方向、命中和浮窗边界。
        private sealed class DockPane
        {
            private readonly float initial, min, max;
            private readonly bool second;
            private ulong id, panel;
            public bool Collapsed;
            public float Ratio;

            public DockPane(float initial, float min, float max, bool second)
            {
                this.initial = initial;
                this.min = min;
                this.max = max;
                this.second = second;
                Reset();
            }

            public void Reset() { Ratio = initial; Collapsed = false; }

            public ulong Attach(ulong parent, uint axis, float y = 0f, float w = 0f, float h = 0f)
            {
                id = UI.CreateSplitView(parent, 0, y, w, h, axis);
                panel = 0;
                UI.SplitViewSetOnRatioChange(id, _dockRatioChanged);
                Apply();
                return id;
            }

            public void Bind(Panel child) { panel = child.Id; UI.SetWidgetVisible(panel, !Collapsed); }

            public void Restore(string value)
            {
                float f;
                if (float.TryParse(value, NumberStyles.Float, CultureInfo.InvariantCulture, out f)
                    && !float.IsInfinity(f) && !float.IsNaN(f)) Ratio = f;
            }

            public void Remember()
            {
                if (id != 0 && !Collapsed) Ratio = UI.SplitViewGetSplitRatio(id);
            }

            public void Apply()
            {
                if (id == 0) return;
                float[] args = { Ratio, min, max, second ? 1f : 0f, Collapsed ? 1f : 0f, 0f };
                if (!UI.DockUpdate(args, DockSplit)) return;
                Ratio = args[0];
                // 先释放旧的固定上限，再设置新范围，零宽和全宽都可恢复。
                UI.SplitViewSetMaxRatio(id, 1f);
                UI.SplitViewSetMinRatio(id, args[1]);
                UI.SplitViewSetMaxRatio(id, args[2]);
                UI.SplitViewSetSplitRatio(id, args[5]);
                if (panel != 0) UI.SetWidgetVisible(panel, !Collapsed);
            }

            public void Toggle()
            {
                Remember();
                Collapsed = !Collapsed;
                Apply();
            }
        }

        private static readonly DockPane _workspace = new DockPane(0.72f, 0.4f, 0.9f, false);
        private static readonly DockPane _assets = new DockPane(0.70f, 0.3f, 0.85f, true);
        private static readonly DockPane _project = new DockPane(0.38f, 0.15f, 0.5f, false);
        private static readonly UI.SplitViewRatioChangeCallbackDelegate _dockRatioChanged = OnDockRatioChanged;

        public static void LoadDockLayout()
        {
            try
            {
                if (!File.Exists(DockLayoutPath)) return;
                foreach (string raw in File.ReadAllLines(DockLayoutPath))
                {
                    int eq = raw.IndexOf('=');
                    if (eq <= 0) continue;
                    string value = raw.Substring(eq + 1).Trim();
                    ulong tab;
                    switch (raw.Substring(0, eq).Trim())
                    {
                        case "outer": _workspace.Restore(value); break;
                        case "leftCenter": _assets.Restore(value); break;
                        case "inner": _project.Restore(value); break;
                        case "propTab": if (ulong.TryParse(value, out tab)) _dockPropTab = tab; break;
                        case "assetTab": if (ulong.TryParse(value, out tab)) _dockAssetTab = tab; break;
                        case "rightMax": _workspace.Collapsed = value == "1"; break;
                        case "projectCollapsed": _project.Collapsed = value == "1"; break;
                        case "assetCollapsed": _assets.Collapsed = value == "1"; break;
                        case "grid": _gridVisible = value == "1"; break;
                        case "aspect":
                            if (ulong.TryParse(value, out tab) && tab < (ulong)AspectLabels.Length) _aspectMode = (int)tab;
                            break;
                        case "textureDocked": _textureDockedRight = value == "1"; break;
                    }
                }
            }
            catch (Exception ex) { Log.Error("Dock", ex.Message); }
        }

        public static void ApplyDockLayout()
        {
            _workspace.Apply();
            _assets.Apply();
            _project.Apply();
            if (_propsTabWidget != null && _assetTabWidget != null)
            {
                MoveTexture(_textureDockedRight);
                if (_dockPropTab < _propsTabWidget.GetTabCount()) _propsTabWidget.SetActive(_dockPropTab);
                if (_dockAssetTab < _assetTabWidget.GetTabCount()) _assetTabWidget.SetActive(_dockAssetTab);
            }
            if (_previewWindowId != 0)
            {
                SetViewportAspect(_aspectMode);
                SetGridVisible(_gridVisible);
            }
            RefreshDock();
        }

        public static void SaveDockLayout()
        {
            _workspace.Remember();
            _assets.Remember();
            _project.Remember();
            if (_propsTabWidget != null) _dockPropTab = _propsTabWidget.GetActive();
            if (_assetTabWidget != null) _dockAssetTab = _assetTabWidget.GetActive();
            try
            {
                File.WriteAllLines(DockLayoutPath, new string[] {
                    "outer=" + _workspace.Ratio.ToString("R", CultureInfo.InvariantCulture),
                    "leftCenter=" + _assets.Ratio.ToString("R", CultureInfo.InvariantCulture),
                    "inner=" + _project.Ratio.ToString("R", CultureInfo.InvariantCulture),
                    "propTab=" + _dockPropTab, "assetTab=" + _dockAssetTab,
                    "rightMax=" + (_workspace.Collapsed ? "1" : "0"),
                    "projectCollapsed=" + (_project.Collapsed ? "1" : "0"),
                    "assetCollapsed=" + (_assets.Collapsed ? "1" : "0"),
                    "grid=" + (_gridVisible ? "1" : "0"), "aspect=" + _aspectMode,
                    "textureDocked=" + (_textureDockedRight ? "1" : "0")
                });
            }
            catch (Exception ex) { Log.Error("Dock", ex.Message); }
        }

        private static void RefreshDock()
        {
            if (_rightMaxButtonId != 0) UI.SetText(_rightMaxButtonId, _workspace.Collapsed ? "◱" : "□");
            UpdateRightMaxButtonPosition();
            UpdateProjectHeader();
            LayoutViewportTools();
        }

        private static void OnDockRatioChanged(ulong id, float ratio)
        {
            RefreshDock();
            SaveDockLayout();
        }

        private static void OnRightMaxClick(ulong widgetId)
        {
            _workspace.Toggle();
            OnDockRatioChanged(widgetId, 0);
        }

        public static void ToggleProjectPanel()
        {
            _project.Toggle();
            if (_statusItem != null) _statusItem.Text = _project.Collapsed ? "项目面板已收起" : "项目面板已展开";
            OnDockRatioChanged(0, 0);
        }

        public static void ToggleAssetPanel()
        {
            _assets.Toggle();
            if (_statusItem != null) _statusItem.Text = _assets.Collapsed ? "资产面板已收起" : "资产面板已展开";
            OnDockRatioChanged(0, 0);
        }

        private static bool HitDock(float[] rect, float x, float y)
        {
            return rect != null && rect.Length >= 4 && UI.DockUpdate(
                new float[] { rect[0], rect[1], rect[2], rect[3], x, y }, DockHit);
        }

        private static void OnTabDragEnd(ulong widgetId, int index, float localX, float localY, string title)
        {
            if (title != "纹理" || widgetId != UI.WidgetGetParent(_assetTextureTabContentId)) return;
            float[] source = UI.WidgetGetAbsoluteLayout(widgetId);
            if (source == null || source.Length < 4) return;
            ulong target = _textureDockedRight ? _assetPanel.Id : _rightPanel.Id;
            if (HitDock(UI.WidgetGetAbsoluteLayout(target), source[0] + localX, source[1] + localY))
                ToggleTextureDock();
            else if (_statusItem != null) _statusItem.Text = "拖拽 Tab 未命中停靠区域";
        }

        private static bool MoveTexture(bool right)
        {
            ulong source = UI.WidgetGetParent(_assetTextureTabContentId);
            TabWidget target = right ? _propsTabWidget : _assetTabWidget;
            _textureDockedRight = source == _propsTabWidget.Id;
            if (source == target.Id) return true;
            int at = right ? (int)target.GetTabCount() : 2;
            if (!UI.DockTransfer(source, target.Id, _assetTextureTabContentId, at)) return false;
            _textureDockedRight = right;
            target.SetActive((ulong)at);
            return true;
        }

        public static void ToggleTextureDock()
        {
            if (_propsTabWidget == null || _assetTabWidget == null || !MoveTexture(!_textureDockedRight)) return;
            if (_workspace.Collapsed) _workspace.Toggle();
            if (!_textureDockedRight && _assets.Collapsed) _assets.Toggle();
            OnDockRatioChanged(0, 0);
            if (_statusItem != null) _statusItem.Text = _textureDockedRight ? "纹理页已停靠右侧" : "纹理页已回到底部";
        }

        private static void DragTextureForTest(TabWidget source, Panel target)
        {
            float[] from = UI.WidgetGetAbsoluteLayout(source.Id);
            float[] to = UI.WidgetGetAbsoluteLayout(target.Id);
            OnTabDragEnd(source.Id, (int)source.GetActive(),
                to[0] + to[2] / 2 - from[0], to[1] + to[3] / 2 - from[1], "纹理");
        }

        public static void TestDragTextureTabToRight() { DragTextureForTest(_assetTabWidget, _rightPanel); }
        public static void TestDragTextureTabBack() { DragTextureForTest(_propsTabWidget, _assetPanel); }
        public static void TestToggleTextureDock() { ToggleTextureDock(); }
        public static bool TestIsTextureDockedRight() { return UI.WidgetGetParent(_assetTextureTabContentId) == _propsTabWidget.Id; }
        public static void TestToggleAssetPanel() { ToggleAssetPanel(); }
        public static void TestToggleProjectPanel() { ToggleProjectPanel(); }
        public static bool TestIsProjectCollapsed() { return _project.Collapsed; }
        public static bool TestIsAssetCollapsed() { return _assets.Collapsed; }

        public static void ResetDockLayout()
        {
            _workspace.Reset();
            _assets.Reset();
            _project.Reset();
            _textureDockedRight = false;
            _dockPropTab = _dockAssetTab = 0;
            _aspectMode = 0;
            _gridVisible = true;
            ApplyDockLayout();
            SaveDockLayout();
        }

        private static void UpdateRightMaxButtonPosition()
        {
            if (_rightMaxButtonId == 0 || _outerSplitViewId == 0) return;
            float rightWidth = _screenWidth * (1f - UI.SplitViewGetSplitRatio(_outerSplitViewId));
            UI.SetWidgetLayout(_rightMaxButtonId, Math.Max(0f, rightWidth - 34f), 8f, 26f, 22f);
            if (_inspectorTitleId != 0)
                UI.SetWidgetLayout(_inspectorTitleId, 38f, 6f, Math.Max(0f, rightWidth - 82f), 28f);
        }

        public static void TestSaveDockLayout() { SaveDockLayout(); }
        public static void TestLoadDockLayout() { LoadDockLayout(); ApplyDockLayout(); }
        public static void TestResetDockLayout() { ResetDockLayout(); }
        public static void TestToggleRightPanelMax() { OnRightMaxClick(0); }
        public static bool TestIsRightPanelMaximized() { return _workspace.Collapsed; }
    }
}
