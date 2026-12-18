//! Retained HUD widgets use the same Luma layout, font atlas and render plan
//! as the editor. No text is reshaped by the game on unchanged frames.
use hezhou_rhi_vulkan::UIVulkanRenderer;
use hezhou_ui::{
    Color, HorizontalAlignment, Label, Layout, Style, TextAlignment, TextStyle, VerticalAlignment,
    Widget, WidgetId, WidgetTree,
};
use hezhou_voxel::{Sandbox, BLOCK_NAMES};

const TINT: [[u8; 3]; 8] = [
    [151, 206, 88],
    [178, 127, 84],
    [162, 172, 185],
    [220, 151, 80],
    [73, 171, 117],
    [246, 214, 145],
    [227, 181, 115],
    [214, 116, 84],
];

const HELP: [&str; 6] = [
    "WASD 移动    Shift 疾跑    空格 跳跃",
    "鼠标或方向键转向    Esc 释放鼠标",
    "左键 / Q 采集    右键 / E 放置",
    "数字 1–8 或滚轮选材    R 返回出生点",
    "C   原木 ×1 → 木板 ×4",
    "B   岩石 ×2 + 沙子 ×1 → 砖块 ×3",
];

#[derive(PartialEq)]
struct State {
    extent: (u32, u32),
    scale: f32,
    selected: u8,
    inventory: [u16; 9],
    target: u8,
    notice: &'static str,
    help: bool,
}

pub(super) struct Hud {
    state: Option<State>,
    crosshair: [WidgetId; 4],
    slots: [[WidgetId; 3]; 8],
    target: WidgetId,
    shortcuts: WidgetId,
    hint: WidgetId,
    help: [WidgetId; 6],
}

impl Hud {
    pub fn new(renderer: &mut UIVulkanRenderer) -> Self {
        renderer.setup_ui_for_script();
        let widgets = renderer.get_ui_system().lock().get_widget_tree();
        let mut tree = widgets.lock();
        let root = tree.root.expect("setup_ui_for_script sets a root");
        let mut label = || {
            let item = Label::new("");
            let id = item.id();
            tree.add_widget(Box::new(item), root);
            id
        };
        Self {
            state: None,
            crosshair: std::array::from_fn(|_| label()),
            slots: std::array::from_fn(|_| std::array::from_fn(|_| label())),
            target: label(),
            shortcuts: label(),
            hint: label(),
            help: std::array::from_fn(|_| label()),
        }
    }

    pub fn update(
        &mut self,
        renderer: &UIVulkanRenderer,
        sandbox: &Sandbox,
        notice: &'static str,
        help: bool,
    ) {
        let player = &sandbox.avatar;
        let target = player
            .target(&sandbox.world)
            .map_or(0, |hit| sandbox.world.get(hit.cell));
        let state = State {
            extent: renderer.get_extent(),
            scale: renderer.get_content_scale(),
            selected: player.selected,
            inventory: player.inventory,
            target,
            notice,
            help,
        };
        if self.state.as_ref() == Some(&state) {
            return;
        }
        let widgets = renderer.get_ui_system().lock().get_widget_tree();
        self.layout(&mut widgets.lock(), &state);
        self.state = Some(state);
    }

    fn layout(&self, tree: &mut WidgetTree, state: &State) {
        let (w, h) = (state.extent.0 as f32, state.extent.1 as f32);
        let s = state
            .scale
            .clamp(1., 2.)
            .min(w / 530.)
            .min(h / 330.)
            .max(0.75);
        let dark = Color::from_rgba(17, 28, 39, 224);
        let mint = Color::from_rgba(124, 246, 216, 255);
        let white = Color::white();
        let cx = (w * 0.5).round();
        let cy = (h * 0.5).round();
        for (id, (width, height, bg)) in self.crosshair.iter().zip([
            (18., 4., dark),
            (4., 18., dark),
            (16., 2., white),
            (2., 16., white),
        ]) {
            let rect = Layout::new(
                cx - width * s * 0.5,
                cy - height * s * 0.5,
                width * s,
                height * s,
            );
            caption(tree, *id, rect, "", 1., white, bg);
        }
        let slot = ((w - 20. * s) / 8.).min(76. * s);
        let base = (w - 8. * slot) / 2.;
        let y = h - 70. * s;
        for (i, &[name, count, stripe]) in self.slots.iter().enumerate() {
            let selected = i + 1 == state.selected as usize;
            let x = base + i as f32 * slot + 2. * s;
            let width = slot - 4. * s;
            let top = y - if selected { 5. * s } else { 0. };
            let [r, g, b] = TINT[i];
            let bg = if selected { mint } else { dark };
            let fg = if selected {
                Color::from_rgba(13, 36, 38, 255)
            } else {
                white
            };
            let rect =
                |offset: f32, height: f32| Layout::new(x, top + offset * s, width, height * s);
            caption(
                tree,
                stripe,
                rect(0., 5.),
                "",
                1.,
                white,
                Color::from_rgba(r, g, b, 255),
            );
            caption(
                tree,
                name,
                rect(5., 26.),
                BLOCK_NAMES[i + 1],
                15. * s,
                fg,
                bg,
            );
            let amount = state.inventory[i + 1];
            let text = if slot < 50. * s {
                format!("{amount}")
            } else {
                format!("{}  ×{amount}", i + 1)
            };
            caption(tree, count, rect(31., 23.), &text, 13. * s, fg, bg);
        }
        let pad = 14. * s;
        let target = if state.target == 0 {
            "无目标".to_owned()
        } else {
            format!("瞄准    {}", BLOCK_NAMES[state.target as usize])
        };
        caption(
            tree,
            self.target,
            Layout::new(pad, pad, 118. * s, 31. * s),
            &target,
            14. * s,
            mint,
            dark,
        );
        let width = (w - 3. * pad - 118. * s).min(237. * s).max(1.);
        let shortcut = if width >= 217. * s {
            "F1 帮助     F5 保存     F9 读取"
        } else {
            "F1 帮助"
        };
        caption(
            tree,
            self.shortcuts,
            Layout::new(w - pad - width, pad, width, 31. * s),
            shortcut,
            14. * s,
            white,
            dark,
        );
        let hint = if !state.notice.is_empty() {
            state.notice
        } else if w > 540. * s {
            "左键采集    右键放置    C 合成木板    B 合成砖块"
        } else {
            "Q 采集   E 放置   C / B 合成"
        };
        let width = (w - pad * 2.).min(390. * s);
        caption(
            tree,
            self.hint,
            Layout::new(cx - width * 0.5, y - 43. * s, width, 29. * s),
            hint,
            14. * s,
            white,
            dark,
        );
        for (i, &id) in self.help.iter().enumerate() {
            let width = (w - pad * 2.).min(351. * s);
            let rect = Layout::new(
                cx - width * 0.5,
                cy + (i as f32 - 3.8) * 27. * s,
                width,
                27. * s,
            );
            caption(tree, id, rect, HELP[i], 14. * s, white, dark);
            if let Some(widget) = tree.get_widget_mut(id) {
                let mut flags = widget.flags();
                flags.visible = state.help;
                widget.set_flags(flags);
            }
        }
    }
}

fn caption(
    tree: &mut WidgetTree,
    id: WidgetId,
    rect: Layout,
    text: &str,
    size: f32,
    fg: Color,
    bg: Color,
) {
    if let Some(label) = tree
        .get_widget_mut(id)
        .and_then(|w| w.as_any_mut().downcast_mut::<Label>())
    {
        label.set_layout(rect);
        if label.get_text() != text {
            label.set_text(text);
        }
        label.set_style(Style::new().with_background(bg));
        label.set_text_style(
            TextStyle::new()
                .with_size(size)
                .with_color(fg)
                .with_alignment(TextAlignment {
                    horizontal: HorizontalAlignment::Center,
                    vertical: VerticalAlignment::Center,
                }),
        );
    }
}
