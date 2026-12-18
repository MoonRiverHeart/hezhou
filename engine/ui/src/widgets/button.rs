use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;
use crate::luma::{self, controls};

pub struct Button {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    text: String,
    text_style: TextStyle,
    on_click: Option<Box<dyn FnMut() + Send + Sync>>,
}

impl Button {
    pub fn new(text: &str) -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 100.0, 40.0),
            style: Style::new()
                .with_background(crate::theme::colors().button_primary_bg)
                .with_border(crate::theme::colors().border, 1.0, 6.0),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            text: text.to_string(),
            text_style: TextStyle::new()
                .with_size(15.0)
                .with_color(crate::theme::colors().text_on_accent)
                .with_alignment(TextAlignment {
                    horizontal: crate::types::HorizontalAlignment::Center,
                    vertical: crate::types::VerticalAlignment::Center,
                }),
            on_click: None,
        }
    }

    pub fn set_on_click(&mut self, callback: Box<dyn FnMut() + Send + Sync>) {
        self.on_click = Some(callback);
    }
    
    pub fn set_font_size(&mut self, size: f32) {
        self.text_style.font_size = size;
        self.flags.dirty_render = true;
    }
    
    pub fn with_on_click(mut self, callback: Box<dyn FnMut() + Send + Sync>) -> Self {
        self.on_click = Some(callback);
        self
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.flags.dirty_render = true;
    }

    pub fn set_style(&mut self, style: Style) {
        self.style = style;
        self.flags.dirty_style = true;
        self.flags.dirty_render = true;
    }
    
    pub fn trigger_click(&mut self) {
        if let Some(callback) = &mut self.on_click {
            callback();
        }
    }
}

impl Widget for Button {
    fn id(&self) -> WidgetId {
        self.id
    }
    fn parent(&self) -> Option<WidgetId> {
        if self.parent_id.is_valid() {
            Some(self.parent_id)
        } else {
            None
        }
    }
    fn set_parent(&mut self, parent: WidgetId) {
        self.parent_id = parent;
    }

    fn children(&self) -> &[WidgetId] {
        &self.children
    }
    fn add_child(&mut self, child: WidgetId) {
        self.children.push(child);
    }
    fn remove_child(&mut self, child: WidgetId) {
        self.children.retain(|c| *c != child);
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    fn style(&self) -> &Style {
        &self.style
    }
    fn set_style(&mut self, style: Style) {
        self.style = style;
        self.flags.dirty_style = true;
        self.flags.dirty_render = true;
    }

    fn state(&self) -> WidgetState {
        self.state
    }
    fn set_state(&mut self, state: WidgetState) {
        self.state = state;
        self.flags.dirty_render = true;
    }

    fn measure(&self, font_atlas: &crate::font_atlas::FontAtlas) -> (f32, f32) {
        let (text_width, text_height) =
            font_atlas.measure_text(0, &self.text, self.text_style.font_size);

        let padding = self.text_style.font_size;
        let width = text_width + padding * 2.0;
        let height = text_height + padding * 2.0;

        (width, height)
    }

    fn widget_type(&self) -> &'static str {
        "Button"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn flags(&self) -> WidgetFlags {
        self.flags
    }

    fn set_flags(&mut self, flags: WidgetFlags) {
        self.flags = flags;
    }

    fn get_text(&self) -> Option<&str> {
        Some(&self.text)
    }

    fn set_text_color(&mut self, color: Color) {
        self.text_style.font_color = color;
        self.flags.dirty_render = true;
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let width = self.layout.width;
        let height = self.layout.height;
        let t = crate::theme::colors();
        let mut style = self.style;
        let base = style.background_color;
        let mut palette = luma::theme();
        palette.accent = luma::rgb(base);
        (palette.hover, palette.pressed) = if palette.accent == luma::rgb(t.button_primary_bg) {
            (luma::rgb(t.button_primary_hover), luma::rgb(t.button_primary_pressed))
        } else if palette.accent == luma::rgb(t.button_secondary_bg) {
            (luma::rgb(t.button_secondary_hover), luma::rgb(t.button_secondary_pressed))
        } else {
            (luma_ui::mix(palette.accent, 0xffffff, 0.12), luma_ui::mix(palette.accent, 0, 0.15))
        };
        let pressed = self.state == WidgetState::Pressed;
        let hover = self.state == WidgetState::Hovered || pressed;
        style.background_color = luma::color(controls::button_color(palette, hover, pressed))
            .with_alpha(base.a);
        if self.state == WidgetState::Disabled {
            style.opacity *= 0.5;
        }
        if base.a <= 0.01 {
            style.border_width = 0.0;
        }
        let bounds = Rect::new(0.0, 0.0, width, height);
        canvas.draw_rect(bounds, &style);
        if self.text.contains(['\r', '\n']) {
            canvas.draw_text(bounds, &self.text, &self.text_style);
        } else {
            canvas.draw_caption(bounds, &self.text, &self.text_style);
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event.event_type {
            EventType::TouchBegin => {
                if self.state != WidgetState::Disabled {
                    self.set_state(WidgetState::Pressed);
                    return EventResult::Handled;
                }
            }

            EventType::TouchEnd => {
                if self.state == WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                    if let Some(callback) = &mut self.on_click {
                        callback();
                    }
                    return EventResult::Stopped;
                }
            }

            EventType::MouseEnter => {
                if self.state != WidgetState::Disabled {
                    self.set_state(WidgetState::Hovered);
                    return EventResult::Handled;
                }
            }

            EventType::MouseLeave => {
                if self.state == WidgetState::Hovered || self.state == WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                    return EventResult::Handled;
                }
            }

            _ => {}
        }

        EventResult::Ignored
    }
}
