use crate::{ffi::WidgetTreeHandle, WidgetId};
use luma_ui::inspector::{Editor, Field};
use std::ffi::{c_char, c_void, CStr};

/// 0..=5 为实体属性，6 为脚本滑块，7/8 为 RGBA 和 RGB 颜色编辑器。
/// 9 为组标题，10 附带向量坐标轴，11 可放置一个主控件和至多两个操作，12 为未选择时的提示。
///
/// # Safety
/// 非空指针必须分别指向有效的 WidgetTreeHandle 和以 NUL 结尾的 UTF-8 名称。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui_inspector_row(
    handle: *mut c_void,
    parent_id: u64,
    name: *const c_char,
    kind: u32,
    read_only: u32,
) -> u64 {
    if handle.is_null() || name.is_null() {
        return 0;
    }
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let mut tree = unsafe { &*(handle as WidgetTreeHandle) }.lock();
    let parent = if parent_id == 0 {
        tree.root().unwrap_or_default()
    } else {
        WidgetId::from_raw(parent_id)
    };
    if (9..=12).contains(&kind) {
        return tree
            .add_inspector_group(parent, &name, kind)
            .map_or(0, |id| id.id);
    }
    if matches!(kind, 7 | 8) && read_only == 0 {
        return tree
            .add_color_picker(parent, &name, kind == 7)
            .map_or(0, |id| id.id);
    }
    let editor = match kind {
        0 => Editor::Float,
        1 => Editor::Vector3,
        2 | 5 => Editor::Text,
        3 => Editor::Bool,
        4 => Editor::Integer,
        6 => Editor::Slider,
        _ => return 0,
    };
    let field = Field {
        editor,
        read_only: read_only != 0,
    };
    tree.add_inspector_row(parent, &name, field)
        .map_or(0, |id| id.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Panel, WidgetTree};
    #[test]
    fn ffi_preserves_component_order_and_read_only_policy() {
        let mut tree = WidgetTree::new();
        tree.set_root(Box::new(Panel::new()));
        let mut handle = std::sync::Arc::new(parking_lot::Mutex::new(tree));
        for (kind, read_only, expected, count) in [
            (0, 0, "InputField", 1),
            (1, 0, "InputField", 3),
            (2, 0, "InputField", 1),
            (3, 0, "Checkbox", 1),
            (4, 0, "InputField", 1),
            (6, 0, "Slider", 1),
            (1, 1, "Label", 3),
            (3, 1, "Label", 1),
            (12, 0, "Label", 2),
        ] {
            let id = unsafe {
                ui_inspector_row(
                    (&mut handle as WidgetTreeHandle).cast(),
                    0,
                    c"位置".as_ptr(),
                    kind,
                    read_only,
                )
            };
            let tree = handle.lock();
            let children = tree.get_children(WidgetId::from_raw(id));
            assert_eq!(children.len(), count + 1);
            assert_eq!(tree.get_widget(children[0]).unwrap().widget_type(), "Label");
            for &child in &children[1..] {
                assert_eq!(tree.get_widget(child).unwrap().widget_type(), expected);
            }
        }
    }
}
