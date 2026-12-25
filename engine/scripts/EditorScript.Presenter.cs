using System;
using ScriptValues = System.Collections.Generic.Dictionary<System.Tuple<ulong, int, string, string>, float>;
using System.IO;
using System.Globalization;
using System.Diagnostics;
using System.Collections.Generic;
using System.Reflection;
using System.Text.RegularExpressions;
using HezhouScripts;

namespace Hezhou
{
    public static partial class EditorScript
    {
        // =====================================================
        // PRESENTER: Event Handlers and Business Logic
        // =====================================================

        /// <summary>
        /// 文件浏览器中可能只进入了目录而没有选中文件。
        /// 优先使用选中项，否则回退到当前目录。
        /// </summary>
        private static string GetBrowserSelectedOrCurrent(ulong browserId)
        {
            string selected = UI.FileBrowserGetSelectedPath(browserId);
            if (!string.IsNullOrEmpty(selected)) return selected;
            return UI.FileBrowserGetCurrentPath(browserId);
        }

        // === Input Event Handlers ===

        private static void OnMouseMove(float x, float y, bool dragging)
        {
            if (_gameScene == null) return;

            if (_pixelActive && !_floatingDragging)
            {
                if (!dragging) _pixelStroke = _pixelPath = _pixelBlocked = false;
                else if (_gameScene.GetGameState() == GameState.Editing)
                {
                    if (UI.PreviewPick(_previewWindowId, x, y, out _, out _))
                    {
                        PaintPixel(x, y, true);
                        return;
                    }
                    _pixelBlocked = true;
                }
            }
            // === 浮动面板拖拽 ===
            if (_floatingDragging)
            {
                if (dragging) { UpdateFloatingDrag(x, y); return; }
                EndFloatingDrag();
            }
            else if (dragging && _floatingPanelId != 0 && PointInFloatingTitle(x, y))
            {
                BeginFloatingDrag(x, y);
                return;
            }

            // === 材质拖拽 ===
            if (dragging && _materialDragName == null)
            {
                string hoverMaterial = FindMaterialAtPoint(x, y);
                if (hoverMaterial != null) _materialDragName = hoverMaterial;
            }
            if (_materialDragName != null)
            {
                if (dragging)
                {
                    if (_statusItem != null) _statusItem.Text = "拖拽材质: " + _materialDragName;
                    return;
                }
                ulong dropTarget = FindEntityAtPoint(x, y);
                if (dropTarget == 0) dropTarget = _selectedEntityId;
                AssignMaterial(dropTarget, _materialDragName);
                _materialDragName = null;
                return;
            }

            // === Gizmo 拖拽 ===
            if (_gizmoAxis != 0)
            {
                if (dragging) { UpdateGizmoDrag(x, y); return; }
                EndGizmoDrag();
            }
            else if (dragging && _selectedEntityId != 0)
            {
                int axis = HitTestGizmo(x, y);
                if (axis != 0) { BeginGizmoDrag(axis, x, y); return; }
            }

            // === Hierarchy 拖拽 ===
            if (dragging && _hierarchyDragSource == 0 && _selectedEntityId != 0
                && IsPointInsideEntityNode(_selectedEntityId, x, y))
            {
                _hierarchyDragSource = _selectedEntityId;
                _hierarchyDragActive = true;
            }
            if (_hierarchyDragActive)
            {
                if (dragging)
                {
                    ulong hover = FindEntityAtPoint(x, y);
                    if (hover != 0 && hover != _hierarchyDragSource)
                    {
                        _hierarchyDragTarget = hover;
                        if (_statusItem != null) _statusItem.Text = "拖拽到: " + UI.SceneGetEntityName(_gameScene.ScenePtr, hover);
                    }
                    return;
                }
                else
                {
                    PerformHierarchyDrop(_hierarchyDragSource, _hierarchyDragTarget);
                    ResetHierarchyDrag();
                    return;
                }
            }
            
            GameState state = _gameScene.GetGameState();
            
            if (_agentPreview || !dragging || !_previewSelected || state == GameState.Paused ||
                !UI.PreviewPick(_previewWindowId, x, y, out _, out _))
            {
                _mouseDragging = false;
                return;
            }
            float dx = x - _lastMouseX;
            float dy = y - _lastMouseY;
            _lastMouseX = x;
            _lastMouseY = y;
            if (!_mouseDragging) { _mouseDragging = true; return; }
            if (state == GameState.Running)
            {
                if (_voxelActive)
                {
                    _voxelYawDelta += dx * 0.0075f;
                    _voxelPitchDelta -= dy * 0.0075f;
                    return;
                }
                _cameraYaw += dx * 0.01f;
                _cameraPitch = Math.Max(-1.57f, Math.Min(1.57f, _cameraPitch + dy * 0.01f));
            }
            else MoveOrbit(dx, dy);
        }

        private static void OnMouseWheel(float deltaX, float deltaY)
        {
            if (_gameScene == null) return;
            GameState state = _gameScene.GetGameState();
            
            // Editing mode: orbit camera zoom
            if (!_pixelActive && !_agentPreview && state == GameState.Editing && _previewSelected)
            {
                _orbitDistance = Math.Max(0.3f, Math.Min(80f,
                    _orbitDistance * (float)Math.Exp(-0.14f * deltaY)));
                ApplyOrbitCamera();
            }
        }

        private static void OnKey(uint keycode, bool pressed, uint modifiers)
        {
            const uint KEY_ESC = 39;
            const uint KEY_LEFT = 45;
            const uint KEY_RIGHT = 46;
            const uint KEY_UP = 47;
            const uint KEY_DOWN = 48;
            const uint KEY_D = 4;
            const uint KEY_N = 14;
            const uint KEY_O = 15;
            const uint KEY_P = 16;
            const uint KEY_F = 6;
            const uint KEY_G = 7;
            const uint KEY_S = 19;
            const uint KEY_Y = 25;
            const uint KEY_Z = 26;
            const uint KEY_DELETE = 49;
            const uint KEY_F5 = 57;
            const uint KEY_F6 = 58;
            const uint KEY_F7 = 59;

            bool ctrl = (modifiers & 2) != 0;
            bool shift = (modifiers & 1) != 0;
            _ctrlPressed = ctrl;
            _shiftPressed = shift;
            _altPressed = (modifiers & 4) != 0;

            if (_agentPreview)
            {
                if (keycode == KEY_ESC && pressed) StopAgentPreview();
                return;
            }

            if (_deleteConfirmDialogId != 0 && pressed)
            {
                if (keycode == KEY_ESC) CancelPendingDelete();
                return;
            }

            if (pressed && ctrl && shift && keycode == KEY_P)
            {
                ToggleCommandPalette();
                return;
            }
            if (pressed && IsCommandPaletteOpen)
            {
                if (keycode == KEY_ESC) HideCommandPalette();
                else if (keycode == 38 && _uniqueCommand != 0) OnCommandClicked(_uniqueCommand);
                return;
            }
            if (pressed && keycode == KEY_ESC && DismissMenus()) return;
            if (pressed && ctrl && !shift && keycode == KEY_G)
            {
                TestGizmoCycleMode();
                return;
            }

            // 文件快捷键：Ctrl+S 保存、Ctrl+Shift+S 另存为、Ctrl+O 打开项目、Ctrl+N 新建场景
            if (pressed && ctrl)
            {
                if (keycode == KEY_Z)
                {
                    Undo();
                    return;
                }
                if (keycode == KEY_Y)
                {
                    Redo();
                    return;
                }
                if (keycode == KEY_S)
                {
                    if (shift) ShowSaveAsDialog();
                    else if (_scriptEditorVisible) SaveScriptDocument();
                    else SaveCurrentProject();
                    return;
                }
                if (keycode == KEY_O)
                {
                    ShowOpenProjectDialog();
                    return;
                }
                if (keycode == KEY_N)
                {
                    NewScene();
                    return;
                }
            }

            if (keycode == KEY_D && pressed && ctrl && shift)
            {
                UI.DebugPrintUITree();
                return;
            }

            // UI Test shortcuts: Ctrl+Shift+F5/F6/F7 → show config dialog
            if (pressed && ctrl && shift)
            {
                if (keycode == KEY_F5)
                {
                    UITestRunner.ShowTestConfigDialog(TestMode.SequentialTraversal);
                    return;
                }
                if (keycode == KEY_F6)
                {
                    UITestRunner.ShowTestConfigDialog(TestMode.RandomTraversal);
                    return;
                }
                if (keycode == KEY_F7)
                {
                    UITestRunner.ShowTestConfigDialog(TestMode.StressTest);
                    return;
                }
            }
            
            bool selected = UI.IsPreviewWindowSelected(_previewWindowId);
            GameState currentState = _gameScene != null ? _gameScene.GetGameState() : GameState.Editing;
            
            if (_voxelActive && currentState == GameState.Running && !ctrl && !IsCommandPaletteOpen &&
                !_scriptEditorVisible && VoxelKey(keycode, pressed, selected)) return;
            if (pressed && currentState == GameState.Editing && !ctrl && !IsCommandPaletteOpen && !_scriptEditorVisible)
            {
                if (keycode == KEY_F && (_selectedEntityId != 0 || (_voxelActive && selected))) { FrameSelection(); return; }
                if (keycode == KEY_G && selected && !_pixelActive) { ToggleGrid(); return; }
            }

            // Delete key: delete selected entity (with confirmation dialog)
            if (keycode == KEY_DELETE && pressed)
            {
                if (_selectedEntityId != 0 && currentState == GameState.Editing)
                {
                    ShowDeleteConfirmDialog();
                    return;
                }
            }
            
            if (keycode == KEY_ESC && pressed)
            {
                if (currentState == GameState.Running || currentState == GameState.Paused)
                {
                    StopPlay();
                }
                else if (selected)
                {
                    if (_gameScene != null)
                    {
                        _gameScene.ClearSelection();
                        _statusItem.Text = "状态: 就绪";
                        ClearPropertiesPanel();
                        Log.Info("Editor", "ESC: 取消选中Entity（Editing模式）");
                    }
                }
                UpdateStatusBar();
                return;
            }
            
            if (pressed && !selected && currentState != GameState.Running) return;
            
            if (keycode == KEY_LEFT) _keyLeftPressed = pressed;
            if (keycode == KEY_RIGHT) _keyRightPressed = pressed;
            if (keycode == KEY_UP) _keyUpPressed = pressed;
            if (keycode == KEY_DOWN) _keyDownPressed = pressed;
        }
        
        private static void OnGlobalClick(float x, float y)
        {
            if (!_agentPreview && _previewWindowId != 0 && UI.IsPreviewWindowSelected(_previewWindowId))
            {
                GameState currentState = _gameScene != null ? _gameScene.GetGameState() : GameState.Editing;
                
                if (currentState == GameState.Editing && _gameScene != null)
                {
                    if (!UI.PreviewPick(_previewWindowId, x, y, out _, out _)) return;
                    if (_pixelActive) { PaintPixel(x, y, false); return; }
                    ulong hitEntity = PickPreview(x, y);
                    if (hitEntity == 0 && _voxelActive && PickVoxel(x, y)) return;
                    if (hitEntity != 0)
                    {
                        if (_ctrlPressed) ToggleEntitySelection(hitEntity);
                        else SelectEntity(hitEntity);
                        _statusItem.Text = "选中实体 " + hitEntity;
                    }
                    else
                    {
                        _gameScene.ClearSelection();
                        _statusItem.Text = "状态: 就绪";
                        ClearPropertiesPanel();
                    }
                }
            }
        }

        // === Property Panel Business Logic ===

        private static void UpdateInspectorTitle()
        {
            if (_inspectorTitleId == 0) return;
            bool voxelPanel = _voxelActive && (_selectedEntityId == 0 || _agentPreview);
            string title = voxelPanel ? "属性检查器  /  体素" : "属性检查器";
            bool playing = _playSnapshot != null || _agentPreview;
            bool pixelPanel = _pixelActive && _selectedEntityId == 0;
            if (pixelPanel) title = "属性检查器  /  2D 关卡";
            if (_pixelPanel != 0) UI.SetWidgetVisible(_pixelPanel, pixelPanel && !playing);
            if (_pixelHelp != 0) UI.SetWidgetVisible(_pixelHelp, pixelPanel && playing);
            if (_voxelPanel != 0) UI.SetWidgetVisible(_voxelPanel, voxelPanel && !playing);
            if (_voxelBag != 0) UI.SetWidgetVisible(_voxelBag, voxelPanel && playing);
            if (_agentPreview) title = "AI 试玩  /  体素";
            else if (_selectedEntityIds.Count > 1)
                title = _selectedEntityIds.Count + " 项 · 材质、脚本、操作轴仅主项";
            else if (_gameScene != null && _selectedEntityId != 0)
                title += "  /  " + UI.SceneGetEntityName(_gameScene.ScenePtr, _selectedEntityId);
            UI.SetText(_inspectorTitleId, title);
            bool active = !_agentPreview && _gameScene != null && _selectedEntityId != 0;
            foreach (KeyValuePair<ulong, ulong> page in _inspectorPages)
            {
                UI.SetWidgetVisible(page.Key, !active && (!(voxelPanel || pixelPanel) || page.Key != _voxelPlaceholder));
                UI.SetWidgetVisible(page.Value, active);
            }
        }

        private static void ResetSelectedTransform(ulong widgetId)
        {
            if (_gameScene == null || _selectedEntityId == 0) return;
            CaptureUndoSnapshot("重置变换");
            foreach (ulong id in GetSelectedEntityIdsForEdit())
            {
                UI.EntitySetPropertyValueFloat3(_gameScene.ScenePtr, id, "position", 0, 0, 0);
                UI.EntitySetPropertyValueFloat3(_gameScene.ScenePtr, id, "rotation", 0, 0, 0);
                UI.EntitySetPropertyValueFloat3(_gameScene.ScenePtr, id, "scale", 1, 1, 1);
            }
            _propertiesDirty = true;
            UpdatePropertiesPanel(_selectedEntityId);
            _propsTabWidget.SetActive(1);
        }

        private static void UpdatePropertiesPanel(ulong entityId)
        {
            if (_propsTabWidget == null || _gameScene == null) return;
            // 0.2 per-entity PBR 材质：选择变化时同步到 Inspector「渲染」Tab 的材质行。
            RefreshPbrMaterialPanel(entityId);
            
            // Bug1 fix: 保存当前active tab index，防止UI重建时跳转到其他标签页
            ulong savedActiveTab = _propsTabWidget.GetActive();
            Log.Info("Editor", "[UpdatePropertiesPanel] ENTRY: savedActiveTab=" + savedActiveTab + ", _propertiesDirty=" + _propertiesDirty + ", _lastScriptBindingCount=" + _lastScriptBindingCount);
            
            if (!_propertiesDirty && _lastPropertiesEntityId == entityId)
            {
                return;
            }
            
            _propertiesDirty = false;
            _selectedEntityId = entityId;
            UpdateInspectorTitle();
            float intensity;
            bool hasLight = UI.EntityGetPropertyValueFloat(_gameScene.ScenePtr, entityId, "light_intensity", out intensity);
            UI.SetWidgetVisible(_inspectorLightGroup, hasLight);
            string visible = UI.EntityGetPropertyValueString(_gameScene.ScenePtr, entityId, "visible");
            UI.SetWidgetVisible(_inspectorMaterialGroup, !string.IsNullOrEmpty(visible));
            foreach (PropertyDescriptor desc in _propertyDescriptors)
            {
                if (desc.Kind == PropertyKind.Float3)
                {
                    float x, y, z;
                    if (!UI.EntityGetPropertyValueFloat3(_gameScene.ScenePtr, entityId, desc.Name, out x, out y, out z))
                    {
                        ResetInspectorValue(desc);
                        continue;
                    }
                    string format = desc.Name == "rotation" ? "F0" : "F2";
                    bool mx = false, my = false, mz = false;
                    foreach (ulong other in _selectedEntityIds)
                    {
                        if (other == entityId) continue;
                        if (!UI.EntityGetPropertyValueFloat3(_gameScene.ScenePtr, other, desc.Name,
                            out float ox, out float oy, out float oz))
                        {
                            mx = my = mz = true;
                            break;
                        }
                        mx |= ox != x;
                        my |= oy != y;
                        mz |= oz != z;
                        if (mx && my && mz) break;
                    }
                    SetInspectorValue(desc, 0, mx ? "—" : x.ToString(format, CultureInfo.InvariantCulture));
                    SetInspectorValue(desc, 1, my ? "—" : y.ToString(format, CultureInfo.InvariantCulture));
                    SetInspectorValue(desc, 2, mz ? "—" : z.ToString(format, CultureInfo.InvariantCulture));
                }
                else if (desc.Kind == PropertyKind.Float)
                {
                    float value;
                    if (UI.EntityGetPropertyValueFloat(_gameScene.ScenePtr, entityId, desc.Name, out value))
                        SetInspectorValue(desc, 0, value.ToString("F2", CultureInfo.InvariantCulture));
                    else
                        ResetInspectorValue(desc);
                }
                else
                {
                    SetInspectorValue(desc, 0, UI.EntityGetPropertyValueString(_gameScene.ScenePtr, entityId, desc.Name));
                }
            }

            // 相同绑定数量的实体仍可能引用不同的脚本实例。
            UpdateScriptBindingsList(entityId);
            _lastPropertiesEntityId = entityId;

            // Selection changes keep the tab the developer was inspecting.
            _propsTabWidget.SetActive(savedActiveTab);
        }
        
        // === 脚本属性runtime值→UI同步 (每5帧执行一次) ===
        // 防止循环更新: 仅值改变时更新UI, Slider/Input回调中同步更新_prevScriptPropertyValues
        private static void SyncScriptPropertyValuesToUI()
        {
            _updateFrameCount++;
            
            // 每5帧执行一次同步, 减少FFI开销
            if (_updateFrameCount % 5 != 0) return;
            
            // 仅在Editing状态 + 有选中Entity + 有脚本属性时执行
            if (_selectedEntityId == 0 || _scriptPropertyInfoMap.Count == 0) return;
            if (_gameScene == null || _gameScene.GetGameState() != GameState.Editing) return;
            
            foreach (KeyValuePair<ulong, ScriptPropertyInfo> entry in _scriptPropertyInfoMap)
            {
                ScriptPropertyInfo propInfo = entry.Value;
                ulong mainWidgetId = propInfo.MainWidgetId;
                
                // 跳过未创建C#实例的属性(instanceId==0)
                if (propInfo.InstanceId == 0) continue;
                
                // 跳过未注册类型
                Type scriptType;
                if (!_scriptTypeRegistry.TryGetValue(propInfo.ClassName, out scriptType)) continue;
                
                IntPtr instancePtr = new IntPtr(propInfo.InstanceId);
                if (instancePtr == IntPtr.Zero) continue;
                
                // 读取当前runtime值
                float runtimeValue = HezhouScripts.ScriptEntityHelper.GetFieldValue(instancePtr, propInfo.PropertyName, scriptType);
                
                // 与_prevScriptPropertyValues对比 — 值未变化时不更新(减少FFI开销)
                float prevValue;
                if (_prevScriptPropertyValues.TryGetValue(mainWidgetId, out prevValue))
                {
                    // 值相同则跳过(防止循环更新)
                    if (runtimeValue == prevValue) continue;
                }
                
                // 值变化 → 更新UI
                if (propInfo.WidgetType == "slider")
                {
                    SetScriptSliderValue(propInfo, runtimeValue);
                }
                else
                {
                    // "input" 或其他 → InputFieldSetText
                    UI.InputFieldSetText(mainWidgetId, runtimeValue.ToString(CultureInfo.InvariantCulture));
                }
                
                // 更新_prevScriptPropertyValues
                _prevScriptPropertyValues[mainWidgetId] = runtimeValue;
            }
        }
        
        /// <summary>
        /// 清空运动/脚本标签页中属于旧场景的绑定行与属性控件。
        /// 仅清场景不清这些控件会留下“幽灵绑定”（新场景仍显示上一个实体的脚本）。
        /// </summary>
        private static void ClearScriptBindingUI()
        {
            // 先按容器实际子节点清理，避免只移除父 HStack 后子 Label/Button 变成孤儿。
            if (_scriptsListContainerId != 0)
            {
                while (UI.WidgetGetChildCount(_scriptsListContainerId) > 0)
                {
                    ulong childId = UI.WidgetGetChildId(_scriptsListContainerId, 0);
                    if (childId == 0) break;
                    UI.RemoveWidget(childId);
                }
            }

            for (int i = 0; i < _scriptRowIds.Count; i++)
            {
                UI.RemoveWidget(_scriptRowIds[i]);
            }
            _scriptRowIds.Clear();

            for (int i = 0; i < _scriptPropertyWidgetIds.Count; i++)
            {
                UI.RemoveWidget(_scriptPropertyWidgetIds[i]);
            }
            _scriptPropertyWidgetIds.Clear();

            _scriptPropertyInfoMap.Clear();
            _prevScriptPropertyValues.Clear();
            _scriptMinMaxInitialToMainWidgetMap.Clear();
            _removeScriptBtnIndices.Clear();
            _scriptToggleBtnIndices.Clear();
            _lastScriptBindingCount = -1;
        }

        private static void ClearPropertiesPanel()
        {
            _selectedEntityId = 0;
            // 清空字段后若再次选中同一个实体，必须重新读取参数和脚本绑定。
            _lastPropertiesEntityId = 0;
            _selectedEntityIds.Clear();
            _selectionAnchorEntityId = 0;
            if (_propsTabWidget == null) return;
            UpdateSelectionStatus();
            RefreshPbrMaterialPanel(0);
            UI.SetWidgetVisible(_inspectorLightGroup, false);
            UI.SetWidgetVisible(_inspectorMaterialGroup, true);
            ClearScriptBindingUI();
            SyncEntityNodeSelection();
            
            foreach (PropertyDescriptor desc in _propertyDescriptors) ResetInspectorValue(desc);
        }

        private static void SetInspectorValue(PropertyDescriptor desc, int component, string text)
        {
            ulong id = desc.WidgetIds[component];
            if (desc.ReadOnly)
                UI.SetText(id, text ?? "");
            else if (desc.Kind == PropertyKind.Bool)
                UI.CheckboxSetChecked(id, text == "1" || string.Equals(text, "true", StringComparison.OrdinalIgnoreCase));
            else
                UI.InputFieldSetText(id, text ?? "");
        }

        private static void ResetInspectorValue(PropertyDescriptor desc)
        {
            string value = "";
            if (desc.Kind == PropertyKind.Float3) value = desc.Name == "scale" ? "1" : "0";
            else if (desc.Kind == PropertyKind.Float) value = "0.00";
            else if (desc.Kind == PropertyKind.Bool) value = "false";
            else if (desc.Kind == PropertyKind.Int && !desc.ReadOnly) value = "0";
            for (int i = 0; i < desc.WidgetIds.Length; i++) SetInspectorValue(desc, i, value);
        }

        private static void OnInspectorCheck(ulong id, bool value)
        {
            OnInspectorInput(id, value ? "true" : "false");
        }

        private static void OnInspectorInput(ulong id, string text)
        {
            foreach (PropertyDescriptor desc in _propertyDescriptors)
            {
                if (desc.ReadOnly) continue;
                int component = Array.IndexOf(desc.WidgetIds, id);
                if (component < 0) continue;
                switch (desc.Kind)
                {
                    case PropertyKind.Float3: HandleFloat3ComponentChange(desc.Name, component, text); break;
                    case PropertyKind.Float: HandleFloatPropertyChange(desc.Name, text); break;
                    case PropertyKind.Int: HandleIntPropertyChange(desc.Name, text); break;
                    default: HandleStringPropertyChange(desc.Name, text); break;
                }
                return;
            }
        }

        private static bool TryInspectorFloat(string text, out float value)
        {
            return float.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out value)
                && !float.IsNaN(value) && !float.IsInfinity(value);
        }

        private static void HandleFloat3ComponentChange(string propertyName, int componentIndex, string text)
        {
            if (_selectedEntityId == 0 || _gameScene == null) return;
            if (TryInspectorFloat(text, out float value))
            {
                CaptureUndoSnapshot();
                List<ulong> targets = GetSelectedEntityIdsForEdit();
                for (int i = 0; i < targets.Count; i++)
                {
                    ulong entityId = targets[i];
                    float x, y, z;
                    if (!UI.EntityGetPropertyValueFloat3(_gameScene.ScenePtr, entityId, propertyName, out x, out y, out z))
                    {
                        continue;
                    }
                    switch (componentIndex)
                    {
                        case 0: x = value; break;
                        case 1: y = value; break;
                        case 2: z = value; break;
                    }
                    UI.EntitySetPropertyValueFloat3(_gameScene.ScenePtr, entityId, propertyName, x, y, z);
                }
                _propertiesDirty = true;
            }
        }

        /// <summary>
        /// 批量编辑目标：多选时对全部选中实体生效；否则回退到主选中实体。
        /// </summary>
        private static List<ulong> GetSelectedEntityIdsForEdit()
        {
            if (_selectedEntityIds.Count > 0)
            {
                return new List<ulong>(_selectedEntityIds);
            }
            List<ulong> single = new List<ulong>();
            if (_selectedEntityId != 0) single.Add(_selectedEntityId);
            return single;
        }
        
        private static void HandleStringPropertyChange(string propertyName, string text)
        {
            if (_selectedEntityId == 0 || _gameScene == null) return;
            CaptureUndoSnapshot();
            List<ulong> targets = GetSelectedEntityIdsForEdit();
            for (int i = 0; i < targets.Count; i++)
            {
                ulong entityId = targets[i];
                UI.EntitySetPropertyValueString(_gameScene.ScenePtr, entityId, propertyName, text);
                if (propertyName == "name")
                {
                    UpdateEntityNameInTree(entityId, text);
                }
            }
            if (propertyName == "name") UpdateInspectorTitle();
            _propertiesDirty = true;
        }
        
        private static void HandleIntPropertyChange(string propertyName, string text)
        {
            if (int.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out int value))
                HandleStringPropertyChange(propertyName, value.ToString(CultureInfo.InvariantCulture));
        }

        private static void HandleFloatPropertyChange(string propertyName, string text)
        {
            if (_selectedEntityId == 0 || _gameScene == null) return;
            if (TryInspectorFloat(text, out float value))
            {
                CaptureUndoSnapshot();
                List<ulong> targets = GetSelectedEntityIdsForEdit();
                for (int i = 0; i < targets.Count; i++)
                {
                    UI.EntitySetPropertyValueFloat(_gameScene.ScenePtr, targets[i], propertyName, value);
                }
                _propertiesDirty = true;
            }
        }

        private static void UpdateScriptBindingsList(ulong entityId)
        {
            if (_gameScene == null || _scriptsListContainerId == 0) return;
            
            int scriptCount = _gameScene.GetScriptBindingCount(entityId);
            
            if (scriptCount == _lastScriptBindingCount && _lastPropertiesEntityId == entityId)
            {
                return;
            }
            
            // 增量更新: 如果只是新增了一个脚本绑定，不重建全部控件（避免UI跳转）
            bool incrementalAdd = (scriptCount == _lastScriptBindingCount + 1) 
                && _lastPropertiesEntityId == entityId 
                && _scriptRowIds.Count == _lastScriptBindingCount;
            
            _lastScriptBindingCount = scriptCount;
            
            if (incrementalAdd)
            {
                // 只添加新的绑定行和属性控件，不清除现有控件
                int newIndex = scriptCount - 1;
                var info = _gameScene.GetScriptBindingInfo(entityId, newIndex);
                
                // 添加新绑定行
                CreateScriptBindingRow(entityId, newIndex, info);
                
                // 添加新脚本的属性控件
                AddScriptPropertyWidgets(entityId, newIndex, info);
            }
            else
            {
                _removeScriptBtnIndices.Clear();
                _scriptToggleBtnIndices.Clear();
                // 完全重建: 实体切换或绑定数量变化>1时
                // Clear existing script rows before rebuilding
                for (int r = 0; r < _scriptRowIds.Count; r++)
                {
                    UI.RemoveWidget(_scriptRowIds[r]);
                }
                _scriptRowIds.Clear();
                
                BuildScriptPropertyWidgets(entityId);
            }
        }

        // 创建单个脚本绑定行 (HStack + Label + Toggle + Remove)
        private static void CreateScriptBindingRow(ulong entityId, int bindingIndex, ScriptBindingInfo info)
        {
            ulong scriptRow = InspectorActions(_scriptsListContainerId);
            InspectorNote(scriptRow, info.ClassName);
            ulong toggleBtnId = UI.CreateButton(scriptRow, 0, 0, info.Enabled ? "启用" : "停用");
            UI.SetOnClick(toggleBtnId, _scriptToggleClickCallback);
            _scriptToggleBtnIndices[toggleBtnId] = bindingIndex;
            
            if (info.Enabled)
            {
                UI.ThemeSetBackground(toggleBtnId, ThemeRole.Success);
            }
            else
            {
                UI.ThemeSetBackground(toggleBtnId, ThemeRole.Danger);
            }
            
            ulong removeBtnId = UI.CreateButton(scriptRow, 0, 0, "移除");
            UI.ThemeSetBackground(removeBtnId, ThemeRole.ButtonSecondaryBg);
            UI.ThemeSetText(removeBtnId, ThemeRole.TextPrimary);
            UI.SetOnClick(removeBtnId, _removeScriptClickCallback);
            _removeScriptBtnIndices[removeBtnId] = bindingIndex;
            _scriptRowIds.Add(scriptRow);
        }
        
        // 增量添加单个脚本的属性控件 (不清除现有属性控件)
        private static void AddScriptPropertyWidgets(ulong entityId, int bindingIndex, ScriptBindingInfo info)
        {
            Type scriptType = null;
            if (!_scriptTypeRegistry.TryGetValue(info.ClassName, out scriptType))
            {
                return;
            }
            
            ulong instanceId = UI.SceneGetScriptBindingInstanceId(_gameScene.ScenePtr, entityId, (ulong)bindingIndex);
            ScriptPropertyDescriptor[] descriptors = HezhouScripts.ScriptEntityHelper.ReflectProperties(scriptType);
            
            for (int d = 0; d < descriptors.Length; d++)
            {
                uint childCountBefore = UI.WidgetGetChildCount(_scriptsListContainerId);
                
                BuildSingleScriptProperty(
                    _scriptsListContainerId, descriptors[d], entityId, bindingIndex, instanceId, scriptType);
                
                uint childCountAfter = UI.WidgetGetChildCount(_scriptsListContainerId);
                for (uint c = childCountBefore; c < childCountAfter; c++)
                {
                    ulong newChildId = UI.WidgetGetChildId(_scriptsListContainerId, c);
                    _scriptPropertyWidgetIds.Add(newChildId);
                }
                
            }
        }

        // === Script Property Widget State (for removal tracking) ===
        private static List<ulong> _scriptPropertyWidgetIds = new List<ulong>();

        // === Build Script Property Widgets: 遍历Entity脚本绑定→反射[Expose]属性→创建Slider/Input控件 ===

        private static void BuildScriptPropertyWidgets(ulong entityId)
        {
            // 移除旧的属性行及其输入控件。
            for (int i = 0; i < _scriptPropertyWidgetIds.Count; i++)
            {
                UI.RemoveWidget(_scriptPropertyWidgetIds[i]);
            }
            _scriptPropertyWidgetIds.Clear();

            // 清空属性数据字典（重建前必须清除旧数据）
            _scriptPropertyInfoMap.Clear();
            _prevScriptPropertyValues.Clear();
            _scriptMinMaxInitialToMainWidgetMap.Clear();

            if (_gameScene == null || _scriptsListContainerId == 0) return;
            int count = _gameScene.GetScriptBindingCount(entityId);
            for (int i = 0; i < count; i++)
            {
                ScriptBindingInfo binding = _gameScene.GetScriptBindingInfo(entityId, i);
                CreateScriptBindingRow(entityId, i, binding);
                AddScriptPropertyWidgets(entityId, i, binding);
            }
        }

        // === Entity Event Handlers ===

        private static void OnTreeNodeToggle(ulong nodeId)
        {
            ulong tree = UI.WidgetGetParent(nodeId);
            if (tree != _projectTreeViewId && tree != _assetSceneTreeId) return;
            bool expanded = UI.TreeViewIsNodeExpanded(tree, nodeId);
            if (nodeId == _entitiesNodeId || nodeId == _scriptsNodeId)
            {
                if (string.IsNullOrEmpty(_projectSearchQuery))
                {
                    if (nodeId == _entitiesNodeId) _entitiesExpanded = expanded;
                    else _scriptsExpanded = expanded;
                    UpdateProjectAction();
                }
                return;
            }

            // 同名实体的展开记录相互独立，筛选或重建后仍按实体 ID 恢复。
            ulong entityId = EntityForNode(nodeId);
            if (entityId == 0) return;
            if (expanded) _expandedEntityIds.Add(entityId);
            else _expandedEntityIds.Remove(entityId);

            bool project = tree == _projectTreeViewId;
            var otherNodes = project ? _sceneEntityNodes : _entityNodeMap;
            ulong otherTree = project ? _assetSceneTreeId : _projectTreeViewId;
            if (!otherNodes.TryGetValue(entityId, out ulong otherNode)) return;
            if (expanded) UI.TreeViewExpandNode(otherTree, otherNode);
            else UI.TreeViewCollapseNode(otherTree, otherNode);
        }

        private static void OnCreateEntityClick(ulong widgetId)
        {
            if (_gameScene == null)
            {
                Log.Error("Editor", "Scene未创建!");
                return;
            }
            
            CaptureUndoSnapshot();
            ulong entityId = _gameScene.CreateEntity();
            if (entityId != 0)
            {
                Log.Info("Editor", $"创建新Entity: id={entityId}");
                _statusItem.Text = $"创建Entity: {entityId}";
                
                string name = UI.SceneGetEntityName(_gameScene.ScenePtr, entityId);
                AddEntityToTree(entityId, name);
                SelectEntity(entityId);
            }
            else
            {
                Log.Error("Editor", "创建Entity失败!");
            }
        }
        
        // 视口、DPI、滚动条和遮挡关系统一交给控件树判断。
        private static ulong EntityForNode(ulong nodeId)
        {
            if (nodeId == 0) return 0;
            ulong entityId = UI.TreeNodeGetUserData(nodeId);
            if (entityId == 0) return 0;
            if (_entityNodeMap.TryGetValue(entityId, out ulong project) && project == nodeId) return entityId;
            return _sceneEntityNodes.TryGetValue(entityId, out ulong scene) && scene == nodeId ? entityId : 0;
        }

        private static bool IsPointInsideEntityNode(ulong entityId, float x, float y)
        {
            return entityId != 0 && FindEntityAtPoint(x, y) == entityId;
        }

        private static ulong FindEntityAtPoint(float x, float y)
        {
            ulong node = UI.TreeViewHitTest(_projectTreeViewId, x, y);
            if (node == 0) node = UI.TreeViewHitTest(_assetSceneTreeId, x, y);
            return EntityForNode(node);
        }

        private static void ResetHierarchyDrag()
        {
            _hierarchyDragSource = 0;
            _hierarchyDragTarget = 0;
            _hierarchyDragActive = false;
        }

        private static void PerformHierarchyDrop(ulong source, ulong target)
        {
            if (target != 0 && SetHierarchyParent(source, target)) SelectEntity(source);
        }

        private static bool SetHierarchyParent(ulong source, ulong target)
        {
            if (_gameScene == null || source == 0 || source == target
                || _gameScene.GetGameState() != GameState.Editing) return false;
            if (_gameScene.GetParent(source) == target) return true;
            string snapshot = UI.SceneSnapshotJson(_gameScene.ScenePtr);
            if (string.IsNullOrEmpty(snapshot)) return false;
            _gameScene.SetParent(source, target);
            if (_gameScene.GetParent(source) != target)
            {
                if (_statusItem != null) _statusItem.Text = "层级设置失败，请检查是否形成循环";
                return false;
            }
            PushUndoSnapshot(snapshot, "修改层级");
            RefreshEntityTree();
            if (_statusItem != null) _statusItem.Text = target == 0 ? "已脱离父级" : "已设置父子层级";
            return true;
        }

        private static void UpdateSelectionStatus()
        {
            if (_selectionItem != null) _selectionItem.Text = "选择: " + _selectedEntityIds.Count;
            UpdateInspectorTitle();
        }

        private static void SelectEntity(ulong entityId)
        {
            if (_gameScene == null) return;
            _gameScene.SelectEntity(entityId);
            _selectedEntityId = entityId;
            _selectedEntityIds.Clear();
            _selectedEntityIds.Add(entityId);
            UpdateSelectionStatus();
            SyncEntityNodeSelection();
            _propertiesDirty = true;
            UpdatePropertiesPanel(entityId);
        }

        /// <summary>
        /// Ctrl+Click 多选：保持 Rust 侧主选中项为最后点击的实体，
        /// C# 侧维护完整 id 列表用于批量属性编辑。
        /// </summary>
        private static void ToggleEntitySelection(ulong entityId)
        {
            if (_gameScene == null || entityId == 0) return;

            if (_selectedEntityIds.Contains(entityId))
            {
                _selectedEntityIds.Remove(entityId);
                _gameScene.RemoveFromSelection(entityId);
                if (_selectedEntityIds.Count == 0)
                {
                    UI.SetSelectedEntity(0, false);
                    _selectedEntityId = 0;
                    ClearPropertiesPanel();
                    return;
                }
                _selectedEntityId = _selectedEntityIds[_selectedEntityIds.Count - 1];
            }
            else
            {
                if (_selectedEntityIds.Count == 0)
                {
                    _gameScene.SelectEntity(entityId);
                }
                else
                {
                    _gameScene.AddToSelection(entityId);
                }
                _selectedEntityIds.Add(entityId);
                _selectedEntityId = entityId;
            }

            UpdateSelectionStatus();
            SyncEntityNodeSelection();
            _propertiesDirty = true;
            UpdatePropertiesPanel(_selectedEntityId);
            _statusItem.Text = "已选中 " + _selectedEntityIds.Count + " 个实体";
        }

        /// <summary>Shift 范围选择：按当前树可见顺序选中 anchor..target。</summary>
        private static void SelectEntityRange(ulong anchor, ulong target, bool scene = false)
        {
            var nodes = scene ? _sceneEntityNodes : _entityNodeMap;
            ulong tree = scene ? _assetSceneTreeId : _projectTreeViewId;
            ulong[] range = nodes.TryGetValue(anchor, out ulong first) && nodes.TryGetValue(target, out ulong last)
                ? UI.TreeViewRange(tree, first, last) : new ulong[0];
            if (range.Length == 0)
            {
                SelectEntity(target);
                _selectionAnchorEntityId = target;
                return;
            }

            _selectedEntityIds.Clear();
            foreach (ulong id in range)
            {
                if (id == 0 || !nodes.ContainsKey(id)) continue;
                if (_selectedEntityIds.Count == 0) _gameScene.SelectEntity(id);
                else _gameScene.AddToSelection(id);
                _selectedEntityIds.Add(id);
            }
            _selectedEntityId = target;
            UpdateSelectionStatus();
            SyncEntityNodeSelection();
            _propertiesDirty = true;
            _lastPropertiesEntityId = 0;
            _lastScriptBindingCount = -1;
            UpdatePropertiesPanel(target);
            if (_statusItem != null) _statusItem.Text = "范围选择: " + _selectedEntityIds.Count + " 个实体";
        }

        // Luma 设置主选择时自动撤销之前的标记，只需补充其余选中实体。
        private static void SyncEntityNodeSelection()
        {
            SyncEntityNodeSelection(_projectTreeViewId, _entityNodeMap);
            SyncEntityNodeSelection(_assetSceneTreeId, _sceneEntityNodes);
        }

        private static void SyncEntityNodeSelection(ulong tree, Dictionary<ulong, ulong> nodes)
        {
            if (tree == 0) return;
            if (_pixelActive && tree == _projectTreeViewId && _selectedEntityId == 0)
            {
                HighlightPixelLevel(_pixelLevel);
                return;
            }
            if (nodes.TryGetValue(_selectedEntityId, out ulong primary))
                UI.TreeViewSetSelected(tree, primary);
            else
                UI.TreeViewClearSelection(tree);

            foreach (ulong id in _selectedEntityIds)
            {
                if (id != _selectedEntityId && nodes.TryGetValue(id, out ulong nodeId))
                    UI.TreeNodeSetSelected(nodeId, true);
            }
        }

        // 按组件选择矢量图标。改名、搜索和热重载都不会改变实体类型。
        private static IconId EntityIcon(ulong entityId)
        {
            float intensity;
            if (UI.EntityGetPropertyValueFloat(_gameScene.ScenePtr, entityId, "light_intensity", out intensity))
                return IconId.Light;
            switch (UI.EntityGetPropertyValueString(_gameScene.ScenePtr, entityId, "mesh_path"))
            {
                case "builtin://plane": return IconId.Plane;
                case "builtin://cylinder": return IconId.Cylinder;
                case null:
                case "": return IconId.Grid;
                default: return IconId.Cube;
            }
        }

        private static void AddEntityNode(ulong tree, ulong root, Dictionary<ulong, ulong> nodes,
            ulong entityId, ulong parentId, string name, IconId icon)
        {
            if (tree == 0 || root == 0) return;
            if (!nodes.TryGetValue(parentId, out ulong parent)) parent = root;
            ulong node = UI.TreeViewAddNode(tree, parent, name, entityId, false);
            if (node == 0) return;
            UI.TreeNodeSetIcon(node, icon);
            nodes[entityId] = node;
            if (_expandedEntityIds.Contains(entityId)) UI.TreeViewExpandNode(tree, node);
        }

        private static void AddEntityToTree(ulong entityId, string name, bool includeScene = true)
        {
            // 场景页始终显示完整层级，项目页搜索按名称过滤并平铺匹配项。
            bool searching = !string.IsNullOrEmpty(_projectSearchQuery);
            bool match = !searching || (name ?? "").IndexOf(_projectSearchQuery, StringComparison.OrdinalIgnoreCase) >= 0;
            if (!match && !includeScene) return;
            ulong parent = _gameScene.GetParent(entityId);
            IconId icon = EntityIcon(entityId);
            if (includeScene)
                AddEntityNode(_assetSceneTreeId, _assetSceneRootId, _sceneEntityNodes, entityId, parent, name, icon);
            if (!match) return;
            AddEntityNode(_projectTreeViewId, _entitiesNodeId, _entityNodeMap,
                entityId, searching ? 0 : parent, name, icon);
            if (searching && includeScene && _entityNodeMap.Count == 1) UpdateProjectResults();
        }

        private static void ClearEntityNodes(bool includeScene = true)
        {
            foreach (ulong node in _entityNodeMap.Values)
                UI.TreeViewRemoveNode(_projectTreeViewId, node);
            _entityNodeMap.Clear();
            if (!includeScene) return;
            foreach (ulong node in _sceneEntityNodes.Values)
                UI.TreeViewRemoveNode(_assetSceneTreeId, node);
            _sceneEntityNodes.Clear();
        }

        // 输入筛选词时只更新项目树，保留场景页的控件、视口和选中项。
        private static void RefreshEntityTree(bool includeScene = true)
        {
            if (_projectTreeViewId == 0 || _entitiesNodeId == 0 || _gameScene == null) return;
            ClearEntityNodes(includeScene);
            uint rootCount = UI.SceneRootEntityCount(_gameScene.ScenePtr);
            for (uint i = 0; i < rootCount; i++)
            {
                ulong eid = UI.SceneGetRootEntityIdAt(_gameScene.ScenePtr, i);
                if (eid != 0)
                {
                    AddEntityNodeRecursive(eid, includeScene);
                }
            }
            if (includeScene) SyncEntityNodeSelection();
            else SyncEntityNodeSelection(_projectTreeViewId, _entityNodeMap);
            UpdateProjectResults();
        }

        private static void OnProjectSearchChange(ulong widgetId, string text)
        {
            _projectSearchQuery = text ?? "";
            if (_pixelActive) RefreshPixelTree();
            RefreshProjectSearch();
        }

        private static void SetProjectGroup(ulong group, bool expanded)
        {
            if (expanded) UI.TreeViewExpandNode(_projectTreeViewId, group);
            else UI.TreeViewCollapseNode(_projectTreeViewId, group);
        }

        private static void UpdateProjectAction()
        {
            UI.SetText(_projectAction, !string.IsNullOrEmpty(_projectSearchQuery)
                ? "清除" : _entitiesExpanded || _scriptsExpanded ? "收起" : "展开");
        }

        private static void OnProjectTool(ulong id)
        {
            if (id == _projectAction)
            {
                if (!string.IsNullOrEmpty(_projectSearchQuery))
                {
                    UI.InputFieldSetText(_projectSearchInputId, "");
                    OnProjectSearchChange(_projectSearchInputId, "");
                    return;
                }
                _entitiesExpanded = _scriptsExpanded = !_entitiesExpanded && !_scriptsExpanded;
                SetProjectGroup(_entitiesNodeId, _entitiesExpanded);
                SetProjectGroup(_scriptsNodeId, _scriptsExpanded);
                if (_pixelRoot != 0) SetProjectGroup(_pixelRoot, _entitiesExpanded);
                UpdateProjectAction();
                return;
            }
            if (_assetTabWidget == null) return;
            ulong content = id == _projectScene ? _assetSceneTreeId : (_pixelActive ? _pixelPalette : _modelTabContent);
            if (UI.TabWidgetSelectContent(_assetTabWidget.Id, content) && _assets.Collapsed)
                ToggleAssetPanel();
        }

        // 搜索临时展开匹配分类，不修改用户保存的展开记录。
        private static void UpdateProjectResults()
        {
            bool searching = !string.IsNullOrEmpty(_projectSearchQuery);
            bool empty = searching && PixelNodes.Count == 0 && _entityNodeMap.Count == 0 && _projectScriptNodes.Count == 0;
            UI.SetWidgetVisible(_projectTreeViewId, !empty);
            UI.SetWidgetVisible(_projectNoResults, empty);
            SetProjectGroup(_scriptsNodeId, searching ? _projectScriptNodes.Count > 0 : _scriptsExpanded);
            SetProjectGroup(_entitiesNodeId, searching ? _entityNodeMap.Count > 0 : _entitiesExpanded);
            UpdateProjectAction();
        }

        private static void RefreshProjectSearch(bool includeScene = false)
        {
            if (_projectTreeViewId == 0) return;
            RefreshScriptFiles(_projectTreeViewId, _scriptsNodeId, _projectScriptNodes, _projectSearchQuery);
            RefreshEntityTree(includeScene);
        }

        private static void AddEntityNodeRecursive(ulong entityId, bool includeScene)
        {
            string name = UI.SceneGetEntityName(_gameScene.ScenePtr, entityId);
            AddEntityToTree(entityId, name, includeScene);

            ulong childCount = UI.SceneGetChildCount(_gameScene.ScenePtr, entityId);
            for (ulong i = 0; i < childCount; i++)
            {
                ulong childId = UI.SceneGetChildId(_gameScene.ScenePtr, entityId, i);
                if (childId != 0)
                {
                    AddEntityNodeRecursive(childId, includeScene);
                }
            }
        }
        
        private static void UpdateEntityNameInTree(ulong entityId, string newName)
        {
            if (!string.IsNullOrEmpty(_projectSearchQuery))
                RefreshEntityTree(false);
            else if (_entityNodeMap.TryGetValue(entityId, out ulong projectNode))
                UI.TreeNodeSetText(projectNode, newName);
            if (_sceneEntityNodes.TryGetValue(entityId, out ulong sceneNode))
                UI.TreeNodeSetText(sceneNode, newName);
        }

        private static void OnTreeNodeSelect(ulong widgetId, ulong userData)
        {
            // 分组整行可展开，点击标题不应清除场景中的选择。
            if (SelectPixelNode(widgetId)) return;
            if (widgetId == _scriptsNodeId || widgetId == _entitiesNodeId)
            {
                SetProjectGroup(widgetId, !UI.TreeViewIsNodeExpanded(_projectTreeViewId, widgetId));
                OnTreeNodeToggle(widgetId);
                SyncEntityNodeSelection(_projectTreeViewId, _entityNodeMap);
                return;
            }
            // Check if this is a directory tree node selection
            if (_dirItemPaths.TryGetValue(widgetId, out string dirPath))
            {
                if (dirPath != null && Directory.Exists(dirPath))
                {
                    _currentDirectory = dirPath;
                    RefreshDirectoryTree();
                }
                return;
            }
            
            if (_projectScriptNodes.TryGetValue(widgetId, out string scriptPath)
                || _assetScriptNodes.TryGetValue(widgetId, out scriptPath))
            {
                _currentDirectory = Path.GetDirectoryName(scriptPath);
                LoadFileToEditor(scriptPath);
                return;
            }

            if (_fileItemPaths.TryGetValue(widgetId, out string filePath))
            {
                LoadFileToEditor(filePath);
                return;
            }
            
            // Project tree entity selection
            if (userData != 0)
            {
                if (_shiftPressed && _selectionAnchorEntityId != 0 && _selectionAnchorEntityId != userData)
                {
                    SelectEntityRange(_selectionAnchorEntityId, userData, UI.WidgetGetParent(widgetId) == _assetSceneTreeId);
                }
                else if (_ctrlPressed)
                {
                    ToggleEntitySelection(userData);
                    if (!_shiftPressed) _selectionAnchorEntityId = userData;
                }
                else
                {
                    SelectEntity(userData);
                    _selectionAnchorEntityId = userData;
                }
            }
        }

        private static ulong _entityMenuId;
        private static ulong _fileMenuPopupId;
        private static ulong _contextMenuId;
        private static ulong _contextMenuTargetNodeId;
        private static ulong _contextMenuTargetEntityId;
        private static readonly UI.PopupMenuClickCallbackDelegate _contextMenuClickCallback = OnContextMenuClick;

        private static void CloseTreeMenu()
        {
            if (_contextMenuId != 0) UI.PopupMenuHide(_contextMenuId);
            _contextMenuId = 0;
            _contextMenuTargetNodeId = 0;
            _contextMenuTargetEntityId = 0;
        }

        private static bool IsFileNode(ulong node)
        {
            return _projectScriptNodes.ContainsKey(node) || _assetScriptNodes.ContainsKey(node)
                || _fileItemPaths.ContainsKey(node);
        }

        private static void OnTreeNodeRightClick(ulong widgetId, float x, float y)
        {
            CloseTreeMenu();
            ulong entityId = EntityForNode(widgetId);
            if (IsFileNode(widgetId))
            {
                if (_fileMenuPopupId == 0)
                {
                    _fileMenuPopupId = UI.CreatePopupMenu(0);
                    UI.PopupMenuAddItem(_fileMenuPopupId, "打开脚本", "", 0);
                    UI.PopupMenuSetOnClick(_fileMenuPopupId, _contextMenuClickCallback);
                }
                _contextMenuId = _fileMenuPopupId;
            }
            else if (entityId != 0 && _gameScene != null && _gameScene.GetGameState() == GameState.Editing)
            {
                if (_entityMenuId == 0)
                {
                    _entityMenuId = UI.CreatePopupMenu(0);
                    UI.PopupMenuAddItem(_entityMenuId, "删除实体…", "Delete", 0);
                    UI.PopupMenuAddSeparator(_entityMenuId);
                    UI.PopupMenuAddItem(_entityMenuId, "设为选中实体的子级", "", 1);
                    UI.PopupMenuAddItem(_entityMenuId, "脱离父级", "", 2);
                    UI.PopupMenuSetOnClick(_entityMenuId, _contextMenuClickCallback);
                }
                _contextMenuId = _entityMenuId;
            }
            if (_contextMenuId == 0) return;
            _contextMenuTargetNodeId = widgetId;
            _contextMenuTargetEntityId = entityId;
            UI.PopupMenuShow(_contextMenuId, x, y);
        }

        private static void OnContextMenuClick(ulong popupMenuId, int actionId)
        {
            if (popupMenuId == 0 || popupMenuId != _contextMenuId) return;
            ulong node = _contextMenuTargetNodeId;
            ulong target = _contextMenuTargetEntityId;
            CloseTreeMenu();
            if (popupMenuId == _fileMenuPopupId)
            {
                if (actionId == 0 && IsFileNode(node)) OnTreeNodeSelect(node, 0);
                return;
            }
            if (_gameScene == null || _deleteConfirmDialogId != 0 || target == 0
                || _gameScene.GetGameState() != GameState.Editing || EntityForNode(node) != target) return;

            if (actionId == 0)
            {
                // 右键点选区外的对象时只能删除该对象，点选区内则保留整组选区。
                if (!_selectedEntityIds.Contains(target))
                {
                    SelectEntity(target);
                    _selectionAnchorEntityId = target;
                }
                ShowDeleteConfirmDialog();
            }
            else if (actionId == 1 && _selectedEntityId != 0)
                SetHierarchyParent(target, _selectedEntityId);
            else if (actionId == 2)
                SetHierarchyParent(target, 0);
        }

        private static void AssignMaterial(ulong entityId, string materialName)
        {
            if (_gameScene == null || entityId == 0 || string.IsNullOrEmpty(materialName))
            {
                if (_statusItem != null) _statusItem.Text = "请先选择实体再赋材质";
                return;
            }
            CaptureUndoSnapshot();
            UI.SceneSetEntityMaterial(_gameScene.ScenePtr, entityId, materialName);
            string entityName = UI.SceneGetEntityName(_gameScene.ScenePtr, entityId);
            if (_statusItem != null) _statusItem.Text = "材质 " + materialName + " → " + entityName;
        }

        public static void TestAssignMaterial(string materialName)
        {
            AssignMaterial(_selectedEntityId, materialName);
        }

        public static string TestGetEntityMaterial(ulong entityId)
        {
            if (_gameScene == null) return "";
            return UI.SceneGetEntityMaterial(_gameScene.ScenePtr, entityId);
        }

        public static ulong TestGetAssetTab()
        {
            return _assetTabWidget != null ? _assetTabWidget.GetActive() : 99;
        }

        public static void TestMoveAssetTab(int from, int to)
        {
            if (_assetTabWidget != null) _assetTabWidget.MoveTab(from, to);
        }

        public static void TestSelectAssetTab(ulong index)
        {
            if (_assetTabWidget != null) _assetTabWidget.SetActive(index);
        }

        // === Menu Event Handlers ===

        // 先关闭当前弹出层，避免 Esc 同时结束试玩或清空场景选区。
        private static bool DismissMenus()
        {
            bool closed = _contextMenuId != 0 && UI.PopupMenuIsVisible(_contextMenuId);
            CloseTreeMenu();
            foreach (ulong menu in new[] { _fileMenuId, _openMenuId, _saveMenuId })
            {
                if (menu == 0 || !UI.PopupMenuIsVisible(menu)) continue;
                UI.PopupMenuHide(menu);
                closed = true;
            }
            return closed;
        }

        private static void OnNewClick(ulong widgetId)
        {
            UI.PopupMenuShow(_fileMenuId, _menuOrigin[0], TOOLBAR_HEIGHT);
        }
        
        private static void OnOpenClick(ulong widgetId)
        {
            UI.PopupMenuShow(_openMenuId, _menuOrigin[1], TOOLBAR_HEIGHT);
        }
        
        private static void OnSaveClick(ulong widgetId)
        {
            UI.PopupMenuShow(_saveMenuId, _menuOrigin[2], TOOLBAR_HEIGHT);
        }
        
        private static void OnRunClick(ulong widgetId)
        {
            if (_agentPreview) { StopAgentPreview(); return; }
            if (_gameScene == null)
            {
                Log.Error("Editor", "Scene未创建!");
                return;
            }
            
            var currentState = _gameScene.GetGameState();
            if (currentState == GameState.Editing)
            {
                string snapshot = UI.SceneSnapshotJson(_gameScene.ScenePtr);
                if (string.IsNullOrEmpty(snapshot))
                {
                    if (_statusItem != null) _statusItem.Text = "无法备份当前场景，已取消运行";
                    return;
                }
                if (_voxelActive && !BeginVoxelPreview()) return;
                _playSnapshot = new HistoryEntry(snapshot, "试玩");
                _savedCameraX = _cameraX;
                _savedCameraY = _cameraY;
                _savedCameraZ = _cameraZ;
                _savedCameraYaw = _cameraYaw;
                _savedCameraPitch = _cameraPitch;
                _gameScene.SetGameState(GameState.Running);
                UI.SetRendererGameState(1);
                UI.SetPreviewWindowEditMode(_previewWindowId, false);
                if (_voxelActive)
                {
                    UI.SetPreviewWindowSelected(_previewWindowId, true);
                    _gameScene.ClearSelection();
                    ClearPropertiesPanel();
                    UI.TabWidgetSelectContent(_propsTabWidget.Id, _geometryTabContentId);
                    UI.ScrollViewSetScrollOffset(_geometryTabContentId, 0f);
                    UI.SetText(_voxelAction, "Q 采集 · E 搭建 · 空格跳跃");
                    UI.VoxelCommand("{\"op\":\"inspect\"}", out string state);
                    ApplyVoxelEye(state);
                }
                if (_pixelActive) {
                    UI.SetPreviewWindowSelected(_previewWindowId, true);
                    UpdateInspectorTitle();
                }
                UI.SetText(_runButtonId, "停止");
                LayoutToolbar();
                UI.SetText(_pauseButtonId, "暂停");
                UI.ButtonSetIcon(_pauseButtonId, IconId.Pause);
                // Set preview border blue for Running
                UI.ThemeSetBackground(_previewWindowId, ThemeRole.SelectionBg);
                _statusItem.Text = "状态: 运行中";
            }
            else if (currentState == GameState.Running || currentState == GameState.Paused)
            {
                StopPlay();
            }
        }

        private static void StopPlay()
        {
            if (_playSnapshot != null && !RestoreSceneSnapshot(_playSnapshot))
            {
                if (_statusItem != null) _statusItem.Text = "恢复编辑场景失败，请重试停止";
                return;
            }
            _playSnapshot = null;
            if (_pixelActive) UpdateInspectorTitle();
            if (_voxelActive)
            {
                ResetVoxelInput();
                UpdateInspectorTitle();
            }
            _gameScene.SetGameState(GameState.Editing);
            UI.SetRendererGameState(0);
            UI.SetPreviewWindowEditMode(_previewWindowId, true);
            UI.SetPreviewWindowSelected(_previewWindowId, false);
            UI.SetText(_runButtonId, "运行");
            UI.SetText(_pauseButtonId, "暂停");
            UI.ButtonSetIcon(_pauseButtonId, IconId.Pause);
            LayoutToolbar();
            UI.ThemeSetBackground(_previewWindowId, ThemeRole.Canvas);
            _cameraX = _savedCameraX;
            _cameraY = _savedCameraY;
            _cameraZ = _savedCameraZ;
            _cameraYaw = _savedCameraYaw;
            _cameraPitch = _savedCameraPitch;
            _keyLeftPressed = _keyRightPressed = _keyUpPressed = _keyDownPressed = false;
            UI.SetCameraParams(_cameraYaw, _cameraPitch, _cameraX, _cameraY, _cameraZ);
            _statusItem.Text = "已恢复编辑场景";
        }

        private static void OnToggleEditorClick(ulong widgetId)
        {
            if (_isTransitioning) return;
            
            _isTransitioning = true;
            
            try
            {
                if (_scriptEditorVisible)
                {
                    HideScriptEditor();  // 隐藏脚本编辑器，内部已调用ShowMainLayout
                }
                else
                {
                    ShowScriptEditor();  // 显示脚本编辑器，内部已调用HideMainLayout
                }
            }
            finally
            {
                _isTransitioning = false;
            }
        }

        // === Console Panel ===

        private static void OnConsoleClick(ulong widgetId)
        {
            if (_consoleDialogId != 0)
            {
                UI.DialogShow(_consoleDialogId);
                return;
            }

            ulong rootId = UI.GetRootId();
            // 逻辑坐标下窗口约 853x480（1280x720 / DPI 1.5），对话框不能超过该范围。
            float dialogWidth = 680f;
            float dialogHeight = 360f;

            _consoleDialogId = UI.CreateDialog(rootId, "Console", dialogWidth, dialogHeight);
            UI.DialogSetOnResult(_consoleDialogId, _consoleDialogResultCallback);

            ulong contentId = UI.CreateVStack(_consoleDialogId, 8f);
            UI.CreateLabel(contentId, dialogWidth - 50f, 24f,
                "日志（打开期间每 30 帧自动刷新；Warn/Error 同时进入测试报告）:");

            ulong filterRow = UI.CreateHStack(contentId, 8f);
            _consoleLevelDropdownId = UI.CreateDropdown(filterRow, 120f, 26f);
            UI.DropdownSetOptions(_consoleLevelDropdownId, new string[] { "All", "Info", "Warn+", "Error+" });
            UI.DropdownSetSelected(_consoleLevelDropdownId, 2);
            UI.DropdownSetOnSelect(_consoleLevelDropdownId, _consoleLevelSelectCallback);

            _consoleSearchInputId = UI.CreateInputField(filterRow, 220f, 26f);
            UI.InputFieldSetPlaceholder(_consoleSearchInputId, "搜索模块/消息...");
            UI.InputFieldSetOnChange(_consoleSearchInputId, _consoleSearchChangeCallback);

            _consoleRefreshBtnId = UI.CreateButton(filterRow, 80f, 26f, "刷新");
            UI.SetOnClick(_consoleRefreshBtnId, _consoleRefreshCallback);

            _consoleJumpBtnId = UI.CreateButton(filterRow, 90f, 26f, "跳转源码");
            UI.SetOnClick(_consoleJumpBtnId, _consoleJumpCallback);

            _consoleTextEditId = UI.CreateTextEdit(contentId, dialogWidth - 50f, 250f);
            RefreshConsoleText();

            UI.DialogSetContent(_consoleDialogId, contentId);
            UI.DialogAddButton(_consoleDialogId, "Close", 0);
            UI.DialogShow(_consoleDialogId);
        }

        private static void RefreshConsoleText()
        {
            if (_consoleTextEditId == 0) return;
            string logs = TestTelemetry.GetRecentLogs(300, _consoleLevelFilter, _consoleSearchQuery);
            UI.TextEditSetText(_consoleTextEditId, logs);
        }

        private static void OnConsoleRefresh(ulong widgetId)
        {
            RefreshConsoleText();
        }

        private static void OnConsoleLevelSelect(ulong widgetId, ulong index)
        {
            string[] levels = new string[] { "All", "Info", "Warn+", "Error+" };
            _consoleLevelFilter = index < (ulong)levels.Length ? levels[index] : "All";
            RefreshConsoleText();
        }

        private static void OnConsoleJumpToSource(ulong widgetId)
        {
            string sourceFile;
            int sourceLine;
            if (!TestTelemetry.GetLastErrorLocation(out sourceFile, out sourceLine))
            {
                if (_statusItem != null) _statusItem.Text = "没有可跳转的错误日志";
                return;
            }
            if (!File.Exists(sourceFile))
            {
                if (_statusItem != null) _statusItem.Text = "错误源文件不存在: " + sourceFile;
                return;
            }
            LoadFileToEditor(sourceFile);
            if (_scriptTextEditId != 0 && sourceLine > 0)
            {
                UI.TextEditSetCursorLine(_scriptTextEditId, (uint)sourceLine);
            }
            if (_statusItem != null)
            {
                _statusItem.Text = "已跳转: " + Path.GetFileName(sourceFile) + ":" + sourceLine;
            }
            UI.DialogHide(_consoleDialogId);
        }

        private static void OnConsoleSearchChange(ulong widgetId, string text)
        {
            _consoleSearchQuery = text ?? "";
            RefreshConsoleText();
        }

        /// <summary>Console 打开时每 30 帧刷新一次，避免每帧重建 TextEdit 文本。</summary>
        private static void RefreshConsoleIfOpen()
        {
            if (_consoleDialogId == 0 || _consoleTextEditId == 0) return;
            _consoleRefreshFrame++;
            if ((_consoleRefreshFrame % 30) == 0)
            {
                RefreshConsoleText();
            }
        }

        private static void OnConsoleDialogResult(ulong dialogId, int result)
        {
            UI.DialogHide(_consoleDialogId);
            _consoleDialogId = 0;
            _consoleTextEditId = 0;
            _consoleLevelDropdownId = 0;
            _consoleSearchInputId = 0;
            _consoleRefreshBtnId = 0;
            _consoleRefreshFrame = 0;
        }

        private static void OpenInExplorer(ulong widgetId)
        {
            try
            {
                Process.Start("explorer.exe", _currentDirectory);
            }
            catch (Exception ex)
            {
                Log.Error("Editor", ex.Message);
            }
        }

        private static void OnBackClick(ulong widgetId)
        {
            var parent = Directory.GetParent(_currentDirectory);
            if (parent != null)
            {
                _currentDirectory = parent.FullName;
                RefreshDirectoryTree();
            }
        }
        
        private static void OnDirectoryClick(ulong widgetId)
        {
            if (_dirItemPaths.TryGetValue(widgetId, out string path))
            {
                _currentDirectory = path;
                RefreshDirectoryTree();
            }
        }
        
        private static void OnFileClick(ulong widgetId)
        {
            if (_fileItemPaths.TryGetValue(widgetId, out string path))
            {
                LoadFileToEditor(path);
            }
        }
        
        private static void LoadFileToEditor(string filePath)
        {
            try
            {
                if (!CanLeaveScript()) return;
                string content = File.ReadAllText(filePath);
                string fileName = Path.GetFileName(filePath);
                
                if (!_scriptEditorVisible)
                {
                    // Use ShowScriptEditor() to toggle visibility (no destroy/recreate)
                    ShowScriptEditor();
                }
                
                if (_scriptTextEditId != 0)
                {
                    UI.TextEditSetText(_scriptTextEditId, content);
                    _scriptFilePath = Path.GetFullPath(filePath);
                    _scriptLoadedText = UI.TextEditGetText(_scriptTextEditId);
                    _scriptDiskText = content;
                    
                    if (_scriptEditorLabel != null)
                    {
                        _scriptEditorLabel.Text = "脚本编辑器 · " + fileName;
                    }
                }
                else
                {
                    Log.Error("Editor", "TextEdit id为0");
                }
            }
            catch (Exception ex)
            {
                Log.Error("Editor", $"loading file: {ex.Message}\n{ex.StackTrace}");
            }
        }

        // === Script Event Handlers ===

        // 共用脚本清单。项目树、资产页和编辑器目录分别保留自己的行 ID，
        // 切换面板时重建目录不会清除另两处的文件绑定。
        private static void RefreshScriptFiles(ulong tree, ulong parent,
            Dictionary<ulong, string> nodes, string query)
        {
            if (tree == 0 || parent == 0) return;
            foreach (ulong node in nodes.Keys)
                UI.TreeViewRemoveNode(tree, node);
            nodes.Clear();

            var files = new List<string>(_scriptFiles);
            files.Sort(StringComparer.OrdinalIgnoreCase);
            foreach (string file in files)
            {
                if (!string.IsNullOrEmpty(query) && file.IndexOf(query, StringComparison.OrdinalIgnoreCase) < 0)
                    continue;
                ulong id = UI.TreeViewAddNode(tree, parent, file, 0, false);
                if (id == 0) continue;
                UI.TreeNodeSetIcon(id, IconId.File);
                nodes[id] = Path.Combine(ProjectScripts, file);
            }
        }

        private static void ScanScripts()
        {
            _availableScripts.Clear();
            _scriptFiles.Clear();
            foreach (var type in _scriptTypeRegistry.Keys)
            {
                if (_compiledProject == ProjectRoot || type == "RotatingEntity" || type == "RotationScript")
                    _availableScripts.Add(type + ".cs");
            }
            _availableScripts.Sort(StringComparer.Ordinal);
            
            try
            {
                if (Directory.Exists(ProjectScripts))
                {
                    string[] files = Directory.GetFiles(ProjectScripts, "*.cs");
                    foreach (string file in files)
                    {
                        string fileName = Path.GetFileName(file);
                        if (fileName != "UI.cs" && fileName != "DFX.cs" && fileName != "EditorScript.cs")
                        {
                            _scriptFiles.Add(fileName);
                        }
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("Editor", $"扫描scripts目录失败: {ex.Message}");
            }
        }

        private static void OnScriptDropdownSelect(ulong widgetId, ulong index)
        {
            _selectedScriptIndex = (int)index;
        }
        
        private static void OnAddScriptClick(ulong widgetId)
        {
            // Legacy alias - now delegates to OnBindScriptClick
            OnBindScriptClick(widgetId);
        }
        
        private static void OnBindScriptClick(ulong widgetId)
        {
            if (!CanChangeDocument() || _selectedEntityId == 0) return;
            if (_selectedScriptIndex < 0 || _selectedScriptIndex >= _availableScripts.Count)
            {
                _statusItem.Text = "请先编译并选择有效的脚本类型";
                return;
            }
            string scriptName = _availableScripts[_selectedScriptIndex];
            string scriptPath = "scripts/" + scriptName;
            string className = Path.GetFileNameWithoutExtension(scriptName);
            if (!_scriptTypeRegistry.TryGetValue(className, out Type scriptType)) return;

            // 重复绑定检查
            int existingCount = _gameScene.GetScriptBindingCount(_selectedEntityId);
            for (int i = 0; i < existingCount; i++)
            {
                if (_gameScene.GetScriptBindingInfo(_selectedEntityId, i).ClassName == className)
                {
                    _statusItem.Text = className + " 已绑定到此实体";
                    return;
                }
            }

            const BindingFlags flags = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
            IntPtr instance;
            try
            {
                var setScene = scriptType.GetMethod("SetScenePtr", flags, null, new[] { typeof(IntPtr) }, null);
                if (setScene != null) setScene.Invoke(null, new object[] { _gameScene.ScenePtr });
                instance = (IntPtr)scriptType.GetMethod("CreateInstance", flags, null, Type.EmptyTypes, null).Invoke(null, null);
                if (instance == IntPtr.Zero) throw new InvalidOperationException("实例 ID 为 0");
            }
            catch (Exception ex)
            {
                _statusItem.Text = className + " 实例化失败";
                Log.Error("Editor", _statusItem.Text + " " + ex);
                return;
            }
            CaptureUndoSnapshot("绑定脚本 " + className);
            _gameScene.AttachScriptBinding(_selectedEntityId, scriptPath, className);
            if (_gameScene.GetScriptBindingCount(_selectedEntityId) != existingCount + 1)
            {
                scriptType.GetMethod("DestroyInstance", flags).Invoke(null, new object[] { instance });
                _statusItem.Text = "无法添加脚本绑定";
                return;
            }
            UI.SceneSetScriptBindingInstanceId(_gameScene.ScenePtr, _selectedEntityId,
                (ulong)existingCount, (ulong)instance.ToInt64());

            _propertiesDirty = true;
            _lastScriptBindingCount = -1;
            UpdatePropertiesPanel(_selectedEntityId);

            if (_statusItem != null)
            {
                _statusItem.Text = "已绑定 " + className;
            }
            Log.Info("Editor", "脚本绑定成功: entity=" + _selectedEntityId + ", className=" + className);

            // 只有 .cs 被修改过才需要重新编译；普通绑定即时生效。
            if (_sourceFilesModified)
            {
                SaveAllScriptPropertyValues();
                UI.TriggerHotReload();
            }
            return;
        }
        
        private static void OnRemoveScriptClick(ulong widgetId)
        {
            // Bug4 fix: 重置pending bind防止冲突
            _pendingBindEntityId = 0;
            
            if (_selectedEntityId == 0 || _gameScene == null)
            {
                Log.Error("Editor", "未选中Entity!");
                return;
            }
            
            if (_removeScriptBtnIndices.TryGetValue(widgetId, out int index))
            {
                CaptureUndoSnapshot("解绑脚本");
                // 销毁C#脚本实例（如果已注册且有有效instance_id）
                var info = _gameScene.GetScriptBindingInfo(_selectedEntityId, index);
                if (_scriptTypeRegistry.TryGetValue(info.ClassName, out Type scriptType))
                {
                    ulong instanceId = UI.SceneGetScriptBindingInstanceId(_gameScene.ScenePtr, _selectedEntityId, (ulong)index);
                    if (instanceId != 0)
                    {
                        try
                        {
                            IntPtr instancePtr = new IntPtr((long)instanceId);
                            
                            MethodInfo destroyMethod = scriptType.GetMethod("DestroyInstance",
                                BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                            if (destroyMethod != null)
                            {
                                destroyMethod.Invoke(null, new object[] { instancePtr });
                                Log.Info("Editor", "脚本实例销毁: className=" + info.ClassName + ", instanceId=" + instanceId);
                            }
                        }
                        catch (Exception ex)
                        {
                            Log.Error("Editor", "脚本实例销毁失败: className=" + info.ClassName + ", instanceId=" + instanceId + ", 错误=" + ex.Message);
                        }
                    }
                }
                
                _gameScene.RemoveScriptBinding(_selectedEntityId, index);
                
                // 强制刷新属性面板 — 必须设_propertiesDirty=true才能绕过UpdatePropertiesPanel自身的缓存检查
                _propertiesDirty = true;
                _lastScriptBindingCount = -1;
                UpdatePropertiesPanel(_selectedEntityId);
            }
        }
        
        // === 热重载属性值保存/恢复机制 ===

        // 面板只显示当前选中实体。按实际的场景绑定取值，不能用旧面板或实例 ID 恢复。
        private static ScriptValues CaptureScriptValues()
        {
            var values = new ScriptValues();
            if (_gameScene == null) return values;
            var fields = new Dictionary<Type, ScriptPropertyDescriptor[]>();
            int count = _gameScene.GetEntityCount();
            for (int i = 0; i < count; i++)
            {
                ulong entity = _gameScene.GetEntityId(i);
                int bindings = _gameScene.GetScriptBindingCount(entity);
                for (int b = 0; b < bindings; b++)
                {
                    ulong id = UI.SceneGetScriptBindingInstanceId(_gameScene.ScenePtr, entity, (ulong)b);
                    if (id == 0) continue;
                    string name = _gameScene.GetScriptBindingInfo(entity, b).ClassName;
                    Type type;
                    if (!_scriptTypeRegistry.TryGetValue(name, out type) || type == null) continue;
                    ScriptPropertyDescriptor[] properties;
                    if (!fields.TryGetValue(type, out properties))
                    {
                        properties = HezhouScripts.ScriptEntityHelper.ReflectProperties(type);
                        fields.Add(type, properties);
                    }
                    foreach (var property in properties)
                    {
                        if (property.Type != 0) continue;
                        float value = HezhouScripts.ScriptEntityHelper.GetFieldValue(
                            new IntPtr((long)id), property.Name, type);
                        values[Tuple.Create(entity, b, name, property.Name)] = value;
                    }
                }
            }
            return values;
        }

        // MonoUIExecutor 卸载程序集时保留 AppDomain。只在域内交接系统类型，
        // 避免旧程序集对象、文件系统权限、语言环境与其他编辑器进程的影响。
        private const string ReloadValuesKey = "Hezhou.Editor.ExposedFields.v1";

        private static void SaveAllScriptPropertyValues()
        {
            AppDomain.CurrentDomain.SetData(ReloadValuesKey, CaptureScriptValues());
        }

        private static void RecreateAllScriptInstances(ScriptValues values = null, bool reloaded = false)
        {
            if (_gameScene == null) return;

            int entityCount = _gameScene.GetEntityCount();

            for (int e = 0; e < entityCount; e++)
            {
                ulong eid = _gameScene.GetEntityId(e);
                int bindingCount = _gameScene.GetScriptBindingCount(eid);

                for (int b = 0; b < bindingCount; b++)
                {
                    ulong instId = UI.SceneGetScriptBindingInstanceId(_gameScene.ScenePtr, eid, (ulong)b);
                    if (instId != 0) continue; // 已有实例，跳过

                    var info = _gameScene.GetScriptBindingInfo(eid, b);
                    if (!_scriptTypeRegistry.TryGetValue(info.ClassName, out Type scriptType)) continue;

                    // 设置Scene指针
                    MethodInfo setScenePtrMethod = scriptType.GetMethod("SetScenePtr",
                        BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                    if (setScenePtrMethod != null)
                    {
                        setScenePtrMethod.Invoke(null, new object[] { _gameScene.ScenePtr });
                    }

                    // 创建实例
                    MethodInfo createInstanceMethod = scriptType.GetMethod("CreateInstance",
                        BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                    if (createInstanceMethod != null)
                    {
                        IntPtr instancePtr = (IntPtr)createInstanceMethod.Invoke(null, null);
                        ulong newInstanceId = (ulong)instancePtr.ToInt64();

                        UI.SceneSetScriptBindingInstanceId(_gameScene.ScenePtr, eid, (ulong)b, newInstanceId);

                        // 用.cs文件Initial值初始化实例字段（绕过Mono缓存导致的旧DLL默认值）
                        ScriptPropertyDescriptor[] initDescs = HezhouScripts.ScriptEntityHelper.ReflectProperties(scriptType);
                        for (int id = 0; id < initDescs.Length; id++)
                        {
                            ExposeConfigValues csCfg = ReadExposeConfigFromCsFile(info.ClassName, initDescs[id].Name);
                            var field = initDescs[id];
                            float value = csCfg.HasInitial ? csCfg.Initial : field.Initial;
                            float previous;
                            if (values != null && values.TryGetValue(
                                Tuple.Create(eid, b, info.ClassName, field.Name), out previous))
                            {
                                value = previous;
                                if (reloaded)
                                {
                                    float min = csCfg.HasMin ? csCfg.Min : field.Min;
                                    float max = csCfg.HasMax ? csCfg.Max : field.Max;
                                    if (min <= max) value = Math.Max(min, Math.Min(max, value));
                                }
                            }
                            HezhouScripts.ScriptEntityHelper.SetFieldValue(instancePtr, field.Name, value, scriptType);
                        }

                        Log.Info("Editor", "重建实例: className=" + info.ClassName + ", entityId=" + eid + ", bindingIndex=" + b + ", instanceId=" + newInstanceId);
                    }
                }
            }
        }

        private static void RestoreAllScriptPropertyValues()
        {
            var domain = AppDomain.CurrentDomain;
            var values = domain.GetData(ReloadValuesKey) as ScriptValues;
            domain.SetData(ReloadValuesKey, null);
            _isRestoringPropertyValues = true;
            try
            {
                RecreateAllScriptInstances(values, true);
                _lastScriptBindingCount = -1;
                _propertiesDirty = true;
            }
            finally
            {
                _isRestoringPropertyValues = false;
            }
        }

        private static void OnHotReloadComplete()
        {
            Log.Info("Editor", "[OnHotReloadComplete] _gameScene=" + (_gameScene != null ? "ptr=" + _gameScene.ScenePtr.ToInt64() + ",entityCount=" + _gameScene.GetEntityCount() : "null") + ", _pendingBindEntityId=" + _pendingBindEntityId + ", _selectedEntityId=" + _selectedEntityId);
            RefreshProjectScripts();

            RestoreAllScriptPropertyValues();

            // Bug4 fix: 如果有pending bind，在hot reload完成后执行绑定
            if (_pendingBindEntityId != 0)
            {
                _selectedEntityId = _pendingBindEntityId;
                _selectedScriptIndex = _pendingBindScriptIndex;
                
                if (_availableScripts.Count == 0 || _selectedScriptIndex >= _availableScripts.Count)
                {
                    Log.Error("Editor", "Hot reload后绑定失败: 无可用脚本!");
                    _pendingBindEntityId = 0;
                    _pendingBindScriptIndex = -1;
                    _sourceFilesModified = false;
                    if (_statusItem != null)
                    {
                        _statusItem.Text = "状态: 热更新后绑定失败";
                    }
                    return;
                }
                
                string scriptName = _availableScripts[_selectedScriptIndex];
                string scriptPath = "scripts/" + scriptName;
                string className = Path.GetFileNameWithoutExtension(scriptName);
                
                // Bug3 fix: 重复绑定检查 — 与正常流程(line 1381-1393)逻辑一致
                int existingCount = _gameScene.GetScriptBindingCount(_selectedEntityId);
                for (int j = 0; j < existingCount; j++)
                {
                    var existingInfo = _gameScene.GetScriptBindingInfo(_selectedEntityId, j);
                    if (existingInfo.ClassName == className)
                    {
                        Log.Info("Editor", "重复绑定(hot reload): entity=" + _selectedEntityId + " 已绑定 " + className + "，跳过");
                        if (_statusItem != null)
                        {
                            _statusItem.Text = className + " 已绑定到此实体";
                        }
                        _pendingBindEntityId = 0;
                        _pendingBindScriptIndex = -1;
                        _sourceFilesModified = false;
                        return;
                    }
                }
                
                // 1) Rust侧创建ScriptBinding(instance_id=0)
                _gameScene.AttachScriptBinding(_selectedEntityId, scriptPath, className);
                
                // 2) 如果脚本类型在注册表中，创建C#实例并更新instance_id
                if (_scriptTypeRegistry.TryGetValue(className, out Type scriptType))
                {
                    MethodInfo setScenePtrMethod = scriptType.GetMethod("SetScenePtr",
                        BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                    if (setScenePtrMethod != null)
                    {
                        setScenePtrMethod.Invoke(null, new object[] { _gameScene.ScenePtr });
                    }
                    
                    MethodInfo createInstanceMethod = scriptType.GetMethod("CreateInstance",
                        BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                    if (createInstanceMethod != null)
                    {
                        IntPtr instancePtr = (IntPtr)createInstanceMethod.Invoke(null, null);
                        ulong instanceId = (ulong)instancePtr.ToInt64();
                        
                        int bindingIndex = _gameScene.GetScriptBindingCount(_selectedEntityId) - 1;
                        UI.SceneSetScriptBindingInstanceId(_gameScene.ScenePtr, _selectedEntityId, (ulong)bindingIndex, instanceId);
                        
                        Log.Info("Editor", "Hot reload后脚本实例创建: className=" + className + ", instanceId=" + instanceId + ", bindingIndex=" + bindingIndex);
                    }
                }
                
                // 重置pending状态
                _pendingBindEntityId = 0;
                _pendingBindScriptIndex = -1;
                _sourceFilesModified = false;
                
                // 强制刷新属性面板
                _propertiesDirty = true;
                _lastScriptBindingCount = -1;
                UpdatePropertiesPanel(_selectedEntityId);
                
                if (_statusItem != null)
                {
                    _statusItem.Text = "状态: 就绪 (脚本已热更新并绑定)";
                }
                return;
            }
            
            // 热重载会重建 C# assembly，_selectedEntityId 静态字段被清零；
            // 从 Rust Scene 恢复当前选中项，否则新绑定行不会重建。
            _propertiesDirty = true;
            _lastScriptBindingCount = -1;

            ulong selectedAfterReload = UI.SceneGetFirstSelectedEntityId(_gameScene.ScenePtr);
            if (selectedAfterReload != 0)
            {
                _selectedEntityId = selectedAfterReload;
                _selectedEntityIds.Clear();
                _selectedEntityIds.Add(selectedAfterReload);
                UpdatePropertiesPanel(selectedAfterReload);
            }
            
            if (_statusItem != null)
            {
                _statusItem.Text = "状态: 就绪";
            }
        }
        
        private static void OnTabSelect(ulong widgetId, ulong index)
        {
            string[] tabNames = { "对象", "变换", "渲染", "脚本", "物理", "纹理" };
            string tabName = ((int)index < tabNames.Length) ? tabNames[(int)index] : "未知";
            _statusItem.Text = "属性页: " + tabName;
            SaveDockLayout();
        }
        
        // === Pipeline Selection Handler ===
        
        private static void OnPipelineSelected(ulong widgetId, ulong index)
        {
            if ((int)index < 0 || (int)index >= _pipelineNames.Length) return;
            string selectedPipeline = _pipelineNames[(int)index];
            
            // 切换管线
            bool success = UI.SwitchPipeline(selectedPipeline);
            if (success)
            {
                _currentPipeline = selectedPipeline;
                Log.Info("Editor", "管线切换成功: " + selectedPipeline);
            }
            else
            {
                Log.Warn("Editor", "管线切换失败: " + selectedPipeline);
            }
        }
        
        private static void OnNewScriptClick(ulong widgetId)
        {
            if (!CanLeaveScript()) return;
            ResetScriptDocument();
            ShowScriptEditor();
        }

        private static void OnHotReloadClick(ulong widgetId)
        {
            if (!CanChangeDocument()) return;
            if (_statusItem != null)
            {
                _statusItem.Text = "正在保存脚本...";
            }
            
            if (_scriptTextEditId != 0)
            {
                try
                {
                    if (!SaveScriptDocument()) return;
                    UI.SetStatusText("正在热更新脚本...");
                    SaveAllScriptPropertyValues();
                    UI.TriggerHotReload();
                }
                catch (Exception ex)
                {
                    Log.Error("Editor", $"保存脚本失败: {ex.Message}");
                    if (_statusItem != null)
                    {
                        _statusItem.Text = $"保存失败: {ex.Message}";
                    }
                }
            }
            else
            {
                Log.Error("Editor", "TextEdit未创建");
                if (_statusItem != null)
                {
                    _statusItem.Text = "错误: 编辑器未初始化";
                }
            }
        }

        // === Delete Entity Confirmation Dialog ===

        private static void ShowDeleteConfirmDialog()
        {
            if (_deleteConfirmDialogId != 0 || _gameScene == null
                || _gameScene.GetGameState() != GameState.Editing) return;

            ulong[] targets = GetSelectedEntityIdsForEdit().ToArray();
            if (targets.Length == 0) return;
            const float width = 370f;
            ulong dialog = UI.CreateDialog(UI.GetRootId(), "删除实体", width, 170f);
            if (dialog == 0) return;
            _deleteConfirmDialogId = dialog;
            _deleteTargets = targets;
            UI.DialogSetOnResult(dialog, _deleteConfirmDialogResultCallback);
            ulong content = UI.CreateVStack(dialog, 4f);
            string first = UI.SceneGetEntityName(_gameScene.ScenePtr, targets[0]);
            string prompt = targets.Length == 1
                ? "确定删除以下实体吗？"
                : "确定删除以下实体及其余 " + (targets.Length - 1) + " 个选中实体吗？";
            UI.CreateLabel(content, width - 40f, 26f, prompt);
            UI.CreateLabel(content, width - 40f, 26f, "#" + targets[0] + "   " + first);
            UI.DialogSetContent(dialog, content);
            UI.DialogAddButton(dialog, "删除", 1);
            UI.DialogAddButton(dialog, "取消", 0);
            UI.DialogShow(dialog);
        }

        // 所有场景替换路径都会取消旧对话框，避免跨场景复用同一数字 ID。
        private static void CancelPendingDelete()
        {
            if (_deleteConfirmDialogId == 0) return;
            ulong dialog = _deleteConfirmDialogId;
            _deleteConfirmDialogId = 0;
            _deleteTargets = null;
            UI.DialogHide(dialog);
            UI.RemoveWidget(dialog);
        }

        private static void OnDeleteConfirmDialogResult(ulong dialogId, int result)
        {
            if (dialogId == 0 || dialogId != _deleteConfirmDialogId) return;
            ulong[] targets = _deleteTargets;
            CancelPendingDelete();
            if (result != 1 || _gameScene == null || _gameScene.GetGameState() != GameState.Editing) return;

            var live = new HashSet<ulong>(_gameScene.EntityIds());
            foreach (ulong id in targets)
            {
                if (id == 0 || !live.Remove(id))
                {
                    if (_statusItem != null) _statusItem.Text = "目标对象已变化，请重新选择";
                    return;
                }
            }
            string snapshot = UI.SceneSnapshotJson(_gameScene.ScenePtr);
            if (string.IsNullOrEmpty(snapshot))
            {
                if (_statusItem != null) _statusItem.Text = "无法保存撤销记录，已取消删除";
                return;
            }
            PushUndoSnapshot(snapshot, "删除实体");
            ReleaseScriptInstances(targets);
            foreach (ulong id in targets) _gameScene.RemoveEntity(id);
            _gameScene.ClearSelection();
            ClearPropertiesPanel();
            RefreshEntityTree();
            _propertiesDirty = true;
            if (_gameScene.GetEntityCount() != live.Count)
            {
                RecreateAllScriptInstances();
                if (_statusItem != null) _statusItem.Text = "删除未完成，可以撤销";
                Log.Warn("Editor", "删除后的实体数量与预期不一致");
                return;
            }
            if (_statusItem != null) _statusItem.Text = "已删除 " + targets.Length + " 个实体";
            Log.Info("Editor", "删除Entity数量: " + targets.Length);
        }

        // === Pause/Resume Handler ===

        private static void OnPauseClick(ulong widgetId)
        {
            if (_gameScene == null) return;
            
            var currentState = _gameScene.GetGameState();
            
            if (currentState == GameState.Running)
            {
                // Running → Paused
                if (_voxelActive) ResetVoxelInput();
                _gameScene.SetGameState(GameState.Paused);
                UI.SetRendererGameState(2);
                UI.SetText(_pauseButtonId, "继续");
                UI.ButtonSetIcon(_pauseButtonId, IconId.Play);
                UI.ThemeSetBackground(_previewWindowId, ThemeRole.Success);
                _statusItem.Text = "状态: 已暂停";
                Log.Info("Editor", "Pause: Running → Paused");
            }
            else if (currentState == GameState.Paused)
            {
                // Paused → Running
                _gameScene.SetGameState(GameState.Running);
                UI.SetRendererGameState(1);
                UI.SetText(_pauseButtonId, "暂停");
                UI.ButtonSetIcon(_pauseButtonId, IconId.Pause);
                UI.ThemeSetBackground(_previewWindowId, ThemeRole.SelectionBg);
                _statusItem.Text = "状态: 运行中";
                Log.Info("Editor", "Pause: Paused → Running");
            }
        }

        // === Menu Action Handlers ===

        /// <summary>
        /// 清空当前场景并创建默认的 Cube + Plane + DirectionalLight。
        /// 菜单“新建场景”和 Ctrl+N 共用该逻辑。
        /// </summary>
        private static void NewScene()
        {
            if (!CanChangeDocument()) return;
            string old = UI.SceneSnapshotJson(_gameScene.ScenePtr);
            if (string.IsNullOrEmpty(old))
            {
                if (_statusItem != null) _statusItem.Text = "无法备份当前场景，新建已取消";
                return;
            }

            string newSlot = null;
            if (Project.IsLoaded())
            {
                string root = Project.GetPath();
                if (string.IsNullOrEmpty(root)) return;
                string folder = Path.Combine(ProjectAssets, "scenes");
                var used = new HashSet<string>(UI.SceneManagerNames(), StringComparer.OrdinalIgnoreCase);
                int number = 1;
                do
                {
                    string file = number == 1 ? "Untitled.scene" : "Untitled-" + number + ".scene";
                    newSlot = Path.Combine(folder, file).Replace(Path.DirectorySeparatorChar, '/');
                    number++;
                } while (used.Contains(newSlot) || File.Exists(newSlot) || Directory.Exists(newSlot));
                if (UI.SceneManagerSaveCurrent(newSlot) != 0)
                {
                    if (_statusItem != null) _statusItem.Text = "新场景创建失败，已保留当前场景";
                    return;
                }
            }

            var previous = new HistoryEntry(old, "新建场景");
            CleanupScriptInstancesBeforeSceneReplace();
            if (newSlot != null && UI.SceneManagerSwitch(newSlot) != 0)
            {
                UI.SceneManagerUnload(newSlot);
                RecreateAllScriptInstances(previous.Values);
                if (_statusItem != null) _statusItem.Text = "切换失败，已保留当前场景";
                return;
            }
            CommitUndoSnapshot(previous);
            ClearEntityNodes();
            _expandedEntityIds.Clear();
            _selectionAnchorEntityId = 0;
            ulong[] ids = _gameScene.EntityIds();
            for (int i = ids.Length - 1; i >= 0; i--) _gameScene.RemoveEntity(ids[i]);

            if (_pixelActive) {
                UI.PixelCommand("{\"op\":\"detach\"}", out _);
                RefreshPixelScene(false);
            }
            if (_voxelActive)
            {
                string ignored;
                UI.VoxelCommand("{\"op\":\"detach\"}", out ignored);
                RefreshVoxelScene(false);
            }
            PopulateStarterScene();
            RefreshEntityTree();

            _gameScene.ClearSelection();
            ClearPropertiesPanel();
            _selectedEntityId = 0;
            _propertiesDirty = true;
            _lastScriptBindingCount = -1;
            _statusItem.Text = "新建场景完成";
            Log.Info("Editor", "新建场景");
        }

        /// <summary>
        /// 保存当前工程；未加载工程时转为“另存为”。
        /// 菜单“保存场景”和 Ctrl+S 共用该逻辑。
        /// </summary>
        private static bool SaveCurrentProject()
        {
            if (_gameScene == null) return false;

            if (!CanChangeDocument()) return false;
            if (!Project.IsLoaded())
            {
                _statusItem.Text = "未加载项目，请选择另存为";
                Log.Info("Editor", "保存失败: 未加载项目");
                ShowSaveAsDialog();
                return false;
            }

            Project.SyncFromScene(_gameScene.ScenePtr);
            bool success = Project.Save();
            _statusItem.Text = success ? "项目已保存" : "保存失败";
            Log.Info("Editor", "保存场景: " + success);
            return success;
        }

        private static void OnFileMenuClick(ulong widgetId, int actionId)
        {
            UI.PopupMenuHide(_fileMenuId);
            if (actionId == 1)
            {
                NewScene();
            }
            else if (actionId == 2) OnNewScriptClick(0);
            else if (actionId == 4) OnNewProjectClick(0);
            else if (actionId == 3)
            {
                // 退出: no window close API available, show message
                _statusItem.Text = "请使用窗口关闭按钮退出";
                Log.Info("Editor", "退出请求（请关闭窗口）");
            }
        }
        
        private static void OnOpenMenuClick(ulong widgetId, int actionId)
        {
            UI.PopupMenuHide(_openMenuId);
            if (actionId == 1)
            {
                ShowSceneFileDialog(1);
            }
            else if (actionId == 2)
            {
                // 打开项目: show FileBrowser dialog, then Project.Load
                ShowOpenProjectDialog();
            }
            else if (actionId == 3) OnProjectTool(_projectModels);
        }
        
        private static void OnSaveMenuClick(ulong widgetId, int actionId)
        {
            UI.PopupMenuHide(_saveMenuId);
            if (actionId == 1)
            {
                SaveCurrentProject();
            }
            else if (actionId == 2)
            {
                if (!SaveScriptDocument() || !SaveCurrentProject()) return;
                _statusItem.Text = SaveBuildSettings() ? "全部已保存" : "场景已保存，构建设置保存失败";
            }
            else if (actionId == 3)
            {
                // 另存为: show FileBrowser to select save path, then Project.Save
                ShowSaveAsDialog();
            }
        }

        // === Open/Save Dialog Methods ===

        private static void ShowOpenProjectDialog()
        {
            if (!CanChangeDocument() || !CanLeaveScript()) return;
            ulong rootId = UI.GetRootId();
            float dialogWidth = 500f;
            float dialogHeight = 400f;
            
            _openProjectDialogId = UI.CreateDialog(rootId, "打开项目", dialogWidth, dialogHeight);
            UI.DialogSetOnResult(_openProjectDialogId, _openProjectDialogResultCallback);
            
            ulong contentId = UI.CreateVStack(_openProjectDialogId, 10f);
            UI.CreateLabel(contentId, dialogWidth - 40f, 30f, "选择项目目录:");
            _openProjectFileBrowserId = UI.CreateFileBrowser(contentId, 10f, 10f, dialogWidth - 60f, dialogHeight - 120f, ".");
            UI.FileBrowserSetFilter(_openProjectFileBrowserId, "*.json");
            UI.DialogSetContent(_openProjectDialogId, contentId);
            UI.DialogAddButton(_openProjectDialogId, "打开", 1);
            UI.DialogAddButton(_openProjectDialogId, "取消", 0);
            UI.DialogShow(_openProjectDialogId);
        }
        
        private static void OnOpenProjectDialogResult(ulong dialogId, int result)
        {
            UI.DialogHide(_openProjectDialogId);
            
            if (result == 1)
            {
                string selectedPath = GetBrowserSelectedOrCurrent(_openProjectFileBrowserId);
                if (!string.IsNullOrEmpty(selectedPath))
                {
                    // Project.Load 支持工程目录和直接传入 json 文件。
                    if (OpenProject(selectedPath))
                    {
                        _statusItem.Text = "项目加载成功: " + Project.GetName();
                        Log.Info("Editor", "打开项目: " + selectedPath);
                    }
                    else
                    {
                        _statusItem.Text = "项目加载失败";
                        Log.Error("Editor", "打开项目失败: " + selectedPath);
                    }
                }
            }
        }
        
        /// <summary>
        /// 工程/场景整体替换前，销毁所有已绑定的 C# 脚本实例。
        /// 否则旧 Entity 被 Rust Scene 清掉后，Mono 的 _instances 字典仍持有对象，
        /// 热重载/重新加载后会残留并继续被引用。
        /// </summary>
        private static void CleanupScriptInstancesBeforeSceneReplace()
        {
            if (_gameScene == null) return;

            CancelPendingDelete();
            CloseTreeMenu();
            ReleaseScriptInstances(_gameScene.EntityIds());
            ClearScriptBindingUI();
            AppDomain.CurrentDomain.SetData(ReloadValuesKey, null);
            _propertiesDirty = true;
        }

        private static bool DestroyScriptInstance(string className, ulong instanceId)
        {
            try
            {
                Type type;
                if (!_scriptTypeRegistry.TryGetValue(className, out type) || type == null)
                {
                    Log.Warn("Editor", "无法清理未注册脚本实例: " + className + ", id=" + instanceId);
                    return false;
                }
                var destroy = type.GetMethod("DestroyInstance",
                    BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic,
                    null, new[] { typeof(IntPtr) }, null);
                if (destroy == null) throw new MissingMethodException(className, "DestroyInstance");
                destroy.Invoke(null, new object[] { new IntPtr((long)instanceId) });
                return true;
            }
            catch (Exception ex)
            {
                Log.Error("Editor", "清理脚本实例失败: " + className + ", id=" + instanceId + ", " + ex.Message);
                return false;
            }
        }

        // MCP 已替换本机场景，只消费切换前存下的实例，不能再按旧实体 ID 寻址。
        private static void ReleaseRetiredScriptInstances()
        {
            string json;
            var released = new HashSet<Tuple<string, ulong>>();
            while (UI.VoxelCommand("{\"op\":\"take_retired_instance\"}", out json))
            {
                foreach (var row in RegistryRow.Read("{\"rows\":[" + json + "]}", "rows"))
                {
                    string name = row.Get("class_name");
                    ulong id;
                    if (ulong.TryParse(row.Get("instance_id"), out id) && id != 0 &&
                        released.Add(Tuple.Create(name, id)))
                        DestroyScriptInstance(name, id);
                }
            }
        }

        private static void ReleaseScriptInstances(ulong[] entities)
        {
            int destroyed = 0;
            int failed = 0;
            foreach (ulong eid in entities)
            {
                int bindingCount = _gameScene.GetScriptBindingCount(eid);

                for (int b = 0; b < bindingCount; b++)
                {
                    ulong instanceId = UI.SceneGetScriptBindingInstanceId(
                        _gameScene.ScenePtr, eid, (ulong)b);
                    if (instanceId == 0) continue;

                    var info = _gameScene.GetScriptBindingInfo(eid, b);
                    if (DestroyScriptInstance(info.ClassName, instanceId))
                    {
                        destroyed++;
                        UI.SceneSetScriptBindingInstanceId(_gameScene.ScenePtr, eid, (ulong)b, 0);
                    }
                    else failed++;
                }
            }

            if (destroyed != 0 || failed != 0)
                Log.Info("Editor", "清理脚本实例: destroyed=" + destroyed + ", failed=" + failed);
        }

        /// <summary>
        /// 工程/场景加载后重建实体树，并清理旧的选中态与属性面板。
        /// 加载会替换整个场景，旧的 entity id 已失效，不能继续保留在 UI 状态中。
        /// </summary>
        private static void RefreshSceneTreeAfterLoad(bool reloadProject = true, ScriptValues values = null)
        {
            if (_gameScene == null) return;
            CancelPendingDelete();
            DismissMenus();
            _selectionAnchorEntityId = 0;
            RecreateAllScriptInstances(values);

            // 0.3 Build Settings：工程/场景加载后自动重新读取项目级设置。
            if (reloadProject && _buildSettingFieldIds[0] != 0)
            {
                LoadBuildSettingsIntoFields();
            }
            // 0.4 包管理器：工程加载后刷新已安装列表。
            if (reloadProject && _packageRegistryContainerId != 0)
            {
                RefreshPackageTab();
            }
            // 0.4 声明式插件：工程加载后刷新插件启用状态。
            if (reloadProject && _pluginListContainerId != 0)
            {
                RefreshPluginTab();
            }

            _gameScene.ClearSelection();
            _selectedEntityId = 0;
            _lastPropertiesEntityId = 0;
            _propertiesDirty = true;
            _lastScriptBindingCount = -1;
            ClearPropertiesPanel();

            RefreshVoxelScene(reloadProject);

            // 按 parent/children 递归重建，保留父子层级。
            RefreshEntityTree();

            if (_projectItem != null) _projectItem.Text = ProjectStatus();
        }

        // === Undo / Redo (场景 JSON 快照) ===

        private static void ResetUndoHistory()
        {
            _undoSnapshots.Clear();
            _redoSnapshots.Clear();
            UpdateUndoRedoButtons();
        }

        private static void CaptureUndoSnapshot(string label = "编辑")
        {
            if (_isRestoringSnapshot || _playSnapshot != null || _gameScene == null) return;
            PushUndoSnapshot(UI.SceneSnapshotJson(_gameScene.ScenePtr), label);
        }

        // 易失败的操作先保存旧场景，写入成功后再提交，避免失败时丢失重做历史。
        private static void PushUndoSnapshot(string snapshot, string label)
        {
            if (_isRestoringSnapshot || _playSnapshot != null || string.IsNullOrEmpty(snapshot)) return;
            CommitUndoSnapshot(new HistoryEntry(snapshot, label));
        }

        private static void CommitUndoSnapshot(HistoryEntry entry)
        {
            if (_undoSnapshots.Count > 0 && _undoSnapshots[_undoSnapshots.Count - 1].SameScene(entry))
                return;
            _undoSnapshots.Add(entry);
            if (_undoSnapshots.Count > MAX_UNDO_SNAPSHOTS) _undoSnapshots.RemoveAt(0);
            _redoSnapshots.Clear();
            UpdateUndoRedoButtons();
        }

        private static void Undo() => MoveHistory(_undoSnapshots, _redoSnapshots, "撤销");
        private static void Redo() => MoveHistory(_redoSnapshots, _undoSnapshots, "重做");

        private static void MoveHistory(List<HistoryEntry> from, List<HistoryEntry> to, string action)
        {
            if (_gameScene == null || _playSnapshot != null || _agentPreview || _isRestoringSnapshot) return;
            if (from.Count == 0)
            {
                if (_statusItem != null) _statusItem.Text = "没有可" + action + "的操作";
                return;
            }
            HistoryEntry target = from[from.Count - 1];
            var current = new HistoryEntry(UI.SceneSnapshotJson(_gameScene.ScenePtr), target.Label);
            if (string.IsNullOrEmpty(current.Snapshot) || !RestoreSceneSnapshot(target, current.Values))
            {
                if (_statusItem != null) _statusItem.Text = action + "失败，已保留历史记录";
                return;
            }
            from.RemoveAt(from.Count - 1);
            to.Add(current);
            if (_statusItem != null) _statusItem.Text = "已" + action + " " + target.Label;
            UpdateUndoRedoButtons();
        }

        private static void OnUndoClick(ulong widgetId)
        {
            Undo();
        }

        private static void OnRedoClick(ulong widgetId)
        {
            Redo();
        }

        private static void UpdateUndoRedoButtons()
        {
            if (_undoButtonId != 0)
            {
                string text = _undoSnapshots.Count > 0
                    ? "撤销 " + _undoSnapshots.Count
                    : "撤销";
                UI.SetText(_undoButtonId, text);
            }
            if (_redoButtonId != 0)
            {
                string text = _redoSnapshots.Count > 0
                    ? "重做 " + _redoSnapshots.Count
                    : "重做";
                UI.SetText(_redoButtonId, text);
            }
        }

        private static bool RestoreSceneSnapshot(HistoryEntry entry, ScriptValues fallback = null)
        {
            if (_gameScene == null || string.IsNullOrEmpty(entry.Snapshot)) return false;
            ulong tab = _propsTabWidget == null ? 0 : _propsTabWidget.GetActive();
            _isRestoringSnapshot = true;
            try
            {
                CleanupScriptInstancesBeforeSceneReplace();
                if (!UI.SceneRestoreJson(_gameScene.ScenePtr, entry.Snapshot))
                {
                    RecreateAllScriptInstances(fallback);
                    return false;
                }

                UI.EditorSyncPbrMaterialsNow();
                RefreshSceneTreeAfterLoad(false, entry.Values);
                if (entry.Selection.Length != 0)
                {
                    var live = new HashSet<ulong>(_gameScene.EntityIds());
                    foreach (ulong id in entry.Selection)
                    {
                        if (id == 0 || !live.Contains(id)) continue;
                        if (_selectedEntityIds.Count == 0) _gameScene.SelectEntity(id);
                        else _gameScene.AddToSelection(id);
                        _selectedEntityIds.Add(id);
                    }
                    if (_selectedEntityIds.Count != 0)
                    {
                        _selectedEntityId = _selectedEntityIds.Contains(entry.Primary)
                            ? entry.Primary : _selectedEntityIds[_selectedEntityIds.Count - 1];
                        _selectionAnchorEntityId = live.Contains(entry.Anchor) ? entry.Anchor : _selectedEntityId;
                        UpdateSelectionStatus();
                        SyncEntityNodeSelection();
                        UpdatePropertiesPanel(_selectedEntityId);
                        if (_propsTabWidget != null && tab < _propsTabWidget.GetTabCount()) _propsTabWidget.SetActive(tab);
                    }
                }
                return true;
            }
            finally
            {
                _isRestoringSnapshot = false;
            }
        }

        // === Test Hooks (供 IntentTestRunner / 外部自动化调用，不属于运行时业务逻辑) ===

        public static int TestGetEntityCount()
        {
            return _gameScene != null ? _gameScene.GetEntityCount() : -1;
        }

        public static int TestGetGameState()
        {
            return _gameScene != null ? (int)_gameScene.GetGameState() : -1;
        }

        public static ulong TestGetSelectedEntityId()
        {
            return _selectedEntityId;
        }

        public static int TestGetSelectedCount()
        {
            return _selectedEntityIds.Count;
        }

        public static void TestShiftRangeSelect(ulong anchor, ulong target)
        {
            SelectEntityRange(anchor, target);
        }

        public static ulong TestCreateMeshEntity(int meshType)
        {
            if (_gameScene == null) return 0;

            CaptureUndoSnapshot();
            ulong entityId = _gameScene.CreateMeshEntity(meshType);
            if (entityId != 0)
            {
                string name = "IntentEntity_" + entityId;
                UI.SceneSetEntityName(_gameScene.ScenePtr, entityId, name);
                AddEntityToTree(entityId, name);
                SelectEntity(entityId);
            }
            return entityId;
        }

        public static bool TestSelectEntity(ulong entityId)
        {
            if (_gameScene == null || entityId == 0) return false;
            SelectEntity(entityId);
            return _selectedEntityId == entityId;
        }

        public static ulong TestBeginDelete(ulong contextTarget = 0)
        {
            if (contextTarget != 0)
            {
                if (!_entityNodeMap.TryGetValue(contextTarget, out ulong node)) return 0;
                OnTreeNodeRightClick(node, 50, 75);
                OnContextMenuClick(_contextMenuId, 0);
            }
            else ShowDeleteConfirmDialog();
            return _deleteConfirmDialogId;
        }

        public static void TestConfirmDelete(ulong dialog) => OnDeleteConfirmDialogResult(dialog, 1);

        public static bool TestDeleteSelectedEntity()
        {
            if (_gameScene == null || _selectedEntityId == 0) return false;
            int before = _gameScene.GetEntityCount();
            ulong dialog = TestBeginDelete();
            TestConfirmDelete(dialog);
            return _gameScene.GetEntityCount() < before;
        }

        public static void TestRecreateScriptInstances()
        {
            SaveAllScriptPropertyValues();
            ReleaseScriptInstances(_gameScene.EntityIds());
            ClearScriptBindingUI();
            RestoreAllScriptPropertyValues();
            if (_selectedEntityId != 0) UpdatePropertiesPanel(_selectedEntityId);
        }

        public static int TestUndoDepth() => _undoSnapshots.Count;
        public static void TestEscape() => OnKey(39, true, 0);

        public static bool TestSetGameState(int state)
        {
            if (_gameScene == null || state < 0 || state > 2) return false;
            int current = TestGetGameState();
            if (current != state)
            {
                if (state == 0 || current == 0) OnRunClick(0);
                if (state != 0 && TestGetGameState() != state) OnPauseClick(0);
            }
            return TestGetGameState() == state;
        }

        public static void TestExpandHierarchy()
        {
            if (_projectTreeViewId == 0) return;
            if (_scriptsNodeId != 0) UI.TreeViewCollapseNode(_projectTreeViewId, _scriptsNodeId);
            if (_entitiesNodeId != 0) UI.TreeViewExpandNode(_projectTreeViewId, _entitiesNodeId);
            foreach (var entry in _entityNodeMap)
            {
                UI.TreeViewExpandNode(_projectTreeViewId, entry.Value);
            }
        }

        public static void TestHierarchyDrop(ulong source, ulong target)
        {
            PerformHierarchyDrop(source, target);
        }

        public static bool TestSetParent(ulong entityId, ulong parentId)
        {
            if (_gameScene == null || entityId == 0) return false;
            _gameScene.SetParent(entityId, parentId);
            RefreshEntityTree();
            return _gameScene.GetParent(entityId) == parentId;
        }

        public static ulong TestGetParent(ulong entityId)
        {
            return _gameScene != null ? _gameScene.GetParent(entityId) : 0;
        }

        public static int TestGetChildCount(ulong parentId)
        {
            return _gameScene != null ? (int)_gameScene.GetChildCount(parentId) : -1;
        }

        public static void TestNewScene()
        {
            NewScene();
        }

        /// <summary>测试用：按脚本文件名绑定到当前选中实体，覆盖 UI 脚本列表路径。</summary>
        public static bool TestBindScript(string fileName)
        {
            if (_gameScene == null || _selectedEntityId == 0 || string.IsNullOrEmpty(fileName))
            {
                return false;
            }

            string className = Path.GetFileNameWithoutExtension(fileName);
            string scriptPath = "scripts/" + fileName;

            for (int i = 0; i < _availableScripts.Count; i++)
            {
                if (_availableScripts[i] == fileName)
                {
                    _selectedScriptIndex = i;
                    if (_scriptDropdownId != 0)
                    {
                        UI.DropdownSetSelected(_scriptDropdownId, (ulong)i);
                    }
                    break;
                }
            }

            int existing = _gameScene.GetScriptBindingCount(_selectedEntityId);
            for (int i = 0; i < existing; i++)
            {
                if (_gameScene.GetScriptBindingInfo(_selectedEntityId, i).ClassName == className)
                {
                    return true;
                }
            }

            CaptureUndoSnapshot("绑定脚本 " + className);
            _gameScene.AttachScriptBinding(_selectedEntityId, scriptPath, className);
            int bindingIndex = _gameScene.GetScriptBindingCount(_selectedEntityId) - 1;

            Type scriptType;
            if (_scriptTypeRegistry.TryGetValue(className, out scriptType) && scriptType != null)
            {
                MethodInfo setScenePtr = scriptType.GetMethod("SetScenePtr",
                    BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                if (setScenePtr != null) setScenePtr.Invoke(null, new object[] { _gameScene.ScenePtr });

                MethodInfo createInstance = scriptType.GetMethod("CreateInstance",
                    BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
                if (createInstance != null)
                {
                    IntPtr instancePtr = (IntPtr)createInstance.Invoke(null, null);
                    UI.SceneSetScriptBindingInstanceId(
                        _gameScene.ScenePtr,
                        _selectedEntityId,
                        (ulong)bindingIndex,
                        (ulong)instancePtr.ToInt64());
                }
            }

            _propertiesDirty = true;
            _lastScriptBindingCount = -1;
            UpdatePropertiesPanel(_selectedEntityId);
            return _gameScene.GetScriptBindingCount(_selectedEntityId) > 0;
        }

        public static string TestGetLastBindingClass()
        {
            if (_gameScene == null || _selectedEntityId == 0) return "";
            int count = _gameScene.GetScriptBindingCount(_selectedEntityId);
            if (count == 0) return "";
            return _gameScene.GetScriptBindingInfo(_selectedEntityId, count - 1).ClassName;
        }

        public static void TestCaptureUndo()
        {
            CaptureUndoSnapshot();
        }

        public static void TestUndo()
        {
            Undo();
        }

        public static void TestRedo()
        {
            Redo();
        }

        public static bool TestSetPosition(ulong entityId, float x, float y, float z)
        {
            if (_gameScene == null || entityId == 0) return false;
            return UI.EntitySetPropertyValueFloat3(_gameScene.ScenePtr, entityId, "position", x, y, z);
        }

        public static float[] TestGetPosition(ulong entityId)
        {
            float x = 0, y = 0, z = 0;
            if (_gameScene == null || entityId == 0) return new float[] { 0, 0, 0 };
            UI.EntityGetPropertyValueFloat3(_gameScene.ScenePtr, entityId, "position", out x, out y, out z);
            return new float[] { x, y, z };
        }

        public static string TestPositionField(int component)
        {
            foreach (var desc in _propertyDescriptors)
                if (desc.Name == "position") return UI.InputFieldGetText(desc.WidgetIds[component]);
            return "";
        }

        public static void TestToggleEntitySelection(ulong entityId)
        {
            ToggleEntitySelection(entityId);
        }

        public static int TestGetSelectionCount()
        {
            return _selectedEntityIds.Count;
        }

        /// <summary>通过真实属性编辑路径批量设置选中实体的 position.x。</summary>
        public static void TestBatchSetPositionX(float x)
        {
            HandleFloat3ComponentChange("position", 0, x.ToString(CultureInfo.InvariantCulture));
        }

        public static bool TestSelectSceneTabEntity(ulong entityId)
        {
            if (!_sceneEntityNodes.TryGetValue(entityId, out ulong sceneNode)
                || !_entityNodeMap.TryGetValue(entityId, out ulong projectNode)) return false;
            ulong previous = _assetTabWidget.GetActive();
            try
            {
                OnProjectTool(_projectScene);
                UI.TreeViewSetSelected(_assetSceneTreeId, sceneNode);
                OnTreeNodeSelect(sceneNode, UI.TreeNodeGetUserData(sceneNode));
                return _selectedEntityId == entityId
                    && UI.TreeViewGetSelected(_projectTreeViewId) == projectNode
                    && UI.TreeViewGetSelected(_assetSceneTreeId) == sceneNode;
            }
            finally
            {
                _assetTabWidget.SetActive(previous);
            }
        }

        public static string TestReadAssetScript(string fileName)
        {
            ulong previous = _assetTabWidget.GetActive();
            try
            {
                UI.TabWidgetSelectContent(_assetTabWidget.Id, _assetScriptTreeId);
                foreach (var entry in _assetScriptNodes)
                {
                    if (Path.GetFileName(entry.Value) != fileName) continue;
                    UI.TreeViewSetSelected(_assetScriptTreeId, entry.Key);
                    OnTreeNodeRightClick(entry.Key, 50, 75);
                    OnContextMenuClick(_contextMenuId, 0);
                    return _scriptEditorVisible ? UI.TextEditGetText(_scriptTextEditId) : "";
                }
                return "";
            }
            finally
            {
                HideScriptEditor();
                _assetTabWidget.SetActive(previous);
            }
        }

        public static void TestProjectAction() { OnProjectTool(_projectAction); }
        public static void TestProjectTab(bool scene) { OnProjectTool(scene ? _projectScene : _projectModels); }
        public static void TestToggleProjectScripts() { OnTreeNodeSelect(_scriptsNodeId, 0); }
        public static int TestProjectMatchCount() { return _entityNodeMap.Count + _projectScriptNodes.Count; }

        public static bool TestProjectScriptsExpanded()
        {
            return UI.TreeViewIsNodeExpanded(_projectTreeViewId, _scriptsNodeId);
        }

        public static void TestSetProjectSearch(string text)
        {
            _projectSearchQuery = text ?? "";
            if (_projectSearchInputId != 0) UI.InputFieldSetText(_projectSearchInputId, _projectSearchQuery);
            RefreshProjectSearch();
        }

        public static void TestClearSourceModifiedFlag()
        {
            _sourceFilesModified = false;
        }

        public static void TestSelectScript(string fileName)
        {
            for (int i = 0; i < _availableScripts.Count; i++)
            {
                if (_availableScripts[i] == fileName)
                {
                    _selectedScriptIndex = i;
                    if (_scriptDropdownId != 0)
                    {
                        UI.DropdownSetSelected(_scriptDropdownId, (ulong)i);
                    }
                    return;
                }
            }
        }

        public static void TestClickBindButton()
        {
            OnBindScriptClick(0);
        }

        public static void TestSetPropertyTab(ulong index)
        {
            if (_propsTabWidget != null)
            {
                _propsTabWidget.SetActive(index);
            }
        }

        public static bool TestOpenConsole()
        {
            OnConsoleClick(0);
            return _consoleDialogId != 0;
        }

        public static void TestCloseConsole()
        {
            if (_consoleDialogId != 0)
            {
                OnConsoleDialogResult(_consoleDialogId, 0);
            }
        }

        // === Script Toggle Handler ===

        private static void OnScriptToggleClick(ulong widgetId)
        {
            if (_selectedEntityId == 0 || _gameScene == null) return;
            
            if (_scriptToggleBtnIndices.TryGetValue(widgetId, out int scriptIndex))
            {
                var info = _gameScene.GetScriptBindingInfo(_selectedEntityId, scriptIndex);
                bool newEnabled = !info.Enabled;
                
                CaptureUndoSnapshot();
                _gameScene.SetScriptBindingEnabled(_selectedEntityId, scriptIndex, newEnabled);
                
                // Update button text and color
                if (newEnabled)
                {
                    UI.SetText(widgetId, "启用");
                    UI.ThemeSetBackground(widgetId, ThemeRole.Success);
                }
                else
                {
                    UI.SetText(widgetId, "停用");
                    UI.ThemeSetBackground(widgetId, ThemeRole.Danger);
                }
                
                _statusItem.Text = newEnabled ? "脚本已启用: " + info.ClassName : "脚本已禁用: " + info.ClassName;
            }
        }
        
        // === Script Property Change Handlers ===
        
        private static void OnScriptPropertyInputChange(ulong widgetId, string text)
        {
            if (!_scriptPropertyInfoMap.TryGetValue(widgetId, out ScriptPropertyInfo propInfo))
            {
                return;
            }
            
            Type scriptType;
            if (!_scriptTypeRegistry.TryGetValue(propInfo.ClassName, out scriptType))
            {
                return;
            }
            
            IntPtr instancePtr = new IntPtr(propInfo.InstanceId);
            
            if (!TryInspectorFloat(text, out float value))
            {
                // TryParse失败时恢复原值
                float currentValue = HezhouScripts.ScriptEntityHelper.GetFieldValue(instancePtr, propInfo.PropertyName, scriptType);
                UI.InputFieldSetText(widgetId, currentValue.ToString(CultureInfo.InvariantCulture));
                return;
            }
            
            // InputField修改只改runtime值，不触发.cs写回
            HezhouScripts.ScriptEntityHelper.SetFieldValue(instancePtr, propInfo.PropertyName, value, scriptType);
            // 更新_prevScriptPropertyValues — 防止下一帧SyncScriptPropertyValuesToUI重复设置InputField值
            _prevScriptPropertyValues[widgetId] = value;
            Log.Info("Editor", "脚本属性Input修改(runtime): " + propInfo.ClassName + "." + propInfo.PropertyName + "=" + value);
        }
        
        private static void SetScriptSliderValue(ScriptPropertyInfo info, float value)
        {
            UI.SliderSetValue(info.MainWidgetId, value);
            UI.SetText(info.ValueLabelId, "当前值  " + FormatPbrFloat(value));
        }

        private static void OnScriptPropertySliderChange(ulong widgetId, float value)
        {
            if (!_scriptPropertyInfoMap.TryGetValue(widgetId, out ScriptPropertyInfo propInfo))
            {
                return;
            }
            
            UI.SetText(propInfo.ValueLabelId, "当前值  " + FormatPbrFloat(value));
            // Slider拖动只修改runtime值，不触发.cs写回
            if (_scriptTypeRegistry.TryGetValue(propInfo.ClassName, out Type scriptType))
            {
                IntPtr instancePtr = new IntPtr(propInfo.InstanceId);
                HezhouScripts.ScriptEntityHelper.SetFieldValue(instancePtr, propInfo.PropertyName, value, scriptType);
                // 更新_prevScriptPropertyValues — 防止下一帧SyncScriptPropertyValuesToUI重复设置Slider值
                _prevScriptPropertyValues[widgetId] = value;
                Log.Info("Editor", "脚本属性Slider修改(runtime): " + propInfo.ClassName + "." + propInfo.PropertyName + "=" + value);
            }
        }
        
        // === 脚本属性配置参数(Min/Max/Step/Initial)修改回调 ===
        // 路由: widgetId → _scriptMinMaxInitialToMainWidgetMap → mainWidgetId → _scriptPropertyInfoMap
        // Task 4将增强: ModifyScriptSourceFile写回.cs + Slider范围/步长更新
        
        private static void OnScriptPropertyConfigInputChange(ulong widgetId, string text)
        {
            // Bug2 fix: Restore期间InputFieldSetText可能触发onChange，阻止写回.cs
            if (_isRestoringPropertyValues)
            {
                Log.Info("Editor", "[OnScriptPropertyConfigInputChange] BLOCKED by _isRestoringPropertyValues=true, widgetId=" + widgetId);
                return;
            }
            Log.Info("Editor", "[OnScriptPropertyConfigInputChange] widgetId=" + widgetId + ", text=" + text);

            // 查找对应的mainWidgetId（Min/Max/Step/Initial input → main slider/input映射）
            ulong mainWidgetId;
            if (!_scriptMinMaxInitialToMainWidgetMap.TryGetValue(widgetId, out mainWidgetId))
            {
                return;
            }
            
            // 查找属性信息
            ScriptPropertyInfo propInfo;
            if (!_scriptPropertyInfoMap.TryGetValue(mainWidgetId, out propInfo))
            {
                return;
            }
            
            // 确定是哪个配置参数
            string paramName = "";
            if (widgetId == propInfo.MinInputId) paramName = "Min";
            else if (widgetId == propInfo.MaxInputId) paramName = "Max";
            else if (widgetId == propInfo.StepInputId) paramName = "Step";
            else if (widgetId == propInfo.InitialInputId) paramName = "Initial";
            
            if (paramName == "")
            {
                return;
            }
            
            // TryParse失败时恢复原值
            if (!TryInspectorFloat(text, out float value))
            {
                // 恢复当前config值到InputField
                float currentConfigValue = 0.0f;
                if (paramName == "Min") currentConfigValue = propInfo.CurrentMin;
                else if (paramName == "Max") currentConfigValue = propInfo.CurrentMax;
                else if (paramName == "Step") currentConfigValue = propInfo.CurrentStep;
                else if (paramName == "Initial") currentConfigValue = propInfo.CurrentInitial;
                UI.InputFieldSetText(widgetId, currentConfigValue.ToString(CultureInfo.InvariantCulture));
                return;
            }
            
            // 防止暂未完成的区间修改传入滑块或写回脚本。
            if ((paramName == "Min" && value > propInfo.CurrentMax) ||
                (paramName == "Max" && value < propInfo.CurrentMin) ||
                (paramName == "Step" && value < 0)) return;

            // 写回.cs源文件
            if (!ModifyScriptSourceFile(propInfo.ClassName, propInfo.PropertyName, paramName, value))
            {
                float previous = paramName == "Min" ? propInfo.CurrentMin :
                    paramName == "Max" ? propInfo.CurrentMax :
                    paramName == "Step" ? propInfo.CurrentStep : propInfo.CurrentInitial;
                _isRestoringPropertyValues = true;
                try { UI.InputFieldSetText(widgetId, previous.ToString(CultureInfo.InvariantCulture)); }
                finally { _isRestoringPropertyValues = false; }
                return;
            }
            
            // 更新propInfo中的config值（struct是值类型，修改后必须重新赋值回字典）
            if (paramName == "Min") propInfo.CurrentMin = value;
            else if (paramName == "Max") propInfo.CurrentMax = value;
            else if (paramName == "Step") propInfo.CurrentStep = value;
            else if (paramName == "Initial") propInfo.CurrentInitial = value;
            
            // Min/Max修改: 更新Slider范围
            if (propInfo.WidgetType == "slider" && (paramName == "Min" || paramName == "Max"))
            {
                UI.SliderSetRange(propInfo.MainWidgetId, propInfo.CurrentMin, propInfo.CurrentMax);
            }
            
            // Step修改: 更新Slider步长
            if (propInfo.WidgetType == "slider" && paramName == "Step")
            {
                UI.SliderSetStep(propInfo.MainWidgetId, propInfo.CurrentStep);
            }
            
            // Initial修改: 更新Slider/InputField显示值和实例运行值
            if (paramName == "Initial")
            {
                if (propInfo.WidgetType == "slider")
                {
                    SetScriptSliderValue(propInfo, value);
                }
                else
                {
                    UI.InputFieldSetText(propInfo.MainWidgetId, value.ToString(CultureInfo.InvariantCulture));
                }
                
                if (propInfo.InstanceId != 0)
                {
                    IntPtr instancePtr = new IntPtr(propInfo.InstanceId);
                    Type scriptType = null;
                    if (_scriptTypeRegistry.TryGetValue(propInfo.ClassName, out scriptType) && scriptType != null)
                    {
                        HezhouScripts.ScriptEntityHelper.SetFieldValue(instancePtr, propInfo.PropertyName, value, scriptType);
                    }
                }
            }
            
            // struct值类型 → 修改后必须重新赋值回字典
            _scriptPropertyInfoMap[mainWidgetId] = propInfo;
            
            Log.Info("Editor", "脚本属性配置修改: " + propInfo.ClassName + "." + propInfo.PropertyName + " " + paramName + "=" + value);
        }
        
        // === .cs源文件修改机制 ===

        // 从.cs文件读取[Expose]属性参数值（绕过Mono assembly缓存导致的descriptor旧值问题）
        private struct ExposeConfigValues
        {
            public float Min;
            public float Max;
            public float Step;
            public float Initial;
            public bool HasMin;
            public bool HasMax;
            public bool HasStep;
            public bool HasInitial;
        }

        // Constrain source edits to a single annotated numeric field in the
        // named class. Never guess with a substring or rewrite whole lines.
        private const string NumberLiteral = @"[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?[fF]?";

        private static Match FindExposedField(string source, string className, string fieldName)
        {
            var declarations = Regex.Matches(source,
                @"(?m)^[ \t]*(?:(?:public|internal|private|protected|sealed|abstract|static|partial)\s+)*class\s+(?<name>\w+)\b");
            Match found = null;
            for (int i = 0; i < declarations.Count; i++)
            {
                var type = declarations[i];
                if (type.Groups["name"].Value != className) continue;
                int limit = i + 1 < declarations.Count ? declarations[i + 1].Index : source.Length;
                var fields = new Regex(@"(?m)^[ \t]*\[Expose\s*\((?<args>[^\]]*?)\)\s*\]\s*"
                    + @"(?:(?:public|private|protected|internal)\s+)?float\s+" + Regex.Escape(fieldName)
                    + @"\s*(?:=\s*(?<initial>" + NumberLiteral + @")\s*)?(?<end>;)");
                var field = fields.Match(source, type.Index, limit - type.Index);
                if (!field.Success) continue;
                if (found != null || field.NextMatch().Success) return null;
                found = field;
            }
            return found;
        }

        private static Match ExposeParameter(string args, string name)
        {
            return Regex.Match(args, @"(?:^|,)\s*" + Regex.Escape(name)
                + @"\s*=\s*(?<value>" + NumberLiteral + @")(?=\s*(?:,|$))");
        }

        private static bool TryReadNumber(string literal, out float value)
        {
            return float.TryParse(literal.TrimEnd('f', 'F'), NumberStyles.Float,
                CultureInfo.InvariantCulture, out value);
        }

        private static ExposeConfigValues ReadExposeConfigFromCsFile(string className, string fieldName)
        {
            var result = new ExposeConfigValues();
            string path = FindScriptSourceFile(className);
            if (path == null) return result;
            try
            {
                Match field = FindExposedField(File.ReadAllText(path), className, fieldName);
                if (field == null) return result;
                string args = field.Groups["args"].Value;
                result.HasMin = TryReadNumber(ExposeParameter(args, "Min").Groups["value"].Value, out result.Min);
                result.HasMax = TryReadNumber(ExposeParameter(args, "Max").Groups["value"].Value, out result.Max);
                result.HasStep = TryReadNumber(ExposeParameter(args, "Step").Groups["value"].Value, out result.Step);
                result.HasInitial = TryReadNumber(ExposeParameter(args, "Initial").Groups["value"].Value, out result.Initial)
                    || TryReadNumber(field.Groups["initial"].Value, out result.Initial);
            }
            catch (IOException ex) { Log.Warn("Editor", ex.Message); }
            catch (UnauthorizedAccessException ex) { Log.Warn("Editor", ex.Message); }
            return result;
        }

        private static string FindScriptSourceFile(string className)
        {
            if (string.IsNullOrEmpty(className) || !Regex.IsMatch(className, @"^\w+$")) return null;
            string path = Path.Combine(ProjectScripts, className + ".cs");
            return File.Exists(path) ? path : null;
        }

        internal static string EditExposedField(string source, string className, string fieldName,
            string paramName, float value)
        {
            Match field = FindExposedField(source, className, fieldName);
            if (field == null || float.IsNaN(value) || float.IsInfinity(value)) return null;
            string literal = value.ToString("R", CultureInfo.InvariantCulture) + "f";
            if (paramName == "Initial")
            {
                Group initial = field.Groups["initial"];
                source = initial.Success ? source.Remove(initial.Index, initial.Length).Insert(initial.Index, literal)
                    : source.Insert(field.Groups["end"].Index, " = " + literal);
            }
            Group args = field.Groups["args"];
            // Reject unusual string literals instead of editing a display label.
            string masked = Regex.Replace(args.Value, @"""(?:\\.|[^""\\])*""", m => new string('x', m.Length));
            if (masked.Contains("\"") || masked.Contains("/") || masked.Contains("@")) return null;
            Group number = ExposeParameter(masked, paramName).Groups["value"];
            if (number.Success)
            {
                int offset = args.Index + number.Index;
                return source.Remove(offset, number.Length).Insert(offset, literal);
            }
            if (Regex.IsMatch(masked, @"\b" + Regex.Escape(paramName) + @"\s*=")) return null;
            string comma = string.IsNullOrWhiteSpace(args.Value) ? "" : ", ";
            return source.Insert(args.Index + args.Length, comma + paramName + " = " + literal);
        }

        private static bool ModifyScriptSourceFile(string className, string fieldName, string paramName, float value)
        {
            string path = FindScriptSourceFile(className);
            try
            {
                if (path == null) throw new IOException("未找到当前项目的 " + className + ".cs");
                bool open = path == _scriptFilePath;
                if (open && !CanLeaveScript()) return false;
                string original = File.ReadAllText(path);
                if (open && original != _scriptDiskText) throw new IOException("脚本已在外部修改，请重新打开");
                string changed = EditExposedField(original, className, fieldName, paramName, value);
                if (changed == null) throw new IOException("无法安全修改 " + className + "." + fieldName);
                if (changed == original) return true;
                string temp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
                try
                {
                    File.WriteAllText(temp, changed);
                    if (File.ReadAllText(path) != original) throw new IOException("脚本已在外部修改");
                    File.Replace(temp, path, null);
                }
                finally { if (File.Exists(temp)) File.Delete(temp); }
                if (open)
                {
                    UI.TextEditSetText(_scriptTextEditId, changed);
                    _scriptLoadedText = UI.TextEditGetText(_scriptTextEditId);
                    _scriptDiskText = changed;
                }
                _sourceFilesModified = true;
                return true;
            }
            catch (Exception ex)
            {
                _statusItem.Text = "参数未保存 · " + ex.Message;
                Log.Warn("Editor", ex.Message);
                return false;
            }
        }
    }
}
