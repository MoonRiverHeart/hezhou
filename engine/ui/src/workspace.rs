//! 工作区跨语言适配。浮点包只传递几何与约束，控件 ID 始终单独以 u64 传递。
use crate::types::WidgetId;
use luma_ui::{
    dock::{Axis, Split},
    workspace::{constrain_window, drop_target, Fold, Side},
    Rect,
};

const SPLIT: u32 = 0;
const HIT: u32 = 1;
const MOVE: u32 = 2;
const TOOLBAR: u32 = 3;

// Wire format: available width and gap followed by (width, anchor, priority)
// per action. Return (x, width, visible) in the same slots.
fn toolbar(width: f32, gap: f32, slots: &mut [f32]) -> bool {
    use luma_ui::toolbar::{self, Anchor, Tool};
    if width < 0. || gap < 0. || slots.is_empty() || slots.len() % 3 != 0 {
        return false;
    }
    let mut tools = Vec::with_capacity(slots.len() / 3);
    for item in slots.chunks_exact(3) {
        let anchor = match item[1] {
            0. => Anchor::Start,
            1. => Anchor::Center,
            2. => Anchor::End,
            _ => return false,
        };
        if item[0] < 0. || !(0. ..=255.).contains(&item[2]) {
            return false;
        }
        tools.push(Tool {
            width: item[0],
            anchor,
            priority: item[2] as u8,
        });
    }
    let result = toolbar::layout(Rect::new(0., 0., width, 1.), gap, &tools);
    for (slot, rect) in slots.chunks_exact_mut(3).zip(result) {
        slot.copy_from_slice(&rect.map_or([0.; 3], |r| [r.x, r.w, 1.]));
    }
    true
}

fn update(data: &mut [f32], action: u32) -> bool {
    if !data.iter().all(|v| v.is_finite()) {
        return false;
    }
    match (action, data) {
        (TOOLBAR, [width, gap, slots @ ..]) => return toolbar(*width, *gap, slots),
        (SPLIT, [ratio, min, max, second, collapsed, visible]) => {
            let side = if *second == 0.0 {
                Side::First
            } else {
                Side::Second
            };
            let Some(mut fold) = Fold::new(side, *ratio, *min, *max) else {
                return false;
            };
            fold.collapsed = *collapsed != 0.0;
            let mut split = Split::new(Axis::Horizontal, *ratio);
            fold.apply(&mut split);
            *ratio = fold.expanded_ratio();
            *min = split.min_ratio;
            *max = split.max_ratio;
            *visible = split.split_ratio;
        }
        (HIT, [x, y, w, h, px, py]) => {
            return drop_target([((), Rect::new(*x, *y, *w, *h))], [*px, *py]).is_some();
        }
        (MOVE, [x, y, w, h, vw, vh]) if *vw > 0. && *vh > 0. => {
            let rect = constrain_window(Rect::new(0., 0., *vw, *vh), Rect::new(*x, *y, *w, *h));
            *x = rect.x;
            *y = rect.y;
        }
        _ => return false,
    }
    true
}

/// # Safety
/// data 必须指向调用期间独占且对齐的 len 个 f32。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui_dock_update(data: *mut f32, len: usize, action: u32) -> bool {
    if data.is_null()
        || (if action == TOOLBAR {
            !(5..=194).contains(&len)
        } else {
            len != 6
        })
    {
        return false;
    }
    update(unsafe { std::slice::from_raw_parts_mut(data, len) }, action)
}

/// # Safety
/// 仅在派发器释放树锁后调用。参数 handle 是编辑器会话持有的 Arc 句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui_dock_transfer(
    handle: *mut std::ffi::c_void,
    source: u64,
    destination: u64,
    content_id: u64,
    at: usize,
) -> bool {
    let Some(tree) = (unsafe { (handle as crate::ffi::WidgetTreeHandle).as_ref() }) else {
        return false;
    };
    tree.lock().transfer_tab(
        WidgetId::from_raw(source),
        WidgetId::from_raw(destination),
        WidgetId::from_raw(content_id),
        at,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{widget::Widget, widgets::TabWidget, WidgetTree};

    #[test]
    fn dock_contract_rejects_bad_input_and_preserves_expanded_position() {
        assert!(!unsafe { ui_dock_update(std::ptr::null_mut(), 6, SPLIT) });
        assert!(!update(&mut [0.; 5], MOVE));
        assert!(!update(&mut [f32::NAN; 6], SPLIT));
        let mut data = [0.4, 0.1, 0.6, 0., 1., 0.];
        assert!(update(&mut data, SPLIT));
        assert_eq!(data, [0.4, 0., 0., 0., 1., 0.]);
    }

    #[test]
    fn toolbar_rejects_malformed_packets_before_writing() {
        assert!(!update(&mut [100., 2., 10., 0.], TOOLBAR));
        assert!(!update(&mut [100., 2., 10., 3., 1.], TOOLBAR));
        let mut data = [100., 6., 55., 0., 1., 60., 1., 4.];
        assert!(update(&mut data, TOOLBAR));
        assert_eq!(&data[2..], &[0., 0., 0., 20., 60., 1.]);
    }

    #[test]
    fn transfer_preserves_subtree_and_prevents_cycles() {
        let mut tree = WidgetTree::new();
        let [root, mut from, to, page, nested] = std::array::from_fn(|_| TabWidget::new());
        let (r, f, t, p, n) = (root.id(), from.id(), to.id(), page.id(), nested.id());
        from.add_tab("one", p, false);
        tree.set_root(Box::new(root));
        tree.add_widget(Box::new(from), r);
        tree.add_widget(Box::new(to), r);
        tree.add_widget(Box::new(page), f);
        tree.add_widget(Box::new(nested), p);
        assert!(!tree.transfer_tab(f, n, p, 0));
        assert!(!tree.transfer_tab(f, f, p, 0));
        assert!(tree.transfer_tab(f, t, p, 0));
        assert_eq!(tree.find_path(n), [r, t, p, n]);
        assert_eq!(tree.get_widget(p).unwrap().parent(), Some(t));
        assert_eq!(tree.get_children(t), [p]);
        assert!(tree.get_children(f).is_empty());
        assert!(!tree.transfer_tab(f, t, p, 0));
        assert!(tree.transfer_tab(t, f, p, 0));
    }
}
