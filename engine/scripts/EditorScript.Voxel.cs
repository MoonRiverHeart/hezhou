using System;
using System.Globalization;

namespace Hezhou
{
    public static partial class EditorScript
    {
        // 场景只持有一份区块数据。检查器、视口点选和 MCP 操作共用同一命令协议。
        private static readonly string[] VoxelNames =
            { "空气", "草地", "泥土", "岩石", "原木", "树叶", "沙子", "木板", "砖块" };
        private static readonly UI.WidgetCallbackDelegate VoxelClick = OnVoxelClick;
        private static readonly ulong[] VoxelFields = new ulong[3];
        private static ulong _voxelPanel, _voxelPlaceholder, _voxelInfo, _voxelMaterial, _voxelHint;
        private static ulong _voxelInspect, _voxelSurface, _voxelFocus, _voxelExtend, _voxelReplace, _voxelRemove;
        private static ulong _voxelRun, _voxelExport;
        private static ulong _voxelBag, _voxelLive, _voxelAction, _voxelCraftWood, _voxelCraftBrick;
        private static readonly ulong[] VoxelSlots = new ulong[9];
        private static string _lastBag = "";
        private static bool _voxelActive, _agentPreview;
        private static ulong _voxelRevision;
        private static int _vx, _vy, _vz, _faceX, _faceY, _faceZ;
        private static readonly CultureInfo VoxelCulture = CultureInfo.InvariantCulture;

        private static ulong VoxelButton(ulong row, string title, bool primary = false)
        {
            ulong button = UI.CreateButton(row, 0f, 0f, title);
            UI.SetOnClick(button, VoxelClick);
            if (!primary)
            {
                UI.ThemeSetBackground(button, ThemeRole.ButtonSecondaryBg);
                UI.ThemeSetText(button, ThemeRole.TextPrimary);
            }
            return button;
        }

        private static void CreateVoxelInspector(ulong parent)
        {
            _voxelPanel = UI.CreateVStack(parent, 6f);
            InspectorHeading(_voxelPanel, "体素世界", true);
            ulong point = UI.InspectorRow(_voxelPanel, "坐标", (uint)PropertyKind.Float3, false);
            for (uint i = 0; i < 3; ++i) VoxelFields[i] = UI.WidgetGetChildId(point, 1 + i);
            ulong query = InspectorActions(_voxelPanel);
            _voxelInspect = VoxelButton(query, "读取");
            _voxelSurface = VoxelButton(query, "找地表");
            _voxelFocus = VoxelButton(query, "聚焦 F");
            _voxelInfo = InspectorNote(InspectorActions(_voxelPanel), "");
            InspectorHeading(_voxelPanel, "方块编辑");
            _voxelMaterial = UI.CreateDropdown(InspectorActions(_voxelPanel), 0f, 0f);
            var choices = new string[VoxelNames.Length - 1];
            for (int i = 0; i < choices.Length; ++i) choices[i] = (i + 1) + "  ·  " + VoxelNames[i + 1];
            UI.DropdownSetOptions(_voxelMaterial, choices);
            UI.DropdownSetSelected(_voxelMaterial, 6);
            ulong row = InspectorActions(_voxelPanel);
            _voxelExtend = VoxelButton(row, "贴面搭建", true);
            _voxelReplace = VoxelButton(row, "写入");
            _voxelRemove = VoxelButton(row, "移除");
            _voxelHint = InspectorNote(InspectorActions(_voxelPanel), "");
            InspectorNote(InspectorActions(_voxelPanel), "点选方块选面，坐标输入后按读取");
            InspectorHeading(_voxelPanel, "第一人称试玩");
            ulong play = InspectorActions(_voxelPanel);
            _voxelExport = VoxelButton(play, "保存并构建");
            _voxelRun = VoxelButton(play, "运行", true);
            InspectorNote(InspectorActions(_voxelPanel), "WASD 移动 · 拖动视角 · 空格跳跃");
            InspectorNote(InspectorActions(_voxelPanel), "Q 采集 · E 搭建 · 1–8 切换");
            InspectorNote(InspectorActions(_voxelPanel), "C 制木板 · B 制砖 · Esc 还原");
            UI.SetWidgetVisible(_voxelPanel, false);

            _voxelBag = UI.CreateVStack(parent, 5f);
            InspectorHeading(_voxelBag, "随身背包");
            _voxelLive = InspectorNote(InspectorActions(_voxelBag), "");
            for (int slot = 1; slot < VoxelSlots.Length; ++slot)
                VoxelSlots[slot] = VoxelButton(InspectorActions(_voxelBag), VoxelNames[slot]);
            InspectorHeading(_voxelBag, "合成");
            _voxelCraftWood = VoxelButton(InspectorActions(_voxelBag), "C   ·   原木 1  →  木板 4");
            _voxelCraftBrick = VoxelButton(InspectorActions(_voxelBag), "B   ·   岩石 2 + 沙子 1  →  砖块 3");
            _voxelAction = InspectorNote(InspectorActions(_voxelBag), "Q 采集 · E 搭建 · 空格跳跃");
            InspectorNote(InspectorActions(_voxelBag), "WASD 移动 · 拖动视角 · Esc 还原");
            UI.SetWidgetVisible(_voxelBag, false);
            _lastBag = "";
        }

        private static string VoxelCell(int x, int y, int z)
        {
            return String.Format(VoxelCulture, "[{0},{1},{2}]", x, y, z);
        }

        private static void VoxelFeedback(string message)
        {
            if (_voxelHint != 0) UI.SetText(_voxelHint, message);
            if (_voxelBag != 0 && (_agentPreview || _playSnapshot != null))
                UI.SetText(_voxelAction, message);
            if (_statusItem != null) _statusItem.Text = message;
        }

        private static bool VoxelRequest(string request, out RegistryRow result, bool quiet = false)
        {
            string json;
            result = null;
            bool ok = UI.VoxelCommand(request, out json);
            // 只取顶层数据，避免把准星处的 block 误作点选位置的材质。
            foreach (var row in RegistryRow.Read("{\"rows\":[" + json + "]}", "rows"))
            {
                result = row;
                break;
            }
            ulong revision;
            if (!ok || result == null || !ulong.TryParse(result.Get("revision"), out revision))
            {
                string error = result == null ? "" : result.Get("error");
                if (!quiet) VoxelFeedback(error.Length == 0 ? "体素操作未完成" : error);
                return false;
            }
            _voxelRevision = revision;
            return true;
        }

        private static bool ReadVoxel(int x, int y, int z, bool surface = false, bool quiet = false)
        {
            RegistryRow data;
            if (!VoxelRequest("{\"op\":\"inspect\",\"cells\":[" + VoxelCell(x,y,z) + "]}", out data, quiet))
                return false;
            int top, block;
            if (!Int32.TryParse(data.Get("surface_y"), out top) ||
                !Int32.TryParse(data.Get("block"), out block) || block < 0 || block >= VoxelNames.Length)
                return false;
            if (surface && top >= 0 && top != y) return ReadVoxel(x, top, z, false, quiet);
            _vx = x; _vy = y; _vz = z;
            _faceX = 0; _faceY = 1; _faceZ = 0;
            UI.InputFieldSetText(VoxelFields[0], x.ToString(VoxelCulture));
            UI.InputFieldSetText(VoxelFields[1], y.ToString(VoxelCulture));
            UI.InputFieldSetText(VoxelFields[2], z.ToString(VoxelCulture));
            UI.SetText(_voxelInfo, VoxelNames[block] + "   ·   地表 " + top + "   ·   种子 " + data.Get("seed"));
            UI.SetText(_voxelHint, "贴面位置  " + VoxelCell(x,y + 1,z));
            _agentPreview = data.Get("mode") == "play" && _playSnapshot == null;
            return true;
        }

        private static void RefreshVoxelScene(bool opening)
        {
            RefreshPixelScene(opening);
            bool previous = _voxelActive;
            _voxelActive = _gameScene != null && _voxelPanel != 0 &&
                (opening || !previous ? ReadVoxel(2, 0, 2, true, true) : ReadVoxel(_vx, _vy, _vz, false, true));
            if (_voxelActive)
            {
                if (opening || !previous)
                {
                    if (_qualityPreset == 3) ApplyQualityPreset(1);
                    if (UI.GetActivePipelineName() == "ray_tracing") UI.SwitchPipeline("rasterization");
                    SetSceneViewMode(0);
                    ResetSceneView();
                    UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
                }
            }
            else if (previous)
            {
                _agentPreview = false;
                ResetSceneView();
            }
            UpdateInspectorTitle();
        }

        private static void DismissWelcomeForAgent()
        {
            if (_welcomeDialog == 0) return;
            UI.DialogHide(_welcomeDialog);
            _welcomeDialog = 0;
        }

        // 在删除前一起保存脚本字段、选中项和场景。删除成功后才清除重做栈。
        private static HistoryEntry _agentDelete;

        public static int PrepareAgentDelete()
        {
            _agentDelete = null;
            if (_gameScene == null || _isRestoringSnapshot || _playSnapshot != null || _agentPreview)
                return 0;
            string snapshot = UI.SceneSnapshotJson(_gameScene.ScenePtr);
            if (string.IsNullOrEmpty(snapshot)) return 0;
            _agentDelete = new HistoryEntry(snapshot, "AI 删除实体");
            return 1;
        }

        public static int CommitAgentDelete()
        {
            var entry = _agentDelete;
            _agentDelete = null;
            if (entry == null) return 0;
            CommitUndoSnapshot(entry);
            return 1;
        }

        public static void CommitAgentUndo(IntPtr before)
        {
            if (before == IntPtr.Zero) return;
            PushUndoSnapshot(System.Runtime.InteropServices.Marshal.PtrToStringUni(before), "AI 编辑");
        }

        public static void RefreshAfterAgentOpen()
        {
            _agentDelete = null;
            DismissWelcomeForAgent();
            ReleaseRetiredScriptInstances();
            ClearScriptBindingUI();
            AppDomain.CurrentDomain.SetData(ReloadValuesKey, null);
            // 同一工程重新加载时保留脚本缓冲，跨项目切换不能保留旧的写入路径。
            ActivateProject(true);
            if (_agentPreview) ShowAgentPreview();
        }

        public static void RefreshAfterAgentScene()
        {
            DismissWelcomeForAgent();
            ReleaseRetiredScriptInstances();
            if (_gameScene == null) return;
            CancelPendingDelete();
            CloseTreeMenu();
            // 编辑实体不重建脚本文档，也不重新载入尚未保存的构建参数。
            var live = new System.Collections.Generic.HashSet<ulong>(_gameScene.EntityIds());
            _selectedEntityIds.RemoveAll(id => !live.Contains(id));
            if (!live.Contains(_selectionAnchorEntityId)) _selectionAnchorEntityId = 0;
            if (_selectedEntityId != 0 && !live.Contains(_selectedEntityId))
                _selectedEntityId = _selectedEntityIds.Count == 0 ? 0 : _selectedEntityIds[0];
            if (_selectedEntityId == 0) ClearPropertiesPanel();
            else
            {
                _propertiesDirty = true;
                UpdatePropertiesPanel(_selectedEntityId);
                UpdateSelectionStatus();
            }
            RefreshEntityTree();
            UI.EditorSyncPbrMaterialsNow();
            RefreshAfterAgentEdit();
        }

        private static void ShowAgentPreview()
        {
            _keyLeftPressed = _keyRightPressed = _keyUpPressed = _keyDownPressed = false;
            UI.SetText(_runButtonId, "停止 AI");
            LayoutToolbar();
            UI.SetText(_voxelAction, "AI 试玩中  ·  按 Esc 结束");
            UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
            string state;
            if (UI.VoxelCommand("{\"op\":\"inspect\"}", out state)) ApplyVoxelEye(state);
        }

        private static void StopAgentPreview()
        {
            RegistryRow result;
            if (VoxelRequest("{\"op\":\"reset\",\"expected_revision\":" + _voxelRevision + "}", out result))
                RefreshAfterAgentEdit();
        }

        public static void RefreshAfterAgentEdit()
        {
            DismissWelcomeForAgent();
            bool wasPlaying = _agentPreview;
            RefreshVoxelScene(false);
            if (_agentPreview) ShowAgentPreview();
            else if (wasPlaying)
            {
                UI.SetText(_runButtonId, "运行");
                LayoutToolbar();
                ApplyOrbitCamera();
                VoxelFeedback("AI 试玩已结束，已恢复编辑场景");
            }
        }

        private static void FrameVoxel()
        {
            _orbitTargetX = _vx + 0.5f;
            _orbitTargetY = _vy + 0.5f;
            _orbitTargetZ = _vz + 0.5f;
            _orbitDistance = 6.5f;
            ApplyOrbitCamera();
        }

        private static bool PickVoxel(float x, float y)
        {
            if (_agentPreview || !UI.PreviewPick(_previewWindowId, x, y, out float u, out float v)) return false;
            float[] rect = UI.PreviewBounds(_previewWindowId);
            if (rect[3] <= 0f) return false;
            UI.PreviewCamera camera = UI.CurrentCamera;
            camera.Offset((2f * u - 1f) * (rect[2] / rect[3]) * UI.PreviewCamera.TanHalfFov,
                (1f - 2f * v) * UI.PreviewCamera.TanHalfFov, 1f,
                out float dx, out float dy, out float dz);
            string query = String.Format(VoxelCulture,
                "{{\"op\":\"raycast\",\"origin\":[{0:R},{1:R},{2:R}],\"direction\":[{3:R},{4:R},{5:R}]}}",
                camera.X, camera.Y, camera.Z, dx, dy, dz);
            RegistryRow hit;
            if (!VoxelRequest(query, out hit, true)) return false;
            int px, py, pz, ax, ay, az;
            if (!Int32.TryParse(hit.Get("x"), out px) || !Int32.TryParse(hit.Get("y"), out py) ||
                !Int32.TryParse(hit.Get("z"), out pz) || !Int32.TryParse(hit.Get("adjacent_x"), out ax) ||
                !Int32.TryParse(hit.Get("adjacent_y"), out ay) || !Int32.TryParse(hit.Get("adjacent_z"), out az) ||
                !ReadVoxel(px, py, pz)) return false;
            _faceX = ax - px; _faceY = ay - py; _faceZ = az - pz;
            _gameScene.ClearSelection();
            ClearPropertiesPanel();
            UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
            VoxelFeedback("贴面位置  " + VoxelCell(ax, ay, az));
            return true;
        }

        private static bool ReadVoxelFields(out int x, out int y, out int z)
        {
            x = y = z = 0;
            if (Int32.TryParse(UI.InputFieldGetText(VoxelFields[0]), out x) &&
                Int32.TryParse(UI.InputFieldGetText(VoxelFields[1]), out y) &&
                Int32.TryParse(UI.InputFieldGetText(VoxelFields[2]), out z)) return true;
            VoxelFeedback("坐标需要三个整数");
            return false;
        }

        private static void OnVoxelClick(ulong id)
        {
            if (!_voxelActive) return;
            if (_agentPreview) { VoxelFeedback("AI 试玩中，按 Esc 结束"); return; }
            if (_playSnapshot != null)
            {
                if (_gameScene.GetGameState() != GameState.Running)
                { VoxelFeedback("请先继续试玩"); return; }
                int slot = Array.IndexOf(VoxelSlots, id);
                if (slot > 0) _voxelSelect = slot;
                else if (id == _voxelCraftWood) _voxelCraft = 7;
                else if (id == _voxelCraftBrick) _voxelCraft = 8;
                UI.SetPreviewWindowSelected(_previewWindowId, true);
                return;
            }
            if (id == _voxelRun) { OnRunClick(_runButtonId); return; }
            if (!CanChangeDocument()) return;
            if (id == _voxelExport) { OnPlayerBuildClick(id); return; }
            if (!ReadVoxelFields(out int x, out int y, out int z)) return;
            if (id == _voxelInspect || id == _voxelSurface || id == _voxelFocus)
            {
                if (ReadVoxel(x, y, z, id == _voxelSurface) && id == _voxelFocus) FrameVoxel();
                return;
            }
            if (id != _voxelExtend && id != _voxelReplace && id != _voxelRemove) return;
            if (x != _vx || y != _vy || z != _vz) { VoxelFeedback("坐标已改变，请先读取"); return; }
            int block = id == _voxelRemove ? 0 : 1 + (int)UI.DropdownGetSelected(_voxelMaterial);
            string expected = "";
            if (id == _voxelExtend)
            {
                x += _faceX; y += _faceY; z += _faceZ;
                expected = ",\"expected\":0";
            }
            string before = UI.SceneSnapshotJson(_gameScene.ScenePtr);
            if (String.IsNullOrEmpty(before)) { VoxelFeedback("无法记录撤销，已取消操作"); return; }
            string patch = "{\"op\":\"edit\",\"expected_revision\":" + _voxelRevision
                + ",\"edits\":[{\"cell\":" + VoxelCell(x,y,z) + ",\"block\":" + block + expected + "}]}";
            RegistryRow result;
            if (!VoxelRequest(patch, out result)) return;
            if (result.Get("changed") != "1") { VoxelFeedback("方块已是该材质"); return; }
            PushUndoSnapshot(before, block == 0 ? "移除方块" : "写入方块");
            ReadVoxel(x, y, z);
            VoxelFeedback(VoxelCell(x,y,z) + "  ·  " + VoxelNames[block]);
        }

        // 试玩输入按真实帧间隔累计，按键边沿只消费一次。恢复已有场景快照时
        // 同时恢复背包和地形，因此停止试玩不会把挖空的方块写回工程。
        private static readonly bool[] VoxelHeld = new bool[49];
        private static bool _voxelJump, _voxelMine, _voxelPlace, _voxelRespawn;
        private static int _voxelSelect, _voxelCraft;
        private static float _voxelFrames, _voxelYawDelta, _voxelPitchDelta;
        private static ulong _voxelMarker;
        private static bool _voxelMarkerVisible;
        private static int _voxelEquipped, _voxelCount, _voxelTarget;

        private static void UpdateVoxelMarker()
        {
            bool visible = _voxelActive && !_scriptEditorVisible && !_workspace.Collapsed &&
                (_agentPreview || _playSnapshot != null);
            if (visible != _voxelMarkerVisible)
                UI.SetWidgetVisible(_voxelMarker, _voxelMarkerVisible = visible);
            if (!visible) return;
            float[] panel = UI.WidgetGetAbsoluteLayout(_previewPanel.Id);
            float[] view = UI.PreviewBounds(_previewWindowId);
            UI.SetWidgetLayout(_voxelMarker, view[0] + view[2] * 0.5f - panel[0] - 5f,
                view[1] + view[3] * 0.5f - panel[1] - 10f, 16f, 20f);
        }

        private static void ResetVoxelEdges()
        {
            _voxelJump = _voxelMine = _voxelPlace = _voxelRespawn = false;
            _voxelSelect = _voxelCraft = 0;
            _voxelYawDelta = _voxelPitchDelta = 0f;
        }

        private static void ResetVoxelInput()
        {
            Array.Clear(VoxelHeld, 0, VoxelHeld.Length);
            _voxelFrames = 0;
            _voxelEquipped = -1;
            ResetVoxelEdges();
        }

        private static bool BeginVoxelPreview()
        {
            if (_agentPreview) { VoxelFeedback("请先结束 AI 试玩"); return false; }
            ResetVoxelInput();
            RegistryRow result;
            return VoxelRequest("{\"op\":\"begin\",\"expected_revision\":" + _voxelRevision + "}", out result);
        }

        private static bool VoxelKey(uint key, bool pressed, bool selected)
        {
            if (key >= VoxelHeld.Length || (pressed && !selected)) return false;
            bool edge = pressed && !VoxelHeld[key];
            VoxelHeld[key] = pressed;
            if (edge)
            {
                if (key == 37) _voxelJump = true;
                if (key == 17) { _voxelMine = true; _voxelPlace = false; } // Q
                if (key == 5)  { _voxelPlace = true; _voxelMine = false; } // E
                if (key == 3) _voxelCraft = 7; // C
                if (key == 2) _voxelCraft = 8; // B
                if (key == 18) _voxelRespawn = true; // R
                if (key >= 28 && key <= 35) _voxelSelect = (int)key - 27;
            }
            return key != 39; // Esc 继续交给通用停止逻辑。
        }

        private static int VoxelAxis(int positive, int negative)
        {
            return (VoxelHeld[positive] ? 1 : 0) - (VoxelHeld[negative] ? 1 : 0);
        }

        private static void ApplyVoxelEye(string json)
        {
            _cameraX = PbrJsonFloat(json, "eye_x", _cameraX);
            _cameraY = PbrJsonFloat(json, "eye_y", _cameraY);
            _cameraZ = PbrJsonFloat(json, "eye_z", _cameraZ);
            _cameraPitch = -PbrJsonFloat(json, "pitch", -_cameraPitch);
            _cameraYaw = PbrJsonFloat(json, "yaw", _cameraYaw);
            UI.SetCameraParams(_cameraYaw, _cameraPitch, _cameraX, _cameraY, _cameraZ);
            int equipped = (int)PbrJsonFloat(json, "selected", 0);
            int count = (int)PbrJsonFloat(json, "count", 0);
            int target = (int)PbrJsonFloat(json, "target_block", 0);
            UpdateVoxelBag(json, equipped);
            if (equipped == _voxelEquipped && count == _voxelCount && target == _voxelTarget) return;
            _voxelEquipped = equipped; _voxelCount = count; _voxelTarget = target;
            if (equipped > 0 && equipped < VoxelNames.Length && target >= 0 && target < VoxelNames.Length)
            {
                string summary = VoxelNames[equipped] + " × " + count + "  ·  瞄准 " + VoxelNames[target];
                UI.SetText(_voxelLive, summary);
                if (_statusItem != null) _statusItem.Text = summary;
            }
        }

        private static void UpdateVoxelBag(string json, int equipped)
        {
            const string key = "\"inventory\":[";
            int start = json.IndexOf(key, StringComparison.Ordinal);
            if (start < 0) return;
            start += key.Length;
            int end = json.IndexOf(']', start);
            if (end < 0) return;
            int length = end - start;
            if (equipped == _voxelEquipped && _lastBag.Length == length &&
                string.CompareOrdinal(json, start, _lastBag, 0, length) == 0) return;
            _lastBag = json.Substring(start, length);
            string[] amounts = _lastBag.Split(',');
            for (int i = 1; i < amounts.Length && i < VoxelSlots.Length; ++i)
            {
                UI.SetText(VoxelSlots[i], i + "     " + VoxelNames[i] + "  ×  " + amounts[i]);
                UI.ThemeSetBackground(VoxelSlots[i], i == equipped ? ThemeRole.SelectionBg : ThemeRole.ButtonSecondaryBg);
                UI.ThemeSetText(VoxelSlots[i], i == equipped ? ThemeRole.SelectionFg : ThemeRole.TextPrimary);
            }
        }

        private static void ShowVoxelAction(string result)
        {
            if (result.Contains("\"mine\":true")) VoxelFeedback("已采集方块");
            else if (result.Contains("\"place\":true")) VoxelFeedback("已放置方块");
            else if (result.Contains("\"craft\":true")) VoxelFeedback("合成成功，已装备");
            else if (result.Contains("\"respawn\":true")) VoxelFeedback("已回到出生点");
            else if (result.Contains("\"no_target\"")) VoxelFeedback("请瞄准更近的方块");
            else if (result.Contains("\"insufficient_items\"")) VoxelFeedback("合成材料不足");
            else if (result.Contains("\"body_overlap\"")) VoxelFeedback("请让开搭建位置");
            else if (result.Contains("\"empty_slot\"")) VoxelFeedback("当前材料已用完");
            else if (result.Contains("_error\"")) VoxelFeedback("当前无法操作");
        }

        private static void TickVoxelPreview(float deltaMs)
        {
            if (!_previewSelected || IsCommandPaletteOpen || _scriptEditorVisible)
            {
                Array.Clear(VoxelHeld, 0, VoxelHeld.Length);
                ResetVoxelEdges();
            }
            _voxelFrames += deltaMs * 0.06f;
            int ticks = (int)_voxelFrames;
            if (ticks == 0) return;
            _voxelFrames -= ticks;
            float rotation = ticks * 0.035f;
            string input = String.Format(VoxelCulture,
                "\"forward\":{0},\"right\":{1},\"yaw_delta\":{2:R},\"pitch_delta\":{3:R}",
                VoxelAxis(23, 19), VoxelAxis(4, 1),
                _voxelYawDelta + rotation * VoxelAxis(46, 45),
                _voxelPitchDelta + rotation * VoxelAxis(47, 48));
            if (VoxelHeld[42] || _shiftPressed) input += ",\"sprint\":true";
            if (_voxelJump) input += ",\"jump\":true";
            if (_voxelMine) input += ",\"mine\":true";
            if (_voxelPlace) input += ",\"place\":true";
            if (_voxelRespawn) input += ",\"respawn\":true";
            if (_voxelSelect > 0) input += ",\"select\":" + _voxelSelect;
            if (_voxelCraft > 0) input += ",\"craft\":" + _voxelCraft;
            ResetVoxelEdges();
            string json;
            string step = "{\"op\":\"step\",\"expected_revision\":" + _voxelRevision
                + ",\"ticks\":" + ticks + ",\"input\":{" + input + "}}";
            // 热路径直接读取固定字段，避免每帧用正则扫描完整背包。
            bool ok = UI.VoxelCommand(step, out json);
            const string key = "\"revision\":";
            int start = json.IndexOf(key, StringComparison.Ordinal);
            int end = start < 0 ? -1 : json.IndexOfAny(new char[] { ',', '}' }, start + key.Length);
            if (!ok || end < 0 || !UInt64.TryParse(json.Substring(start + key.Length,
                end - start - key.Length), out _voxelRevision))
            {
                OnPauseClick(0);
                VoxelFeedback("试玩已暂停，请停止后重试");
                return;
            }
            ApplyVoxelEye(json);
            ShowVoxelAction(json);
        }
    }
}
