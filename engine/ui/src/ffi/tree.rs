use crate::*;
use hezhou_dfx::*;
use std::ffi::CStr;

use super::WidgetTreeHandle;
use crate::widgets::{TreeNode, TreeView};

// 所有入口都只在一次调用内借用宿主持有的 Arc。树锁在返回脚本前释放。
fn with_tree<R: Default>(
    handle: WidgetTreeHandle,
    operation: impl FnOnce(&mut WidgetTree) -> R,
) -> R {
    let Some(tree) = (unsafe { handle.as_ref() }) else {
        return R::default();
    };
    operation(&mut tree.lock())
}

fn with_view<R: Default>(
    handle: WidgetTreeHandle,
    id: u64,
    operation: impl FnOnce(&mut TreeView) -> R,
) -> R {
    with_tree(handle, |tree| {
        tree.get_widget_mut(WidgetId::from_raw(id))
            .and_then(|w| w.as_any_mut().downcast_mut::<TreeView>())
            .map(operation)
            .unwrap_or_default()
    })
}

fn with_node<R: Default>(
    handle: WidgetTreeHandle,
    id: u64,
    operation: impl FnOnce(&mut TreeNode) -> R,
) -> R {
    with_tree(handle, |tree| {
        tree.get_widget_mut(WidgetId::from_raw(id))
            .and_then(|w| w.as_any_mut().downcast_mut::<TreeNode>())
            .map(operation)
            .unwrap_or_default()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_create_tree_view(
    handle: WidgetTreeHandle,
    parent_id: u64,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> u64 {
    with_tree(handle, |tree| {
        let view = TreeView::new()
            .with_layout(x, y, width, height)
            .with_content_scale(crate::thunk::ui_get_content_scale());
        let id = view.id();
        let parent = if parent_id == 0 {
            tree.root.unwrap_or(WidgetId::invalid())
        } else {
            WidgetId::from_raw(parent_id)
        };
        tree.add_widget(Box::new(view), parent);
        id.id
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_add_node(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    parent_node_id: u64,
    text: *const std::ffi::c_char,
    user_data: u64,
    has_children: bool,
) -> u64 {
    with_tree(handle, |tree| {
        if text.is_null() {
            return 0;
        }
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        let view_id = WidgetId::from_raw(tree_view_id);
        let parent = (parent_node_id != 0).then(|| WidgetId::from_raw(parent_node_id));
        let Some(node) = tree
            .get_widget_mut(view_id)
            .and_then(|w| w.as_any_mut().downcast_mut::<TreeView>())
            .and_then(|view| view.create_node(parent, &text))
        else {
            return 0;
        };
        let node = node
            .with_user_data(user_data)
            .with_has_children(has_children);
        let id = node.id();
        tree.add_widget(Box::new(node), view_id);
        id.id
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_remove_node(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    node_id: u64,
) {
    with_tree(handle, |tree| {
        let id = WidgetId::from_raw(node_id);
        if tree
            .get_widget(WidgetId::from_raw(tree_view_id))
            .and_then(|w| w.as_any().downcast_ref::<TreeView>())
            .is_some_and(|view| view.contains(id))
        {
            tree.remove_widget(id);
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_set_selected(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    node_id: u64,
) {
    with_view(handle, tree_view_id, |view| {
        if node_id == 0 {
            view.clear_selection()
        } else {
            view.set_selected(WidgetId::from_raw(node_id))
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_get_selected(handle: WidgetTreeHandle, tree_view_id: u64) -> u64 {
    with_view(handle, tree_view_id, |view| {
        view.selected_node().map_or(0, |id| id.id)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_expand_node(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    node_id: u64,
) {
    with_view(handle, tree_view_id, |view| {
        view.expand_node(WidgetId::from_raw(node_id))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_collapse_node(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    node_id: u64,
) {
    with_view(handle, tree_view_id, |view| {
        view.collapse_node(WidgetId::from_raw(node_id))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_set_on_select_thunk_ptr(
    _handle: WidgetTreeHandle,
    tree_view_id: u64,
    callback_ptr: *const std::ffi::c_void,
) {
    if callback_ptr.is_null() {
        return;
    }
    let callback: crate::thunk::TreeNodeSelectCallback =
        unsafe { std::mem::transmute(callback_ptr) };
    crate::thunk::ui_register_tree_node_select_callback(tree_view_id, callback);
    dfx_debug!(
        "FFI",
        "TreeViewSetOnSelectThunkPtr: tree_view_id={}",
        tree_view_id
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_set_on_toggle_thunk_ptr(
    _handle: WidgetTreeHandle,
    tree_view_id: u64,
    callback_ptr: *const std::ffi::c_void,
) {
    if callback_ptr.is_null() {
        return;
    }
    let callback: crate::thunk::TreeNodeToggleCallback =
        unsafe { std::mem::transmute(callback_ptr) };
    crate::thunk::ui_register_tree_node_toggle_callback(tree_view_id, callback);
    dfx_debug!(
        "FFI",
        "TreeViewSetOnToggleThunkPtr: tree_view_id={}",
        tree_view_id
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_is_node_expanded(
    handle: WidgetTreeHandle,
    tree_view_id: u64,
    node_id: u64,
) -> bool {
    with_view(handle, tree_view_id, |view| {
        view.is_expanded(WidgetId::from_raw(node_id))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_node_set_text(
    handle: WidgetTreeHandle,
    node_id: u64,
    text: *const std::ffi::c_char,
) {
    if !text.is_null() {
        with_node(handle, node_id, |node| {
            let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
            node.set_text(&text);
        });
    }
}

/// 用矢量图标装饰节点，未知编号清除图标。节点文字保持原值。
///
/// # Safety
/// handle 是有效的控件树句柄或空指针。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui_tree_node_set_icon(handle: *mut std::ffi::c_void, id: u64, icon: u32) {
    with_node(handle.cast(), id, |node| node.set_icon(icon));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_node_get_user_data(handle: WidgetTreeHandle, node_id: u64) -> u64 {
    with_node(handle, node_id, |node| node.user_data())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_node_set_selected(
    handle: WidgetTreeHandle,
    node_id: u64,
    selected: bool,
) {
    with_node(handle, node_id, |node| node.set_selected(selected))
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_clear_selection(handle: WidgetTreeHandle, tree_view_id: u64) {
    with_view(handle, tree_view_id, TreeView::clear_selection)
}

/// 输入与鼠标移动回调处于同一窗口坐标系。沿用事件命中路径，
/// 避免可见行滚动后把拖放目标解析为已隐藏节点的旧布局。
#[unsafe(no_mangle)]
pub extern "C" fn ui_tree_view_hit_test(
    handle: *mut std::ffi::c_void,
    tree_view_id: u64,
    x: f32,
    y: f32,
) -> u64 {
    with_tree(handle.cast(), |tree| {
        let Some(view) = tree
            .get_widget(WidgetId::from_raw(tree_view_id))
            .and_then(|w| w.as_any().downcast_ref::<TreeView>())
        else {
            return 0;
        };
        tree.hit_test(Point::new(x, y))
            .filter(|&node| view.contains(node))
            .map_or(0, |node| node.id)
    })
}

/// 返回可见行区间的长度；缓冲区足够时按显示顺序写出每行绑定的 user_data。
///
/// # Safety
/// handle 是有效的控件树句柄或空指针。out 可传空指针查询数量，否则必须指向
/// 可独占写入 capacity 个 u64 的缓冲区。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui_tree_view_range(
    handle: *mut std::ffi::c_void,
    tree_view_id: u64,
    anchor: u64,
    target: u64,
    out: *mut u64,
    capacity: u32,
) -> u32 {
    with_tree(handle.cast(), |tree| {
        let Some(view) = tree
            .get_widget(WidgetId::from_raw(tree_view_id))
            .and_then(|w| w.as_any().downcast_ref::<TreeView>())
        else {
            return 0;
        };
        view.with_range(
            WidgetId::from_raw(anchor),
            WidgetId::from_raw(target),
            |rows| {
                let Ok(count) = u32::try_from(rows.len()) else {
                    return 0;
                };
                if !out.is_null() && capacity >= count {
                    for (index, &(id, _)) in rows.iter().enumerate() {
                        let data = tree
                            .get_widget(id)
                            .and_then(|w| w.as_any().downcast_ref::<TreeNode>())
                            .map_or(0, TreeNode::user_data);
                        unsafe {
                            out.add(index).write(data);
                        }
                    }
                }
                count
            },
        )
    })
}
