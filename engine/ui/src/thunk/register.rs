use hezhou_dfx::*;

use super::types::*;
use super::UI_CALLBACKS;

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_update_callback(callback: UpdateCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.update = Some(callback);
    dfx_info!("UI", "注册Update回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_onclick_callback(widget_id: u64, callback: WidgetCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.onclicks.insert(widget_id, callback);
    dfx_info!("UI", "注册OnClick回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_init_callback(callback: InitCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_init = Some(callback);
    dfx_info!("UI", "注册Init回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_resize_callback(callback: ResizeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_resize = Some(callback);
    dfx_info!("UI", "注册Resize回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_global_click_callback(callback: GlobalClickCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_global_click = Some(callback);
    dfx_info!("UI", "注册GlobalClick回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_key_callback(callback: KeyCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_key = Some(callback);
    dfx_info!("UI", "注册Key回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_mouse_move_callback(callback: MouseMoveCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_mouse_move = Some(callback);
    dfx_info!("UI", "注册MouseMove回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_dropdown_select_callback(widget_id: u64, callback: DropdownSelectCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_dropdown_select.insert(widget_id, callback);
    dfx_info!("UI", "注册DropdownSelect回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_input_field_change_callback(widget_id: u64, callback: InputFieldChangeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_input_field_change.insert(widget_id, callback);
    dfx_info!("UI", "注册InputFieldChange回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tab_select_callback(widget_id: u64, callback: TabSelectCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tab_select.insert(widget_id, callback);
    dfx_info!("UI", "注册TabSelect回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tab_close_callback(widget_id: u64, callback: TabCloseCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tab_close.insert(widget_id, callback);
    dfx_info!("UI", "注册TabClose回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tree_node_select_callback(_widget_id: u64, callback: TreeNodeSelectCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tree_node_select = Some(callback);
    dfx_debug!("UI", "注册TreeNodeSelect全局回调");
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tree_node_toggle_callback(_widget_id: u64, callback: TreeNodeToggleCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tree_node_toggle = Some(callback);
    dfx_debug!("UI", "注册TreeNodeToggle全局回调");
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_popup_menu_click_callback(widget_id: u64, callback: PopupMenuClickCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_popup_menu_click.insert(widget_id, callback);
    dfx_info!("UI", "注册PopupMenuClick回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_popup_menu_close_callback(widget_id: u64, callback: PopupMenuCloseCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_popup_menu_close.insert(widget_id, callback);
    dfx_info!("UI", "注册PopupMenuClose回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_grid_view_click_callback(widget_id: u64, callback: GridViewClickCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_grid_view_click.insert(widget_id, callback);
    dfx_info!("UI", "注册GridViewClick回调: widget={} callback={:?}", widget_id, callback);
}

pub(crate) fn remove_dialog_result_callback(widget_id: u64) {
    UI_CALLBACKS.lock().on_dialog_result.remove(&widget_id);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_dialog_result_callback(widget_id: u64, callback: DialogResultCallback) {
    luma_retained::signals::set_dialog_cleanup(remove_dialog_result_callback);
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_dialog_result.insert(widget_id, callback);
    dfx_info!("UI", "注册DialogResult回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_file_browser_select_callback(widget_id: u64, callback: FileBrowserSelectCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_file_browser_select.insert(widget_id, callback);
    dfx_info!("UI", "注册FileBrowserSelect回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_file_browser_double_click_callback(widget_id: u64, callback: FileBrowserDoubleClickCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_file_browser_double_click.insert(widget_id, callback);
    dfx_info!("UI", "注册FileBrowserDoubleClick回调: widget={} callback={:?}", widget_id, callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_focus_change_callback(callback: FocusChangeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_focus_change = Some(callback);
    dfx_info!("UI", "注册FocusChange回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_entity_selected_callback(callback: EntitySelectedCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_entity_selected = Some(callback);
    dfx_info!("UI", "注册EntitySelected回调: {:?}", callback);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_checkbox_change_callback(widget_id: u64, callback: CheckboxChangeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_checkbox_change.insert(widget_id, callback);
    dfx_debug!("UI", "注册CheckboxChange回调: widget={}", widget_id);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_slider_change_callback(widget_id: u64, callback: SliderChangeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_slider_change.insert(widget_id, callback);
    dfx_debug!("UI", "注册SliderChange回调: widget={}", widget_id);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_scroll_view_scroll_callback(widget_id: u64, callback: ScrollViewScrollCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_scroll_view_scroll.insert(widget_id, callback);
    dfx_debug!("UI", "注册ScrollViewScroll回调: widget={}", widget_id);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_split_view_ratio_change_callback(widget_id: u64, callback: SplitViewRatioChangeCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_split_view_ratio_change.insert(widget_id, callback);
    dfx_debug!("UI", "注册SplitViewRatioChange回调: widget={}", widget_id);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_mouse_wheel_callback(callback: MouseWheelCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_mouse_wheel = Some(callback);
    dfx_debug!("UI", "注册MouseWheel回调");
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tree_node_right_click_callback(callback: TreeNodeRightClickCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tree_node_right_click = Some(callback);
    dfx_debug!("UI", "注册TreeNodeRightClick全局回调");
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_register_tab_drag_end_callback(callback: crate::thunk::types::TabDragEndCallback) {
    let mut callbacks = UI_CALLBACKS.lock();
    callbacks.on_tab_drag_end = Some(callback);
}
