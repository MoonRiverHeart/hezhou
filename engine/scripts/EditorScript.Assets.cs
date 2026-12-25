using System;
using System.Collections.Generic;
using System.IO;

namespace Hezhou
{
    public static partial class EditorScript
    {
        // 页面持有筛选、缩放与资产 ID 映射，停靠时整页转移，保持输入和滚动位置。
        private sealed class AssetBrowser
        {
            internal readonly ulong Page, Grid, Search;
            internal readonly AssetType Kind;
            private readonly ulong count, smaller, larger, reset, refresh, clear, hint;
            private readonly List<AssetInfo> entries = new List<AssetInfo>();
            private readonly List<AssetInfo> visible = new List<AssetInfo>();
            private string query = "";
            private string projectRoot = "";
            private float size = 80f, width, scale;
            public int Count { get { return entries.Count; } }

            internal AssetBrowser(ulong parent, AssetType kind, string title, string help)
            {
                Kind = kind;
                Page = UI.CreatePanel(parent, 0, 0, 0, 0, ThemeRole.Panel);
                Search = UI.CreateInputField(Page, 180f, 26f);
                UI.InputFieldSetPlaceholder(Search, "搜索" + title + "...");
                UI.InputFieldSetOnChange(Search, _assetSearchChangeCallback);
                count = UI.CreateLabel(Page, 72f, 24f, "");
                UI.ThemeSetText(count, ThemeRole.TextSecondary);
                hint = UI.CreateLabel(Page, 200f, 24f, help);
                UI.ThemeSetText(hint, ThemeRole.TextSecondary);
                smaller = ActionButton("-", _assetZoomCallback);
                reset = ActionButton("80", _assetZoomCallback);
                larger = ActionButton("+", _assetZoomCallback);
                if (kind == AssetType.Texture)
                {
                    refresh = ActionButton("刷新", _textureRefreshCallback);
                    clear = ActionButton("清除贴图", _textureClearCallback);
                    _textureCurrentLabelId = hint;
                }
                // Panel 在当帧布局中分配余下的宽高，网格独立处理滚动。
                Grid = UI.CreateGridView(Page, 0f, 36f * UI.GetContentScale(), 0, 0, size);
                UI.GridViewSetOnClick(Grid, _gridViewClickCallback);
                Layout(320f, 1f);
                Reload();
            }

            private ulong ActionButton(string text, UI.WidgetCallbackDelegate callback)
            {
                ulong id = UI.CreateButton(Page, 28f, 24f, text);
                UI.ThemeSetBackground(id, ThemeRole.ButtonSecondaryBg);
                UI.ThemeSetText(id, ThemeRole.TextPrimary);
                UI.SetOnClick(id, callback);
                return id;
            }

            internal void UpdateLayout(float dpi)
            {
                float[] layout = UI.WidgetGetLayout(Page);
                if (layout != null && layout[2] > 0) Layout(layout[2] / dpi, dpi);
            }

            private void Place(ulong id, float x, float w, float y = 6f)
            {
                if (id == 0) return;
                UI.SetWidgetVisible(id, w > 0);
                if (w > 0) UI.SetWidgetLayout(id, x * scale, y * scale, w * scale, 26f * scale);
            }

            private void Layout(float w, float dpi)
            {
                if (width == w && scale == dpi) return;
                width = w;
                scale = dpi;
                // 收窄时先隐藏说明与计数，再隐藏重置按钮。搜索始终可用。
                bool zoom = w >= 164f, full = w >= 250f;
                float right = w - 8f;
                Place(larger, right - 28f, zoom ? 28f : 0);
                if (zoom) right -= 32f;
                Place(reset, right - 44f, full ? 44f : 0);
                if (full) right -= 48f;
                Place(smaller, right - 28f, zoom ? 28f : 0);
                if (zoom) right -= 39f;
                bool stack = Kind == AssetType.Texture && right < 242f;
                if (Kind == AssetType.Texture)
                {
                    float end = stack ? w - 8f : right;
                    Place(clear, end - 82f, end >= 96f ? 82f : 0f, stack ? 38f : 6f);
                    Place(refresh, end - 142f, end >= 150f ? 54f : 0f, stack ? 38f : 6f);
                    if (!stack) right -= 152f;
                }
                float inputWidth = Math.Min(250f, Math.Max(1f, right - 8f));
                if (right >= 245f) inputWidth = Math.Min(inputWidth, right - 92f);
                Place(Search, 8f, inputWidth);
                if (stack) Place(count, 8f, w >= 238f ? 72f : 0f, 38f);
                else Place(count, 20f + inputWidth, right >= 245f ? 72f : 0f);
                float hintWidth = right - inputWidth - 108f;
                Place(hint, 102f + inputWidth, hintWidth >= 160f ? hintWidth : 0f);
                UI.SetWidgetLayout(Grid, 0f, (stack ? 68f : 36f) * scale, 1f, 1f);
            }

            internal bool Zoom(float value)
            {
                if (!UI.GridViewSetCellSize(Grid, value)) return false;
                size = value;
                UI.SetText(reset, value.ToString("0"));
                return true;
            }

            internal bool ZoomButton(ulong id)
            {
                if (id == reset) return Zoom(80f);
                if (id == smaller) return Zoom(Math.Max(48f, size - 16f));
                if (id == larger) return Zoom(Math.Min(160f, size + 16f));
                return false;
            }

            internal void Reload()
            {
                entries.Clear();
                int categories = AssetLibrary.GetCategoryCount();
                for (int c = 0; c < categories; c++)
                {
                    int length = AssetLibrary.GetAssetCount(c);
                    for (int i = 0; i < length; i++)
                    {
                        AssetInfo asset = AssetLibrary.GetAssetInfo(c, i);
                        if (asset.Type == Kind && asset.Id != 0) entries.Add(asset);
                    }
                }
                if (Kind == AssetType.Texture)
                {
                    string root = UI.ProjectGetPath();
                    if (string.IsNullOrEmpty(root)) root = Directory.GetCurrentDirectory();
                    if (File.Exists(root)) root = Path.GetDirectoryName(root);
                    projectRoot = Path.GetFullPath(root).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
                    var known = new HashSet<string>(Path.DirectorySeparatorChar == '\\'
                        ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal);
                    foreach (AssetInfo asset in entries)
                    {
                        string source = TexturePath(asset);
                        if (File.Exists(source)) known.Add(Path.GetFullPath(source));
                    }
                    foreach (string relative in ParseTextureAssets(UI.AssetTextureListJson()))
                    {
                        string path = Path.Combine(root, relative);
                        if (!File.Exists(path)) path = Path.Combine(root, "assets", relative);
                        if (!File.Exists(path) || !known.Add(Path.GetFullPath(path))) continue;
                        entries.Add(new AssetInfo { Name = Path.GetFileName(path), Description = path, Type = Kind });
                    }
                }
                Filter(query);
            }

            private static string TexturePath(AssetInfo asset)
            {
                string description = asset.Description ?? "";
                int from = description.IndexOf("from ", StringComparison.Ordinal);
                return from >= 0 ? description.Substring(from + 5).Trim() : description.Trim();
            }

            private string Thumbnail(AssetInfo asset)
            {
                if (Kind == AssetType.EntityTemplate) return "mesh:" + asset.Name;
                if (Kind == AssetType.Material) return "mesh:Material";
                string path = TexturePath(asset);
                if (path.EndsWith(".png", StringComparison.OrdinalIgnoreCase))
                {
                    ulong id = LoadUiTextureId(path);
                    if (id != 0) return "img:" + id;
                }
                if (path.EndsWith(".bmp", StringComparison.OrdinalIgnoreCase))
                    return DecodeBmpThumbnail(path) ?? "tex:solid";
                if (asset.Name.IndexOf("Checker", StringComparison.OrdinalIgnoreCase) >= 0) return "tex:checker";
                if (asset.Name.IndexOf("UV", StringComparison.OrdinalIgnoreCase) >= 0) return "tex:uv";
                return "tex:solid";
            }

            internal void Filter(string text)
            {
                query = (text ?? "").Trim();
                UI.GridViewClear(Grid);
                visible.Clear();
                foreach (AssetInfo asset in entries)
                {
                    if (string.IsNullOrEmpty(asset.Name) ||
                        asset.Name.IndexOf(query, StringComparison.OrdinalIgnoreCase) < 0) continue;
                    int index = (int)UI.GridViewAddItem(Grid, asset.Name, asset.Id);
                    UI.GridViewSetItemThumbnail(Grid, index, Thumbnail(asset));
                    visible.Add(asset);
                }
                UI.SetText(count, visible.Count + " / " + Count);
            }

            internal string Hit(float x, float y)
            {
                int index = UI.GridViewHitTest(Grid, x, y);
                return index < 0 || index >= visible.Count ? null : visible[index].Name;
            }

            internal void Activate(int index, ulong id)
            {
                if (index < 0 || index >= visible.Count || visible[index].Id != id) return;
                AssetInfo asset = visible[index];
                if (Kind == AssetType.Material)
                    AssignMaterial(_selectedEntityId, asset.Name);
                else if (Kind == AssetType.Texture)
                {
                    string path = TexturePath(asset);
                    if (id != 0 && !Path.IsPathRooted(path) && !Path.HasExtension(path))
                    {
                        if (_statusItem != null) _statusItem.Text = "纹理 " + asset.Name;
                        return;
                    }
                    string absolute = Path.GetFullPath(Path.Combine(projectRoot, path));
                    StringComparison comparison = Path.DirectorySeparatorChar == '\\'
                        ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
                    string source = absolute.StartsWith(projectRoot, comparison)
                        ? absolute.Substring(projectRoot.Length).Replace('\\', '/') : absolute;
                    AssignPbrTexture(source, true);
                }
                else if (_gameScene != null)
                {
                    if (_pixelActive)
                    {
                        ShowPixelPalette(true);
                        if (_statusItem != null) _statusItem.Text = "2D 关卡请用图块绘制";
                        return;
                    }
                    CaptureUndoSnapshot();
                    ulong entity = AssetLibrary.CreateEntityFromTemplate(_gameScene.ScenePtr, id);
                    if (entity == 0) return;
                    UI.SceneSetEntityName(_gameScene.ScenePtr, entity, asset.Name);
                    AddEntityToTree(entity, asset.Name);
                    SelectEntity(entity);
                    if (_statusItem != null) _statusItem.Text = "已添加 " + asset.Name;
                }
            }
        }

        // 三个常驻页面与一个按需创建的浮窗，使用独立筛选状态。
        private const int FloatingAssetSlot = 3;
        private static readonly AssetBrowser[] _browsers = new AssetBrowser[FloatingAssetSlot + 1];
        private static AssetBrowser Models { get { return _browsers[(int)AssetType.EntityTemplate]; } }
        private static AssetBrowser Materials { get { return _browsers[(int)AssetType.Material]; } }
        private static AssetBrowser Textures { get { return _browsers[(int)AssetType.Texture]; } }
        private static readonly UI.WidgetCallbackDelegate _assetZoomCallback = OnAssetZoom;

        private static ulong BuildAssetBrowser(ulong parent, AssetType kind, string title, string help)
        {
            var page = new AssetBrowser(parent, kind, title, help);
            _browsers[(int)kind] = page;
            return page.Page;
        }

        private static void OnAssetSearchChange(ulong id, string query)
        {
            foreach (var browser in _browsers)
                if (browser != null && browser.Search == id) browser.Filter(query);
        }

        private static void OnAssetZoom(ulong id)
        {
            foreach (var browser in _browsers)
                if (browser != null && browser.ZoomButton(id)) return;
        }

        private static void OnGridViewClick(ulong id, int index, ulong data)
        {
            foreach (var browser in _browsers)
                if (browser != null && browser.Grid == id) browser.Activate(index, data);
        }

        private static void RefreshAssetBrowsers()
        {
            foreach (var browser in _browsers)
                if (browser != null) browser.Reload();
        }

        private static void UpdateAssetBrowsers()
        {
            float dpi = Math.Max(0.1f, UI.GetContentScale());
            foreach (var browser in _browsers)
                if (browser != null) browser.UpdateLayout(dpi);
        }

        private static string FindMaterialAtPoint(float x, float y)
        {
            return Materials == null ? null : Materials.Hit(x, y);
        }

        public static int TestMaterialCount() { return Materials == null ? 0 : Materials.Count; }
        public static int TestTextureCount() { return Textures == null ? 0 : Textures.Count; }
        public static int TestAssetResultCount() { return UI.GridViewItemCount(Models.Grid); }
        public static bool TestSetAssetCellSize(float size) { return Models.Zoom(size); }
        public static void TestSetAssetSearch(string text)
        {
            UI.InputFieldSetText(Models.Search, text ?? "");
            Models.Filter(text);
        }
    }
}
