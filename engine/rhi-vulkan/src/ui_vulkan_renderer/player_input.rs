use super::UIVulkanRenderer;
use hezhou_platform::KeyCode;

/// Events since the previous poll. Use `is_key_down` for continuous axes.
#[derive(Default)]
pub struct PlayerInputFrame {
    pub pressed: Vec<KeyCode>,
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub scroll: f32,
    pub cursor: (f64, f64),
    pub focused: bool,
    pub focus_lost: bool,
}

impl UIVulkanRenderer {
    /// Disabled mode gives a continuous virtual cursor, independent of screen edges.
    pub fn set_pointer_capture(&mut self, capture: bool) {
        self.window.set_cursor_mode(if capture {
            glfw::CursorMode::Disabled
        } else {
            glfw::CursorMode::Normal
        });
    }
}
