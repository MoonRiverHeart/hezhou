//! 保留模式适配层。属性的类型、只读策略、校验和排版由 Luma 决定。
//! 编辑器保留原生控件 ID，沿用现有的聚焦、输入、撤销和脚本回调路径。

use crate::ffi::WidgetTreeHandle;
use crate::layout::Layout;
use crate::types::WidgetId;
use crate::widget::Widget;
use crate::widget_tree::WidgetTree;
use crate::widgets::{Checkbox, HStack, InputField, Label, ScrollView, Slider, VStack, WrapMode};
use luma_ui::inspector::{Control, Editor, Field};
use std::ffi::{c_char, c_void, CStr};

fn label(text: &str, scale: f32) -> Label {
    let mut label = Label::new(text);
    label.set_wrap_mode(WrapMode::Truncate);
    label.set_font_size(14.0 * scale);
    label
}

impl WidgetTree {
    /// 子节点依次为名称和各分量，重排时不重建节点或改变 ID。
    pub fn add_inspector_row(
        &mut self,
        parent: WidgetId,
        name: &str,
        field: Field,
    ) -> Option<WidgetId> {
        self.get_widget(parent)?;
        let scale = crate::thunk::ui_get_content_scale();
        let mut stack = HStack::new();
        stack.inspector = Some(field);
        let id = stack.id();
        self.add_widget(Box::new(stack), parent);
        self.add_widget(Box::new(label(name, scale)), id);
        for axis in 0..field.components() {
            let editor: Box<dyn Widget> = match field.control() {
                Control::Label => {
                    let mut value = label("", scale);
                    value.set_text_color(crate::theme::colors().text_secondary);
                    Box::new(value)
                }
                Control::Input => {
                    let mut input =
                        InputField::new().with_placeholder(field.editor.placeholder(axis));
                    input.inspector_editor = Some(field.editor);
                    input.set_content_scale(scale);
                    Box::new(input)
                }
                Control::Checkbox => {
                    let mut checkbox = Checkbox::new("");
                    checkbox.set_content_scale(scale);
                    Box::new(checkbox)
                }
                Control::Slider => {
                    let mut slider = Slider::new(0.0, 1.0, 0.0);
                    slider.set_content_scale(scale);
                    Box::new(slider)
                }
            };
            self.add_widget(editor, id);
        }
        Some(id)
    }

    // VStack 的自然宽度取决于子节点，不能反过来作为属性行的测量约束。
    fn inspector_width(&self, mut id: WidgetId) -> f32 {
        let mut padding = 0.0;
        while let Some(parent) = self.get_parent(id) {
            let Some(widget) = self.get_widget(parent) else {
                break;
            };
            if let Some(stack) = widget.as_any().downcast_ref::<VStack>() {
                padding += stack.padding.left + stack.padding.right;
            } else {
                let width = widget
                    .as_any()
                    .downcast_ref::<ScrollView>()
                    .map_or(widget.layout().width, ScrollView::viewport_width);
                if width > 0.0 {
                    return (width - padding).max(0.0);
                }
            }
            id = parent;
        }
        0.0
    }

    pub(crate) fn layout_inspector_row(&mut self, id: WidgetId, field: Field) -> (f32, f32) {
        let scale = crate::thunk::ui_get_content_scale().max(f32::EPSILON);
        let width = self.inspector_width(id);
        let layout = field.layout(width / scale);
        let height = layout.height * scale;
        if let Some(row) = self.get_widget_mut(id) {
            let previous = *row.layout();
            row.set_layout(Layout::new(previous.x, previous.y, width, height));
        }
        let slots = std::iter::once(layout.label).chain(layout.editors);
        for (i, slot) in slots.enumerate() {
            let Some(&child) = self.get_children(id).get(i) else {
                break;
            };
            if let Some(widget) = self.get_widget_mut(child) {
                widget.set_layout(Layout::new(
                    slot.x * scale,
                    slot.y * scale,
                    slot.w * scale,
                    slot.h * scale,
                ));
            }
        }
        (width, height)
    }
}

/// 0..=5 与实体属性的类型编码一致，6 为脚本使用的连续滑块。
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
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let mut tree = unsafe { &*(handle as WidgetTreeHandle) }.lock();
    let parent = if parent_id == 0 {
        tree.root.unwrap_or_default()
    } else {
        WidgetId::from_raw(parent_id)
    };
    tree.add_inspector_row(parent, &name, field)
        .map_or(0, |id| id.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{font_atlas::FontAtlas, widgets::Panel};

    #[test]
    fn retains_controls_when_panel_switches_to_compact_layout() {
        let mut tree = WidgetTree::new();
        let mut panel = Panel::new();
        panel.set_layout(Layout::new(0.0, 0.0, 380.0, 400.0));
        let root = panel.id();
        tree.set_root(Box::new(panel));
        let stack = VStack::new();
        let parent = stack.id();
        tree.add_widget(Box::new(stack), root);
        let field = Field {
            editor: Editor::Vector3,
            read_only: false,
        };
        let row = tree.add_inspector_row(parent, "位置", field).unwrap();
        let ids = tree.get_children(row).to_vec();
        assert_eq!(ids.len(), 4);
        let atlas = FontAtlas::new();
        tree.perform_layout(&atlas);
        let first = *tree.get_widget(ids[1]).unwrap().layout();
        assert_eq!(first.y, 0.0);
        assert!(first.x > 0.0);
        tree.get_widget_mut(root)
            .unwrap()
            .set_layout(Layout::new(0.0, 0.0, 220.0, 400.0));
        tree.perform_layout(&atlas);
        assert_eq!(tree.get_children(row), ids);
        let last = tree.get_widget(ids[3]).unwrap().layout();
        assert!(last.y > 0.0);
        assert!((last.x + last.width - 220.0).abs() < 0.001);
    }

    #[test]
    fn incomplete_numeric_keystrokes_are_drafts_not_binding_changes() {
        use crate::event::{Event, EventData, EventType, KeyData};
        use std::sync::{Arc, Mutex};

        let mut tree = WidgetTree::new();
        tree.set_root(Box::new(Panel::new()));
        let field = Field {
            editor: Editor::Float,
            read_only: false,
        };
        let row = tree
            .add_inspector_row(tree.root.unwrap(), "Mass", field)
            .unwrap();
        let id = tree.get_children(row)[1];
        let input = tree
            .get_widget_mut(id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<InputField>()
            .unwrap();
        let changes = Arc::new(Mutex::new(Vec::new()));
        let log = changes.clone();
        input.set_on_change(Box::new(move |text| {
            log.lock().unwrap().push(text.to_owned())
        }));
        input.set_text("1.0");
        input.focus();
        input.select_all();
        let key = |c: char| {
            Event::new(EventType::KeyDown, 0)
                .with_data(EventData::Key(KeyData::new(0, 0).with_unicode(c as u32)))
        };
        input.on_event(&key('-'));
        assert_eq!(input.text(), "-");
        assert!(changes.lock().unwrap().is_empty());
        input.on_event(&key('2'));
        input.blur();
        assert_eq!(changes.lock().unwrap().as_slice(), ["-2"]);
    }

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
