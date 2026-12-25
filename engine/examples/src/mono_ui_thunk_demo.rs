use hezhou_rhi_vulkan::UIVulkanRenderer;
use hezhou_scripting::{MonoUIExecutor, ffi_context::{FfiContext, WidgetTreeHandle}};
use hezhou_ui::ffi as ui_ffi;
use hezhou_dfx::*;
use std::time::{Duration, Instant};

pub extern "C" fn trigger_hot_reload() {}
pub extern "C" fn set_game_preview_extent(_width: u32, _height: u32) {}
pub extern "C" fn set_camera_params(_yaw: f32, _pitch: f32, _x: f32, _y: f32, _z: f32) {}
pub extern "C" fn register_key_stub(_ptr: *const std::ffi::c_void) {}
pub extern "C" fn register_mouse_move_stub(_ptr: *const std::ffi::c_void) {}
pub extern "C" fn register_mouse_wheel_stub(_ptr: *const std::ffi::c_void) {}
pub extern "C" fn register_tree_node_right_click_stub(_ptr: *const std::ffi::c_void) {}
pub extern "C" fn set_preview_window_edit_mode_stub(_handle: WidgetTreeHandle, _id: u64, _mode: bool) {}
pub extern "C" fn scene_create_stub() -> *mut std::ffi::c_void { std::ptr::null_mut() }
pub extern "C" fn scene_destroy_stub(_scene: *mut std::ffi::c_void) {}
pub extern "C" fn scene_create_cube_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_create_plane_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_create_cornell_box_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_create_directional_light_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_attach_script_stub(_scene: *mut std::ffi::c_void, _id: u64, _path: *const i8, _class: *const i8) {}
pub extern "C" fn scene_set_game_state_stub(_scene: *mut std::ffi::c_void, _state: i32) {}
pub extern "C" fn scene_get_game_state_stub(_scene: *mut std::ffi::c_void) -> i32 { 0 }
pub extern "C" fn scene_pick_entity_stub(_scene: *mut std::ffi::c_void, _ox: f32, _oy: f32, _oz: f32, _dx: f32, _dy: f32, _dz: f32) -> u64 { 0 }
pub extern "C" fn scene_select_entity_stub(_scene: *mut std::ffi::c_void, _id: u64) {}
pub extern "C" fn scene_add_to_selection_stub(_scene: *mut std::ffi::c_void, _id: u64) {}
pub extern "C" fn scene_remove_from_selection_stub(_scene: *mut std::ffi::c_void, _id: u64) {}
pub extern "C" fn scene_toggle_selection_stub(_scene: *mut std::ffi::c_void, _id: u64) {}
pub extern "C" fn scene_get_first_selected_entity_id_stub(_scene: *const std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_update_stub(_scene: *mut std::ffi::c_void, _dt: f32) {}
pub extern "C" fn set_renderer_game_state_stub(_state: i32) {}
pub extern "C" fn get_renderer_game_state_stub() -> i32 { 0 }
pub extern "C" fn set_entity_transform_stub(_px: f32, _py: f32, _pz: f32, _rx: f32, _ry: f32, _rz: f32, _rw: f32, _sx: f32, _sy: f32, _sz: f32) {}
pub extern "C" fn set_entity_angle_stub(_angle: f32) {}
pub extern "C" fn get_entity_angle_stub() -> f32 { 0.0 }
pub extern "C" fn scene_get_entity_position_stub(_scene: *mut std::ffi::c_void, _id: u64, _x: *mut f32, _y: *mut f32, _z: *mut f32) {}
pub extern "C" fn scene_get_entity_rotation_stub(_scene: *mut std::ffi::c_void, _id: u64, _x: *mut f32, _y: *mut f32, _z: *mut f32, _w: *mut f32) {}
pub extern "C" fn scene_get_entity_scale_stub(_scene: *mut std::ffi::c_void, _id: u64, _x: *mut f32, _y: *mut f32, _z: *mut f32) {}

pub extern "C" fn scene_set_entity_position_stub(_scene: *mut std::ffi::c_void, _id: u64, _x: f32, _y: f32, _z: f32) {}

pub extern "C" fn scene_set_entity_scale_stub(_scene: *mut std::ffi::c_void, _id: u64, _x: f32, _y: f32, _z: f32) {}

pub extern "C" fn scene_rotate_entity_stub(_scene: *mut std::ffi::c_void, _id: u64, _angle: f32) {}

pub extern "C" fn scene_set_entity_name_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const i8) {}

pub extern "C" fn scene_get_entity_name_stub(_scene: *mut std::ffi::c_void, _id: u64, _buffer: *mut i8, _size: usize) -> usize { 0 }

pub extern "C" fn set_selected_entity_stub(_id: u64, _selected: bool) {}
pub extern "C" fn scene_attach_script_binding_stub(_scene: *mut std::ffi::c_void, _id: u64, _path: *const i8, _class: *const i8) {}
pub extern "C" fn scene_remove_script_binding_stub(_scene: *mut std::ffi::c_void, _id: u64, _index: usize) {}
pub extern "C" fn scene_get_script_binding_count_stub(_scene: *mut std::ffi::c_void, _id: u64) -> usize { 0 }
pub extern "C" fn scene_get_script_binding_info_stub(_scene: *mut std::ffi::c_void, _id: u64, _index: usize, _path: *mut i8, _path_size: usize, _class: *mut i8, _class_size: usize, _enabled: *mut bool) -> bool { false }
pub extern "C" fn scene_set_script_binding_enabled_stub(_scene: *mut std::ffi::c_void, _id: u64, _index: usize, _enabled: bool) {}
pub extern "C" fn scene_create_entity_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_remove_entity_stub(_scene: *mut std::ffi::c_void, _entity_id: u64) { }
pub extern "C" fn scene_get_entity_count_stub(_scene: *mut std::ffi::c_void) -> u64 { 0 }
pub extern "C" fn scene_get_entity_id_stub(_scene: *mut std::ffi::c_void, _index: u64) -> u64 { 0 }
pub extern "C" fn scene_set_parent_stub(_scene: *mut std::ffi::c_void, _entity_id: u64, _parent_id: u64) {}
pub extern "C" fn scene_get_parent_stub(_scene: *mut std::ffi::c_void, _entity_id: u64) -> u64 { 0 }
pub extern "C" fn scene_get_child_count_stub(_scene: *mut std::ffi::c_void, _parent_id: u64) -> usize { 0 }
pub extern "C" fn scene_get_child_id_stub(_scene: *mut std::ffi::c_void, _parent_id: u64, _index: usize) -> u64 { 0 }
pub extern "C" fn ui_create_slider_stub(_handle: *mut std::ffi::c_void, _parent_id: u64, _w: f32, _h: f32) -> u64 { 0 }
pub extern "C" fn ui_create_slider_in_parent_stub(_handle: *mut std::ffi::c_void, _parent_id: u64, _x: f32, _y: f32, _w: f32, _h: f32, _min: f32, _max: f32, _val: f32) -> u64 { 0 }
pub extern "C" fn ui_slider_set_value_stub(_handle: *mut std::ffi::c_void, _id: u64, _val: f32) {}
pub extern "C" fn ui_slider_get_value_stub(_handle: *mut std::ffi::c_void, _id: u64) -> f32 { 0.0 }
pub extern "C" fn ui_slider_set_range_stub(_handle: *mut std::ffi::c_void, _id: u64, _min: f32, _max: f32) {}
pub extern "C" fn ui_slider_set_on_change_thunk_ptr_stub(_handle: *mut std::ffi::c_void, _id: u64, _ptr: *const std::ffi::c_void) {}
pub extern "C" fn ui_slider_set_step_stub(_handle: *mut std::ffi::c_void, _id: u64, _step: f32) {}
pub extern "C" fn ui_create_scroll_view_stub(_handle: *mut std::ffi::c_void, _parent_id: u64, _x: f32, _y: f32, _w: f32, _h: f32) -> u64 { 0 }
pub extern "C" fn ui_scroll_view_set_scroll_offset_stub(_handle: *mut std::ffi::c_void, _id: u64, _offset: f32) {}
pub extern "C" fn ui_scroll_view_get_scroll_offset_stub(_handle: *mut std::ffi::c_void, _id: u64) -> f32 { 0.0 }
pub extern "C" fn ui_scroll_view_set_show_scrollbars_stub(_handle: *mut std::ffi::c_void, _id: u64, _v: u32, _h: u32) {}
pub extern "C" fn ui_scroll_view_set_content_size_stub(_handle: *mut std::ffi::c_void, _id: u64, _w: f32, _h: f32) {}
pub extern "C" fn ui_scroll_view_set_on_scroll_thunk_ptr_stub(_handle: *mut std::ffi::c_void, _id: u64, _ptr: *const std::ffi::c_void) {}
pub extern "C" fn ui_create_split_view_stub(_handle: *mut std::ffi::c_void, _parent_id: u64, _x: f32, _y: f32, _w: f32, _h: f32, _orientation: u32) -> u64 { 0 }
pub extern "C" fn ui_split_view_set_split_ratio_stub(_handle: *mut std::ffi::c_void, _id: u64, _ratio: f32) {}
pub extern "C" fn ui_split_view_get_split_ratio_stub(_handle: *mut std::ffi::c_void, _id: u64) -> f32 { 0.5 }
pub extern "C" fn ui_split_view_set_min_ratio_stub(_handle: *mut std::ffi::c_void, _id: u64, _min: f32) {}
pub extern "C" fn ui_split_view_set_max_ratio_stub(_handle: *mut std::ffi::c_void, _id: u64, _max: f32) {}
pub extern "C" fn ui_split_view_set_on_ratio_change_thunk_ptr_stub(_handle: *mut std::ffi::c_void, _id: u64, _ptr: *const std::ffi::c_void) {}
pub extern "C" fn ui_create_image_stub(_handle: *mut std::ffi::c_void, _parent_id: u64, _x: f32, _y: f32, _w: f32, _h: f32) -> u64 { 0 }
pub extern "C" fn ui_image_set_texture_id_stub(_handle: *mut std::ffi::c_void, _id: u64, _tid: u64) {}
pub extern "C" fn ui_image_get_texture_id_stub(_handle: *mut std::ffi::c_void, _id: u64) -> u64 { 0 }
pub extern "C" fn ui_image_set_scale_mode_stub(_handle: *mut std::ffi::c_void, _id: u64, _mode: u32) {}
pub extern "C" fn ui_image_set_uv_stub(_handle: *mut std::ffi::c_void, _id: u64, _x: f32, _y: f32, _w: f32, _h: f32) {}
// Property reflection stubs
pub extern "C" fn ui_entity_get_property_count_stub() -> u32 { 0 }
pub extern "C" fn ui_entity_get_property_name_stub(_index: u32) -> *const std::ffi::c_char { std::ptr::null() }
pub extern "C" fn ui_entity_get_property_type_stub(_index: u32) -> u32 { 0 }
pub extern "C" fn ui_entity_get_property_category_stub(_index: u32) -> *const std::ffi::c_char { std::ptr::null() }
pub extern "C" fn ui_entity_get_property_read_only_stub(_index: u32) -> bool { true }
pub extern "C" fn ui_entity_get_property_value_float3_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _x: *mut f32, _y: *mut f32, _z: *mut f32) -> bool { false }
pub extern "C" fn ui_entity_set_property_value_float3_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _x: f32, _y: f32, _z: f32) -> bool { false }
pub extern "C" fn ui_entity_get_property_value_string_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _buf: *mut std::ffi::c_char, _len: u32) -> u32 { 0 }
pub extern "C" fn ui_entity_set_property_value_string_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _val: *const std::ffi::c_char) -> bool { false }
pub extern "C" fn ui_entity_get_property_value_float_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _out: *mut f32) -> bool { false }
pub extern "C" fn ui_entity_set_property_value_float_stub(_scene: *mut std::ffi::c_void, _id: u64, _name: *const std::ffi::c_char, _val: f32) -> bool { false }
pub extern "C" fn set_status_text_stub(_text: *const i8) {}
pub extern "C" fn on_hot_reload_complete_stub() {}
pub extern "C" fn dfx_set_counter_stub(_system: *mut std::ffi::c_void, _name: *const i8, _category: *const i8, _value: i64) {}
pub extern "C" fn dfx_perf_begin_frame_stub(_system: *mut std::ffi::c_void) {}
pub extern "C" fn dfx_perf_end_frame_stub(_system: *mut std::ffi::c_void) {}
// UI Testing stubs
pub extern "C" fn ui_simulate_click_at_stub(_handle: *mut std::ffi::c_void, _ed: *mut std::ffi::c_void, _x: f32, _y: f32) -> u64 { 0 }
pub extern "C" fn ui_widget_get_type_stub(_handle: *mut std::ffi::c_void, _id: u64, _buf: *mut u8, _len: u32) -> u32 { 0 }
pub extern "C" fn ui_widget_get_layout_stub(_handle: *mut std::ffi::c_void, _id: u64, _out: *mut f32) -> u32 { 0 }
pub extern "C" fn ui_widget_get_absolute_layout_stub(_handle: *mut std::ffi::c_void, _id: u64, _out: *mut f32) -> u32 { 0 }
pub extern "C" fn ui_widget_get_parent_stub(_handle: *mut std::ffi::c_void, _id: u64) -> u64 { 0 }
pub extern "C" fn ui_widget_get_child_count_stub(_handle: *mut std::ffi::c_void, _id: u64) -> u32 { 0 }
pub extern "C" fn ui_widget_get_child_id_stub(_handle: *mut std::ffi::c_void, _id: u64, _index: u32) -> u64 { 0 }
pub extern "C" fn ui_widget_get_total_count_stub(_handle: *mut std::ffi::c_void) -> u32 { 0 }
pub extern "C" fn ui_debug_dump_tree_to_buffer_stub(_handle: *mut std::ffi::c_void, _buf: *mut u8, _len: u32) -> u32 { 0 }
pub extern "C" fn capture_screenshot_to_file_stub(_path: *const i8) -> i32 { -1 }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let screenshot_mode = args.iter().any(|a| a == "--screenshot");
    let screenshot_delay = if screenshot_mode { 
        args.iter().position(|a| a == "--delay")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(2.0)
    } else { 0.0 };
    let screenshot_path = if screenshot_mode {
        args.iter().position(|a| a == "--output")
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| "screenshots/mono_ui_thunk_demo.png".to_string())
    } else { String::new() };
    
    let dfx = init_dfx();
    dfx.lock().get_logger().lock().set_level(LogLevel::Debug);
    
    dfx_info!("Demo", "=== Thunk + Mono JIT UI Demo ===");
    if screenshot_mode {
        std::fs::create_dir_all("screenshots").ok();
        dfx_info!("Demo", "[Screenshot mode] delay={}s, output={}", screenshot_delay, screenshot_path);
    }
    dfx_info!("Demo", "[1] 初始化 Vulkan UI Renderer...");
    
    let mut renderer = UIVulkanRenderer::new(800, 600, "C# UI Demo")
        .expect("Failed to create renderer");
    dfx_info!("Demo", "Renderer初始化成功!");

    dfx_info!("Demo", "[2] 设置UI Root Panel...");
    renderer.setup_ui_for_script();
    dfx_info!("Demo", "Root Panel设置完成!");

    dfx_info!("Demo", "[3] 编译C#脚本...");
    compile_csharp_script();

    dfx_info!("Demo", "[4] 设置FFI Context...");
    let widget_tree_handle: WidgetTreeHandle = renderer.get_widget_tree_handle() as WidgetTreeHandle;
    
    let ffi_ctx = FfiContext {
        ui_get_primary_button_id: ui_ffi::ui_get_primary_button_id,
        ui_set_primary_button_id: ui_ffi::ui_set_primary_button_id,
        ui_widget_set_text: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_text as *const std::ffi::c_void) },
        ui_button_set_on_click_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_button_set_on_click_thunk_ptr as *const std::ffi::c_void) },
        ui_register_update_thunk_ptr: ui_ffi::ui_register_update_thunk_ptr,
        ui_register_resize_thunk_ptr: ui_ffi::ui_register_resize_thunk_ptr,
        ui_register_global_click_thunk_ptr: ui_ffi::ui_register_global_click_thunk_ptr,
        ui_register_key_thunk_ptr: register_key_stub,
        ui_register_mouse_move_thunk_ptr: register_mouse_move_stub,
        ui_register_mouse_wheel_thunk_ptr: register_mouse_wheel_stub,
        ui_register_tree_node_right_click_thunk_ptr: register_tree_node_right_click_stub,
        ui_trigger_resize: ui_ffi::ui_trigger_resize,
        ui_get_screen_size: ui_ffi::ui_get_screen_size,
        ui_set_content_scale: ui_ffi::ui_set_content_scale,
        ui_get_content_scale: ui_ffi::ui_get_content_scale,
        ui_create_button: unsafe { std::mem::transmute(ui_ffi::ui_create_button as *const std::ffi::c_void) },
        ui_create_label: unsafe { std::mem::transmute(ui_ffi::ui_create_label as *const std::ffi::c_void) },
        ui_create_panel: unsafe { std::mem::transmute(ui_ffi::ui_create_panel as *const std::ffi::c_void) },
        ui_create_vstack: unsafe { std::mem::transmute(ui_ffi::ui_create_vstack as *const std::ffi::c_void) },
        ui_create_vstack_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_vstack_in_parent as *const std::ffi::c_void) },
        ui_create_hstack: unsafe { std::mem::transmute(ui_ffi::ui_create_hstack as *const std::ffi::c_void) },
        ui_create_hstack_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_hstack_in_parent as *const std::ffi::c_void) },
        ui_create_button_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_button_in_parent as *const std::ffi::c_void) },
        ui_create_label_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_label_in_parent as *const std::ffi::c_void) },
        ui_create_panel_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_panel_in_parent as *const std::ffi::c_void) },
        ui_create_preview_window: unsafe { std::mem::transmute(ui_ffi::ui_create_preview_window as *const std::ffi::c_void) },
        ui_set_preview_texture: unsafe { std::mem::transmute(ui_ffi::ui_set_preview_texture as *const std::ffi::c_void) },
        ui_get_root_id: unsafe { std::mem::transmute(ui_ffi::ui_get_root_id as *const std::ffi::c_void) },
        ui_clear_widget_tree: unsafe { std::mem::transmute(ui_ffi::ui_clear_widget_tree as *const std::ffi::c_void) },
        ui_set_widget_layout: unsafe { std::mem::transmute(ui_ffi::ui_set_widget_layout as *const std::ffi::c_void) },
        ui_widget_set_position: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_position as *const std::ffi::c_void) },
        ui_widget_set_size: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_size as *const std::ffi::c_void) },
        ui_widget_set_layer: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_layer as *const std::ffi::c_void) },
        ui_widget_get_layer: unsafe { std::mem::transmute(ui_ffi::ui_widget_get_layer as *const std::ffi::c_void) },
        ui_remove_widget: unsafe { std::mem::transmute(ui_ffi::ui_remove_widget as *const std::ffi::c_void) },
        ui_create_text_edit: unsafe { std::mem::transmute(ui_ffi::ui_create_text_edit as *const std::ffi::c_void) },
        ui_create_text_edit_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_text_edit_in_parent as *const std::ffi::c_void) },
        ui_text_edit_set_text: unsafe { std::mem::transmute(ui_ffi::ui_text_edit_set_text as *const std::ffi::c_void) },
        ui_text_edit_insert_char: unsafe { std::mem::transmute(ui_ffi::ui_text_edit_insert_char as *const std::ffi::c_void) },
        ui_text_edit_delete_char: unsafe { std::mem::transmute(ui_ffi::ui_text_edit_delete_char as *const std::ffi::c_void) },
        ui_text_edit_get_text_len: unsafe { std::mem::transmute(ui_ffi::ui_text_edit_get_text_len as *const std::ffi::c_void) },
        ui_text_edit_get_text: unsafe { std::mem::transmute(ui_ffi::ui_text_edit_get_text as *const std::ffi::c_void) },
        ui_text_edit_show_line_numbers: unsafe { std::mem::transmute(ui_ffi::ui_set_text_edit_show_line_numbers as *const std::ffi::c_void) },
        ui_trigger_hot_reload: trigger_hot_reload,
        ui_set_game_preview_extent: set_game_preview_extent,
        ui_set_camera_params: set_camera_params,
        ui_is_preview_window_selected: unsafe { std::mem::transmute(ui_ffi::ui_is_preview_window_selected as *const std::ffi::c_void) },
        ui_set_preview_window_selected: unsafe { std::mem::transmute(ui_ffi::ui_set_preview_window_selected as *const std::ffi::c_void) },
        ui_set_preview_window_edit_mode: unsafe { std::mem::transmute(set_preview_window_edit_mode_stub as *const std::ffi::c_void) },
        ui_create_list: unsafe { std::mem::transmute(ui_ffi::ui_create_list as *const std::ffi::c_void) },
        ui_create_list_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_list_in_parent as *const std::ffi::c_void) },
        ui_create_list_item: unsafe { std::mem::transmute(ui_ffi::ui_create_list_item as *const std::ffi::c_void) },
        ui_create_list_item_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_list_item_in_parent as *const std::ffi::c_void) },
        ui_list_item_set_text: unsafe { std::mem::transmute(ui_ffi::ui_list_item_set_text as *const std::ffi::c_void) },
        ui_list_item_set_font_size: unsafe { std::mem::transmute(ui_ffi::ui_list_item_set_font_size as *const std::ffi::c_void) },
        ui_create_dropdown: unsafe { std::mem::transmute(ui_ffi::ui_create_dropdown as *const std::ffi::c_void) },
        ui_dropdown_set_options: unsafe { std::mem::transmute(ui_ffi::ui_dropdown_set_options as *const std::ffi::c_void) },
        ui_dropdown_set_selected: unsafe { std::mem::transmute(ui_ffi::ui_dropdown_set_selected as *const std::ffi::c_void) },
        ui_dropdown_get_selected: unsafe { std::mem::transmute(ui_ffi::ui_dropdown_get_selected as *const std::ffi::c_void) },
        ui_dropdown_set_on_select_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_dropdown_set_on_select_thunk_ptr as *const std::ffi::c_void) },
        ui_create_input_field: unsafe { std::mem::transmute(ui_ffi::ui_create_input_field as *const std::ffi::c_void) },
        ui_input_field_set_text: unsafe { std::mem::transmute(ui_ffi::ui_input_field_set_text as *const std::ffi::c_void) },
        ui_input_field_get_text: unsafe { std::mem::transmute(ui_ffi::ui_input_field_get_text as *const std::ffi::c_void) },
        ui_input_field_set_on_change_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_input_field_set_on_change_thunk_ptr as *const std::ffi::c_void) },
        ui_input_field_set_placeholder: unsafe { std::mem::transmute(ui_ffi::ui_input_field_set_placeholder as *const std::ffi::c_void) },
        ui_create_checkbox: unsafe { std::mem::transmute(ui_ffi::ui_create_checkbox as *const std::ffi::c_void) },
        ui_create_checkbox_in_parent: unsafe { std::mem::transmute(ui_ffi::ui_create_checkbox_in_parent as *const std::ffi::c_void) },
        ui_checkbox_set_checked: unsafe { std::mem::transmute(ui_ffi::ui_checkbox_set_checked as *const std::ffi::c_void) },
        ui_checkbox_get_checked: unsafe { std::mem::transmute(ui_ffi::ui_checkbox_get_checked as *const std::ffi::c_void) },
        ui_checkbox_set_on_change_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_checkbox_set_on_change_thunk_ptr as *const std::ffi::c_void) },
        ui_checkbox_set_text: unsafe { std::mem::transmute(ui_ffi::ui_checkbox_set_text as *const std::ffi::c_void) },
        ui_create_slider: unsafe { std::mem::transmute(ui_create_slider_stub as *const std::ffi::c_void) },
        ui_create_slider_in_parent: unsafe { std::mem::transmute(ui_create_slider_in_parent_stub as *const std::ffi::c_void) },
        ui_slider_set_value: unsafe { std::mem::transmute(ui_slider_set_value_stub as *const std::ffi::c_void) },
        ui_slider_get_value: unsafe { std::mem::transmute(ui_slider_get_value_stub as *const std::ffi::c_void) },
        ui_slider_set_range: unsafe { std::mem::transmute(ui_slider_set_range_stub as *const std::ffi::c_void) },
        ui_slider_set_on_change_thunk_ptr: unsafe { std::mem::transmute(ui_slider_set_on_change_thunk_ptr_stub as *const std::ffi::c_void) },
        ui_slider_set_step: unsafe { std::mem::transmute(ui_slider_set_step_stub as *const std::ffi::c_void) },
        ui_create_scroll_view: unsafe { std::mem::transmute(ui_create_scroll_view_stub as *const std::ffi::c_void) },
        ui_scroll_view_set_scroll_offset: unsafe { std::mem::transmute(ui_scroll_view_set_scroll_offset_stub as *const std::ffi::c_void) },
        ui_scroll_view_get_scroll_offset: unsafe { std::mem::transmute(ui_scroll_view_get_scroll_offset_stub as *const std::ffi::c_void) },
        ui_scroll_view_set_show_scrollbars: unsafe { std::mem::transmute(ui_scroll_view_set_show_scrollbars_stub as *const std::ffi::c_void) },
        ui_scroll_view_set_content_size: unsafe { std::mem::transmute(ui_scroll_view_set_content_size_stub as *const std::ffi::c_void) },
        ui_scroll_view_set_on_scroll_thunk_ptr: unsafe { std::mem::transmute(ui_scroll_view_set_on_scroll_thunk_ptr_stub as *const std::ffi::c_void) },
        ui_create_split_view: unsafe { std::mem::transmute(ui_create_split_view_stub as *const std::ffi::c_void) },
        ui_split_view_set_split_ratio: unsafe { std::mem::transmute(ui_split_view_set_split_ratio_stub as *const std::ffi::c_void) },
        ui_split_view_get_split_ratio: unsafe { std::mem::transmute(ui_split_view_get_split_ratio_stub as *const std::ffi::c_void) },
        ui_split_view_set_min_ratio: unsafe { std::mem::transmute(ui_split_view_set_min_ratio_stub as *const std::ffi::c_void) },
        ui_split_view_set_max_ratio: unsafe { std::mem::transmute(ui_split_view_set_max_ratio_stub as *const std::ffi::c_void) },
        ui_split_view_set_on_ratio_change_thunk_ptr: unsafe { std::mem::transmute(ui_split_view_set_on_ratio_change_thunk_ptr_stub as *const std::ffi::c_void) },
        ui_create_image: unsafe { std::mem::transmute(ui_create_image_stub as *const std::ffi::c_void) },
        ui_image_set_texture_id: unsafe { std::mem::transmute(ui_image_set_texture_id_stub as *const std::ffi::c_void) },
        ui_image_get_texture_id: unsafe { std::mem::transmute(ui_image_get_texture_id_stub as *const std::ffi::c_void) },
        ui_image_set_scale_mode: unsafe { std::mem::transmute(ui_image_set_scale_mode_stub as *const std::ffi::c_void) },
        ui_image_set_uv: unsafe { std::mem::transmute(ui_image_set_uv_stub as *const std::ffi::c_void) },
        ui_create_tab_widget: unsafe { std::mem::transmute(ui_ffi::ui_create_tab_widget as *const std::ffi::c_void) },
        ui_tab_widget_add_tab: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_add_tab as *const std::ffi::c_void) },
        ui_tab_widget_set_active: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_set_active as *const std::ffi::c_void) },
        ui_tab_widget_get_active: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_get_active as *const std::ffi::c_void) },
        ui_tab_widget_remove_tab: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_remove_tab as *const std::ffi::c_void) },
        ui_tab_widget_set_on_select_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_set_on_select_thunk_ptr as *const std::ffi::c_void) },
        ui_tab_widget_set_on_close_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_set_on_close_thunk_ptr as *const std::ffi::c_void) },
        ui_tab_widget_get_tab_count: unsafe { std::mem::transmute(ui_ffi::ui_tab_widget_get_tab_count as *const std::ffi::c_void) },
        ui_create_tree_view: unsafe { std::mem::transmute(ui_ffi::ui_create_tree_view as *const std::ffi::c_void) },
        ui_tree_view_add_node: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_add_node as *const std::ffi::c_void) },
        ui_tree_view_remove_node: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_remove_node as *const std::ffi::c_void) },
        ui_tree_view_set_selected: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_set_selected as *const std::ffi::c_void) },
        ui_tree_view_get_selected: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_get_selected as *const std::ffi::c_void) },
        ui_tree_view_expand_node: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_expand_node as *const std::ffi::c_void) },
        ui_tree_view_collapse_node: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_collapse_node as *const std::ffi::c_void) },
        ui_tree_view_set_on_select_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_set_on_select_thunk_ptr as *const std::ffi::c_void) },
        ui_tree_view_set_on_toggle_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_set_on_toggle_thunk_ptr as *const std::ffi::c_void) },
        ui_tree_view_is_node_expanded: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_is_node_expanded as *const std::ffi::c_void) },
        ui_tree_node_set_text: unsafe { std::mem::transmute(ui_ffi::ui_tree_node_set_text as *const std::ffi::c_void) },
        ui_tree_node_set_selected: unsafe { std::mem::transmute(ui_ffi::ui_tree_node_set_selected as *const std::ffi::c_void) },
        ui_tree_node_get_user_data: unsafe { std::mem::transmute(ui_ffi::ui_tree_node_get_user_data as *const std::ffi::c_void) },
        ui_tree_view_clear_selection: unsafe { std::mem::transmute(ui_ffi::ui_tree_view_clear_selection as *const std::ffi::c_void) },
        ui_create_popup_menu: unsafe { std::mem::transmute(ui_ffi::ui_create_popup_menu as *const std::ffi::c_void) },
        ui_popup_menu_add_item: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_add_item as *const std::ffi::c_void) },
        ui_popup_menu_add_separator: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_add_separator as *const std::ffi::c_void) },
        ui_popup_menu_show: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_show as *const std::ffi::c_void) },
        ui_popup_menu_hide: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_hide as *const std::ffi::c_void) },
        ui_popup_menu_is_visible: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_is_visible as *const std::ffi::c_void) },
        ui_popup_menu_set_on_click_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_popup_menu_set_on_click_thunk_ptr as *const std::ffi::c_void) },
        ui_create_grid_view: unsafe { std::mem::transmute(ui_ffi::ui_create_grid_view as *const std::ffi::c_void) },
        ui_grid_view_add_item: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_add_item as *const std::ffi::c_void) },
        ui_grid_view_remove_item: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_remove_item as *const std::ffi::c_void) },
        ui_grid_view_set_selected: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_set_selected as *const std::ffi::c_void) },
        ui_grid_view_get_selected: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_get_selected as *const std::ffi::c_void) },
        ui_grid_view_get_selected_user_data: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_get_selected_user_data as *const std::ffi::c_void) },
        ui_grid_view_clear: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_clear as *const std::ffi::c_void) },
        ui_grid_view_item_count: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_item_count as *const std::ffi::c_void) },
        ui_grid_view_set_on_click_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_grid_view_set_on_click_thunk_ptr as *const std::ffi::c_void) },
        ui_create_dialog: unsafe { std::mem::transmute(ui_ffi::ui_create_dialog as *const std::ffi::c_void) },
        ui_dialog_set_content: unsafe { std::mem::transmute(ui_ffi::ui_dialog_set_content as *const std::ffi::c_void) },
        ui_dialog_add_button: unsafe { std::mem::transmute(ui_ffi::ui_dialog_add_button as *const std::ffi::c_void) },
        ui_dialog_show: unsafe { std::mem::transmute(ui_ffi::ui_dialog_show as *const std::ffi::c_void) },
        ui_dialog_hide: unsafe { std::mem::transmute(ui_ffi::ui_dialog_hide as *const std::ffi::c_void) },
        ui_dialog_is_visible: unsafe { std::mem::transmute(ui_ffi::ui_dialog_is_visible as *const std::ffi::c_void) },
        ui_dialog_get_result: unsafe { std::mem::transmute(ui_ffi::ui_dialog_get_result as *const std::ffi::c_void) },
        ui_dialog_set_on_result_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_dialog_set_on_result_thunk_ptr as *const std::ffi::c_void) },
        ui_create_file_browser: unsafe { std::mem::transmute(ui_ffi::ui_create_file_browser as *const std::ffi::c_void) },
        ui_file_browser_set_path: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_set_path as *const std::ffi::c_void) },
        ui_file_browser_set_filter: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_set_filter as *const std::ffi::c_void) },
        ui_file_browser_navigate_up: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_navigate_up as *const std::ffi::c_void) },
        ui_file_browser_refresh: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_refresh as *const std::ffi::c_void) },
        ui_file_browser_get_selected_path: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_get_selected_path as *const std::ffi::c_void) },
        ui_file_browser_get_current_path: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_get_current_path as *const std::ffi::c_void) },
        ui_file_browser_set_on_select_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_set_on_select_thunk_ptr as *const std::ffi::c_void) },
        ui_file_browser_set_on_double_click_thunk_ptr: unsafe { std::mem::transmute(ui_ffi::ui_file_browser_set_on_double_click_thunk_ptr as *const std::ffi::c_void) },
        scene_create: scene_create_stub,
        scene_destroy: scene_destroy_stub,
        scene_get_existing_ptr: scene_get_existing_ptr_stub,
        scene_root_entity_count: scene_root_entity_count_stub,
        scene_get_root_entity_id_at: scene_get_root_entity_id_at_stub,
        scene_create_cube: scene_create_cube_stub,
        scene_create_plane: scene_create_plane_stub,
        scene_create_cornell_box: scene_create_cornell_box_stub,
        scene_create_directional_light: scene_create_directional_light_stub,
        scene_attach_script: scene_attach_script_stub,
        scene_set_game_state: scene_set_game_state_stub,
        scene_get_game_state: scene_get_game_state_stub,
        scene_pick_entity: scene_pick_entity_stub,
        scene_select_entity: scene_select_entity_stub,
        scene_add_to_selection: scene_add_to_selection_stub,
        scene_remove_from_selection: scene_remove_from_selection_stub,
        scene_toggle_selection: scene_toggle_selection_stub,
        scene_get_first_selected_entity_id: scene_get_first_selected_entity_id_stub,
        scene_update: scene_update_stub,
        set_renderer_game_state: set_renderer_game_state_stub,
        get_renderer_game_state: get_renderer_game_state_stub,
        set_entity_transform: set_entity_transform_stub,
        set_entity_angle: set_entity_angle_stub,
        get_entity_angle: get_entity_angle_stub,
        scene_get_entity_position: scene_get_entity_position_stub,
        scene_get_entity_rotation: scene_get_entity_rotation_stub,
        scene_get_entity_scale: scene_get_entity_scale_stub,
        scene_set_entity_position: scene_set_entity_position_stub,
        scene_set_entity_scale: scene_set_entity_scale_stub,
        scene_rotate_entity: scene_rotate_entity_stub,
        scene_set_entity_name: scene_set_entity_name_stub,
        scene_get_entity_name: scene_get_entity_name_stub,
        set_selected_entity: set_selected_entity_stub,
        scene_attach_script_binding: scene_attach_script_binding_stub,
        scene_remove_script_binding: scene_remove_script_binding_stub,
        scene_get_script_binding_count: scene_get_script_binding_count_stub,
        scene_get_script_binding_info: scene_get_script_binding_info_stub,
        scene_set_script_binding_enabled: scene_set_script_binding_enabled_stub,
        scene_set_script_binding_instance_id: scene_set_script_binding_instance_id_stub,
        scene_get_script_binding_instance_id: scene_get_script_binding_instance_id_stub,
        scene_create_entity: scene_create_entity_stub,
        scene_get_entity_count: scene_get_entity_count_stub,
        scene_get_entity_id: scene_get_entity_id_stub,
        scene_remove_entity: scene_remove_entity_stub,
        scene_set_parent: scene_set_parent_stub,
        scene_get_parent: scene_get_parent_stub,
        scene_get_child_count: scene_get_child_count_stub,
        scene_get_child_id: scene_get_child_id_stub,
        ui_entity_get_property_count: ui_entity_get_property_count_stub,
        ui_entity_get_property_name: ui_entity_get_property_name_stub,
        ui_entity_get_property_type: ui_entity_get_property_type_stub,
        ui_entity_get_property_category: ui_entity_get_property_category_stub,
        ui_entity_get_property_read_only: ui_entity_get_property_read_only_stub,
        ui_entity_get_property_value_float3: ui_entity_get_property_value_float3_stub,
        ui_entity_set_property_value_float3: ui_entity_set_property_value_float3_stub,
        ui_entity_get_property_value_string: ui_entity_get_property_value_string_stub,
        ui_entity_set_property_value_string: ui_entity_set_property_value_string_stub,
        ui_entity_get_property_value_float: ui_entity_get_property_value_float_stub,
        ui_entity_set_property_value_float: ui_entity_set_property_value_float_stub,
        widget_tree_ptr: widget_tree_handle,
        dfx_handle: std::ptr::null_mut(),
        dfx_log: unsafe { std::mem::transmute(hezhou_dfx::dfx_log as *const std::ffi::c_void) },
        dfx_trace_begin: unsafe { std::mem::transmute(hezhou_dfx::dfx_trace_begin as *const std::ffi::c_void) },
        dfx_trace_end: unsafe { std::mem::transmute(hezhou_dfx::dfx_trace_end as *const std::ffi::c_void) },
        dfx_set_counter: dfx_set_counter_stub,
        dfx_perf_begin_frame: dfx_perf_begin_frame_stub,
        dfx_perf_end_frame: dfx_perf_end_frame_stub,
        set_status_text: set_status_text_stub,
        on_hot_reload_complete: on_hot_reload_complete_stub,
        register_hot_reload_complete_callback: register_hot_reload_complete_callback_stub,
        ui_debug_print_widget_tree: unsafe { std::mem::transmute(ui_ffi::ui_debug_print_widget_tree as *const std::ffi::c_void) },
        ui_widget_set_flex_expand: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_flex_expand as *const std::ffi::c_void) },
        ui_widget_set_cross_axis_fill: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_cross_axis_fill as *const std::ffi::c_void) },
        ui_widget_set_background_color: unsafe { std::mem::transmute(ui_ffi::ui_widget_set_background_color as *const std::ffi::c_void) },
        ui_label_set_wrap_mode: unsafe { std::mem::transmute(ui_ffi::ui_label_set_wrap_mode as *const std::ffi::c_void) },
        event_dispatcher_ptr: std::ptr::null_mut(),
        ui_simulate_click_at: unsafe { std::mem::transmute(ui_simulate_click_at_stub as *const std::ffi::c_void) },
        ui_widget_get_type: unsafe { std::mem::transmute(ui_widget_get_type_stub as *const std::ffi::c_void) },
        ui_widget_get_layout: unsafe { std::mem::transmute(ui_widget_get_layout_stub as *const std::ffi::c_void) },
            ui_widget_get_absolute_layout: unsafe { std::mem::transmute(ui_widget_get_absolute_layout_stub as *const std::ffi::c_void) },
        ui_widget_get_parent: unsafe { std::mem::transmute(ui_widget_get_parent_stub as *const std::ffi::c_void) },
        ui_widget_get_child_count: unsafe { std::mem::transmute(ui_widget_get_child_count_stub as *const std::ffi::c_void) },
        ui_widget_get_child_id: unsafe { std::mem::transmute(ui_widget_get_child_id_stub as *const std::ffi::c_void) },
        ui_widget_get_total_count: unsafe { std::mem::transmute(ui_widget_get_total_count_stub as *const std::ffi::c_void) },
        ui_debug_dump_tree_to_buffer: unsafe { std::mem::transmute(ui_debug_dump_tree_to_buffer_stub as *const std::ffi::c_void) },
        capture_screenshot_to_file: unsafe { std::mem::transmute(capture_screenshot_to_file_stub as *const std::ffi::c_void) },
        // Asset library stubs (not used in this demo)
        asset_library_get_category_count: stub_asset_library_get_category_count,
        asset_library_get_category_name: stub_asset_library_get_category_name,
        asset_library_get_asset_count: stub_asset_library_get_asset_count,
        asset_library_get_asset_info: stub_asset_library_get_asset_info,
        asset_library_create_entity_from_template: stub_asset_library_create_entity_from_template,
        asset_library_create_mesh_entity: stub_asset_library_create_mesh_entity,
        asset_library_load_texture: stub_asset_library_load_texture,
        asset_library_load_mesh: stub_asset_library_load_mesh,
        // Project stubs (not used in this demo)
        project_create_new: stub_project_create_new,
        project_load: stub_project_load,
        project_save: stub_project_save,
        project_get_name: stub_project_get_name,
        project_get_path: stub_project_get_path,
        project_get_entity_count: stub_project_get_entity_count,
        project_is_loaded: stub_project_is_loaded,
        project_sync_to_scene: stub_project_sync_to_scene,
        project_sync_from_scene: stub_project_sync_from_scene,
        project_get_settings: stub_project_get_settings,
        project_set_settings: stub_project_set_settings,
        project_get_entity_info: stub_project_get_entity_info,
        project_add_entity: stub_project_add_entity,
        project_remove_entity: stub_project_remove_entity,
        ui_set_widget_visible: unsafe { std::mem::transmute(stub_set_widget_visible as *const std::ffi::c_void) },
        get_pipeline_names: unsafe { std::mem::transmute(stub_get_pipeline_names as *const std::ffi::c_void) },
        switch_pipeline: unsafe { std::mem::transmute(stub_switch_pipeline as *const std::ffi::c_void) },
        get_active_pipeline_name: unsafe { std::mem::transmute(stub_get_active_pipeline_name as *const std::ffi::c_void) },
        scene_snapshot_json: unsafe { std::mem::transmute(stub_scene_snapshot_json as *const std::ffi::c_void) },
        scene_free_json: stub_scene_free_json,
        scene_restore_json: unsafe { std::mem::transmute(stub_scene_restore_json as *const std::ffi::c_void) },
        ui_theme_get_mode: stub_theme_get_mode,
        ui_theme_set_mode: stub_theme_set_mode,
        ui_theme_color: stub_theme_color,
        ui_theme_role_count: stub_theme_role_count,
        ui_widget_set_text_color: stub_widget_set_text_color,
        ui_clear_widget_tree_keep_callbacks: stub_clear_widget_tree_keep_callbacks,
        ui_create_icon_in_parent: stub_create_icon_in_parent,
        ui_icon_set_color: stub_icon_set_color,
        ui_icon_count: stub_icon_count,
        ui_grid_view_set_item_thumbnail: stub_grid_view_set_item_thumbnail,
        ui_text_edit_set_cursor_line: stub_text_edit_set_cursor_line,
        scene_set_entity_material: stub_scene_set_entity_material,
        scene_get_entity_material: stub_scene_get_entity_material,
        ui_tab_widget_move_tab: stub_tab_move,
        ui_tab_widget_set_reorderable: stub_tab_reorder,
        ui_register_tab_drag_end_thunk_ptr: stub_register_tab_drag_end,
        ui_load_image_texture: stub_load_image_texture,
        set_gizmo_3d: stub_set_gizmo_3d,
        renderer_set_quality_preset: stub_renderer_set_quality_preset,
        renderer_pbr_active: stub_renderer_pbr_active,
        renderer_get_pbr_summary: stub_renderer_get_pbr_summary,
        audio_init: stub_audio_init,
        audio_shutdown: stub_audio_shutdown,
        audio_play_first_asset: stub_audio_play_first_asset,
        audio_pause: stub_audio_pause,
        audio_resume: stub_audio_resume,
        audio_stop: stub_audio_stop,
        audio_set_master_volume: stub_audio_set_master_volume,
        audio_set_listener: stub_audio_set_listener,
        audio_get_summary: stub_audio_get_summary,
        asset_open_project: stub_asset_open_project,
        asset_scan: stub_asset_scan,
        asset_import_gltf: stub_asset_import_gltf,
        asset_count: stub_asset_count,
        asset_get_summary: stub_asset_get_summary,
        asset_get_asset: stub_asset_get_asset,
        asset_texture_list_json: stub_asset_texture_list_json,
        prefab_capture_from_scene: stub_prefab_capture,
        prefab_instantiate: stub_prefab_instantiate,
        scene_manager_save_current: stub_scene_manager_save,
        scene_manager_load_file: stub_scene_manager_load,
        scene_manager_switch: stub_scene_manager_switch,
        scene_manager_unload: stub_scene_manager_unload,
        scene_manager_count: stub_scene_manager_count,
        scene_manager_current_name: stub_scene_manager_current_name,
        scene_manager_names: stub_scene_manager_names,
        player_export_dry_run: stub_player_export_dry_run,
        player_export_build: stub_player_export_build,
        player_export_summary: stub_player_export_summary,
        scene_set_entity_pbr_material_json: stub_scene_set_pbr_material_json,
        scene_get_entity_pbr_material_json: stub_scene_get_pbr_material_json,
        editor_sync_pbr_materials_now: stub_editor_sync_pbr_materials_now,
        profiler_snapshot_json: stub_profiler_snapshot_json,
        profiler_reset: stub_profiler_reset,
        profiler_frame_count: stub_profiler_frame_count,
        build_settings_snapshot_json: stub_build_settings_snapshot_json,
        build_settings_save_json: stub_build_settings_save_json,
        build_settings_validate_json: stub_build_settings_validate_json,
        animation_asset_summary: stub_animation_asset_summary,
        animation_preview_tick: stub_animation_preview_tick,
        animation_preview_set_clip: stub_animation_preview_set_clip,
        animation_preview_set_time: stub_animation_preview_set_time,
        animation_preview_play: stub_animation_preview_play,
        animation_preview_pause: stub_animation_preview_pause,
        animation_preview_snapshot: stub_animation_preview_snapshot,
        animation_preview_init_graph: stub_animation_preview_init_graph,
        animation_preview_set_state: stub_animation_preview_set_state,
        animation_preview_state_snapshot: stub_animation_preview_state_snapshot,
        animation_preview_graph_free: stub_animation_preview_graph_free,
        template_list_json: stub_template_list_json,
        template_create: stub_template_create,
        package_registry_list_json: stub_package_registry_list_json,
        package_install_json: stub_package_install_json,
        package_installed_json: stub_package_installed_json,
        package_uninstall: stub_package_uninstall,
        plugin_list_json: stub_plugin_list_json,
        plugin_set_enabled: stub_plugin_set_enabled,
        plugin_commands_json: stub_plugin_commands_json,
        ui_dock_update: ui_ffi::ui_dock_update,
        ui_inspector_row: ui_ffi::ui_inspector_row,
        ui_dock_transfer: ui_ffi::ui_dock_transfer,
        ui_tree_view_hit_test: ui_ffi::ui_tree_view_hit_test,
        ui_tree_view_range: ui_ffi::ui_tree_view_range,
        ui_set_preview_aspect: ui_ffi::ui_set_preview_aspect,
        ui_preview_bounds: ui_ffi::ui_preview_bounds,
        ui_preview_pick: ui_ffi::ui_preview_pick,
        set_editor_grid_visible: stub_set_editor_grid_visible,
        scene_world_bounds: stub_scene_world_bounds,
        set_scene_view_mode: stub_set_scene_view_mode,
        ui_grid_view_set_cell_size: ui_ffi::ui_grid_view_set_cell_size,
        ui_grid_view_hit_test: ui_ffi::ui_grid_view_hit_test,
        ui_tree_node_set_icon: ui_ffi::ui_tree_node_set_icon,
        ui_tab_widget_select_content: ui_ffi::ui_tab_widget_select_content,
        editor_prepare_pbr_texture: stub_editor_prepare_pbr_texture,
        voxel_command: stub_voxel_command,
        pixel_command: stub_voxel_command,
        ui_button_set_icon: ui_ffi::ui_button_set_icon,
        ui_input_field_focus: ui_ffi::ui_input_field_focus,
    };
    hezhou_scripting::ffi_context::set_ffi_context(ffi_ctx);
    let ffi_ptr = hezhou_scripting::ffi_context::get_ffi_context_ptr();
    dfx_info!("Demo", "FfiContext已设置, ptr={:?}", ffi_ptr);

    dfx_info!("Demo", "[5] 加载Mono DLL...");
    let dll_path = "scripts/bin/Mono/TestScript.dll";
    let executor = MonoUIExecutor::new(dll_path)
        .expect("Failed to load Mono DLL");
    dfx_info!("Demo", "加载成功!");

    dfx_info!("Demo", "[6] 调用Initialize...");
    executor.call_static_with_ptr("TestScript", "Initialize", ffi_ptr as usize)
        .expect("Initialize failed");
    dfx_info!("Demo", "Initialize调用成功!");

    dfx_info!("Demo", "[7] 开始主循环...");
    
    let start_time = Instant::now();
    let mut screenshot_taken = false;

    loop {
        renderer.process_events();
        
        if screenshot_mode && !screenshot_taken {
            let elapsed = start_time.elapsed().as_secs_f32();
            if elapsed >= screenshot_delay {
                dfx_info!("Screenshot", "Taking screenshot...");
                if let Err(e) = renderer.capture_screenshot(&screenshot_path) {
                    dfx_error!("Screenshot", "Failed: {}", e);
                } else {
                    dfx_info!("Screenshot", "Saved: {}", screenshot_path);
                }
                screenshot_taken = true;
                break;
            }
        }

        match renderer.draw_frame() {
            Ok(running) => {
                if !running {
                    break;
                }
            }
            Err(e) => {
                dfx_error!("Demo", "{}", e);
                break;
            }
        }

        std::thread::sleep(Duration::from_millis(16));
    }

    dfx_info!("Demo", "[8] 清理资源...");
    
    if screenshot_mode {
        dfx_info!("Demo", "Screenshot mode - skipping cleanup");
    } else {
        renderer.cleanup();
    }
    dfx_info!("Demo", "=== Demo Complete ===");
}

// Asset library stubs (not used in this demo)
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_get_category_count() -> usize { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_get_category_name(_: usize, _: *mut std::ffi::c_char, _: usize) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_get_asset_count(_: usize) -> usize { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_get_asset_info(_: usize, _: usize, _: *mut u64, _: *mut std::ffi::c_char, _: usize, _: *mut u32, _: *mut std::ffi::c_char, _: usize) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_create_entity_from_template(_: *mut std::ffi::c_void, _: u64) -> u64 { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_create_mesh_entity(_: *mut std::ffi::c_void, _: u32) -> u64 { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_load_texture(_: *const std::ffi::c_char) -> u64 { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_asset_library_load_mesh(_: *const std::ffi::c_char) -> u64 { 0 }

// Project stubs (not used in this demo)
#[unsafe(no_mangle)]
extern "C" fn stub_project_create_new(_: *const std::ffi::c_char, _: *const std::ffi::c_char) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_load(_: *const std::ffi::c_char) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_save() -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_get_name(_: *mut std::ffi::c_char, _: usize) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_get_path(_: *mut std::ffi::c_char, _: usize) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_get_entity_count() -> usize { 0 }
#[unsafe(no_mangle)]
extern "C" fn stub_project_is_loaded() -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_sync_to_scene(_: *mut std::ffi::c_void) {}
#[unsafe(no_mangle)]
extern "C" fn stub_project_sync_from_scene(_: *const std::ffi::c_void) {}
#[unsafe(no_mangle)]
extern "C" fn stub_project_get_settings(_: *mut u32, _: *mut u32, _: *mut u32) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_set_settings(_: u32, _: u32, _: u32) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_get_entity_info(_: u64, _: *mut std::ffi::c_char, _: usize, _: *mut f32, _: *mut f32, _: *mut f32, _: *mut std::ffi::c_char, _: usize) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_add_entity(_: u64, _: *const std::ffi::c_char, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: *const std::ffi::c_char) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_project_remove_entity(_: u64) -> bool { false }
#[unsafe(no_mangle)]
extern "C" fn stub_set_widget_visible(_: hezhou_ui::ffi::WidgetTreeHandle, _: u64, _: bool) { }

// Pipeline切换stub函数 — thunk demo不需要管线切换功能
extern "C" fn stub_get_pipeline_names(_: hezhou_scripting::ffi_context::WidgetTreeHandle, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_switch_pipeline(_: hezhou_scripting::ffi_context::WidgetTreeHandle, _: *const std::ffi::c_char) -> i32 { -1 }
extern "C" fn stub_get_active_pipeline_name(_: hezhou_scripting::ffi_context::WidgetTreeHandle, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }

#[unsafe(no_mangle)]
extern "C" fn stub_scene_snapshot_json(_: *const std::ffi::c_void) -> *mut std::ffi::c_char {
    std::ptr::null_mut()
}

#[unsafe(no_mangle)]
extern "C" fn stub_scene_free_json(_: *mut std::ffi::c_char) {}

#[unsafe(no_mangle)]
extern "C" fn stub_scene_restore_json(_: *mut std::ffi::c_void, _: *const std::ffi::c_char) -> bool {
    false
}

extern "C" fn stub_theme_get_mode() -> u32 {
    0
}

extern "C" fn stub_theme_set_mode(_: u32) -> u32 {
    0
}

extern "C" fn stub_theme_color(_: u32) -> u32 {
    0xFFFFFFFF
}

extern "C" fn stub_theme_role_count() -> u32 {
    44
}

extern "C" fn stub_widget_set_text_color(_: *mut std::ffi::c_void, _: u64, _: f32, _: f32, _: f32, _: f32) {}
extern "C" fn stub_clear_widget_tree_keep_callbacks(_: *mut std::ffi::c_void) {}
extern "C" fn stub_create_icon_in_parent(_: *mut std::ffi::c_void, _: u64, _: f32, _: f32, _: f32, _: f32, _: u32) -> u64 { 0 }
extern "C" fn stub_icon_set_color(_: *mut std::ffi::c_void, _: u64, _: f32, _: f32, _: f32, _: f32) {}
extern "C" fn stub_icon_count() -> u32 { 24 }
extern "C" fn stub_grid_view_set_item_thumbnail(_: *mut std::ffi::c_void, _: u64, _: usize, _: *const std::ffi::c_char) {}
extern "C" fn stub_text_edit_set_cursor_line(_: *mut std::ffi::c_void, _: u64, _: u32) {}
extern "C" fn stub_scene_set_entity_material(_: *mut std::ffi::c_void, _: u64, _: *const std::ffi::c_char) {}
extern "C" fn stub_scene_get_entity_material(_: *mut std::ffi::c_void, _: u64, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_tab_move(_: *mut std::ffi::c_void, _: u64, _: usize, _: usize) {}
extern "C" fn stub_tab_reorder(_: *mut std::ffi::c_void, _: u64, _: bool) {}
extern "C" fn stub_register_tab_drag_end(_: *const std::ffi::c_void) {}
extern "C" fn stub_load_image_texture(_: *const std::ffi::c_char) -> u64 { 0 }
extern "C" fn stub_set_gizmo_3d(_: i32, _: f32, _: f32, _: f32) {}
extern "C" fn stub_set_editor_grid_visible(_: bool) {}
extern "C" fn stub_scene_world_bounds(_: *mut std::ffi::c_void, _: u64, _: *mut f32) -> bool { false }
extern "C" fn stub_set_scene_view_mode(_: u32) -> bool { false }
extern "C" fn stub_renderer_set_quality_preset(_: i32) -> i32 { 0 }
extern "C" fn stub_renderer_pbr_active() -> i32 { 0 }
extern "C" fn stub_renderer_get_pbr_summary(
    _: *mut std::ffi::c_char,
    _: usize,
) -> usize {
    0
}

extern "C" fn stub_audio_init() -> i32 { 0 }
extern "C" fn stub_audio_shutdown() -> i32 { 0 }
extern "C" fn stub_audio_play_first_asset(_: i32) -> i32 { 0 }
extern "C" fn stub_audio_pause() -> i32 { 0 }
extern "C" fn stub_audio_resume() -> i32 { 0 }
extern "C" fn stub_audio_stop() -> i32 { 0 }
extern "C" fn stub_audio_set_master_volume(_: f32) -> i32 { 0 }
extern "C" fn stub_audio_set_listener(_: f32, _: f32, _: f32) -> i32 { 0 }
extern "C" fn stub_audio_get_summary(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_asset_open_project(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_asset_scan() -> i32 { 0 }
extern "C" fn stub_asset_import_gltf(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_asset_count() -> i32 { 0 }
extern "C" fn stub_asset_get_summary(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_asset_texture_list_json(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_asset_get_asset(
    _: i32,
    _: *mut std::ffi::c_char,
    _: usize,
    _: *mut std::ffi::c_char,
    _: usize,
) -> i32 {
    0
}

extern "C" fn stub_prefab_capture(
    _: *mut std::ffi::c_void,
    _: u64,
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
) -> i32 {
    0
}
extern "C" fn stub_prefab_instantiate(
    _: *mut std::ffi::c_void,
    _: *const std::ffi::c_char,
    _: u64,
    _: f32,
    _: f32,
    _: f32,
) -> u64 {
    0
}
extern "C" fn stub_scene_manager_save(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_scene_manager_load(
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
) -> i32 {
    0
}
extern "C" fn stub_scene_manager_switch(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_scene_manager_unload(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_scene_manager_count() -> i32 { 0 }
extern "C" fn stub_scene_manager_current_name(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_scene_manager_names(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_player_export_dry_run(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_player_export_build(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_player_export_summary(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_scene_set_pbr_material_json(
    _: *mut std::ffi::c_void,
    _: u64,
    _: *const std::ffi::c_char,
) -> i32 {
    0
}
extern "C" fn stub_scene_get_pbr_material_json(
    _: *const std::ffi::c_void,
    _: u64,
    _: *mut std::ffi::c_char,
    _: usize,
) -> usize {
    0
}
extern "C" fn stub_editor_sync_pbr_materials_now() -> i32 { 0 }
extern "C" fn stub_voxel_command(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: i32) -> i32 { -1 }
extern "C" fn stub_editor_prepare_pbr_texture(_: *const std::ffi::c_char) -> bool { false }
extern "C" fn stub_profiler_snapshot_json(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_profiler_reset() -> i32 { 0 }
extern "C" fn stub_profiler_frame_count() -> i32 { 0 }
extern "C" fn stub_build_settings_snapshot_json(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_build_settings_save_json(_: *const std::ffi::c_char) -> i32 { 0 }
extern "C" fn stub_animation_asset_summary(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_animation_preview_tick(_: f32, _: i32) -> f64 { 0.0 }
extern "C" fn stub_animation_preview_set_clip(_: i32) -> i32 { -1 }
extern "C" fn stub_animation_preview_set_time(_: f32) -> f64 { 0.0 }
extern "C" fn stub_animation_preview_play() -> i32 { 0 }
extern "C" fn stub_animation_preview_pause() -> i32 { 0 }
extern "C" fn stub_animation_preview_snapshot(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_animation_preview_init_graph(_: *const std::ffi::c_char, _: i32) -> i32 { -1 }
extern "C" fn stub_animation_preview_set_state(_: *const std::ffi::c_char) -> i32 { -2 }
extern "C" fn stub_animation_preview_state_snapshot(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_animation_preview_graph_free() -> i32 { 0 }
extern "C" fn stub_template_list_json(_: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_package_registry_list_json(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_package_install_json(
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
    _: *mut std::ffi::c_char,
    _: usize,
) -> i32 { -1 }
extern "C" fn stub_package_installed_json(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_package_uninstall(_: *const std::ffi::c_char, _: *const std::ffi::c_char) -> i32 { -1 }
extern "C" fn stub_plugin_list_json(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_plugin_set_enabled(_: *const std::ffi::c_char, _: *const std::ffi::c_char, _: i32) -> i32 { -1 }
extern "C" fn stub_plugin_commands_json(_: *const std::ffi::c_char, _: *mut std::ffi::c_char, _: usize) -> usize { 0 }
extern "C" fn stub_template_create(
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
    _: *const std::ffi::c_char,
) -> i32 { -1 }
extern "C" fn stub_build_settings_validate_json(
    _: *const std::ffi::c_char,
    _: *mut std::ffi::c_char,
    _: usize,
) -> i32 { 0 }

// 新增stub函数 — Feature 1脚本绑定
pub extern "C" fn scene_get_existing_ptr_stub() -> *mut std::ffi::c_void { std::ptr::null_mut() }
pub extern "C" fn scene_root_entity_count_stub(_scene: *mut std::ffi::c_void) -> u32 { 0 }
pub extern "C" fn scene_get_root_entity_id_at_stub(_scene: *mut std::ffi::c_void, _index: u32) -> u64 { 0 }
pub extern "C" fn scene_set_script_binding_instance_id_stub(_scene: *mut std::ffi::c_void, _entity_id: u64, _index: usize, _instance_id: u64) {}
pub extern "C" fn scene_get_script_binding_instance_id_stub(_scene: *mut std::ffi::c_void, _entity_id: u64, _index: usize) -> u64 { 0 }
extern "C" fn register_hot_reload_complete_callback_stub(_callback: hezhou_scripting::ffi_context::OnHotReloadCompleteFn) {}

fn compile_csharp_script() {
    use std::process::Command;
    
    let result = Command::new("mcs")
        .args([
            "-target:library",
            "-out:scripts/bin/Mono/TestScript.dll",
            "scripts/TestScript.cs",
            "scripts/UI.cs",
        ])
        .output();
    
    match result {
        Ok(output) => {
            if output.status.success() {
                dfx_info!("Demo", "TestScript.dll编译成功");
            } else {
                dfx_error!("Demo", "编译失败: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
        Err(_) => {
            dfx_info!("Demo", "mcs not found");
        }
    }
}






