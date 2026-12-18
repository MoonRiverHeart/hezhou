using System;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private static ulong _floatingPanelId;
        private static readonly UI.DialogResultCallbackDelegate _floatingClose = OnFloatingClose;

        private static void OnFloatingClose(ulong dialogId, int result)
        {
            if (_floatingPanelId == dialogId) HideFloatingAssetPanel();
        }

        private static bool _floatingDragging;
        private static float _floatingDragStartX;
        private static float _floatingDragStartY;
        private static float _floatingPanelStartX;
        private static float _floatingPanelStartY;

        public static bool IsFloatingPanelOpen { get { return _floatingPanelId != 0; } }

        public static void ToggleFloatingAssetPanel()
        {
            if (_floatingPanelId != 0) { HideFloatingAssetPanel(); return; }
            ShowFloatingAssetPanel();
        }

        public static void ShowFloatingAssetPanel()
        {
            if (_floatingPanelId != 0) return;
            ulong root = UI.GetRootId();
            _floatingPanelId = UI.CreateDialog(root, "浮动资产面板", 560f, 360f);

            // 资产面板是可拖动的非模态浮窗，不应拦截场景和停靠区的输入。
            UI.SetWidgetLayer(_floatingPanelId, 2);
            ulong content = UI.CreateVStack(_floatingPanelId, 8f);
            var browser = new AssetBrowser(content, AssetType.EntityTemplate, "模型", "点击模型添加到场景");
            _browsers[FloatingAssetSlot] = browser;
            UI.SetWidgetLayout(browser.Page, 0f, 0f, 520f, 230f);
            UI.DialogSetOnResult(_floatingPanelId, _floatingClose);
            UI.DialogSetContent(_floatingPanelId, content);
            UI.DialogAddButton(_floatingPanelId, "关闭", 0);
            UI.DialogShow(_floatingPanelId);
        }

        public static void HideFloatingAssetPanel()
        {
            if (_floatingPanelId == 0) return;
            EndFloatingDrag();
            _browsers[FloatingAssetSlot] = null;
            UI.RemoveWidget(_floatingPanelId);
            _floatingPanelId = 0;
        }

        private static bool PointInFloatingTitle(float x, float y)
        {
            if (_floatingPanelId == 0) return false;
            float[] layout = UI.WidgetGetAbsoluteLayout(_floatingPanelId);
            if (layout == null || layout.Length < 4) return false;
            layout[3] = Math.Min(layout[3], 36f * UI.GetContentScale());
            return HitDock(layout, x, y);
        }

        private static void MoveFloatingPanel(float x, float y)
        {
            float[] rect = UI.WidgetGetAbsoluteLayout(_floatingPanelId);
            if (rect == null || rect.Length < 4) return;
            float[] data = { x, y, rect[2], rect[3], _screenWidth, _screenHeight };
            if (UI.DockUpdate(data, DockMove))
                UI.SetWidgetLayout(_floatingPanelId, data[0], data[1], data[2], data[3]);
        }

        private static void BeginFloatingDrag(float x, float y)
        {
            float[] layout = UI.WidgetGetAbsoluteLayout(_floatingPanelId);
            if (layout == null || layout.Length < 4) return;
            _floatingDragging = true;
            _floatingDragStartX = x;
            _floatingDragStartY = y;
            _floatingPanelStartX = layout[0];
            _floatingPanelStartY = layout[1];
        }

        private static void UpdateFloatingDrag(float x, float y)
        {
            if (!_floatingDragging) return;
            MoveFloatingPanel(_floatingPanelStartX + x - _floatingDragStartX,
                _floatingPanelStartY + y - _floatingDragStartY);
        }

        private static void EndFloatingDrag() { _floatingDragging = false; }

        public static void TestMoveFloatingPanel(float dx, float dy)
        {
            if (_floatingPanelId == 0) return;
            float[] layout = UI.WidgetGetAbsoluteLayout(_floatingPanelId);
            if (layout == null || layout.Length < 4) return;
            MoveFloatingPanel(layout[0] + dx, layout[1] + dy);
        }

        public static void TestShowFloatingPanel() { ShowFloatingAssetPanel(); }
        public static void TestHideFloatingPanel() { HideFloatingAssetPanel(); }
    }
}
