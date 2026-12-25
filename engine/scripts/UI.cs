using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;

namespace Hezhou
{
    public static partial class UI
    {
        private static IntPtr _widgetTree;
        public static IntPtr WidgetTreeHandle { get { return _widgetTree; } }
        private static IntPtr _eventDispatcher;
        public static FfiContext _ffi;
        
        private static ResizeCallbackDelegate _savedResizeCallback;
        private static GlobalClickCallbackDelegate _savedGlobalClickCallback;
        private static TabDragEndDelegate _savedTabDragEndCallback;
        private static KeyCallbackDelegate _savedKeyCallback;
        private static MouseMoveCallbackDelegate _savedMouseMoveCallback;
        private static MouseWheelCallbackDelegate _savedMouseWheelCallback;
        private static UpdateCallbackDelegate _savedUpdateCallback;
        private static Dictionary<ulong, WidgetCallbackDelegate> _onclickCallbacks = new Dictionary<ulong, WidgetCallbackDelegate>();
        private static Dictionary<ulong, DropdownSelectCallbackDelegate> _dropdownCallbacks = new Dictionary<ulong, DropdownSelectCallbackDelegate>();
        private static Dictionary<ulong, InputFieldChangeCallbackDelegate> _inputFieldCallbacks = new Dictionary<ulong, InputFieldChangeCallbackDelegate>();
        private static Dictionary<ulong, TabSelectCallbackDelegate> _tabSelectCallbacks = new Dictionary<ulong, TabSelectCallbackDelegate>();
        private static Dictionary<ulong, TabCloseCallbackDelegate> _tabCloseCallbacks = new Dictionary<ulong, TabCloseCallbackDelegate>();
        private static Dictionary<ulong, TreeNodeSelectCallbackDelegate> _treeNodeSelectCallbacks = new Dictionary<ulong, TreeNodeSelectCallbackDelegate>();
        private static Dictionary<ulong, TreeNodeToggleCallbackDelegate> _treeNodeToggleCallbacks = new Dictionary<ulong, TreeNodeToggleCallbackDelegate>();
        private static TreeNodeRightClickCallbackDelegate _savedTreeNodeRightClickCallback;
        private static Dictionary<ulong, PopupMenuClickCallbackDelegate> _popupMenuCallbacks = new Dictionary<ulong, PopupMenuClickCallbackDelegate>();
        private static Dictionary<ulong, GridViewClickCallbackDelegate> _gridViewCallbacks = new Dictionary<ulong, GridViewClickCallbackDelegate>();
        private static Dictionary<ulong, DialogResultCallbackDelegate> _dialogCallbacks = new Dictionary<ulong, DialogResultCallbackDelegate>();
        private static Dictionary<ulong, FileBrowserSelectCallbackDelegate> _fileBrowserSelectCallbacks = new Dictionary<ulong, FileBrowserSelectCallbackDelegate>();
        private static Dictionary<ulong, FileBrowserDoubleClickCallbackDelegate> _fileBrowserDoubleClickCallbacks = new Dictionary<ulong, FileBrowserDoubleClickCallbackDelegate>();
        private static Dictionary<ulong, CheckboxChangeCallbackDelegate> _checkboxCallbacks = new Dictionary<ulong, CheckboxChangeCallbackDelegate>();
        private static Dictionary<ulong, SliderChangeCallbackDelegate> _sliderCallbacks = new Dictionary<ulong, SliderChangeCallbackDelegate>();
        private static Dictionary<ulong, ScrollViewScrollCallbackDelegate> _scrollViewCallbacks = new Dictionary<ulong, ScrollViewScrollCallbackDelegate>();
        private static Dictionary<ulong, SplitViewRatioChangeCallbackDelegate> _splitViewCallbacks = new Dictionary<ulong, SplitViewRatioChangeCallbackDelegate>();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong GetButtonIdDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetOnClickDelegate(IntPtr handle, ulong widgetId, IntPtr callback);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void KeyCallbackDelegate(uint keycode, bool pressed, uint modifiers);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void MouseMoveCallbackDelegate(float x, float y, bool dragging);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void MouseWheelCallbackDelegate(float deltaX, float deltaY);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetTextDelegate(IntPtr handle, ulong widgetId, [MarshalAs(UnmanagedType.LPStr)] string text);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateVStackDelegate(IntPtr handle, float spacing);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateVStackInParentDelegate(IntPtr handle, ulong parentId, float spacing);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateHStackDelegate(IntPtr handle, float spacing);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateHStackInParentDelegate(IntPtr handle, ulong parentId, float spacing);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateButtonInParentDelegate(IntPtr handle, ulong parentId, float width, float height, [MarshalAs(UnmanagedType.LPStr)] string text);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateLabelInParentDelegate(IntPtr handle, ulong parentId, float width, float height, [MarshalAs(UnmanagedType.LPStr)] string text);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreatePreviewWindowDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, ulong textureId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetPreviewTextureDelegate(IntPtr handle, ulong widgetId, ulong textureId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreatePanelInParentDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, float r, float g, float b, float a);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateIconInParentDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, uint iconId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void IconSetColorDelegate(IntPtr handle, ulong iconId, float r, float g, float b, float a);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint IconCountDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewSetItemThumbnailDelegate(IntPtr handle, ulong gridId, int index, string thumbnail);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditSetCursorLineDelegate(IntPtr handle, ulong widgetId, uint line);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetEntityMaterialDelegate(IntPtr scene, ulong entityId, string material);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneGetEntityMaterialDelegate(IntPtr scene, ulong entityId, IntPtr buffer, int bufferSize);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetMoveTabDelegate(IntPtr handle, ulong widgetId, int from, int to);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetSetReorderableDelegate(IntPtr handle, ulong widgetId, bool enabled);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabDragEndDelegate(ulong widgetId, int index, float x, float y, string title);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RegisterTabDragEndDelegate(IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong LoadImageTextureDelegate(string path);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetGizmo3DDelegate(int visible, float x, float y, float z);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong GetRootIdDelegate(IntPtr handle);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ClearWidgetTreeDelegate(IntPtr handle);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ClearWidgetTreeKeepCallbacksDelegate(IntPtr handle);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetWidgetLayoutDelegate(IntPtr handle, ulong widgetId, float x, float y, float width, float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetPositionDelegate(IntPtr handle, ulong widgetId, float x, float y);

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetSizeDelegate(IntPtr handle, ulong widgetId, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RemoveWidgetDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateTextEditDelegate(IntPtr handle, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateTextEditInParentDelegate(IntPtr handle, ulong parentId, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditSetTextDelegate(IntPtr handle, ulong widgetId, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditInsertCharDelegate(IntPtr handle, ulong widgetId, byte c);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditDeleteCharDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int TextEditGetTextLenDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditGetTextDelegate(IntPtr handle, ulong widgetId, IntPtr buffer, int bufferSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TextEditShowLineNumbersDelegate(IntPtr handle, ulong widgetId, bool show);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RegisterResizeDelegate(IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GetScreenSizeDelegate(out float width, out float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetContentScaleDelegate(float scale);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate float GetContentScaleDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TriggerHotReloadDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetStatusTextDelegate([MarshalAs(UnmanagedType.LPStr)] string status);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void OnHotReloadCompleteDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DebugPrintWidgetTreeDelegate(IntPtr handle);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetFlexExpandDelegate(IntPtr handle, ulong widgetId, uint expand);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetCrossAxisFillDelegate(IntPtr handle, ulong widgetId, uint fill);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetWidgetBackgroundColorDelegate(IntPtr handle, ulong widgetId, float r, float g, float b, float a);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetWidgetTextColorDelegate(IntPtr handle, ulong widgetId, float r, float g, float b, float a);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetLabelWrapModeDelegate(IntPtr handle, ulong widgetId, int mode);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RegisterHotReloadCompleteCallbackDelegate(IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetGamePreviewExtentDelegate(uint width, uint height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetCameraParamsDelegate(float yaw, float pitch, float x, float y, float z);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool IsPreviewWindowSelectedDelegate(IntPtr handle, ulong widgetId);

[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetPreviewWindowSelectedDelegate(IntPtr handle, ulong widgetId, bool selected);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetPreviewWindowEditModeDelegate(IntPtr handle, ulong widgetId, bool editMode);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateListDelegate(IntPtr handle, float spacing, uint orientation);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateListInParentDelegate(IntPtr handle, ulong parentId, float spacing, uint orientation);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateListItemDelegate(IntPtr handle, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateListItemInParentDelegate(IntPtr handle, ulong parentId, string text, uint showBorder);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ListItemSetTextDelegate(IntPtr handle, ulong widgetId, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ListItemSetFontSizeDelegate(IntPtr handle, ulong widgetId, float fontSize);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateDropdownDelegate(IntPtr handle, ulong parentId, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DropdownSetOptionsDelegate(IntPtr handle, ulong widgetId, IntPtr options, ulong count);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DropdownSetSelectedDelegate(IntPtr handle, ulong widgetId, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong DropdownGetSelectedDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DropdownSetOnSelectThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DropdownSelectCallbackDelegate(ulong widgetId, ulong index);

        // Pipeline FFI delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong GetPipelineNamesDelegate(IntPtr handle, IntPtr buffer, ulong bufferSize);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SwitchPipelineDelegate(IntPtr handle, string pipelineName);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong GetActivePipelineNameDelegate(IntPtr handle, IntPtr buffer, ulong bufferSize);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateInputFieldDelegate(IntPtr handle, ulong parentId, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void InputFieldSetTextDelegate(IntPtr handle, ulong widgetId, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int InputFieldGetTextDelegate(IntPtr handle, ulong widgetId, IntPtr buffer, int bufferSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void InputFieldSetOnChangeThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void InputFieldChangeCallbackDelegate(ulong widgetId, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void InputFieldSetPlaceholderDelegate(IntPtr handle, ulong widgetId, string placeholder);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateTabWidgetDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint TabWidgetAddTabDelegate(IntPtr handle, ulong tabWidgetId, string title, ulong contentWidgetId, bool closable);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetSetActiveDelegate(IntPtr handle, ulong tabWidgetId, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TabWidgetGetActiveDelegate(IntPtr handle, ulong tabWidgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetRemoveTabDelegate(IntPtr handle, ulong tabWidgetId, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetSetOnSelectThunkPtrDelegate(IntPtr handle, ulong tabWidgetId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabWidgetSetOnCloseThunkPtrDelegate(IntPtr handle, ulong tabWidgetId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TabWidgetGetTabCountDelegate(IntPtr handle, ulong tabWidgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabSelectCallbackDelegate(ulong widgetId, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TabCloseCallbackDelegate(ulong widgetId, ulong index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateTreeViewDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TreeViewAddNodeDelegate(IntPtr handle, ulong treeViewId, ulong parentNodeId, string text, ulong userData, bool hasChildren);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewRemoveNodeDelegate(IntPtr handle, ulong treeViewId, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewSetSelectedDelegate(IntPtr handle, ulong treeViewId, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TreeViewGetSelectedDelegate(IntPtr handle, ulong treeViewId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewExpandNodeDelegate(IntPtr handle, ulong treeViewId, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewCollapseNodeDelegate(IntPtr handle, ulong treeViewId, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewSetOnSelectThunkPtrDelegate(IntPtr handle, ulong treeViewId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeNodeSelectCallbackDelegate(ulong widgetId, ulong userData);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewSetOnToggleThunkPtrDelegate(IntPtr handle, ulong treeViewId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeNodeToggleCallbackDelegate(ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeNodeRightClickCallbackDelegate(ulong widgetId, float x, float y);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool TreeViewIsNodeExpandedDelegate(IntPtr handle, ulong treeViewId, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuClickCallbackDelegate(ulong widgetId, int actionId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewClickCallbackDelegate(ulong widgetId, int index, ulong userData);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogResultCallbackDelegate(ulong dialogId, int result);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserSelectCallbackDelegate(ulong browserId, string path);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserDoubleClickCallbackDelegate(ulong browserId, string path);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeNodeSetTextDelegate(IntPtr handle, ulong nodeId, string text);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TreeNodeGetUserDataDelegate(IntPtr handle, ulong nodeId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeNodeSetSelectedDelegate(IntPtr handle, ulong nodeId, bool selected);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void TreeViewClearSelectionDelegate(IntPtr handle, ulong treeViewId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreatePopupMenuDelegate(IntPtr handle, ulong parentId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuAddItemDelegate(IntPtr handle, ulong menuId, string text, string shortcut, int actionId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuAddSeparatorDelegate(IntPtr handle, ulong menuId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuShowDelegate(IntPtr handle, ulong menuId, float x, float y);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuHideDelegate(IntPtr handle, ulong menuId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool PopupMenuIsVisibleDelegate(IntPtr handle, ulong menuId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void PopupMenuSetOnClickThunkPtrDelegate(IntPtr handle, ulong menuId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateGridViewDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, float cellSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint GridViewAddItemDelegate(IntPtr handle, ulong gridId, string label, ulong userData);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewRemoveItemDelegate(IntPtr handle, ulong gridId, int index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewSetSelectedDelegate(IntPtr handle, ulong gridId, int index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int GridViewGetSelectedDelegate(IntPtr handle, ulong gridId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong GridViewGetSelectedUserDataDelegate(IntPtr handle, ulong gridId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewClearDelegate(IntPtr handle, ulong gridId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int GridViewItemCountDelegate(IntPtr handle, ulong gridId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GridViewSetOnClickThunkPtrDelegate(IntPtr handle, ulong gridId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateDialogDelegate(IntPtr handle, ulong parentId, string title, float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogSetContentDelegate(IntPtr handle, ulong dialogId, ulong contentId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogAddButtonDelegate(IntPtr handle, ulong dialogId, string text, int action);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogShowDelegate(IntPtr handle, ulong dialogId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogHideDelegate(IntPtr handle, ulong dialogId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool DialogIsVisibleDelegate(IntPtr handle, ulong dialogId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int DialogGetResultDelegate(IntPtr handle, ulong dialogId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void DialogSetOnResultThunkPtrDelegate(IntPtr handle, ulong dialogId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateFileBrowserDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, string initialPath);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserSetPathDelegate(IntPtr handle, ulong browserId, string path);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserSetFilterDelegate(IntPtr handle, ulong browserId, string filter);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserNavigateUpDelegate(IntPtr handle, ulong browserId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserRefreshDelegate(IntPtr handle, ulong browserId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool FileBrowserGetSelectedPathDelegate(IntPtr handle, ulong browserId, IntPtr buffer, int size);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool FileBrowserGetCurrentPathDelegate(IntPtr handle, ulong browserId, IntPtr buffer, int size);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserSetOnSelectThunkPtrDelegate(IntPtr handle, ulong browserId, IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void FileBrowserSetOnDoubleClickThunkPtrDelegate(IntPtr handle, ulong browserId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateCheckboxDelegate(IntPtr handle, ulong parentId, float width, float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateCheckboxInParentDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, [MarshalAs(UnmanagedType.LPStr)] string text);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void CheckboxSetCheckedDelegate(IntPtr handle, ulong widgetId, uint isChecked);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint CheckboxGetCheckedDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void CheckboxSetOnChangeThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void CheckboxChangeCallbackDelegate(ulong widgetId, bool isChecked);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void CheckboxSetTextDelegate(IntPtr handle, ulong widgetId, [MarshalAs(UnmanagedType.LPStr)] string text);

        // Slider delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateSliderDelegate(IntPtr handle, ulong parentId, float width, float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateSliderInParentDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, float min, float max, float value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SliderSetValueDelegate(IntPtr handle, ulong widgetId, float value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate float SliderGetValueDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SliderSetRangeDelegate(IntPtr handle, ulong widgetId, float min, float max);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SliderSetOnChangeThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SliderChangeCallbackDelegate(ulong widgetId, float value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SliderSetStepDelegate(IntPtr handle, ulong widgetId, float step);

        // ScrollView delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateScrollViewDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ScrollViewSetScrollOffsetDelegate(IntPtr handle, ulong widgetId, float offsetY);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate float ScrollViewGetScrollOffsetDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ScrollViewSetShowScrollbarsDelegate(IntPtr handle, ulong widgetId, uint showV, uint showH);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ScrollViewSetContentSizeDelegate(IntPtr handle, ulong widgetId, float contentWidth, float contentHeight);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ScrollViewSetOnScrollThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ScrollViewScrollCallbackDelegate(ulong widgetId, float offsetY);

        // SplitView delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateSplitViewDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height, uint orientation);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SplitViewSetSplitRatioDelegate(IntPtr handle, ulong widgetId, float ratio);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate float SplitViewGetSplitRatioDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SplitViewSetMinRatioDelegate(IntPtr handle, ulong widgetId, float min);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SplitViewSetMaxRatioDelegate(IntPtr handle, ulong widgetId, float max);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SplitViewSetOnRatioChangeThunkPtrDelegate(IntPtr handle, ulong widgetId, IntPtr callbackPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SplitViewRatioChangeCallbackDelegate(ulong widgetId, float ratio);

        // Image delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong CreateImageDelegate(IntPtr handle, ulong parentId, float x, float y, float width, float height);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ImageSetTextureIdDelegate(IntPtr handle, ulong widgetId, ulong textureId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong ImageGetTextureIdDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ImageSetScaleModeDelegate(IntPtr handle, ulong widgetId, uint scaleMode);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ImageSetUvDelegate(IntPtr handle, ulong widgetId, float uvX, float uvY, float uvW, float uvH);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetWidgetLayerDelegate(IntPtr handle, ulong widgetId, uint layer);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint GetWidgetLayerDelegate(IntPtr handle, ulong widgetId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate IntPtr SceneCreateDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneDestroyDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate IntPtr SceneGetExistingPtrDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint SceneRootEntityCountDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetRootEntityIdAtDelegate(IntPtr scene, uint index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneCreateCubeDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneCreatePlaneDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneCreateCornellBoxDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneCreateDirectionalLightDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneAttachScriptDelegate(IntPtr scene, ulong entityId, string scriptPath, string className);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetGameStateDelegate(IntPtr scene, int state);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneGetGameStateDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong ScenePickEntityDelegate(IntPtr scene, float ox, float oy, float oz, float dx, float dy, float dz);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSelectEntityDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneAddToSelectionDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneRemoveFromSelectionDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneToggleSelectionDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetFirstSelectedEntityIdDelegate(IntPtr scene);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint ThemeGetModeDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint ThemeSetModeDelegate(uint mode);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint ThemeColorDelegate(uint role);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint ThemeRoleCountDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneUpdateDelegate(IntPtr scene, float deltaTime);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetRendererGameStateDelegate(int state);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int GetRendererGameStateDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetEntityTransformDelegate(float px, float py, float pz,
                                                         float rx, float ry, float rz, float rw,
                                                         float sx, float sy, float sz);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetEntityAngleDelegate(float angle);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate float GetEntityAngleDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneGetEntityPositionDelegate(IntPtr scene, ulong entityId, out float x, out float y, out float z);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneGetEntityRotationDelegate(IntPtr scene, ulong entityId, out float x, out float y, out float z, out float w);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneGetEntityScaleDelegate(IntPtr scene, ulong entityId, out float x, out float y, out float z);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetEntityPositionDelegate(IntPtr scene, ulong entityId, float x, float y, float z);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetEntityScaleDelegate(IntPtr scene, ulong entityId, float x, float y, float z);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneRotateEntityDelegate(IntPtr scene, ulong entityId, float angleDegrees);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetEntityNameDelegate(IntPtr scene, ulong entityId, string name);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneGetEntityNameDelegate(IntPtr scene, ulong entityId, IntPtr buffer, int bufferSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetSelectedEntityDelegate(ulong entityId, bool selected);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneAttachScriptBindingDelegate(IntPtr scene, ulong entityId, string scriptPath, string className);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneRemoveScriptBindingDelegate(IntPtr scene, ulong entityId, ulong scriptIndex);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetScriptBindingCountDelegate(IntPtr scene, ulong entityId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool SceneGetScriptBindingInfoDelegate(IntPtr scene, ulong entityId, ulong index, IntPtr pathBuffer, int pathBufferSize, IntPtr classBuffer, int classBufferSize, out bool enabled);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetScriptBindingEnabledDelegate(IntPtr scene, ulong entityId, ulong index, bool enabled);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetScriptBindingInstanceIdDelegate(IntPtr scene, ulong entityId, ulong index, ulong instanceId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetScriptBindingInstanceIdDelegate(IntPtr scene, ulong entityId, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneCreateEntityDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetEntityCountDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetEntityIdDelegate(IntPtr scene, ulong index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneRemoveEntityDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneSetParentDelegate(IntPtr scene, ulong entityId, ulong parentId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetParentDelegate(IntPtr scene, ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetChildCountDelegate(IntPtr scene, ulong parentId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetChildIdDelegate(IntPtr scene, ulong parentId, ulong index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint EntityGetPropertyCountDelegate();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate IntPtr EntityGetPropertyNameDelegate(uint index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint EntityGetPropertyTypeDelegate(uint index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate IntPtr EntityGetPropertyCategoryDelegate(uint index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntityGetPropertyReadOnlyDelegate(uint index);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntityGetPropertyValueFloat3Delegate(IntPtr scene, ulong entityId, IntPtr propertyName, out float x, out float y, out float z);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntitySetPropertyValueFloat3Delegate(IntPtr scene, ulong entityId, IntPtr propertyName, float x, float y, float z);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntityGetPropertyValueFloatDelegate(IntPtr scene, ulong entityId, IntPtr propertyName, out float value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntitySetPropertyValueFloatDelegate(IntPtr scene, ulong entityId, IntPtr propertyName, float value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint EntityGetPropertyValueStringDelegate(IntPtr scene, ulong entityId, IntPtr propertyName, IntPtr outBuf, uint bufLen);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool EntitySetPropertyValueStringDelegate(IntPtr scene, ulong entityId, IntPtr propertyName, IntPtr value);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetLibraryGetCategoryCountDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool AssetLibraryGetCategoryNameDelegate(int index, IntPtr buffer, int bufferSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetLibraryGetAssetCountDelegate(int categoryIndex);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool AssetLibraryGetAssetInfoDelegate(int categoryIndex, int assetIndex, 
            out ulong id, IntPtr nameBuffer, int nameSize, out uint type, IntPtr descBuffer, int descSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetLibraryCreateEntityFromTemplateDelegate(IntPtr scene, ulong templateId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetLibraryCreateMeshEntityDelegate(IntPtr scene, uint meshType);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetLibraryLoadTextureDelegate([MarshalAs(UnmanagedType.LPStr)] string path);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetLibraryLoadMeshDelegate([MarshalAs(UnmanagedType.LPStr)] string path);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectCreateNewDelegate([MarshalAs(UnmanagedType.LPStr)] string name, [MarshalAs(UnmanagedType.LPStr)] string path);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectLoadDelegate([MarshalAs(UnmanagedType.LPStr)] string path);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectSaveDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectGetNameDelegate(IntPtr buffer, int size);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectGetPathDelegate(IntPtr buffer, int size);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int ProjectGetEntityCountDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectIsLoadedDelegate();
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ProjectSyncToSceneDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ProjectSyncFromSceneDelegate(IntPtr scene);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectGetSettingsDelegate(out uint width, out uint height, out uint fps);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectSetSettingsDelegate(uint width, uint height, uint fps);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectGetEntityInfoDelegate(ulong entityId, IntPtr nameBuffer, int nameSize,
            IntPtr posBuffer, IntPtr rotBuffer, IntPtr scaleBuffer, IntPtr meshTypeBuffer, int meshTypeSize);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectAddEntityDelegate(ulong entityId, [MarshalAs(UnmanagedType.LPStr)] string name,
            float posX, float posY, float posZ, float rotX, float rotY, float rotZ,
            float scaleX, float scaleY, float scaleZ, [MarshalAs(UnmanagedType.LPStr)] string meshType);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool ProjectRemoveEntityDelegate(ulong entityId);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate IntPtr SceneSnapshotJsonDelegate(IntPtr scene);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SceneFreeJsonDelegate(IntPtr ptr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate bool SceneRestoreJsonDelegate(IntPtr scene, IntPtr json);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void SetWidgetVisibleDelegate(IntPtr handle, ulong widgetId, bool visible);

        // Automated UI Testing delegates
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SimulateClickAtDelegate(IntPtr widgetTree, IntPtr eventDispatcher, float x, float y);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint WidgetGetTypeDelegate(IntPtr handle, ulong widgetId, IntPtr buf, uint bufLen);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint WidgetGetLayoutDelegate(IntPtr handle, ulong widgetId, IntPtr outLayout);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint WidgetGetAbsoluteLayoutDelegate(IntPtr handle, ulong widgetId, IntPtr outLayout);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong WidgetGetParentDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint WidgetGetChildCountDelegate(IntPtr handle, ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong WidgetGetChildIdDelegate(IntPtr handle, ulong widgetId, uint index);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint WidgetGetTotalCountDelegate(IntPtr handle);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate uint DebugDumpTreeToBufferDelegate(IntPtr handle, IntPtr buf, uint bufLen);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int CaptureScreenshotToFileDelegate(IntPtr pathPtr);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void WidgetCallbackDelegate(ulong widgetId);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void ResizeCallbackDelegate(float width, float height);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void GlobalClickCallbackDelegate(float x, float y);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void UpdateCallbackDelegate(float deltaTime);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RegisterGlobalClickDelegate(IntPtr callbackPtr);
        public delegate void RegisterKeyDelegate(IntPtr callbackPtr);
        public delegate void RegisterMouseMoveDelegate(IntPtr callbackPtr);
        public delegate void RegisterMouseWheelDelegate(IntPtr callbackPtr);
        public delegate void RegisterTreeNodeRightClickDelegate(IntPtr callbackPtr);
        
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate void RegisterUpdateDelegate(IntPtr callbackPtr);

        // 0.2 渲染质量 / PBR FFI（Rust: engine/examples/src/editor/ffi_impl.rs）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int RendererSetQualityPresetDelegate(int preset);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int RendererPbrActiveDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong RendererGetPbrSummaryDelegate(IntPtr buffer, ulong bufferSize);

        // 0.2 音频 / 资产数据库 FFI（Rust: engine/examples/src/editor/audio_asset_ffi.rs）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioInitDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioShutdownDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioPlayFirstAssetDelegate(int looping);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioPauseDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioResumeDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioStopDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioSetMasterVolumeDelegate(float volume);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AudioSetListenerDelegate(float x, float y, float z);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AudioGetSummaryDelegate(IntPtr buffer, ulong bufferSize);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetOpenProjectDelegate(IntPtr path);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetScanDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetImportGltfDelegate(IntPtr path);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetCountDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetGetSummaryDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AssetGetAssetDelegate(
            int index, IntPtr idBuffer, ulong idSize, IntPtr pathBuffer, ulong pathSize);

        // 0.3 材质纹理列表 FFI（task-45）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AssetTextureListJsonDelegate(IntPtr buffer, ulong bufferSize);

        // 0.2 Prefab / SceneManager / Player 导出 FFI（Rust: editor/prefab_scene_player_ffi.rs）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PrefabCaptureFromSceneDelegate(
            IntPtr scene, ulong entityId, IntPtr name, IntPtr path);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PrefabInstantiateDelegate(
            IntPtr scene, IntPtr path, ulong parentId, float x, float y, float z);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneManagerSaveCurrentDelegate(IntPtr name);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneManagerLoadFileDelegate(IntPtr name, IntPtr path);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneManagerSwitchDelegate(IntPtr name);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneManagerUnloadDelegate(IntPtr name);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneManagerCountDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneManagerCurrentNameDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneManagerNamesDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PlayerExportDryRunDelegate(IntPtr requestJson);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PlayerExportBuildDelegate(IntPtr requestJson);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PlayerExportSummaryDelegate(IntPtr buffer, ulong bufferSize);

        // 0.2 per-entity PBR 材质 FFI（task-26）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int SceneSetEntityPbrMaterialDelegate(IntPtr scene, ulong entityId, IntPtr json);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong SceneGetEntityPbrMaterialDelegate(
            IntPtr scene, ulong entityId, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int EditorSyncPbrMaterialsNowDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        public delegate bool EditorPreparePbrTextureDelegate([MarshalAs(UnmanagedType.LPUTF8Str)] string path);

        // 0.3 编辑器 Profiler FFI（task-39）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong ProfilerSnapshotJsonDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int ProfilerResetDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int ProfilerFrameCountDelegate();

        // 0.3 Build Settings FFI（task-41）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong BuildSettingsSnapshotJsonDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int BuildSettingsSaveJsonDelegate(IntPtr json);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int BuildSettingsValidateJsonDelegate(IntPtr json, IntPtr errors, ulong errorsSize);

        // 0.3 动画时间轴 FFI（task-43）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AnimationAssetSummaryDelegate(IntPtr path, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate double AnimationPreviewTickDelegate(float dt, int playing);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewSetClipDelegate(int index);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate double AnimationPreviewSetTimeDelegate(float time);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewPlayDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewPauseDelegate();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AnimationPreviewSnapshotDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewInitGraphDelegate(IntPtr path, int clipIndex);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewSetStateDelegate(IntPtr name);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong AnimationPreviewStateSnapshotDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int AnimationPreviewGraphFreeDelegate();

        // 0.4 项目模板 FFI（task-49）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong TemplateListJsonDelegate(IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int TemplateCreateDelegate(IntPtr templateId, IntPtr destDir, IntPtr projectName);

        // 0.4 包管理器 FFI（task-52）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PackageRegistryListJsonDelegate(IntPtr registryDir, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PackageInstallJsonDelegate(IntPtr projectRoot, IntPtr registryDir, IntPtr name, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PackageInstalledJsonDelegate(IntPtr projectRoot, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PackageUninstallDelegate(IntPtr projectRoot, IntPtr name);

        // 0.4 声明式插件 FFI（task-55）
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PluginListJsonDelegate(IntPtr projectRoot, IntPtr buffer, ulong bufferSize);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate int PluginSetEnabledDelegate(IntPtr projectRoot, IntPtr id, int enabled);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        public delegate ulong PluginCommandsJsonDelegate(IntPtr projectRoot, IntPtr buffer, ulong bufferSize);

        // Rust 的 bool 为一个字节，usize 随目标平台指针宽度变化。
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool DockUpdateDelegate(IntPtr data, UIntPtr length, uint action);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate ulong InspectorRowDelegate(IntPtr handle, ulong parentId,
            [MarshalAs(UnmanagedType.LPUTF8Str)] string name, uint kind, uint readOnly);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool DockTransferDelegate(IntPtr handle, ulong source, ulong destination,
            ulong contentId, UIntPtr at);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate ulong TreeViewHitTestDelegate(IntPtr handle, ulong treeViewId, float x, float y);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate uint TreeViewRangeDelegate(IntPtr handle, ulong treeViewId,
            ulong anchor, ulong target, IntPtr values, uint capacity);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool SetPreviewAspectDelegate(IntPtr handle, ulong id, uint mode);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool PreviewBoundsDelegate(IntPtr handle, ulong id,
            [Out, MarshalAs(UnmanagedType.LPArray, SizeConst = 4)] float[] bounds);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool PreviewPickDelegate(IntPtr handle, ulong id, float x, float y,
            out float u, out float v);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void SetEditorGridVisibleDelegate([MarshalAs(UnmanagedType.I1)] bool visible);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool SceneWorldBoundsDelegate(IntPtr scene, ulong entityId,
            [Out, MarshalAs(UnmanagedType.LPArray, SizeConst = 6)] float[] bounds);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool SetSceneViewModeDelegate(uint mode);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool GridViewSetCellSizeDelegate(IntPtr handle, ulong gridId, float size);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int GridViewHitTestDelegate(IntPtr handle, ulong gridId, float x, float y);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void InputFieldFocusDelegate(IntPtr handle, ulong id);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void ButtonSetIconDelegate(IntPtr handle, ulong id, uint icon);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void TreeNodeSetIconDelegate(IntPtr handle, ulong nodeId, uint icon);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        [return: MarshalAs(UnmanagedType.I1)]
        private delegate bool TabWidgetSelectContentDelegate(IntPtr handle, ulong tab, ulong content);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int SceneCommandDelegate([MarshalAs(UnmanagedType.LPStr)] string request,
            [Out] byte[] response, int capacity);

        // 游戏帧和检查器都在主线程回调中调用，复用缓冲区，不持有本机内存。
        private static SceneCommandDelegate _voxelCommand, _pixelCommand;
        private static readonly byte[] SceneResponse = new byte[4096];
        public static bool VoxelCommand(string request, out string response)
            => SceneCommand(_voxelCommand, request, out response);
        public static bool PixelCommand(string request, out string response)
            => SceneCommand(_pixelCommand, request, out response);
        private static bool SceneCommand(SceneCommandDelegate command, string request, out string response)
        {
            response = "";
            if (command == null || string.IsNullOrEmpty(request)) return false;
            SceneResponse[0] = 0;
            int rc = command(request, SceneResponse, SceneResponse.Length);
            int size = Array.IndexOf(SceneResponse, (byte)0);
            if (size <= 0) return false;
            response = System.Text.Encoding.UTF8.GetString(SceneResponse, 0, size);
            return rc == 0;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct FfiContext
        {
            public IntPtr ui_get_primary_button_id;
            public IntPtr ui_set_primary_button_id;
            public IntPtr ui_widget_set_text;
            public IntPtr ui_button_set_on_click_thunk_ptr;
            public IntPtr ui_register_update_thunk_ptr;
            public IntPtr ui_register_resize_thunk_ptr;
            public IntPtr ui_register_global_click_thunk_ptr;
            public IntPtr ui_register_key_thunk_ptr;
            public IntPtr ui_register_mouse_move_thunk_ptr;
            public IntPtr ui_register_mouse_wheel_thunk_ptr;
            public IntPtr ui_register_tree_node_right_click_thunk_ptr;
            public IntPtr ui_trigger_resize;
            public IntPtr ui_get_screen_size;
            public IntPtr ui_set_content_scale;
            public IntPtr ui_get_content_scale;
            public IntPtr ui_create_button;
            public IntPtr ui_create_label;
            public IntPtr ui_create_panel;
            public IntPtr ui_create_vstack;
            public IntPtr ui_create_vstack_in_parent;
            public IntPtr ui_create_hstack;
            public IntPtr ui_create_hstack_in_parent;
            public IntPtr ui_create_button_in_parent;
            public IntPtr ui_create_label_in_parent;
            public IntPtr ui_create_panel_in_parent;
            public IntPtr ui_create_preview_window;
            public IntPtr ui_set_preview_texture;
            public IntPtr ui_get_root_id;
            public IntPtr ui_clear_widget_tree;
            public IntPtr ui_set_widget_layout;
            public IntPtr ui_widget_set_position;
            public IntPtr ui_widget_set_size;
            public IntPtr ui_widget_set_layer;
            public IntPtr ui_widget_get_layer;
            public IntPtr ui_remove_widget;
            public IntPtr ui_create_text_edit;
            public IntPtr ui_create_text_edit_in_parent;
            public IntPtr ui_text_edit_set_text;
            public IntPtr ui_text_edit_insert_char;
            public IntPtr ui_text_edit_delete_char;
            public IntPtr ui_text_edit_get_text_len;
            public IntPtr ui_text_edit_get_text;
            public IntPtr ui_text_edit_show_line_numbers;
            public IntPtr ui_trigger_hot_reload;
            public IntPtr ui_set_game_preview_extent;
            public IntPtr ui_set_camera_params;
            public IntPtr ui_is_preview_window_selected;
            public IntPtr ui_set_preview_window_selected;
            public IntPtr ui_set_preview_window_edit_mode;
            public IntPtr ui_create_list;
            public IntPtr ui_create_list_in_parent;
            public IntPtr ui_create_list_item;
            public IntPtr ui_create_list_item_in_parent;
            public IntPtr ui_list_item_set_text;
            public IntPtr ui_list_item_set_font_size;
            public IntPtr ui_create_dropdown;
            public IntPtr ui_dropdown_set_options;
            public IntPtr ui_dropdown_set_selected;
            public IntPtr ui_dropdown_get_selected;
            public IntPtr ui_dropdown_set_on_select_thunk_ptr;
            public IntPtr ui_create_input_field;
            public IntPtr ui_input_field_set_text;
            public IntPtr ui_input_field_get_text;
            public IntPtr ui_input_field_set_on_change_thunk_ptr;
            public IntPtr ui_input_field_set_placeholder;
            public IntPtr ui_create_checkbox;
            public IntPtr ui_create_checkbox_in_parent;
            public IntPtr ui_checkbox_set_checked;
            public IntPtr ui_checkbox_get_checked;
            public IntPtr ui_checkbox_set_on_change_thunk_ptr;
            public IntPtr ui_checkbox_set_text;
            // Slider
            public IntPtr ui_create_slider;
            public IntPtr ui_create_slider_in_parent;
            public IntPtr ui_slider_set_value;
            public IntPtr ui_slider_get_value;
            public IntPtr ui_slider_set_range;
            public IntPtr ui_slider_set_on_change_thunk_ptr;
            public IntPtr ui_slider_set_step;
            // ScrollView
            public IntPtr ui_create_scroll_view;
            public IntPtr ui_scroll_view_set_scroll_offset;
            public IntPtr ui_scroll_view_get_scroll_offset;
            public IntPtr ui_scroll_view_set_show_scrollbars;
            public IntPtr ui_scroll_view_set_content_size;
            public IntPtr ui_scroll_view_set_on_scroll_thunk_ptr;
            // SplitView
            public IntPtr ui_create_split_view;
            public IntPtr ui_split_view_set_split_ratio;
            public IntPtr ui_split_view_get_split_ratio;
            public IntPtr ui_split_view_set_min_ratio;
            public IntPtr ui_split_view_set_max_ratio;
            public IntPtr ui_split_view_set_on_ratio_change_thunk_ptr;
            // Image
            public IntPtr ui_create_image;
            public IntPtr ui_image_set_texture_id;
            public IntPtr ui_image_get_texture_id;
            public IntPtr ui_image_set_scale_mode;
            public IntPtr ui_image_set_uv;
            public IntPtr ui_create_tab_widget;
            public IntPtr ui_tab_widget_add_tab;
            public IntPtr ui_tab_widget_set_active;
            public IntPtr ui_tab_widget_get_active;
            public IntPtr ui_tab_widget_remove_tab;
            public IntPtr ui_tab_widget_set_on_select_thunk_ptr;
            public IntPtr ui_tab_widget_set_on_close_thunk_ptr;
            public IntPtr ui_tab_widget_get_tab_count;
            public IntPtr ui_create_tree_view;
            public IntPtr ui_tree_view_add_node;
            public IntPtr ui_tree_view_remove_node;
            public IntPtr ui_tree_view_set_selected;
            public IntPtr ui_tree_view_get_selected;
            public IntPtr ui_tree_view_expand_node;
            public IntPtr ui_tree_view_collapse_node;
            public IntPtr ui_tree_view_set_on_select_thunk_ptr;
            public IntPtr ui_tree_view_set_on_toggle_thunk_ptr;
            public IntPtr ui_tree_view_is_node_expanded;
            public IntPtr ui_tree_node_set_text;
            public IntPtr ui_tree_node_set_selected;
            public IntPtr ui_tree_node_get_user_data;
            public IntPtr ui_tree_view_clear_selection;
            public IntPtr ui_create_popup_menu;
            public IntPtr ui_popup_menu_add_item;
            public IntPtr ui_popup_menu_add_separator;
            public IntPtr ui_popup_menu_show;
            public IntPtr ui_popup_menu_hide;
            public IntPtr ui_popup_menu_is_visible;
            public IntPtr ui_popup_menu_set_on_click_thunk_ptr;
            public IntPtr ui_create_grid_view;
            public IntPtr ui_grid_view_add_item;
            public IntPtr ui_grid_view_remove_item;
            public IntPtr ui_grid_view_set_selected;
            public IntPtr ui_grid_view_get_selected;
            public IntPtr ui_grid_view_get_selected_user_data;
            public IntPtr ui_grid_view_clear;
            public IntPtr ui_grid_view_item_count;
            public IntPtr ui_grid_view_set_on_click_thunk_ptr;
            public IntPtr ui_create_dialog;
            public IntPtr ui_dialog_set_content;
            public IntPtr ui_dialog_add_button;
            public IntPtr ui_dialog_show;
            public IntPtr ui_dialog_hide;
            public IntPtr ui_dialog_is_visible;
            public IntPtr ui_dialog_get_result;
            public IntPtr ui_dialog_set_on_result_thunk_ptr;
            public IntPtr ui_create_file_browser;
            public IntPtr ui_file_browser_set_path;
            public IntPtr ui_file_browser_set_filter;
            public IntPtr ui_file_browser_navigate_up;
            public IntPtr ui_file_browser_refresh;
            public IntPtr ui_file_browser_get_selected_path;
            public IntPtr ui_file_browser_get_current_path;
            public IntPtr ui_file_browser_set_on_select_thunk_ptr;
            public IntPtr ui_file_browser_set_on_double_click_thunk_ptr;
            public IntPtr scene_create;
            public IntPtr scene_destroy;
            public IntPtr scene_get_existing_ptr;
            public IntPtr scene_root_entity_count;
            public IntPtr scene_get_root_entity_id_at;
            public IntPtr scene_create_cube;
            public IntPtr scene_create_plane;
            public IntPtr scene_create_cornell_box;
            public IntPtr scene_create_directional_light;
            public IntPtr scene_attach_script;
            public IntPtr scene_set_game_state;
            public IntPtr scene_get_game_state;
            public IntPtr scene_pick_entity;
            public IntPtr scene_select_entity;
            public IntPtr scene_add_to_selection;
            public IntPtr scene_remove_from_selection;
            public IntPtr scene_toggle_selection;
            public IntPtr scene_get_first_selected_entity_id;
            public IntPtr scene_update;
            public IntPtr set_renderer_game_state;
            public IntPtr get_renderer_game_state;
            public IntPtr set_entity_transform;
            public IntPtr set_entity_angle;
            public IntPtr get_entity_angle;
            public IntPtr scene_get_entity_position;
            public IntPtr scene_get_entity_rotation;
            public IntPtr scene_get_entity_scale;
            public IntPtr scene_set_entity_position;
            public IntPtr scene_set_entity_scale;
            public IntPtr scene_rotate_entity;
            public IntPtr scene_set_entity_name;
            public IntPtr scene_get_entity_name;
            public IntPtr set_selected_entity;
            public IntPtr scene_attach_script_binding;
            public IntPtr scene_remove_script_binding;
            public IntPtr scene_get_script_binding_count;
            public IntPtr scene_get_script_binding_info;
            public IntPtr scene_set_script_binding_enabled;
            public IntPtr scene_set_script_binding_instance_id;
            public IntPtr scene_get_script_binding_instance_id;
            public IntPtr scene_create_entity;
            public IntPtr scene_get_entity_count;
            public IntPtr scene_get_entity_id;
            public IntPtr scene_remove_entity;
            public IntPtr scene_set_parent;
            public IntPtr scene_get_parent;
            public IntPtr scene_get_child_count;
            public IntPtr scene_get_child_id;
            public IntPtr ui_entity_get_property_count;
            public IntPtr ui_entity_get_property_name;
            public IntPtr ui_entity_get_property_type;
            public IntPtr ui_entity_get_property_category;
            public IntPtr ui_entity_get_property_read_only;
            public IntPtr ui_entity_get_property_value_float3;
            public IntPtr ui_entity_set_property_value_float3;
            public IntPtr ui_entity_get_property_value_string;
            public IntPtr ui_entity_set_property_value_string;
            public IntPtr ui_entity_get_property_value_float;
            public IntPtr ui_entity_set_property_value_float;
            public IntPtr widget_tree_ptr;
            public IntPtr dfx_handle;
            public IntPtr dfx_log;
            public IntPtr dfx_trace_begin;
            public IntPtr dfx_trace_end;
            public IntPtr dfx_set_counter;
            public IntPtr dfx_perf_begin_frame;
            public IntPtr dfx_perf_end_frame;
            public IntPtr set_status_text;
            public IntPtr on_hot_reload_complete;
            public IntPtr register_hot_reload_complete_callback;
            public IntPtr ui_debug_print_widget_tree;
            public IntPtr ui_widget_set_flex_expand;
            public IntPtr ui_widget_set_cross_axis_fill;
            public IntPtr ui_widget_set_background_color;
            public IntPtr ui_label_set_wrap_mode;
            public IntPtr event_dispatcher_ptr;
            public IntPtr ui_simulate_click_at;
            public IntPtr ui_widget_get_type;
            public IntPtr ui_widget_get_layout;
            public IntPtr ui_widget_get_absolute_layout;
            public IntPtr ui_widget_get_parent;
            public IntPtr ui_widget_get_child_count;
            public IntPtr ui_widget_get_child_id;
            public IntPtr ui_widget_get_total_count;
            public IntPtr ui_debug_dump_tree_to_buffer;
            public IntPtr capture_screenshot_to_file;
            public IntPtr asset_library_get_category_count;
            public IntPtr asset_library_get_category_name;
            public IntPtr asset_library_get_asset_count;
            public IntPtr asset_library_get_asset_info;
            public IntPtr asset_library_create_entity_from_template;
            public IntPtr asset_library_create_mesh_entity;
            public IntPtr asset_library_load_texture;
            public IntPtr asset_library_load_mesh;
            public IntPtr project_create_new;
            public IntPtr project_load;
            public IntPtr project_save;
            public IntPtr project_get_name;
            public IntPtr project_get_path;
            public IntPtr project_get_entity_count;
            public IntPtr project_is_loaded;
            public IntPtr project_sync_to_scene;
            public IntPtr project_sync_from_scene;
            public IntPtr project_get_settings;
            public IntPtr project_set_settings;
            public IntPtr project_get_entity_info;
            public IntPtr project_add_entity;
            public IntPtr project_remove_entity;
            public IntPtr ui_set_widget_visible;
            // Pipeline FFI
            public IntPtr get_pipeline_names;
            public IntPtr switch_pipeline;
            public IntPtr get_active_pipeline_name;
            // Scene snapshot / undo-redo FFI (must stay at the tail to match Rust FfiContext)
            public IntPtr scene_snapshot_json;
            public IntPtr scene_free_json;
            public IntPtr scene_restore_json;
            // Theme FFI (tail; must match Rust FfiContext)
            public IntPtr ui_theme_get_mode;
            public IntPtr ui_theme_set_mode;
            public IntPtr ui_theme_color;
            public IntPtr ui_theme_role_count;
            public IntPtr ui_widget_set_text_color;
            public IntPtr ui_clear_widget_tree_keep_callbacks;
            public IntPtr ui_create_icon_in_parent;
            public IntPtr ui_icon_set_color;
            public IntPtr ui_icon_count;
            public IntPtr ui_grid_view_set_item_thumbnail;
            public IntPtr ui_text_edit_set_cursor_line;
            public IntPtr scene_set_entity_material;
            public IntPtr scene_get_entity_material;
            public IntPtr ui_tab_widget_move_tab;
            public IntPtr ui_tab_widget_set_reorderable;
            public IntPtr ui_register_tab_drag_end_thunk_ptr;
            public IntPtr ui_load_image_texture;
            public IntPtr set_gizmo_3d;
            // 0.2 渲染质量 / PBR FFI（tail；必须与 Rust FfiContext 字段顺序一致）
            public IntPtr renderer_set_quality_preset;
            public IntPtr renderer_pbr_active;
            public IntPtr renderer_get_pbr_summary;
            // 0.2 音频 FFI（tail；必须与 Rust FfiContext 字段顺序一致）
            public IntPtr audio_init;
            public IntPtr audio_shutdown;
            public IntPtr audio_play_first_asset;
            public IntPtr audio_pause;
            public IntPtr audio_resume;
            public IntPtr audio_stop;
            public IntPtr audio_set_master_volume;
            public IntPtr audio_set_listener;
            public IntPtr audio_get_summary;
            // 0.2 资产数据库 FFI（tail；必须与 Rust FfiContext 字段顺序一致）
            public IntPtr asset_open_project;
            public IntPtr asset_scan;
            public IntPtr asset_import_gltf;
            public IntPtr asset_count;
            public IntPtr asset_get_summary;
            public IntPtr asset_get_asset;
            public IntPtr asset_texture_list_json;
            // 0.2 Prefab / SceneManager / Player 导出 FFI（tail；必须与 Rust FfiContext 字段顺序一致）
            public IntPtr prefab_capture_from_scene;
            public IntPtr prefab_instantiate;
            public IntPtr scene_manager_save_current;
            public IntPtr scene_manager_load_file;
            public IntPtr scene_manager_switch;
            public IntPtr scene_manager_unload;
            public IntPtr scene_manager_count;
            public IntPtr scene_manager_current_name;
            public IntPtr scene_manager_names;
            public IntPtr player_export_dry_run;
            public IntPtr player_export_build;
            public IntPtr player_export_summary;
            // 0.2 per-entity PBR 材质 FFI（tail；必须与 Rust FfiContext 字段顺序一致）
            public IntPtr scene_set_entity_pbr_material_json;
            public IntPtr scene_get_entity_pbr_material_json;
            public IntPtr editor_sync_pbr_materials_now;
            // 0.3 编辑器 Profiler FFI（tail）
            public IntPtr profiler_snapshot_json;
            public IntPtr profiler_reset;
            public IntPtr profiler_frame_count;
            // 0.3 Build Settings FFI（tail）
            public IntPtr build_settings_snapshot_json;
            public IntPtr build_settings_save_json;
            public IntPtr build_settings_validate_json;
            // 0.3 动画时间轴 FFI（tail）
            public IntPtr animation_asset_summary;
            public IntPtr animation_preview_tick;
            public IntPtr animation_preview_set_clip;
            public IntPtr animation_preview_set_time;
            public IntPtr animation_preview_play;
            public IntPtr animation_preview_pause;
            public IntPtr animation_preview_snapshot;
            public IntPtr animation_preview_init_graph;
            public IntPtr animation_preview_set_state;
            public IntPtr animation_preview_state_snapshot;
            public IntPtr animation_preview_graph_free;
            // 0.4 项目模板 FFI（tail）
            public IntPtr template_list_json;
            public IntPtr template_create;
            // 0.4 包管理器 FFI（tail）
            public IntPtr package_registry_list_json;
            public IntPtr package_install_json;
            public IntPtr package_installed_json;
            public IntPtr package_uninstall;
            // 0.4 声明式插件 FFI（tail）
            public IntPtr plugin_list_json;
            public IntPtr plugin_set_enabled;
            public IntPtr plugin_commands_json;
            // Luma 编辑器控件，顺序与 Rust 保持一致。
            public IntPtr ui_dock_update;
            public IntPtr ui_inspector_row;
            public IntPtr ui_dock_transfer;
            public IntPtr ui_tree_view_hit_test;
            public IntPtr ui_tree_view_range;
            public IntPtr ui_set_preview_aspect;
            public IntPtr ui_preview_bounds;
            public IntPtr ui_preview_pick;
            public IntPtr set_editor_grid_visible;
            public IntPtr scene_world_bounds;
            public IntPtr set_scene_view_mode;
            public IntPtr ui_grid_view_set_cell_size;
            public IntPtr ui_grid_view_hit_test;
            public IntPtr ui_tree_node_set_icon;
            public IntPtr ui_tab_widget_select_content;
            public IntPtr editor_prepare_pbr_texture;
            public IntPtr voxel_command;
            public IntPtr pixel_command;
            public IntPtr ui_button_set_icon;
            public IntPtr ui_input_field_focus;
        }

        public static void InitFromContext(IntPtr contextPtr)
        {
            _ffi = Marshal.PtrToStructure<FfiContext>(contextPtr);
            _pixelCommand = _ffi.pixel_command == IntPtr.Zero ? null :
                Marshal.GetDelegateForFunctionPointer<SceneCommandDelegate>(_ffi.pixel_command);
            _voxelCommand = _ffi.voxel_command == IntPtr.Zero ? null :
                Marshal.GetDelegateForFunctionPointer<SceneCommandDelegate>(_ffi.voxel_command);
            _widgetTree = _ffi.widget_tree_ptr;
            _eventDispatcher = _ffi.event_dispatcher_ptr;
            
            if (_ffi.dfx_handle != IntPtr.Zero)
            {
                Log.Init(_ffi.dfx_handle);
                Log.SetFunctionPointers(_ffi.dfx_log, _ffi.dfx_trace_begin, _ffi.dfx_trace_end);
                Log.SetPerfFunctionPointers(_ffi.dfx_set_counter, _ffi.dfx_perf_begin_frame, _ffi.dfx_perf_end_frame);
            }
        }

        public static void GetScreenSize(out float width, out float height)
        {
            if (_ffi.ui_get_screen_size == IntPtr.Zero)
            {
                width = 800f;
                height = 600f;
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<GetScreenSizeDelegate>(_ffi.ui_get_screen_size);
            func(out width, out height);
        }

        public static float GetContentScale()
        {
            if (_ffi.ui_get_content_scale == IntPtr.Zero)
            {
                return 1.0f;
            }
            var func = Marshal.GetDelegateForFunctionPointer<GetContentScaleDelegate>(_ffi.ui_get_content_scale);
            return func();
        }

        public static void SetContentScale(float scale)
        {
            if (_ffi.ui_set_content_scale == IntPtr.Zero)
            {
                Log.Error("C#", "SetContentScale函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<SetContentScaleDelegate>(_ffi.ui_set_content_scale);
            func(scale);
        }

public static void RegisterResizeCallback(ResizeCallbackDelegate callback)
        {
            _savedResizeCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_resize_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterResizeThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterResizeDelegate>(_ffi.ui_register_resize_thunk_ptr);
            func(callbackPtr);
        }
        
        public static void RegisterGlobalClickCallback(GlobalClickCallbackDelegate callback)
        {
            _savedGlobalClickCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_global_click_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterGlobalClickThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterGlobalClickDelegate>(_ffi.ui_register_global_click_thunk_ptr);
            func(callbackPtr);
        }

        public static void RegisterKeyCallback(KeyCallbackDelegate callback)
        {
            _savedKeyCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_key_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterKeyThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterKeyDelegate>(_ffi.ui_register_key_thunk_ptr);
            func(callbackPtr);
        }

        public static void RegisterMouseMoveCallback(MouseMoveCallbackDelegate callback)
        {
            _savedMouseMoveCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_mouse_move_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterMouseMoveThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterMouseMoveDelegate>(_ffi.ui_register_mouse_move_thunk_ptr);
            func(callbackPtr);
        }

        public static void RegisterMouseWheelCallback(MouseWheelCallbackDelegate callback)
        {
            _savedMouseWheelCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_mouse_wheel_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterMouseWheelThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterMouseWheelDelegate>(_ffi.ui_register_mouse_wheel_thunk_ptr);
            func(callbackPtr);
        }

        public static void RegisterTreeNodeRightClickCallback(TreeNodeRightClickCallbackDelegate callback)
        {
            _savedTreeNodeRightClickCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_tree_node_right_click_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterTreeNodeRightClickThunkPtr函数指针为空");
                return;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RegisterTreeNodeRightClickDelegate>(_ffi.ui_register_tree_node_right_click_thunk_ptr);
            func(callbackPtr);
        }

        private static OnHotReloadCompleteDelegate _savedHotReloadCompleteCallback;

        public static void RegisterHotReloadCompleteCallback(OnHotReloadCompleteDelegate callback)
        {
            _savedHotReloadCompleteCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            // 注册回调到Rust侧（关键：让hot_reload.rs能调用C#的OnHotReloadComplete）
            if (_ffi.register_hot_reload_complete_callback != IntPtr.Zero)
            {
                var func = Marshal.GetDelegateForFunctionPointer<RegisterHotReloadCompleteCallbackDelegate>(_ffi.register_hot_reload_complete_callback);
                func(callbackPtr);
                Log.Info("C#", "RegisterHotReloadCompleteCallback已注册到Rust侧: ptr=" + callbackPtr.ToInt64());
            }
            else
            {
                Log.Error("C#", "register_hot_reload_complete_callback函数指针为空 — 无法注册HotReloadComplete回调到Rust侧!");
            }
        }

        public static void RegisterUpdateCallback(UpdateCallbackDelegate callback)
        {
            _savedUpdateCallback = callback;
            IntPtr callbackPtr = Marshal.GetFunctionPointerForDelegate(callback);
            
            if (_ffi.ui_register_update_thunk_ptr == IntPtr.Zero)
            {
                Log.Error("C#", "RegisterUpdateThunkPtr函数指针为空");
                return;
            }
            
            var func = Marshal.GetDelegateForFunctionPointer<RegisterUpdateDelegate>(_ffi.ui_register_update_thunk_ptr);
            func(callbackPtr);
        }

        // Property reflection API
        public static uint EntityGetPropertyCount()
        {
            if (_ffi.ui_entity_get_property_count == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyCount函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyCountDelegate>(_ffi.ui_entity_get_property_count);
            return func();
        }

        public static string EntityGetPropertyName(uint index)
        {
            if (_ffi.ui_entity_get_property_name == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyName函数指针为空");
                return "";
            }
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyNameDelegate>(_ffi.ui_entity_get_property_name);
            IntPtr namePtr = func(index);
            return namePtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(namePtr) ?? "" : "";
        }

        public static uint EntityGetPropertyType(uint index)
        {
            if (_ffi.ui_entity_get_property_type == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyType函数指针为空");
                return 0;
            }
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyTypeDelegate>(_ffi.ui_entity_get_property_type);
            return func(index);
        }

        public static string EntityGetPropertyCategory(uint index)
        {
            if (_ffi.ui_entity_get_property_category == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyCategory函数指针为空");
                return "";
            }
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyCategoryDelegate>(_ffi.ui_entity_get_property_category);
            IntPtr catPtr = func(index);
            return catPtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(catPtr) ?? "" : "";
        }

        public static bool EntityGetPropertyReadOnly(uint index)
        {
            if (_ffi.ui_entity_get_property_read_only == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyReadOnly函数指针为空");
                return true;
            }
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyReadOnlyDelegate>(_ffi.ui_entity_get_property_read_only);
            return func(index);
        }

        public static bool EntityGetPropertyValueFloat3(IntPtr scene, ulong entityId, string propertyName, out float x, out float y, out float z)
        {
            if (_ffi.ui_entity_get_property_value_float3 == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyValueFloat3函数指针为空");
                x = 0; y = 0; z = 0;
                return false;
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyValueFloat3Delegate>(_ffi.ui_entity_get_property_value_float3);
            bool result = func(scene, entityId, namePtr, out x, out y, out z);
            Marshal.FreeHGlobal(namePtr);
            return result;
        }

        public static bool EntitySetPropertyValueFloat3(IntPtr scene, ulong entityId, string propertyName, float x, float y, float z)
        {
            if (_ffi.ui_entity_set_property_value_float3 == IntPtr.Zero)
            {
                Log.Error("C#", "EntitySetPropertyValueFloat3函数指针为空");
                return false;
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            var func = Marshal.GetDelegateForFunctionPointer<EntitySetPropertyValueFloat3Delegate>(_ffi.ui_entity_set_property_value_float3);
            bool result = func(scene, entityId, namePtr, x, y, z);
            Marshal.FreeHGlobal(namePtr);
            return result;
        }

        public static bool EntityGetPropertyValueFloat(IntPtr scene, ulong entityId, string propertyName, out float value)
        {
            if (_ffi.ui_entity_get_property_value_float == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyValueFloat函数指针为空");
                value = 0;
                return false;
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyValueFloatDelegate>(_ffi.ui_entity_get_property_value_float);
            bool result = func(scene, entityId, namePtr, out value);
            Marshal.FreeHGlobal(namePtr);
            return result;
        }

        public static bool EntitySetPropertyValueFloat(IntPtr scene, ulong entityId, string propertyName, float value)
        {
            if (_ffi.ui_entity_set_property_value_float == IntPtr.Zero)
            {
                Log.Error("C#", "EntitySetPropertyValueFloat函数指针为空");
                return false;
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            var func = Marshal.GetDelegateForFunctionPointer<EntitySetPropertyValueFloatDelegate>(_ffi.ui_entity_set_property_value_float);
            bool result = func(scene, entityId, namePtr, value);
            Marshal.FreeHGlobal(namePtr);
            return result;
        }

        public static string EntityGetPropertyValueString(IntPtr scene, ulong entityId, string propertyName)
        {
            if (_ffi.ui_entity_get_property_value_string == IntPtr.Zero)
            {
                Log.Error("C#", "EntityGetPropertyValueString函数指针为空");
                return "";
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            IntPtr buffer = Marshal.AllocHGlobal(256);
            var func = Marshal.GetDelegateForFunctionPointer<EntityGetPropertyValueStringDelegate>(_ffi.ui_entity_get_property_value_string);
            uint len = func(scene, entityId, namePtr, buffer, 256);
            Marshal.FreeHGlobal(namePtr);
            string result = len > 0 ? Marshal.PtrToStringAnsi(buffer, (int)len) ?? "" : "";
            Marshal.FreeHGlobal(buffer);
            return result;
        }

        public static bool EntitySetPropertyValueString(IntPtr scene, ulong entityId, string propertyName, string value)
        {
            if (_ffi.ui_entity_set_property_value_string == IntPtr.Zero)
            {
                Log.Error("C#", "EntitySetPropertyValueString函数指针为空");
                return false;
            }
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(propertyName);
            IntPtr valuePtr = Marshal.StringToHGlobalAnsi(value);
            var func = Marshal.GetDelegateForFunctionPointer<EntitySetPropertyValueStringDelegate>(_ffi.ui_entity_set_property_value_string);
            bool result = func(scene, entityId, namePtr, valuePtr);
            Marshal.FreeHGlobal(namePtr);
            Marshal.FreeHGlobal(valuePtr);
            return result;
        }

        // === 0.2 渲染质量 / PBR（FFI: engine/examples/src/editor/ffi_impl.rs） ===

        /// <summary>质量档整数 → 显示名（3/tail 默认 Legacy）。</summary>
        public static string RendererQualityName(int preset)
        {
            switch (preset)
            {
                case 0: return "Low";
                case 1: return "Medium";
                case 2: return "High";
                default: return "Legacy";
            }
        }

        /// <summary>切换画质：0=Low 1=Medium 2=High 3=Legacy；返回 0 成功，负数失败。</summary>
        public static int RendererSetQualityPreset(int preset)
        {
            if (_ffi.renderer_set_quality_preset == IntPtr.Zero)
            {
                Log.Warn("C#", "RendererSetQualityPreset函数指针为空");
                return -1;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RendererSetQualityPresetDelegate>(_ffi.renderer_set_quality_preset);
            return func(preset);
        }

        /// <summary>PBR draw path 是否激活（false = legacy / 未初始化）。</summary>
        public static bool RendererPbrActive()
        {
            if (_ffi.renderer_pbr_active == IntPtr.Zero)
            {
                return false;
            }
            var func = Marshal.GetDelegateForFunctionPointer<RendererPbrActiveDelegate>(_ffi.renderer_pbr_active);
            return func() != 0;
        }

        /// <summary>PBR/质量档摘要字符串（状态栏展示；失败返回空串）。</summary>
        public static string RendererGetPbrSummary()
        {
            if (_ffi.renderer_get_pbr_summary == IntPtr.Zero)
            {
                return "";
            }
            const int bufferSize = 512;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<RendererGetPbrSummaryDelegate>(_ffi.renderer_get_pbr_summary);
                ulong written = func(buffer, (ulong)bufferSize);
                if (written == 0UL)
                {
                    return "";
                }
                return Marshal.PtrToStringAnsi(buffer, (int)written) ?? "";
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        // === 0.2 音频 FFI（Rust: audio_asset_ffi.rs） ===

        /// <summary>初始化音频引擎（幂等；无声卡自动降级）。返回 0 成功。</summary>
        public static int AudioInit()
        {
            if (_ffi.audio_init == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioInitDelegate>(_ffi.audio_init);
            return func();
        }

        /// <summary>关闭音频引擎。</summary>
        public static int AudioShutdown()
        {
            if (_ffi.audio_shutdown == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioShutdownDelegate>(_ffi.audio_shutdown);
            return func();
        }

        /// <summary>播放工程内第一个音频资产（WAV/OGG；无资产时内置测试音）。</summary>
        public static int AudioPlayFirstAsset(bool looping)
        {
            if (_ffi.audio_play_first_asset == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioPlayFirstAssetDelegate>(_ffi.audio_play_first_asset);
            return func(looping ? 1 : 0);
        }

        public static int AudioPause()
        {
            if (_ffi.audio_pause == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioPauseDelegate>(_ffi.audio_pause);
            return func();
        }

        public static int AudioResume()
        {
            if (_ffi.audio_resume == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioResumeDelegate>(_ffi.audio_resume);
            return func();
        }

        public static int AudioStop()
        {
            if (_ffi.audio_stop == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioStopDelegate>(_ffi.audio_stop);
            return func();
        }

        public static int AudioSetMasterVolume(float volume)
        {
            if (_ffi.audio_set_master_volume == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioSetMasterVolumeDelegate>(_ffi.audio_set_master_volume);
            return func(volume);
        }

        public static int AudioSetListener(float x, float y, float z)
        {
            if (_ffi.audio_set_listener == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AudioSetListenerDelegate>(_ffi.audio_set_listener);
            return func(x, y, z);
        }

        public static string AudioGetSummary()
        {
            if (_ffi.audio_get_summary == IntPtr.Zero) return "audio=off";
            const int bufferSize = 512;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<AudioGetSummaryDelegate>(_ffi.audio_get_summary);
                ulong written = func(buffer, (ulong)bufferSize);
                if (written == 0UL) return "audio=off";
                return Marshal.PtrToStringAnsi(buffer, (int)written) ?? "audio=off";
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        // === 0.2 资产数据库 FFI（AssetDatabase） ===

        /// <summary>打开工程资产数据库并扫描（空路径=当前工作目录）。返回 0 成功。</summary>
        public static int AssetOpenProject(string projectPath)
        {
            if (_ffi.asset_open_project == IntPtr.Zero) return -1;
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(projectPath ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<AssetOpenProjectDelegate>(_ffi.asset_open_project);
                return func(pathPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(pathPtr);
            }
        }

        /// <summary>重新扫描当前工程资产（0 成功，-1 未打开工程）。</summary>
        public static int AssetScan()
        {
            if (_ffi.asset_scan == IntPtr.Zero) return -1;
            var func = Marshal.GetDelegateForFunctionPointer<AssetScanDelegate>(_ffi.asset_scan);
            return func();
        }

        /// <summary>导入 glTF/GLB（支持绝对路径或工程相对逻辑路径）。</summary>
        public static int AssetImportGltf(string path)
        {
            if (_ffi.asset_import_gltf == IntPtr.Zero) return -1;
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(path ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<AssetImportGltfDelegate>(_ffi.asset_import_gltf);
                return func(pathPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(pathPtr);
            }
        }

        /// <summary>已注册资产总数（文件 + 子资产；未打开工程返回 0）。</summary>
        public static int AssetCount()
        {
            if (_ffi.asset_count == IntPtr.Zero) return 0;
            var func = Marshal.GetDelegateForFunctionPointer<AssetCountDelegate>(_ffi.asset_count);
            return func();
        }

        /// <summary>资产数据库摘要（project/assets/sub_assets/gltf/warnings）。</summary>
        public static string AssetGetSummary()
        {
            if (_ffi.asset_get_summary == IntPtr.Zero) return "assets=0 project=-";
            const int bufferSize = 512;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<AssetGetSummaryDelegate>(_ffi.asset_get_summary);
                ulong written = func(buffer, (ulong)bufferSize);
                if (written == 0UL) return "assets=0 project=-";
                return Marshal.PtrToStringAnsi(buffer, (int)written) ?? "assets=0 project=-";
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        /// <summary>查询第 index 个资产的 AssetId 与定位符；返回 false 表示越界/不可用。</summary>
        public static bool AssetGetAsset(int index, out string assetId, out string locator)
        {
            assetId = "";
            locator = "";
            if (_ffi.asset_get_asset == IntPtr.Zero) return false;
            const int bufferSize = 512;
            IntPtr idBuffer = Marshal.AllocHGlobal(bufferSize);
            IntPtr pathBuffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(idBuffer, 0, 0);
                Marshal.WriteByte(pathBuffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<AssetGetAssetDelegate>(_ffi.asset_get_asset);
                int rc = func(index, idBuffer, (ulong)bufferSize, pathBuffer, (ulong)bufferSize);
                if (rc != 0) return false;
                assetId = Marshal.PtrToStringAnsi(idBuffer) ?? "";
                locator = Marshal.PtrToStringAnsi(pathBuffer) ?? "";
                return assetId.Length > 0;
            }
            finally
            {
                Marshal.FreeHGlobal(idBuffer);
                Marshal.FreeHGlobal(pathBuffer);
            }
        }

        // === 0.2 Prefab FFI ===

        /// <summary>列出 AssetDatabase 中的 Texture 源资产（JSON：count/textures[]）。</summary>
        public static string AssetTextureListJson()
        {
            if (_ffi.asset_texture_list_json == IntPtr.Zero) return "";
            const int bufferSize = 32768;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<AssetTextureListJsonDelegate>(
                    _ffi.asset_texture_list_json);
                ulong written = func(buffer, (ulong)bufferSize);
                return written == 0UL ? "" : (Marshal.PtrToStringAnsi(buffer, (int)written) ?? "");
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        /// <summary>捕获场景实体子树为 Prefab JSON 文件；返回 0 成功。</summary>
        public static int PrefabCaptureFromScene(IntPtr scene, ulong entityId, string name, string path)
        {
            if (_ffi.prefab_capture_from_scene == IntPtr.Zero) return -1;
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(name ?? "");
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(path ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<PrefabCaptureFromSceneDelegate>(
                    _ffi.prefab_capture_from_scene);
                return func(scene, entityId, namePtr, pathPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
                Marshal.FreeHGlobal(pathPtr);
            }
        }

        /// <summary>从 Prefab JSON 文件实例化，返回新根实体 ID（0=失败）。</summary>
        public static ulong PrefabInstantiate(
            IntPtr scene, string prefabPath, ulong parentId, float x, float y, float z)
        {
            if (_ffi.prefab_instantiate == IntPtr.Zero) return 0;
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(prefabPath ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<PrefabInstantiateDelegate>(
                    _ffi.prefab_instantiate);
                return func(scene, pathPtr, parentId, x, y, z);
            }
            finally
            {
                Marshal.FreeHGlobal(pathPtr);
            }
        }

        // === 0.2 SceneManager FFI ===

        /// <summary>把当前编辑场景保存为命名场景槽（0 成功）。</summary>
        public static int SceneManagerSaveCurrent(string name)
        {
            if (_ffi.scene_manager_save_current == IntPtr.Zero) return -1;
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(name ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerSaveCurrentDelegate>(
                    _ffi.scene_manager_save_current);
                return func(namePtr);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
            }
        }

        /// <summary>从 Project JSON 文件加载场景槽（0 成功）。</summary>
        public static int SceneManagerLoadFile(string name, string path)
        {
            if (_ffi.scene_manager_load_file == IntPtr.Zero) return -1;
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(name ?? "");
            IntPtr pathPtr = Marshal.StringToHGlobalAnsi(path ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerLoadFileDelegate>(
                    _ffi.scene_manager_load_file);
                return func(namePtr, pathPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
                Marshal.FreeHGlobal(pathPtr);
            }
        }

        /// <summary>切换场景槽（0 成功；-2 表示当前场景尚未保存为场景槽）。</summary>
        public static int SceneManagerSwitch(string name)
        {
            if (_ffi.scene_manager_switch == IntPtr.Zero) return -1;
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(name ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerSwitchDelegate>(
                    _ffi.scene_manager_switch);
                return func(namePtr);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
            }
        }

        /// <summary>卸载场景槽（0 成功）。</summary>
        public static int SceneManagerUnload(string name)
        {
            if (_ffi.scene_manager_unload == IntPtr.Zero) return -1;
            IntPtr namePtr = Marshal.StringToHGlobalAnsi(name ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerUnloadDelegate>(
                    _ffi.scene_manager_unload);
                return func(namePtr);
            }
            finally
            {
                Marshal.FreeHGlobal(namePtr);
            }
        }

        /// <summary>场景槽数量。</summary>
        public static int SceneManagerCount()
        {
            if (_ffi.scene_manager_count == IntPtr.Zero) return 0;
            var func = Marshal.GetDelegateForFunctionPointer<SceneManagerCountDelegate>(
                _ffi.scene_manager_count);
            return func();
        }

        /// <summary>当前场景槽名（无则空串）。</summary>
        public static string SceneManagerCurrentName()
        {
            if (_ffi.scene_manager_current_name == IntPtr.Zero) return "";
            const int bufferSize = 4096;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerCurrentNameDelegate>(
                    _ffi.scene_manager_current_name);
                ulong written = func(buffer, (ulong)bufferSize);
                return written == 0UL ? "" : (Marshal.PtrToStringAnsi(buffer) ?? "");
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        /// <summary>全部场景槽名（排序）。</summary>
        public static string[] SceneManagerNames()
        {
            if (_ffi.scene_manager_names == IntPtr.Zero) return new string[0];
            const int bufferSize = 65536;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<SceneManagerNamesDelegate>(
                    _ffi.scene_manager_names);
                ulong written = func(buffer, (ulong)bufferSize);
                if (written == 0UL) return new string[0];
                string joined = Marshal.PtrToStringAnsi(buffer, (int)written) ?? "";
                string[] parts = joined.Split('\0');
                System.Collections.Generic.List<string> names = new System.Collections.Generic.List<string>();
                for (int i = 0; i < parts.Length; i++)
                {
                    if (!string.IsNullOrEmpty(parts[i])) names.Add(parts[i]);
                }
                return names.ToArray();
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }

        // === 0.2 Player 导出 dry-run FFI ===

        /// <summary>生成双平台 Player dry-run 计划（0 成功）。</summary>
        public static int PlayerExportDryRun(string requestJson)
        {
            if (_ffi.player_export_dry_run == IntPtr.Zero) return -1;
            IntPtr jsonPtr = Marshal.StringToHGlobalAnsi(requestJson ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<PlayerExportDryRunDelegate>(
                    _ffi.player_export_dry_run);
                return func(jsonPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(jsonPtr);
            }
        }

        /// <summary>真实构建当前平台 Player 包（0 成功，失败摘要见 PlayerExportSummary）。</summary>
        public static int PlayerExportBuild(string requestJson)
        {
            if (_ffi.player_export_build == IntPtr.Zero) return -1;
            IntPtr jsonPtr = Marshal.StringToHGlobalAnsi(requestJson ?? "");
            try
            {
                var func = Marshal.GetDelegateForFunctionPointer<PlayerExportBuildDelegate>(
                    _ffi.player_export_build);
                return func(jsonPtr);
            }
            finally
            {
                Marshal.FreeHGlobal(jsonPtr);
            }
        }

        /// <summary>最近一次 Player dry-run / 真实构建摘要。</summary>
        public static string PlayerExportSummary()
        {
            if (_ffi.player_export_summary == IntPtr.Zero) return "";
            const int bufferSize = 4096;
            IntPtr buffer = Marshal.AllocHGlobal(bufferSize);
            try
            {
                Marshal.WriteByte(buffer, 0, 0);
                var func = Marshal.GetDelegateForFunctionPointer<PlayerExportSummaryDelegate>(
                    _ffi.player_export_summary);
                ulong written = func(buffer, (ulong)bufferSize);
                return written == 0UL ? "" : (Marshal.PtrToStringAnsi(buffer, (int)written) ?? "");
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }
    }
}



