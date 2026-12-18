using System;
using System.Runtime.InteropServices;

namespace Hezhou
{
    public static partial class UI
    {
        public static ulong CreateVStack(float spacing = 8f)
        {
            if (_ffi.ui_create_vstack == IntPtr.Zero)
            {
                Log.Error("C#", "CreateVStack函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateVStackDelegate>(_ffi.ui_create_vstack);
            return func(_widgetTree, spacing);
        }

        public static ulong CreateVStack(ulong parentId, float spacing = 8f)
        {
            if (_ffi.ui_create_vstack_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreateVStackInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateVStackInParentDelegate>(_ffi.ui_create_vstack_in_parent);
            return func(_widgetTree, parentId, spacing);
        }

        public static ulong CreateHStack(float spacing = 8f)
        {
            if (_ffi.ui_create_hstack == IntPtr.Zero)
            {
                Log.Error("C#", "CreateHStack函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateHStackDelegate>(_ffi.ui_create_hstack);
            return func(_widgetTree, spacing);
        }

        public static ulong CreateHStack(ulong parentId, float spacing = 8f)
        {
            if (_ffi.ui_create_hstack_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreateHStackInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateHStackInParentDelegate>(_ffi.ui_create_hstack_in_parent);
            return func(_widgetTree, parentId, spacing);
        }

        public static ulong CreateButton(ulong parentId, float width, float height, string text)
        {
            if (_ffi.ui_create_button_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreateButtonInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateButtonInParentDelegate>(_ffi.ui_create_button_in_parent);
            return func(_widgetTree, parentId, width, height, text);
        }

        public static ulong CreateLabel(ulong parentId, float width, float height, string text)
        {
            if (_ffi.ui_create_label_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreateLabelInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateLabelInParentDelegate>(_ffi.ui_create_label_in_parent);
            return func(_widgetTree, parentId, width, height, text);
        }

        public static ulong CreateLabel(ulong parentId, float x, float y, float width, float height, string text)
        {
            ulong id = CreateLabel(parentId, width, height, text);
            SetWidgetLayout(id, x, y, width, height);
            return id;
        }

        public static ulong CreatePreviewWindow(ulong parentId, float x, float y, float width, float height, ulong textureId = 1)
        {
            if (_ffi.ui_create_preview_window == IntPtr.Zero)
            {
                Log.Error("C#", "CreatePreviewWindow函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreatePreviewWindowDelegate>(_ffi.ui_create_preview_window);
            return func(_widgetTree, parentId, x, y, width, height, textureId);
        }

        public static void SetPreviewTexture(ulong widgetId, ulong textureId)
        {
            if (_ffi.ui_set_preview_texture == IntPtr.Zero)
            {
                Log.Error("C#", "SetPreviewTexture函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetPreviewTextureDelegate>(_ffi.ui_set_preview_texture);
            func(_widgetTree, widgetId, textureId);
        }

        public static ulong CreatePanel(ulong parentId, float x, float y, float width, float height, float r = 0.2f, float g = 0.2f, float b = 0.2f, float a = 1.0f)
        {
            if (_ffi.ui_create_panel_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreatePanelInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreatePanelInParentDelegate>(_ffi.ui_create_panel_in_parent);
            return func(_widgetTree, parentId, x, y, width, height, r, g, b, a);
        }

        public static ulong CreatePanel(ulong parentId, float x, float y, float width, float height, ThemeRole role)
        {
            ThemeColor c = Theme.Color(role);
            return CreatePanel(parentId, x, y, width, height, c.R, c.G, c.B, c.A);
        }

        public static ulong CreateIcon(ulong parentId, float x, float y, float width, float height, IconId icon)
        {
            if (_ffi.ui_create_icon_in_parent == IntPtr.Zero) return 0;
            var func = Marshal.GetDelegateForFunctionPointer<CreateIconInParentDelegate>(_ffi.ui_create_icon_in_parent);
            return func(_widgetTree, parentId, x, y, width, height, (uint)icon);
        }

        public static void ThemeSetIconColor(ulong iconId, ThemeRole role)
        {
            if (_ffi.ui_icon_set_color == IntPtr.Zero) return;
            ThemeColor color = ThemeColorOf(role);
            var func = Marshal.GetDelegateForFunctionPointer<IconSetColorDelegate>(_ffi.ui_icon_set_color);
            func(_widgetTree, iconId, color.R, color.G, color.B, color.A);
        }

        public static uint IconCount()
        {
            if (_ffi.ui_icon_count == IntPtr.Zero) return 0;
            var func = Marshal.GetDelegateForFunctionPointer<IconCountDelegate>(_ffi.ui_icon_count);
            return func();
        }

        public static ulong CreateTextEdit(ulong parentId, float width, float height)
        {
            if (_ffi.ui_create_text_edit_in_parent == IntPtr.Zero)
            {
                Log.Error("C#", "CreateTextEditInParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<CreateTextEditInParentDelegate>(_ffi.ui_create_text_edit_in_parent);
            return func(_widgetTree, parentId, width, height);
        }

        public static void TextEditSetCursorLine(ulong widgetId, uint line)
        {
            if (_ffi.ui_text_edit_set_cursor_line == IntPtr.Zero) return;
            var func = Marshal.GetDelegateForFunctionPointer<TextEditSetCursorLineDelegate>(_ffi.ui_text_edit_set_cursor_line);
            func(_widgetTree, widgetId, line);
        }

        public static void TextEditSetText(ulong widgetId, string text)
        {
            if (_ffi.ui_text_edit_set_text == IntPtr.Zero)
            {
                Log.Error("C#", "TextEditSetText函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<TextEditSetTextDelegate>(_ffi.ui_text_edit_set_text);
            func(_widgetTree, widgetId, text);
        }
        
        public static string TextEditGetText(ulong widgetId)
        {
            if (_ffi.ui_text_edit_get_text_len == IntPtr.Zero || _ffi.ui_text_edit_get_text == IntPtr.Zero)
            {
                Log.Error("C#", "TextEditGetText函数指针为空");
                return "";
            }
            
            var getLenFunc = Marshal.GetDelegateForFunctionPointer<TextEditGetTextLenDelegate>(_ffi.ui_text_edit_get_text_len);
            int len = getLenFunc(_widgetTree, widgetId);
            
            if (len == 0) return "";
            
            IntPtr buffer = Marshal.AllocHGlobal(len + 1);
            var getTextFunc = Marshal.GetDelegateForFunctionPointer<TextEditGetTextDelegate>(_ffi.ui_text_edit_get_text);
            getTextFunc(_widgetTree, widgetId, buffer, len + 1);
            
            string result = Marshal.PtrToStringAnsi(buffer);
            Marshal.FreeHGlobal(buffer);
            
            return result ?? "";
        }

        public static void TriggerHotReload()
        {
            if (_ffi.ui_trigger_hot_reload == IntPtr.Zero)
            {
                Log.Error("C#", "TriggerHotReload函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<TriggerHotReloadDelegate>(_ffi.ui_trigger_hot_reload);
            func();
        }

        public static void SetStatusText(string status)
        {
            if (_ffi.set_status_text == IntPtr.Zero)
            {
                Log.Error("C#", "SetStatusText函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetStatusTextDelegate>(_ffi.set_status_text);
            func(status);
        }

        public static void SetGamePreviewExtent(uint width, uint height)
        {
            if (_ffi.ui_set_game_preview_extent == IntPtr.Zero)
            {
                Log.Error("C#", "SetGamePreviewExtent函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetGamePreviewExtentDelegate>(_ffi.ui_set_game_preview_extent);
            func(width, height);
        }

        // 轨道相机和第一人称相机都走这个入口，命中测试读取送给渲染器的同一帧参数。
        internal struct PreviewCamera
        {
            internal float Yaw, Pitch, X, Y, Z;
            internal static readonly float TanHalfFov = (float)Math.Tan(Math.PI / 6.0);

            // rotation.vert 和 PBR 相机的逆视图基。right/up/depth 对应相机空间的右、上、前。
            internal void Offset(float right, float up, float depth, out float x, out float y, out float z)
            {
                float cy = (float)Math.Cos(Yaw), sy = (float)Math.Sin(Yaw);
                float cp = (float)Math.Cos(Pitch), sp = (float)Math.Sin(Pitch);
                float forward = sp * up + cp * depth;
                x = cy * right + sy * forward;
                y = cp * up - sp * depth;
                z = sy * right - cy * forward;
            }

            internal bool Project(float[] viewport, float x, float y, float z, out float sx, out float sy)
            {
                sx = sy = 0f;
                float cy = (float)Math.Cos(Yaw), syaw = (float)Math.Sin(Yaw);
                float cp = (float)Math.Cos(Pitch), sp = (float)Math.Sin(Pitch);
                x -= X; y -= Y; z -= Z;
                // 与 rotation.vert 一致，前方的裁剪空间 w 为 -view.z。
                float forward = syaw * x - cy * z;
                float depth = cp * forward - sp * y;
                if (depth <= 0.1f || depth >= 100f) return false;
                float scale = viewport[3] * 0.5f / (TanHalfFov * depth);
                sx = viewport[0] + viewport[2] * 0.5f + (cy * x + syaw * z) * scale;
                sy = viewport[1] + viewport[3] * 0.5f - (sp * forward + cp * y) * scale;
                return true;
            }
        }

        internal static PreviewCamera CurrentCamera { get; private set; }

        public static void SetCameraParams(float yaw, float pitch, float x, float y, float z)
        {
            if (_ffi.ui_set_camera_params == IntPtr.Zero)
            {
                Log.Error("C#", "SetCameraParams函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetCameraParamsDelegate>(_ffi.ui_set_camera_params);
            func(yaw, pitch, x, y, z);
            CurrentCamera = new PreviewCamera { Yaw = yaw, Pitch = pitch, X = x, Y = y, Z = z };
        }

        public static bool IsPreviewWindowSelected(ulong widgetId)
        {
            if (_ffi.ui_is_preview_window_selected == IntPtr.Zero)
            {
                return false;
            }
            var func = Marshal.GetDelegateForFunctionPointer<IsPreviewWindowSelectedDelegate>(_ffi.ui_is_preview_window_selected);
            return func(_widgetTree, widgetId);
        }

public static void SetPreviewWindowSelected(ulong widgetId, bool selected)
        {
            if (_ffi.ui_set_preview_window_selected == IntPtr.Zero)
            {
                Log.Error("C#", "SetPreviewWindowSelected函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetPreviewWindowSelectedDelegate>(_ffi.ui_set_preview_window_selected);
            func(_widgetTree, widgetId, selected);
        }
        
        public static void SetPreviewWindowEditMode(ulong widgetId, bool editMode)
        {
            if (_ffi.ui_set_preview_window_edit_mode == IntPtr.Zero)
            {
                Log.Error("C#", "SetPreviewWindowEditMode函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetPreviewWindowEditModeDelegate>(_ffi.ui_set_preview_window_edit_mode);
            func(_widgetTree, widgetId, editMode);
        }
        
public static ulong GetRootId()
        {
            if (_ffi.ui_get_root_id == IntPtr.Zero)
            {
                Log.Error("C#", "GetRootId函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<GetRootIdDelegate>(_ffi.ui_get_root_id);
            return func(_widgetTree);
        }
        
        public static void ClearWidgetTreeKeepCallbacks()
        {
            if (_ffi.ui_clear_widget_tree_keep_callbacks == IntPtr.Zero)
            {
                Log.Error("C#", "ClearWidgetTreeKeepCallbacks函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<ClearWidgetTreeKeepCallbacksDelegate>(_ffi.ui_clear_widget_tree_keep_callbacks);
            func(_widgetTree);
        }

        public static void ClearWidgetTree()
        {
            if (_ffi.ui_clear_widget_tree == IntPtr.Zero)
            {
                Log.Error("C#", "ClearWidgetTree函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<ClearWidgetTreeDelegate>(_ffi.ui_clear_widget_tree);
            func(_widgetTree);
            Log.Info("C#", "ClearWidgetTree: 已清空widget树和回调");
        }
        
        public static void SetTextEditShowLineNumbers(ulong widgetId, bool show)
        {
            if (_ffi.ui_text_edit_show_line_numbers == IntPtr.Zero)
            {
                Log.Error("C#", "SetTextEditShowLineNumbers函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<TextEditShowLineNumbersDelegate>(_ffi.ui_text_edit_show_line_numbers);
            func(_widgetTree, widgetId, show);
        }

        public static void SetWidgetLayout(ulong widgetId, float x, float y, float width, float height)
        {
            if (_ffi.ui_set_widget_layout == IntPtr.Zero)
            {
                Log.Error("C#", "SetWidgetLayout函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetWidgetLayoutDelegate>(_ffi.ui_set_widget_layout);
            func(_widgetTree, widgetId, x, y, width, height);
        }
        
        public static void SetWidgetLayer(ulong widgetId, uint layer)
        {
            if (_ffi.ui_widget_set_layer == IntPtr.Zero)
            {
                Log.Error("C#", "SetWidgetLayer函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetWidgetLayerDelegate>(_ffi.ui_widget_set_layer);
            func(_widgetTree, widgetId, layer);
        }

        public static void SetFlexExpand(ulong widgetId, bool expand)
        {
            if (_ffi.ui_widget_set_flex_expand == IntPtr.Zero)
            {
                Log.Error("C#", "SetFlexExpand函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetFlexExpandDelegate>(_ffi.ui_widget_set_flex_expand);
            func(_widgetTree, widgetId, expand ? 1u : 0u);
        }

        public static void SetCrossAxisFill(ulong widgetId, bool fill)
        {
            if (_ffi.ui_widget_set_cross_axis_fill == IntPtr.Zero)
            {
                Log.Error("C#", "SetCrossAxisFill函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetCrossAxisFillDelegate>(_ffi.ui_widget_set_cross_axis_fill);
            func(_widgetTree, widgetId, fill ? 1u : 0u);
        }

        public static void SetWidgetTextColor(ulong widgetId, float r, float g, float b, float a)
        {
            if (_ffi.ui_widget_set_text_color == IntPtr.Zero) return;
            var func = Marshal.GetDelegateForFunctionPointer<SetWidgetTextColorDelegate>(_ffi.ui_widget_set_text_color);
            func(_widgetTree, widgetId, r, g, b, a);
        }

        public static void SetWidgetBackgroundColor(ulong widgetId, float r, float g, float b, float a)
        {
            if (_ffi.ui_widget_set_background_color == IntPtr.Zero)
            {
                Log.Error("C#", "SetWidgetBackgroundColor函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetWidgetBackgroundColorDelegate>(_ffi.ui_widget_set_background_color);
            func(_widgetTree, widgetId, r, g, b, a);
        }

        /// 设置Label的换行模式
        /// mode: 0=None(单行), 1=Wrap(自动换行), 2=Truncate(截断)
        public static void SetLabelWrapMode(ulong widgetId, int mode)
        {
            if (_ffi.ui_label_set_wrap_mode == IntPtr.Zero)
            {
                Log.Error("C#", "SetLabelWrapMode函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetLabelWrapModeDelegate>(_ffi.ui_label_set_wrap_mode);
            func(_widgetTree, widgetId, mode);
        }

        public static void SetWidgetVisible(ulong widgetId, bool visible)
        {
            if (_ffi.ui_set_widget_visible == IntPtr.Zero)
            {
                Log.Error("C#", "SetWidgetVisible函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetWidgetVisibleDelegate>(_ffi.ui_set_widget_visible);
            func(_widgetTree, widgetId, visible);
        }

        public static void DebugPrintUITree()
        {
            if (_ffi.ui_debug_print_widget_tree == IntPtr.Zero)
            {
                Log.Error("C#", "DebugPrintUITree函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<DebugPrintWidgetTreeDelegate>(_ffi.ui_debug_print_widget_tree);
            func(_widgetTree);
        }
        
        public static uint GetWidgetLayer(ulong widgetId)
        {
            if (_ffi.ui_widget_get_layer == IntPtr.Zero)
            {
                Log.Error("C#", "GetWidgetLayer函数指针为空");
                return 1;
            }
            var func = Marshal.GetDelegateForFunctionPointer<GetWidgetLayerDelegate>(_ffi.ui_widget_get_layer);
            return func(_widgetTree, widgetId);
        }

        public static void RemoveWidget(ulong widgetId)
        {
            if (_ffi.ui_remove_widget == IntPtr.Zero)
            {
                Log.Error("C#", "RemoveWidget函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RemoveWidgetDelegate>(_ffi.ui_remove_widget);
            func(_widgetTree, widgetId);
            _dialogCallbacks.Remove(widgetId);
        }

        public static void SetText(ulong widgetId, string text)
        {
            if (_ffi.ui_widget_set_text == IntPtr.Zero)
            {
                Log.Error("C#", "SetText函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetTextDelegate>(_ffi.ui_widget_set_text);
            func(_widgetTree, widgetId, text);
        }

        public static void SetOnClick(ulong widgetId, WidgetCallbackDelegate callback)
        {
            if (_ffi.ui_button_set_on_click_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "SetOnClick函数指针为空");
                return;
            }
            _onclickCallbacks[widgetId] = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            var func = Marshal.GetDelegateForFunctionPointer<SetOnClickDelegate>(_ffi.ui_button_set_on_click_thunk_ptr);
            func(_widgetTree, widgetId, callbackPtr);
        }

        // ========== Automated UI Testing ==========

        public static ulong SimulateClickAt(float x, float y)
        {
            if (_ffi.ui_simulate_click_at == IntPtr.Zero)
            {
                Log.Error("C#", "SimulateClickAt函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SimulateClickAtDelegate>(_ffi.ui_simulate_click_at);
            return func(_widgetTree, _eventDispatcher, x, y);
        }

        // ========== Scene Snapshot / Undo-Redo ==========

        public static string SceneSnapshotJson(IntPtr scene)
        {
            if (_ffi.scene_snapshot_json == IntPtr.Zero)
            {
                Log.Error("C#", "SceneSnapshotJson函数指针为空");
                return null;
            }

            var func = Marshal.GetDelegateForFunctionPointer<SceneSnapshotJsonDelegate>(_ffi.scene_snapshot_json);
            IntPtr ptr = func(scene);
            if (ptr == IntPtr.Zero)
            {
                return null;
            }

            try
            {
                return Marshal.PtrToStringAnsi(ptr);
            }
            finally
            {
                if (_ffi.scene_free_json != IntPtr.Zero)
                {
                    var freeFunc = Marshal.GetDelegateForFunctionPointer<SceneFreeJsonDelegate>(_ffi.scene_free_json);
                    freeFunc(ptr);
                }
            }
        }

        public static bool SceneRestoreJson(IntPtr scene, string json)
        {
            if (_ffi.scene_restore_json == IntPtr.Zero || json == null)
            {
                Log.Error("C#", "SceneRestoreJson函数指针为空或json为null");
                return false;
            }

            IntPtr jsonPtr = Marshal.StringToHGlobalAnsi(json);
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<SceneRestoreJsonDelegate>(_ffi.scene_restore_json);
                return func(scene, jsonPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(jsonPtr);
            }
        }

        public static string WidgetGetType(ulong widgetId)
        {
            if (_ffi.ui_widget_get_type == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetType函数指针为空");
                return "";
            }
            const uint BUF_SIZE = 256;
            IntPtr buf = Marshal.AllocHGlobal((int)BUF_SIZE);
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetTypeDelegate>(_ffi.ui_widget_get_type);
            uint written = func(_widgetTree, widgetId, buf, BUF_SIZE);
            if (written == 0)
            {
                Marshal.FreeHGlobal(buf);
                return "";
            }
            string result = Marshal.PtrToStringAnsi(buf);
            Marshal.FreeHGlobal(buf);
            return result ?? "";
        }

        public static float[] WidgetGetLayout(ulong widgetId)
        {
            if (_ffi.ui_widget_get_layout == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetLayout函数指针为空");
                return new float[] { 0, 0, 0, 0 };
            }
            float[] buffer = new float[4];
            IntPtr outLayout = Marshal.AllocHGlobal(4 * 4); // float[4] = 16 bytes
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetLayoutDelegate>(_ffi.ui_widget_get_layout);
            uint found = func(_widgetTree, widgetId, outLayout);
            if (found == 1)
            {
                Marshal.Copy(outLayout, buffer, 0, 4);
            }
            Marshal.FreeHGlobal(outLayout);
            return buffer;
        }

        public static float[] WidgetGetAbsoluteLayout(ulong widgetId)
        {
            if (_ffi.ui_widget_get_absolute_layout == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetAbsoluteLayout函数指针为空");
                return new float[] { 0, 0, 0, 0 };
            }
            float[] buffer = new float[4];
            IntPtr outLayout = Marshal.AllocHGlobal(4 * 4); // float[4] = 16 bytes
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetAbsoluteLayoutDelegate>(_ffi.ui_widget_get_absolute_layout);
            uint found = func(_widgetTree, widgetId, outLayout);
            if (found == 1)
            {
                Marshal.Copy(outLayout, buffer, 0, 4);
            }
            Marshal.FreeHGlobal(outLayout);
            return buffer;
        }

        public static ulong WidgetGetParent(ulong widgetId)
        {
            if (_ffi.ui_widget_get_parent == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetParent函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetParentDelegate>(_ffi.ui_widget_get_parent);
            return func(_widgetTree, widgetId);
        }

        public static uint WidgetGetChildCount(ulong widgetId)
        {
            if (_ffi.ui_widget_get_child_count == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetChildCount函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetChildCountDelegate>(_ffi.ui_widget_get_child_count);
            return func(_widgetTree, widgetId);
        }

        public static ulong WidgetGetChildId(ulong widgetId, uint index)
        {
            if (_ffi.ui_widget_get_child_id == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetChildId函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetChildIdDelegate>(_ffi.ui_widget_get_child_id);
            return func(_widgetTree, widgetId, index);
        }

        public static uint WidgetGetTotalCount()
        {
            if (_ffi.ui_widget_get_total_count == IntPtr.Zero)
            {
                Log.Error("C#", "WidgetGetTotalCount函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<WidgetGetTotalCountDelegate>(_ffi.ui_widget_get_total_count);
            return func(_widgetTree);
        }

        public static string DebugDumpTree()
        {
            if (_ffi.ui_debug_dump_tree_to_buffer == IntPtr.Zero)
            {
                Log.Error("C#", "DebugDumpTree函数指针为空");
                return "";
            }
            var func = Marshal.GetDelegateForFunctionPointer<DebugDumpTreeToBufferDelegate>(_ffi.ui_debug_dump_tree_to_buffer);

            // 先查询所需大小（Rust 在 buf=null/len=0 时返回包含 NUL 的长度）
            uint needed = func(_widgetTree, IntPtr.Zero, 0);
            if (needed == 0)
            {
                return "";
            }

            IntPtr buf = Marshal.AllocHGlobal((int)needed);
            try
            {
                uint written = func(_widgetTree, buf, needed);
                if (written == 0)
                {
                    return "";
                }
                string result = Marshal.PtrToStringAnsi(buf);
                return result ?? "";
            }
            finally
            {
                Marshal.FreeHGlobal(buf);
            }
        }

        public static int CaptureScreenshotToFile(string path)
        {
            if (_ffi.capture_screenshot_to_file == IntPtr.Zero)
            {
                Log.Error("C#", "CaptureScreenshotToFile函数指针为空");
                return -1;
            }
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(path);
            var func = Marshal.GetDelegateForFunctionPointer<CaptureScreenshotToFileDelegate>(_ffi.capture_screenshot_to_file);
            int result = func(pathPtr);
            Marshal.FreeHGlobal(pathPtr);
            return result;
        }
    }

    public class VStack
    {
        public ulong Id { get; private set; }
        
        public VStack(ulong parentId, float spacing = 8f)
        {
            Id = UI.CreateVStack(parentId, spacing);
        }
        
        public ulong AddButton(float width, float height, string text)
        {
            return UI.CreateButton(Id, width, height, text);
        }
        
        public ulong AddLabel(float width, float height, string text)
        {
            return UI.CreateLabel(Id, width, height, text);
        }
        
        public void SetPosition(float x, float y)
        {
            UI.SetWidgetLayout(Id, x, y, 0, 0);
        }
    }

    public class HStack
    {
        public ulong Id { get; private set; }
        
        public HStack(ulong parentId, float spacing = 8f)
        {
            Id = UI.CreateHStack(parentId, spacing);
        }
        
        public Button AddButton(float width, float height, string text)
        {
            return new Button(Id, width, height, text);
        }
        
        public ulong AddLabel(float width, float height, string text)
        {
            return UI.CreateLabel(Id, width, height, text);
        }
        
        public void SetPosition(float x, float y)
        {
            UI.SetWidgetLayout(Id, x, y, 0, 0);
        }
    }

    public class Button
    {
        public ulong Id { get; private set; }
        private string _text;
        private UI.WidgetCallbackDelegate _callback;
        
        public Button(ulong parentId, float width, float height, string text)
        {
            _text = text;
            Id = UI.CreateButton(parentId, width, height, text);
        }
        
        public string Text
        {
            get => _text;
            set { _text = value; UI.SetText(Id, _text); }
        }
        
        public void SetOnClick(UI.WidgetCallbackDelegate callback)
        {
            _callback = callback;
            UI.SetOnClick(Id, callback);
        }
    }

    public class Label
    {
        public ulong Id { get; private set; }
        private string _text;
        
        public Label(ulong parentId, float width, float height, string text)
        {
            _text = text;
            Id = UI.CreateLabel(parentId, width, height, text);
        }
        
        public string Text
        {
            get => _text;
            set { _text = value; UI.SetText(Id, _text); }
        }
    }

    public class Panel
    {
        public ulong Id { get; private set; }
        
        public Panel(ulong parentId, float x, float y, float width, float height, float r = 0.2f, float g = 0.2f, float b = 0.2f, float a = 1.0f)
        {
            Id = UI.CreatePanel(parentId, x, y, width, height, r, g, b, a);
        }

        public Panel(ulong parentId, float x, float y, float width, float height, ThemeRole role)
        {
            Id = UI.CreatePanel(parentId, x, y, width, height, role);
        }
        
        public ulong AddButton(float width, float height, string text)
        {
            return UI.CreateButton(Id, width, height, text);
        }
        
        public ulong AddLabel(float width, float height, string text)
        {
            return UI.CreateLabel(Id, width, height, text);
        }
        
        public ulong AddPanel(float x, float y, float width, float height, float r = 0.2f, float g = 0.2f, float b = 0.2f, float a = 1.0f)
        {
            return UI.CreatePanel(Id, x, y, width, height, r, g, b, a);
        }

        public ulong AddPanel(float x, float y, float width, float height, ThemeRole role)
        {
            return UI.CreatePanel(Id, x, y, width, height, role);
        }
        
public void SetPosition(float x, float y)
        {
            UI.SetWidgetLayout(Id, x, y, 0, 0);
        }
    }
}
