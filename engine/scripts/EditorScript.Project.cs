using System;
using System.IO;
using System.Reflection;
using System.Collections.Generic;

namespace Hezhou
{
    public static partial class EditorScript
    {
        // Documents and project resources follow the Rust project. The host working
        // directory is reserved for the installed editor and shared toolchain.
        private static string ProjectRoot
        {
            get
            {
                string root = Project.IsLoaded() ? Project.GetPath() : "";
                if (string.IsNullOrEmpty(root)) return Directory.GetCurrentDirectory();
                return Path.GetFullPath(File.Exists(root) ? Path.GetDirectoryName(root) : root);
            }
        }

        private static string ProjectScripts { get { return Path.Combine(ProjectRoot, "scripts"); } }
        private static string ProjectAssets { get { return Path.Combine(ProjectRoot, "assets"); } }
        private static ulong _saveAsNameId;
        private static ulong _saveAsStatusId;
        private static bool _thirdPersonDemo;

        private static string _scriptFilePath;
        private static string _scriptProjectRoot;
        private static string _scriptLoadedText;
        private static string _scriptDiskText;
        private const string NewScriptText =
@"using System;

namespace HezhouScripts
{
    public class NewScript
    {
        private static long nextId;
        public static IntPtr CreateInstance() { return new IntPtr(++nextId); }
        public static void DestroyInstance(IntPtr id) { }
        public static void UpdateInstance(IntPtr id, float deltaTime, ulong entityId)
        {
        }
    }
}
";
        private static readonly List<string> _scriptFiles = new List<string>();
        private static readonly Dictionary<string, Action<IntPtr, float, ulong>> _scriptUpdates =
            new Dictionary<string, Action<IntPtr, float, ulong>>();
        private static string _compiledProject;

        private static void DiscoverScriptTypes(Assembly assembly)
        {
            _compiledProject = ProjectRoot;
            _scriptTypeRegistry.Clear();
            _scriptUpdates.Clear();
            const BindingFlags flags = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
            // Bindings store short class names. Reject ambiguous names instead of
            // resolving them according to assembly enumeration order.
            var seen = new HashSet<string>();
            foreach (var type in assembly.GetTypes())
            {
                if (!type.IsClass || type.ContainsGenericParameters) continue;
                var create = type.GetMethod("CreateInstance", flags, null, Type.EmptyTypes, null);
                var destroy = type.GetMethod("DestroyInstance", flags, null, new[] { typeof(IntPtr) }, null);
                var update = type.GetMethod("UpdateInstance", flags, null,
                    new[] { typeof(IntPtr), typeof(float), typeof(ulong) }, null);
                if (create == null || create.ReturnType != typeof(IntPtr) ||
                    destroy == null || destroy.ReturnType != typeof(void) ||
                    update == null || update.ReturnType != typeof(void) || update.ContainsGenericParameters) continue;
                if (!seen.Add(type.Name))
                {
                    _scriptTypeRegistry.Remove(type.Name);
                    _scriptUpdates.Remove(type.Name);
                    Log.Warn("Editor", "多个脚本类型同名，已跳过 " + type.Name);
                    continue;
                }
                _scriptTypeRegistry[type.Name] = type;
                _scriptUpdates[type.Name] = (Action<IntPtr, float, ulong>)Delegate.CreateDelegate(
                    typeof(Action<IntPtr, float, ulong>), update);
            }
        }

        public static bool TestIsBindable(string file) { return _availableScripts.Contains(file); }

        public static void HotReloadFailed()
        {
            if (_statusItem != null) _statusItem.Text = "脚本编译失败，沿用上次版本。请查看控制台";
        }

        private static void ResetScriptDocument()
        {
            _scriptProjectRoot = ProjectRoot;
            _scriptFilePath = null;
            _scriptDiskText = null;
            _scriptLoadedText = null;
            if (_scriptTextEditId == 0) return;
            UI.TextEditSetText(_scriptTextEditId, NewScriptText);
            _scriptLoadedText = UI.TextEditGetText(_scriptTextEditId);
            if (_scriptEditorLabel != null) _scriptEditorLabel.Text = "脚本编辑器 · 新脚本";
        }

        private static bool HasUnsavedScript()
        {
            return _scriptTextEditId != 0 && _scriptLoadedText != null &&
                _scriptLoadedText != UI.TextEditGetText(_scriptTextEditId);
        }

        public static int CanAgentChangeProject() { return HasUnsavedScript() ? 0 : 1; }

        private static bool CanLeaveScript()
        {
            if (!HasUnsavedScript()) return true;
            _statusItem.Text = "脚本尚未保存。请在脚本编辑器按 Ctrl+S 后再切换";
            return false;
        }

        private static bool SaveScriptDocument()
        {
            if (_scriptTextEditId == 0 || _scriptLoadedText == null) return true;
            string text = UI.TextEditGetText(_scriptTextEditId);
            if (text == _scriptLoadedText) return true;
            string target = _scriptFilePath ?? Path.Combine(ProjectScripts, "NewScript.cs");
            string temp = target + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                if (!target.EndsWith(".cs", StringComparison.OrdinalIgnoreCase))
                    throw new IOException("仅支持保存 C# 脚本");
                Directory.CreateDirectory(Path.GetDirectoryName(target));
                File.WriteAllText(temp, text);
                if (_scriptFilePath == null)
                {
                    // File.Move refuses to overwrite another document.
                    File.Move(temp, target);
                    _scriptFilePath = target;
                }
                else
                {
                    if (!File.Exists(target) || File.ReadAllText(target) != _scriptDiskText)
                        throw new IOException("文件已在外部修改，已保留编辑缓冲");
                    File.Replace(temp, target, null);
                }
                _scriptDiskText = text;
                _scriptLoadedText = text;
                _scriptEditorLabel.Text = "脚本编辑器 · " + Path.GetFileName(target);
                RefreshProjectScripts();
                if (_scriptEditorVisible) RefreshDirectoryTree();
                _statusItem.Text = "已保存 " + Path.GetFileName(target);
                return true;
            }
            catch (Exception ex)
            {
                _statusItem.Text = "脚本保存失败 " + ex.Message;
                Log.Warn("Editor", "保存脚本失败 " + target + " " + ex.Message);
                return false;
            }
            finally
            {
                try { File.Delete(temp); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            }
        }

        private static string ExportScripts()
        {
            // Prefer a project-built assembly. Templates use the shared host DLL
            // until the project supplies its own PlayerGame entry point.
            string path = Path.Combine(ProjectScripts, "bin", "Mono");
            string installed = Environment.GetEnvironmentVariable("HEZHOU_INSTALL_DIR");
            if (!string.IsNullOrEmpty(installed) && !Project.IsLoaded())
                return Path.Combine(installed, "scripts", "bin", "Mono");
            if (File.Exists(Path.Combine(path, "PlayerGame.dll")) ||
                File.Exists(Path.Combine(path, "EditorScript.dll"))) return path;
            return Path.GetFullPath(Path.Combine(installed ?? "", "scripts", "bin", "Mono"));
        }

        private static string ExportRuntime()
        {
            string runtime = Path.Combine(ProjectRoot, "runtime");
            if (Directory.Exists(runtime)) return runtime;
            string host = Environment.GetEnvironmentVariable("HEZHOU_INSTALL_DIR");
            if (string.IsNullOrEmpty(host)) host = Directory.GetCurrentDirectory();
            return Path.Combine(host, "runtime");
        }

        private static bool CanChangeDocument()
        {
            if (_gameScene == null) return false;
            if (!_agentPreview && _gameScene.GetGameState() == GameState.Editing) return true;
            if (_statusItem != null) _statusItem.Text = "请先停止试玩，再保存或切换场景";
            return false;
        }

        private static bool OpenProject(string path)
        {
            if (!CanChangeDocument() || !CanLeaveScript() || !Project.Load(path)) return false;
            CleanupScriptInstancesBeforeSceneReplace();
            Project.SyncToScene(_gameScene.ScenePtr);
            ActivateProject();
            return true;
        }

        // On success the native project and its asset database are already committed.
        private static void ActivateProject(bool keepScript = false)
        {
            _currentDirectory = ProjectScripts;
            if (!keepScript || _scriptProjectRoot != ProjectRoot) ResetScriptDocument();
            _buildSettingsLoaded = false;
            _thirdPersonDemo = false;
            _lastPlayerExportSummary = "";
            _selectedScriptIndex = 0;
            _projectSearchQuery = "";
            if (_projectSearchInputId != 0) UI.InputFieldSetText(_projectSearchInputId, "");
            RefreshProjectScripts();
            RefreshAssetBrowsers();
            RefreshAssetAudioStatus();
            RefreshSceneTreeAfterLoad();
            ResetUndoHistory();
            if (_scriptEditorVisible) RefreshDirectoryTree();
        }

        private static void RefreshProjectScripts()
        {
            ScanScripts();
            RefreshScriptFiles(_assetScriptTreeId, _assetScriptRootId, _assetScriptNodes, "");
            RefreshScriptFiles(_projectTreeViewId, _scriptsNodeId, _projectScriptNodes, _projectSearchQuery);
            if (_projectTreeViewId != 0) UpdateProjectResults();
            if (_scriptDropdownId != 0)
            {
                UI.DropdownSetOptions(_scriptDropdownId,
                    _availableScripts.Count > 0 ? _availableScripts.ToArray() : new string[] { "无可用脚本" });
                UI.DropdownSetSelected(_scriptDropdownId, 0);
            }
        }

        private static ulong _welcomeDialog;

        private static void ShowWelcome()
        {
            ulong id = UI.CreateDialog(UI.GetRootId(), "欢迎使用 Hezhou", 464f, 186f);
            _welcomeDialog = id;
            UI.DialogSetOnResult(id, _welcomeCallback);
            ulong body = UI.CreateVStack(id, 8f);
            UI.CreateLabel(body, 420f, 28f, "从像素闯关、体素沙盒或空白项目开始。");
            ulong note = UI.CreateLabel(body, 420f, 24f, "也可以直接探索示例场景，保存时再创建项目。");
            UI.ThemeSetText(note, ThemeRole.TextSecondary);
            UI.DialogSetContent(id, body);
            UI.DialogAddButton(id, "新建项目", 0);
            UI.DialogAddButton(id, "打开项目", 2);
            UI.DialogAddButton(id, "探索示例", 1);
            UI.DialogShow(id);
        }

        private static void OnWelcome(ulong id, int action)
        {
            UI.DialogHide(id);
            _welcomeDialog = 0;
            if (action == 0) OnNewProjectClick(0);
            if (action == 2) ShowOpenProjectDialog();
        }

        private static void ShowSaveAsDialog()
        {
            if (!CanChangeDocument() || !CanLeaveScript()) return;
            _saveAsDialogId = UI.CreateDialog(UI.GetRootId(), "另存为新项目", 540f, 470f);
            UI.DialogSetOnResult(_saveAsDialogId, _saveAsDialogResultCallback);
            ulong content = UI.CreateVStack(_saveAsDialogId, 7f);
            UI.CreateLabel(content, 500f, 24f, "项目名称");
            _saveAsNameId = UI.CreateInputField(content, 480f, 26f);
            UI.InputFieldSetText(_saveAsNameId, Project.IsLoaded() ? Project.GetName() : "UntitledProject");
            UI.CreateLabel(content, 500f, 24f, "选择父目录，保存当前场景到新的项目文件夹");
            _saveAsFileBrowserId = UI.CreateFileBrowser(content, 10f, 10f, 480f, 235f, ".");
            _saveAsStatusId = UI.CreateLabel(content, 500f, 26f, "不会覆盖已有目录。外部资源需单独导入。");
            UI.DialogSetContent(_saveAsDialogId, content);
            UI.DialogAddButton(_saveAsDialogId, "保存", 1);
            UI.DialogAddButton(_saveAsDialogId, "取消", 0);
            UI.DialogShow(_saveAsDialogId);
        }

        private static void OnSaveAsDialogResult(ulong id, int result)
        {
            if (id != _saveAsDialogId) return;
            if (result != 1) { UI.DialogHide(id); return; }
            if (!CanChangeDocument() || !CanLeaveScript()) return;
            string parent = GetBrowserSelectedOrCurrent(_saveAsFileBrowserId);
            string name = UI.InputFieldGetText(_saveAsNameId).Trim();
            string error;
            if (!Directory.Exists(parent)) error = "请选择父目录";
            else if (name.Length == 0 || name == "." || name == ".." ||
                     name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0 || name.Contains("\\"))
                error = "请输入有效的项目名称";
            else if (Directory.Exists(Path.Combine(parent, name)) || File.Exists(Path.Combine(parent, name)))
                error = "目标已存在，请修改名称或选择其他目录";
            else if (!UI.ProjectCreateNew(name, parent))
                error = "创建失败，请检查目录权限和剩余空间";
            else
            {
                UI.DialogHide(id);
                ActivateProject();
                _statusItem.Text = "已保存到 " + ProjectRoot;
                return;
            }
            UI.SetText(_saveAsStatusId, error);
            _statusItem.Text = error;
            UI.DialogShow(id);
        }
    }
}
