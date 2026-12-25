using System;
using System.Collections.Generic;
namespace Hezhou
{
    public static partial class EditorScript
    {
        // 关卡编辑走普通场景快照。运行中只改变模拟状态，退出时还原关卡。
        private static bool _pixelActive, _pixelStroke, _pixelBlocked;
        private static ulong _pixelName, _pixelWidth;
        private static ulong _pixelPanel, _pixelHelp, _pixelInfo, _pixelBrush, _pixelSpeed, _pixelJump;
        private static readonly Dictionary<ulong, string> PixelActions = new Dictionary<ulong, string>();
        private static readonly UI.WidgetCallbackDelegate PixelClick = OnPixelClick;
        private const string PixelCodes = ".#=^*CFPSM";

        private static void PixelButton(ulong row, string label, string op)
        {
            ulong id = UI.CreateButton(row, 0f, 0f, label);
            if (op == "run") UI.ButtonSetIcon(id, IconId.Play);
            if (op == "new") UI.ButtonSetIcon(id, IconId.Plus);
            if (op == "build") UI.ButtonSetIcon(id, IconId.Save);
            if (op == "remove") UI.ButtonSetIcon(id, IconId.Trash);
            PixelActions[id] = op;
            UI.SetOnClick(id, PixelClick);
            if (op != "run")
            {
                UI.ThemeSetBackground(id, ThemeRole.ButtonSecondaryBg);
                UI.ThemeSetText(id, op == "remove" ? ThemeRole.Danger : ThemeRole.TextPrimary);
            }
        }

        private static void CreatePixelInspector(ulong parent)
        {
            PixelActions.Clear();
            _pixelPalette = _pixelRoot = 0;
            _pixelLevels = "";
            PixelNodes.Clear();
            _pixelActive = false;
            _pixelPanel = UI.CreateVStack(parent, 5f);
            InspectorHeading(_pixelPanel, "关卡顺序");
            _pixelInfo = InspectorNote(InspectorActions(_pixelPanel), "");
            var row = InspectorActions(_pixelPanel);
            _pixelName = UI.CreateInputField(row, 0, 0);
            PixelButton(row, "改名", "rename");
            row = InspectorActions(_pixelPanel);
            _pixelWidth = InspectorNote(row, "");
            PixelButton(row, "− 2 列", "width-");
            PixelButton(row, "+ 2 列", "width+");
            row = InspectorActions(_pixelPanel);
            PixelButton(row, "上一关", "prev");
            PixelButton(row, "下一关", "next");
            row = InspectorActions(_pixelPanel);
            PixelButton(row, "新建", "new");
            PixelButton(row, "复制", "copy");
            row = InspectorActions(_pixelPanel);
            PixelButton(row, "前移", "move_left");
            PixelButton(row, "后移", "move_right");
            PixelButton(row, "删除本关", "remove");
            InspectorHeading(_pixelPanel, "图块笔刷");
            _pixelBrush = UI.CreateDropdown(InspectorActions(_pixelPanel), 0f, 0f);
            UI.DropdownSetOptions(_pixelBrush, new string[] {
                "擦除", "草地  ·  实心", "木台  ·  单向", "尖刺", "星晶  ·  必须收集",
                "复活旗", "星门  ·  出口", "出生点", "弹簧", "巡逻怪" });
            UI.DropdownSetSelected(_pixelBrush, 1);
            UI.DropdownSetOnSelect(_pixelBrush, BrushSelect);
            InspectorNote(InspectorActions(_pixelPanel), "点击或拖动绘制   ·   Ctrl+Z 撤销");
            InspectorHeading(_pixelPanel, "角色参数  /  全部关卡");
            row = InspectorActions(_pixelPanel);
            _pixelSpeed = InspectorNote(row, "");
            PixelButton(row, "−", "speed-");
            PixelButton(row, "+", "speed+");
            row = InspectorActions(_pixelPanel);
            _pixelJump = InspectorNote(row, "");
            PixelButton(row, "−", "jump-");
            PixelButton(row, "+", "jump+");
            row = InspectorActions(_pixelPanel);
            PixelButton(row, "保存并构建", "build");
            PixelButton(row, "试玩本关", "run");
            InspectorNote(InspectorActions(_pixelPanel), "独立游戏从第一关开始");
            UI.SetWidgetVisible(_pixelPanel, false);
            _pixelHelp = UI.CreateVStack(parent, 6f);
            InspectorHeading(_pixelHelp, "收齐星晶，穿过星门");
            InspectorNote(InspectorActions(_pixelHelp), "A / D 或方向键移动");
            InspectorNote(InspectorActions(_pixelHelp), "空格跳跃，松开可短跳");
            InspectorNote(InspectorActions(_pixelHelp), "踩怪反弹，触碰旗帜设置复活点");
            InspectorNote(InspectorActions(_pixelHelp), "R 重试  ·  Esc 结束试玩");
            PixelButton(InspectorActions(_pixelHelp), "返回编辑", "run");
            UI.SetWidgetVisible(_pixelHelp, false);
        }

        private static bool PixelRequest(string fields, bool history = false, bool quiet = false)
        {
            string before = history ? UI.SceneSnapshotJson(_gameScene.ScenePtr) : "";
            string json;
            bool ok = UI.PixelCommand("{" + fields + "}", out json);
            foreach (var row in RegistryRow.Read("{\"rows\":[" + json + "]}", "rows"))
            {
                if (!ok)
                {
                    if (!quiet && _statusItem != null) _statusItem.Text = row.Get("error");
                    return false;
                }
                bool painting = fields.Contains("\"paint\"");
                if (painting && row.Get("changed") != "true") return false;
                string number = row.Get("level");
                string gems = row.Get("gems");
                if (fields.Contains("\"inspect\"") || (painting ? gems != _pixelGemCount : row.Get("changed") == "true"))
                {
                    _pixelLevels = json;
                    RefreshPixelTree();
                    UpdateProjectResults();
                }
                _pixelGemCount = gems;
                _pixelLevel = number;
                if (!painting || history) HighlightPixelLevel(number);
                if (row.Get("changed") == "true" && history)
                    PushUndoSnapshot(before, "编辑关卡");
                if (!painting)
                {
                    UI.InputFieldSetText(_pixelName, row.Get("name"));
                    UI.SetText(_pixelWidth, "地图宽度  " + row.Get("columns"));
                }
                UI.SetText(_pixelInfo, row.Get("level") + " / " + row.Get("count") + "    " +
                    row.Get("name") + "    ·    " + row.Get("gems") + " 星晶");
                UI.SetText(_pixelSpeed, "移速  " + row.Get("speed"));
                UI.SetText(_pixelJump, "跳力  " + row.Get("jump"));
                return true;
            }
            return false;
        }

        private static void RefreshPixelScene(bool opening)
        {
            bool previous = _pixelActive;
            _pixelActive = _gameScene != null && _pixelPanel != 0 &&
                PixelRequest("\"op\":\"inspect\"", false, true);
            _pixelStroke = _pixelPath = _pixelBlocked = false;
            if (previous != _pixelActive || opening)
            {
                if (!_pixelActive && previous)
                {
                    _pixelLevels = "";
                    RefreshPixelTree();
                    UpdateProjectResults();
                }
                ShowPixelPalette(_pixelActive);
                UpdateProjectHeader();
                if (_renderItem != null) _renderItem.Text = _pixelActive
                    ? "渲染: 像素 2D" : "渲染: " + ShortenRenderSummary(UI.RendererGetPbrSummary());
            }
            if (_pixelActive && (opening || !previous))
            {
                UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
                UI.ScrollViewSetScrollOffset(_geometryTabContentId, 0f);
            }
            if (previous != _pixelActive || _pixelActive) LayoutViewportTools();
        }

        private static void OnPixelClick(ulong id)
        {
            string op;
            if (!_pixelActive || !PixelActions.TryGetValue(id, out op)) return;
            if (op == "run") { OnRunClick(id); return; }
            if (_playSnapshot != null) return;
            if (op == "build") { OnPlayerBuildClick(id); return; }
            if (op == "rename")
            {
                string name = EscapeJsonPath(UI.InputFieldGetText(_pixelName));
                PixelRequest("\"op\":\"rename\",\"name\":\"" + name + "\"", true);
                return;
            }
            string delta = "";
            if (op.EndsWith("+") || op.EndsWith("-"))
            {
                delta = ",\"delta\":" + (op.EndsWith("+") ? "1" : "-1");
                op = op.Substring(0, op.Length - 1);
            }
            PixelRequest("\"op\":\"" + op + "\"" + delta, op != "prev" && op != "next");
        }

        private static void PaintPixel(float x, float y, bool drag)
        {
            float u, v;
            if (!UI.PreviewPick(_previewWindowId, x, y, out u, out v)) return;
            float[] r = UI.PreviewBounds(_previewWindowId);
            int i = (int)UI.DropdownGetSelected(_pixelBrush);
            if (i < 0 || i >= PixelCodes.Length || r[2] < 1 || r[3] < 1) return;
            int w = (int)r[2], h = (int)r[3];
            int px = (int)(u*w), py = (int)(v*h);
            if (drag && !_pixelPath && py < 42) _pixelBlocked = true;
            if (drag && _pixelBlocked) return;
            string path = drag && _pixelPath ? ",\"from_x\":" + _pixelX + ",\"from_y\":" + _pixelY : "";
            _pixelPath = drag;
            _pixelX = px;
            _pixelY = py;
            bool changed = PixelRequest("\"op\":\"paint\",\"tile\":\"" + PixelCodes[i] +
                "\",\"width\":" + w + ",\"height\":" + h + ",\"x\":" + px +
                ",\"y\":" + py + path, !_pixelStroke);
            _pixelStroke = drag && (_pixelStroke || changed);
        }
    }
}
