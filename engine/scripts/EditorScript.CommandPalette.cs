using System;
using System.Collections.Generic;

namespace Hezhou
{
    public static partial class EditorScript
    {
        private const float CommandCardWidth = 560f;
        private const float CommandRowHeight = 34f;
        private static ulong _commandPanelId;
        private static ulong _commandCardId;
        private static ulong _commandTitleId;
        private static ulong _commandInputId;
        private static ulong _commandListId;
        private static ulong _commandEmptyId, _uniqueCommand;
        private static UI.WidgetCallbackDelegate _commandClickCallback;
        private static UI.InputFieldChangeCallbackDelegate _commandInputCallback;
        private static readonly Dictionary<ulong, string> _commandLabels = new Dictionary<ulong, string>();
        private static readonly Dictionary<ulong, int> _commandActions = new Dictionary<ulong, int>();
        /// <summary>插件命令按钮 → action 名（内置 action 白名单）。</summary>
        private static readonly Dictionary<ulong, string> _pluginCommandActions = new Dictionary<ulong, string>();

        private static readonly string[] CommandNames = new string[]
        {
            "新建场景            Ctrl+N",
            "保存                Ctrl+S",
            "撤销                Ctrl+Z",
            "重做                Ctrl+Y",
            "运行 / 暂停",
            "打开 Console",
            "切换深浅主题",
            "控件画廊",
            "最大化属性面板",
            "重置 Dock 布局",
            "打开项目            Ctrl+O",
            "收起/展开项目面板",
            "收起/展开资产面板",
            "浮动资产面板",
            "纹理页停靠右侧/回到底部",
            "切换渲染画质",
            "试听或停止音频",
            "打开脚本编辑器"
        };

        public static bool IsCommandPaletteOpen { get { return _commandPanelId != 0; } }

        private static void OnCommandPaletteInput(ulong widgetId, string text)
        {
            if (IsCommandPaletteOpen && widgetId == _commandInputId)
                FilterCommandPalette(text);
        }

        private static int FilterCommandPalette(string text)
        {
            string query = (text ?? "").Trim();
            int matches = 0;
            _uniqueCommand = 0;
            foreach (var entry in _commandLabels)
            {
                bool visible = entry.Value.IndexOf(query, StringComparison.OrdinalIgnoreCase) >= 0;
                UI.SetWidgetVisible(entry.Key, visible);
                if (visible) _uniqueCommand = ++matches == 1 ? entry.Key : 0;
            }
            // ScrollView 只排列可见行，保留原按钮 ID 和对应的命令。
            UI.SetWidgetVisible(_commandEmptyId, matches == 0);
            UI.ScrollViewSetScrollOffset(_commandListId, 0f);
            return matches;
        }

        private static void OnCommandClicked(ulong widgetId)
        {
            string pluginAction;
            if (_pluginCommandActions.TryGetValue(widgetId, out pluginAction))
            {
                HideCommandPalette();
                ExecutePluginAction(pluginAction);
                return;
            }
            int action;
            if (!_commandActions.TryGetValue(widgetId, out action)) return;
            HideCommandPalette();
            ExecuteCommand(action);
        }

        private static void ExecuteCommand(int action)
        {
            switch (action)
            {
                case 0: NewScene(); break;
                case 1: SaveCurrentProject(); break;
                case 2: Undo(); break;
                case 3: Redo(); break;
                case 4:
                    if (_gameScene != null && _gameScene.GetGameState() == GameState.Running) OnPauseClick(0);
                    else OnRunClick(0);
                    break;
                case 5: OnConsoleClick(0); break;
                case 6: ApplyTheme(Theme.IsDark ? ThemeMode.Light : ThemeMode.Dark, true); break;
                case 7: ShowWidgetGallery(); break;
                case 8: OnRightMaxClick(0); break;
                case 9: ResetDockLayout(); break;
                case 10: ShowOpenProjectDialog(); break;
                case 11: ToggleProjectPanel(); break;
                case 12: ToggleAssetPanel(); break;
                case 13: ToggleFloatingAssetPanel(); break;
                case 14: ToggleTextureDock(); break;
                case 15: OnQualityClick(_qualityButtonId); break;
                case 16: OnAudioTestClick(_audioTestButtonId); break;
                case 17: _toggleEditorClickCallback(_toggleEditorBtn.Id); break;
            }
        }

        public static void ToggleCommandPalette()
        {
            if (_commandPanelId != 0) HideCommandPalette();
            else ShowCommandPalette();
        }

        public static void ShowCommandPalette()
        {
            if (_commandPanelId != 0) return;
            DismissMenus();
            if (_commandClickCallback == null) _commandClickCallback = OnCommandClicked;
            if (_commandInputCallback == null) _commandInputCallback = OnCommandPaletteInput;

            ulong root = UI.GetRootId();
            _commandPanelId = UI.CreatePanel(root, 0f, 0f, _screenWidth, _screenHeight, ThemeRole.Overlay);
            UI.SetWidgetLayer(_commandPanelId, 3);

            _commandCardId = UI.CreatePanel(_commandPanelId, 0f, 0f, 0f, 0f, ThemeRole.Elevated);
            _commandTitleId = UI.CreateLabel(_commandCardId, 0f, 0f, "命令面板    /    Ctrl+Shift+P");
            _commandInputId = UI.CreateInputField(_commandCardId, 0f, 0f);
            UI.InputFieldSetPlaceholder(_commandInputId, "搜索命令或快捷键，唯一匹配时按 Enter 执行");
            UI.InputFieldSetOnChange(_commandInputId, _commandInputCallback);
            UI.FocusInputField(_commandInputId);
            _uniqueCommand = 0;

            _commandListId = UI.CreateScrollView(_commandCardId, 0f, 0f, 0f, 0f);
            LayoutCommandPalette();
            for (int i = 0; i < CommandNames.Length; i++)
                _commandActions[AddCommandButton(CommandNames[i])] = i;
            AppendPluginCommands();
            _commandEmptyId = UI.CreateLabel(_commandListId, CommandCardWidth, CommandRowHeight, "没有匹配的命令");
            UI.ThemeSetText(_commandEmptyId, ThemeRole.TextSecondary);
            UI.SetWidgetVisible(_commandEmptyId, false);
        }

        private static void LayoutCommandPalette()
        {
            if (!IsCommandPaletteOpen) return;
            float width = Math.Max(1f, Math.Min(CommandCardWidth, _screenWidth - 24f));
            float height = Math.Max(1f, Math.Min(450f, _screenHeight - 24f));
            float inset = Math.Min(16f, width * 0.05f);
            float innerWidth = width - 2f * inset;
            bool showTitle = height >= 180f && width >= 280f;
            float inputY = showTitle ? 44f : 8f;
            float listY = inputY + 44f;
            // 窗口足够高时展示完整行，避免底部只露出半条命令。
            if (height >= listY + CommandRowHeight)
                height = listY + (float)Math.Floor((height - listY) / CommandRowHeight) * CommandRowHeight;
            UI.SetWidgetLayout(_commandPanelId, 0f, 0f, _screenWidth, _screenHeight);
            UI.SetWidgetLayout(_commandCardId, (_screenWidth - width) / 2f, (_screenHeight - height) / 2f, width, height);
            UI.SetWidgetVisible(_commandTitleId, showTitle);
            UI.SetWidgetLayout(_commandTitleId, inset, 10f, innerWidth, 26f);
            UI.SetWidgetLayout(_commandInputId, inset, inputY, innerWidth, 32f);
            UI.SetWidgetLayout(_commandListId, 0f, listY, width, Math.Max(1f, height - listY));
        }

        private static ulong AddCommandButton(string label)
        {
            int split = label.IndexOf("  ", StringComparison.Ordinal);
            string title = split < 0 ? label : label.Substring(0, split);
            string shortcut = split < 0 ? "" : label.Substring(split).Trim();
            ulong button = UI.CreateButton(_commandListId, CommandCardWidth, CommandRowHeight, title + "\t" + shortcut);
            UI.SetOnClick(button, _commandClickCallback);
            UI.ThemeSetBackground(button, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(button, ThemeRole.TextPrimary);
            _commandLabels[button] = label;
            return button;
        }

        /// <summary>把启用插件的声明命令追加到命令面板（action 白名单内）。</summary>
        private static void AppendPluginCommands()
        {
            string projectRoot = ProjectRoot;
            string json = UI.PluginCommandsJson(projectRoot);
            int appended = 0;
            foreach (var row in RegistryRow.Read(json, "commands"))
            {
                string title = row.Get("title");
                string action = row.Get("action");
                string shortcut = row.Get("shortcut");
                if (title.Length > 0 && action.Length > 0)
                {
                    string label = "[插件] " + title + (shortcut.Length > 0 ? "    " + shortcut : "");
                    _pluginCommandActions[AddCommandButton(label)] = action;
                    appended++;
                }
            }
            if (appended > 0)
            {
                Log.Info("Plugin", "命令面板追加插件命令 " + appended + " 条");
            }
        }

        /// <summary>执行插件声明命令（仅内置 action 白名单，不执行任意代码）。</summary>
        private static bool ExecutePluginAction(string action)
        {
            if (string.IsNullOrEmpty(action)) return false;
            switch (action)
            {
                case "toggle_theme":
                    ApplyTheme(Theme.IsDark ? ThemeMode.Light : ThemeMode.Dark, true);
                    return true;
                case "console":
                    OnConsoleClick(0);
                    return true;
                case "new_project":
                    ShowNewProjectDialog();
                    return true;
                case "open_project":
                    ShowOpenProjectDialog();
                    return true;
                case "save":
                    SaveCurrentProject();
                    return true;
                case "new_scene":
                    NewScene();
                    return true;
                case "command_palette":
                    ShowCommandPalette();
                    return true;
                case "profiler_tab":
                    if (_statusItem != null) _statusItem.Text = "插件命令: Profiler Tab 在资产面板「Profiler」";
                    Log.Info("Plugin", "插件命令 profiler_tab（面板切换提示）");
                    return true;
                case "packages_tab":
                    if (_statusItem != null) _statusItem.Text = "插件命令: 包管理器在资产面板「包」Tab";
                    Log.Info("Plugin", "插件命令 packages_tab（面板切换提示）");
                    return true;
                default:
                    Log.Warn("Plugin", "拒绝未知插件 action: " + action);
                    return false;
            }
        }

        /// <summary>自检用：执行插件 action（白名单外返回 false）。</summary>
        public static bool TestExecutePluginAction(string action)
        {
            return ExecutePluginAction(action);
        }

        public static void HideCommandPalette()
        {
            if (_commandPanelId != 0)
            {
                UI.RemoveWidget(_commandPanelId);
                _commandPanelId = 0;
                _commandCardId = 0;
                _commandTitleId = 0;
                _commandInputId = 0;
                _commandListId = 0;
                _commandEmptyId = 0;
                _commandLabels.Clear();
                _commandActions.Clear();
                _pluginCommandActions.Clear();
            }
        }

        public static void TestShowCommandPalette() { ShowCommandPalette(); }
        public static void TestHideCommandPalette() { HideCommandPalette(); }
        public static int TestFilterCommandPalette(string query) { return FilterCommandPalette(query); }

        public static bool TestCommandPaletteScrollable()
        {
            if (UI.WidgetGetType(_commandListId) != "ScrollView") return false;
            foreach (ulong button in _commandLabels.Keys)
                if (UI.WidgetGetParent(button) != _commandListId) return false;
            return UI.WidgetGetParent(_commandEmptyId) == _commandListId
                && UI.WidgetGetLayout(_commandListId)[3] < _commandLabels.Count * CommandRowHeight;
        }
    }
}
