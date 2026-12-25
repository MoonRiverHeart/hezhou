using System;
using System.Collections.Generic;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private static ulong _pixelRoot, _pixelPalette;
        private static int _pixelX, _pixelY;
        private static bool _pixelPath;
        private static string _pixelLevels = "", _pixelGemCount = "", _pixelLevel = "";
        private static readonly Dictionary<ulong, int> PixelNodes = new Dictionary<ulong, int>();
        private static readonly UI.GridViewClickCallbackDelegate PaletteClick = ChooseTile;
        private static readonly UI.DropdownSelectCallbackDelegate BrushSelect = SelectBrush;
        private static readonly string[] TileNames = {
            "擦除", "草地", "木台", "尖刺", "星晶", "复活旗", "星门", "出生点", "弹簧", "巡逻怪"
        };
        // 复用 Luma 资产网格已有的 8×8 缩略图协议，缩略图只在创建时编码。
        private static readonly string[] TileArt = {
            "......../.....aa./....aaa./...aaa../..bba.../.bbb..../..b...../.aaaaaa.",
            "gggggggg/jjjjjjjj/jjljjjlj/lllcllll/cdccccdc/dcccdccc/ccdccdcc/dddddddd",
            "......../......../......../yyyyyyyy/ococococ/dddddddd/......../........",
            "......../......../...r..r./...r..r./.r.ar.ar/.r.rr.rr/arrrrrrr/dddddddd",
            "...yy.../..ywwy../..yway../.ywwaay./.yaaaay./..yaay../..oyyo../...oo...",
            ".yy...../.wrrrrr./.wrrrr../.wrrr.../.w....../.w....../.w....../.ww.....",
            "..bbbb../.byyyyb./.bvvvvb./.bvvvvb./.bvvyyb./.bvvvvb./.bvvvvb./.byyyyb.",
            "...rrr../..rrrrr./..dwaaw./..doaao./.rrrbbr./..rbbbr./..bb.bb./..dd.dd.",
            "......../.rrrrrr./.yyyyyy./..aa..../....aa../..aa..../....aa../.bbbbbb.",
            "......../.v....v./..vvvv../.vvvvvv./.vwvvwv./.vvvvvv./..vvvv../.dd..dd."
        };
        private static string TileThumbnail(int i)
        {
            const string palette = ".agjlcdwroybv";
            string[] colors = { "202b41","ffbd55","edff9d","9adb55","428a59","976056",
                "523345","fff6d2","fa435f","e37839","ffea70","6285ff","a358bd" };
            var data = new System.Text.StringBuilder("pixels:");
            foreach (char c in TileArt[i]) if (c != '/') data.Append(colors[palette.IndexOf(c)]);
            return data.ToString();
        }

        private static void SelectBrush(ulong id, ulong index)
        {
            if (_pixelPalette != 0 && index < (ulong)TileNames.Length)
                UI.GridViewSetSelected(_pixelPalette, (int)index);
        }

        private static void ChooseTile(ulong id, int index, ulong data)
        {
            if (!_pixelActive || _playSnapshot != null || index < 0 || index >= TileNames.Length) return;
            UI.DropdownSetSelected(_pixelBrush, (ulong)index);
            UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
            if (_statusItem != null) _statusItem.Text = "当前笔刷  ·  " + TileNames[index];
        }

        private static void ShowPixelPalette(bool active)
        {
            if (_assetTabWidget == null) return;
            if (active)
            {
                if (_pixelPalette == 0)
                {
                    _pixelPalette = UI.CreateGridView(_assetTabWidget.Id, 0, 0, 0, 0, 64f);
                    UI.GridViewSetOnClick(_pixelPalette, PaletteClick);
                    for (int i = 0; i < TileNames.Length; i++)
                    {
                        UI.GridViewAddItem(_pixelPalette, TileNames[i], (ulong)i + 1);
                        UI.GridViewSetItemThumbnail(_pixelPalette, i, TileThumbnail(i));
                    }
                }
                if (!UI.TabWidgetSelectContent(_assetTabWidget.Id, _pixelPalette))
                {
                    _assetTabWidget.AddTab("图块", _pixelPalette, false);
                    _assetTabWidget.MoveTab((int)_assetTabWidget.GetTabCount() - 1, 0);
                    _dockPages[_pixelPalette] = "tiles";
                    UI.TabWidgetSelectContent(_assetTabWidget.Id, _pixelPalette);
                }
                SelectBrush(_pixelBrush, UI.DropdownGetSelected(_pixelBrush));
            }
            else if (_pixelPalette != 0)
            {
                for (ulong i = 0; i < _assetTabWidget.GetTabCount(); i++)
                {
                    if (UI.WidgetGetChildId(_assetTabWidget.Id, (uint)i) != _pixelPalette) continue;
                    UI.TabWidgetRemoveTab(_assetTabWidget.Id, i);
                    _dockPages.Remove(_pixelPalette);
                    break;
                }
            }
        }

        private static void RefreshPixelTree()
        {
            if (_projectTreeViewId == 0) return;
            if (_pixelRoot != 0) UI.TreeViewRemoveNode(_projectTreeViewId, _pixelRoot);
            _pixelRoot = 0;
            PixelNodes.Clear();
            if (string.IsNullOrEmpty(_pixelLevels)) return;
            int index = -1;
            foreach (var level in RegistryRow.Read(_pixelLevels, "levels"))
            {
                index++;
                string name = level.Get("name");
                if (!string.IsNullOrEmpty(_projectSearchQuery) &&
                    name.IndexOf(_projectSearchQuery, StringComparison.OrdinalIgnoreCase) < 0) continue;
                if (_pixelRoot == 0)
                {
                    _pixelRoot = UI.TreeViewAddNode(_projectTreeViewId, 0, "闯关地图", 0, true);
                    UI.TreeNodeSetIcon(_pixelRoot, IconId.Grid);
                }
                string title = (index + 1).ToString("00") + "   " + name + "    ·    " + level.Get("gems") + " 星晶";
                ulong node = UI.TreeViewAddNode(_projectTreeViewId, _pixelRoot, title, 0, false);
                PixelNodes[node] = index;
                UI.TreeNodeSetIcon(node, IconId.Play);
            }
            if (_pixelRoot != 0) UI.TreeViewExpandNode(_projectTreeViewId, _pixelRoot);
        }

        private static void HighlightPixelLevel(string number)
        {
            foreach (var pair in PixelNodes)
                if ((pair.Value + 1).ToString() == number) UI.TreeViewSetSelected(_projectTreeViewId, pair.Key);
        }

        private static bool SelectPixelNode(ulong node)
        {
            if (!_pixelActive || node == 0) return false;
            if (node == _pixelRoot)
            {
                SetProjectGroup(node, !UI.TreeViewIsNodeExpanded(_projectTreeViewId, node));
                return true;
            }
            int index;
            if (!PixelNodes.TryGetValue(node, out index)) return false;
            if (_playSnapshot != null) return true;
            PixelRequest("\"op\":\"select\",\"index\":" + index);
            UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
            return true;
        }
    }
}
