use parking_lot::Mutex;
use std::sync::LazyLock;

use super::trigger::*;

pub enum PendingCallback {
    GridViewClick { widget_id: u64, index: usize, user_data: u64 },
    PopupMenuClick { widget_id: u64, action_id: usize },
    PopupMenuClose { widget_id: u64 },
    TreeNodeSelect { widget_id: u64, user_data: u64 },
    TreeNodeToggle { widget_id: u64 },
    DropdownSelect { widget_id: u64, index: usize },
    TabSelect { widget_id: u64, index: usize },
    TabClose { widget_id: u64, index: usize },
    TabDragEnd { widget_id: u64, index: usize, x: f32, y: f32, title: String },
    ButtonClick { widget_id: u64 },
    InputFieldChange { widget_id: u64, text: String },
    DialogResult { dialog_id: u64, result: i32 },
    FileBrowserSelect { browser_id: u64, path: String },
    FileBrowserDoubleClick { browser_id: u64, path: String },
    FocusChange { widget_id: u64, is_focused: bool },
    EntitySelected { entity_id: u64, is_selected: bool },
    CheckboxChange { widget_id: u64, checked: bool },
    SliderChange { widget_id: u64, value: f32 },
    ScrollViewScroll { widget_id: u64, offset_y: f32 },
    SplitViewRatioChange { widget_id: u64, ratio: f32 },
    TreeNodeRightClick { widget_id: u64, x: f32, y: f32 },
}

static PENDING_CALLBACKS: LazyLock<Mutex<Vec<PendingCallback>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

pub fn queue_callback(callback: PendingCallback) {
    PENDING_CALLBACKS.lock().push(callback);
}

pub fn flush_pending_callbacks() {
    let callbacks: Vec<PendingCallback> = PENDING_CALLBACKS.lock().drain(..).collect();
    for cb in callbacks {
        match cb {
            PendingCallback::GridViewClick { widget_id, index, user_data } => {
                trigger_grid_view_click_callback(widget_id, index, user_data);
            }
            PendingCallback::PopupMenuClick { widget_id, action_id } => {
                trigger_popup_menu_click_callback(widget_id, action_id);
            }
            PendingCallback::PopupMenuClose { widget_id } => {
                trigger_popup_menu_close_callback(widget_id);
            }
            PendingCallback::TreeNodeSelect { widget_id, user_data } => {
                trigger_tree_node_select_callback(widget_id, user_data);
            }
            PendingCallback::TreeNodeToggle { widget_id } => {
                trigger_tree_node_toggle_callback(widget_id);
            }
            PendingCallback::DropdownSelect { widget_id, index } => {
                trigger_dropdown_select_callback(widget_id, index);
            }
            PendingCallback::TabSelect { widget_id, index } => {
                trigger_tab_select_callback(widget_id, index);
            }
            PendingCallback::ButtonClick { widget_id } => {
                trigger_onclick_callback(widget_id);
            }
            PendingCallback::InputFieldChange { widget_id, text } => {
                trigger_input_field_change_callback(widget_id, &text);
            }
            PendingCallback::TabDragEnd { widget_id, index, x, y, title } => {
                trigger_tab_drag_end(widget_id, index, x, y, &title);
            }
            PendingCallback::TabClose { widget_id, index } => {
                trigger_tab_close_callback(widget_id, index);
            }
            PendingCallback::DialogResult { dialog_id, result } => {
                trigger_dialog_result_callback(dialog_id, result);
            }
            PendingCallback::FileBrowserSelect { browser_id, path } => {
                trigger_file_browser_select_callback(browser_id, &path);
            }
            PendingCallback::FileBrowserDoubleClick { browser_id, path } => {
                trigger_file_browser_double_click_callback(browser_id, &path);
            }
            PendingCallback::FocusChange { widget_id, is_focused } => {
                trigger_focus_change_callback(widget_id, is_focused);
            }
            PendingCallback::EntitySelected { entity_id, is_selected } => {
                trigger_entity_selected_callback(entity_id, is_selected);
            }
            PendingCallback::CheckboxChange { widget_id, checked } => {
                trigger_checkbox_change_callback(widget_id, checked);
            }
            PendingCallback::SliderChange { widget_id, value } => {
                trigger_slider_change_callback(widget_id, value);
            }
            PendingCallback::ScrollViewScroll { widget_id, offset_y } => {
                trigger_scroll_view_scroll_callback(widget_id, offset_y);
            }
            PendingCallback::SplitViewRatioChange { widget_id, ratio } => {
                trigger_split_view_ratio_change_callback(widget_id, ratio);
            }
            PendingCallback::TreeNodeRightClick { widget_id, x, y } => {
                trigger_tree_node_right_click_callback(widget_id, x, y);
            }
        }
    }
}