use super::trigger::*;
pub use luma_retained::signals::{queue_callback, PendingCallback};

pub fn flush_pending_callbacks() {
    let callbacks: Vec<PendingCallback> = luma_retained::signals::take_pending_callbacks();
    for cb in callbacks {
        match cb {
            PendingCallback::GridViewClick {
                widget_id,
                index,
                user_data,
            } => {
                trigger_grid_view_click_callback(widget_id, index, user_data);
            }
            PendingCallback::PopupMenuClick {
                widget_id,
                action_id,
            } => {
                trigger_popup_menu_click_callback(widget_id, action_id);
            }
            PendingCallback::PopupMenuClose { widget_id } => {
                trigger_popup_menu_close_callback(widget_id);
            }
            PendingCallback::TreeNodeSelect {
                widget_id,
                user_data,
            } => {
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
            PendingCallback::TabDragEnd {
                widget_id,
                index,
                x,
                y,
                title,
            } => {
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
            PendingCallback::FocusChange {
                widget_id,
                is_focused,
            } => {
                trigger_focus_change_callback(widget_id, is_focused);
            }
            PendingCallback::GlobalClick { x, y } => ui_trigger_global_click(x, y),
            PendingCallback::CheckboxChange { widget_id, checked } => {
                trigger_checkbox_change_callback(widget_id, checked);
            }
            PendingCallback::SliderChange { widget_id, value } => {
                trigger_slider_change_callback(widget_id, value);
            }
            PendingCallback::ScrollViewScroll {
                widget_id,
                offset_y,
            } => {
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
