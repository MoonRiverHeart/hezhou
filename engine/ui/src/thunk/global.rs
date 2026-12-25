use hezhou_dfx::*;
pub use luma_retained::signals::{
    is_input_field_focused, ui_get_content_scale, ui_get_screen_size, ui_set_content_scale,
    ui_set_screen_size, CONTENT_SCALE, FOCUSED_INPUT_FIELD, SCREEN_SIZE,
};
use parking_lot::Mutex;
use std::sync::LazyLock;
pub static PRIMARY_BUTTON_ID: LazyLock<Mutex<Option<u64>>> = LazyLock::new(|| Mutex::new(None));

pub fn ui_set_primary_button_id(id: u64) {
    let mut primary_id = PRIMARY_BUTTON_ID.lock();
    *primary_id = Some(id);
    dfx_debug!("UI", "设置主按钮ID: {}", id);
}

pub fn ui_get_primary_button_id() -> u64 {
    let primary_id = PRIMARY_BUTTON_ID.lock();
    primary_id.unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_set_focused_input_field(widget_id: u64) {
    luma_retained::signals::ui_set_focused_input_field(widget_id);
}
#[unsafe(no_mangle)]
pub extern "C" fn ui_clear_focused_input_field() {
    luma_retained::signals::ui_clear_focused_input_field();
}
#[unsafe(no_mangle)]
pub extern "C" fn ui_get_focused_input_field() -> u64 {
    luma_retained::signals::ui_get_focused_input_field()
}
