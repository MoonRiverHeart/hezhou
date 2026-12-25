use hezhou_core::Scene;
use std::{cell::RefCell, ffi::c_void};

// 每个场景单独装箱，让脚本持有的地址不随容器扩容移动。最后创建的场景用于预览。
thread_local! {
    static SCENES: RefCell<Vec<Box<Scene>>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn current() -> Option<*mut Scene> {
    SCENES.with_borrow_mut(|scenes| scenes.last_mut().map(|scene| std::ptr::from_mut(&mut **scene)))
}

fn bind_preview(scene: Option<*mut Scene>) {
    if let Some(renderer) = super::RENDERER.get() {
        unsafe { (*renderer).set_scene(scene.unwrap_or(std::ptr::null_mut())); }
    }
}

pub(super) fn close_all() {
    bind_preview(None);
    SCENES.with_borrow_mut(Vec::clear);
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_editor() -> *mut c_void {
    SCENES.with_borrow_mut(|scenes| scenes.push(Box::new(Scene::new())));
    let ptr = current();
    bind_preview(ptr);
    ptr.unwrap().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_destroy_editor(scene: *mut c_void) {
    let removed = SCENES.with_borrow_mut(|scenes| {
        let index = scenes.iter().position(|item| std::ptr::eq(&**item, scene.cast::<Scene>()))?;
        Some(scenes.remove(index))
    });
    if removed.is_some() {
        // 先解除设备引用，然后释放场景。传入空指针或已销毁的地址不会重复回收。
        bind_preview(current());
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_existing_ptr_editor() -> *mut c_void {
    current().unwrap_or(std::ptr::null_mut()).cast()
}

#[test]
fn scenes_belong_to_the_host_thread_and_destroy_restores_the_previous_scene() {
    let first = scene_create_editor();
    let second = scene_create_editor();
    assert_eq!(scene_get_existing_ptr_editor(), second);
    assert!(std::thread::spawn(|| scene_get_existing_ptr_editor().is_null()).join().unwrap());
    scene_destroy_editor(second);
    scene_destroy_editor(second);
    assert_eq!(scene_get_existing_ptr_editor(), first);
    close_all();
    assert!(scene_get_existing_ptr_editor().is_null());
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_root_entity_count_editor(scene: *mut std::ffi::c_void) -> u32 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *const hezhou_core::Scene;
        (*scene_ptr).root_entities.len() as u32
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_root_entity_id_at_editor(scene: *mut std::ffi::c_void, index: u32) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *const hezhou_core::Scene;
        let root = &(*scene_ptr).root_entities;
        if index as usize >= root.len() {
            return 0;
        }
        root[index as usize].id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_cube_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_cube();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_plane_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_plane();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_bunny_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_bunny();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_cornell_box_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_cornell_box();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_directional_light_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_directional_light();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_attach_script_editor(scene: *mut std::ffi::c_void, entity_id: u64,
                                             script_path: *const i8, class_name: *const i8) {
    if scene.is_null() {
        return;
    }
    let script_path_str = unsafe {
        std::ffi::CStr::from_ptr(script_path).to_string_lossy().into_owned()
    };
    let class_name_str = unsafe {
        std::ffi::CStr::from_ptr(class_name).to_string_lossy().into_owned()
    };
    
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        let script = hezhou_core::ScriptComponent::from_path(&script_path_str, &class_name_str);
        (*scene_ptr).attach_script(entity, script);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_game_state_editor(scene: *mut std::ffi::c_void, state: i32) {
    if scene.is_null() {
        return;
    }
    let state_enum = match state {
        0 => hezhou_core::GameState::Editing,
        1 => hezhou_core::GameState::Running,
        2 => hezhou_core::GameState::Paused,
        _ => hezhou_core::GameState::Editing,
    };
    
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).set_state(state_enum);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_game_state_editor(scene: *mut std::ffi::c_void) -> i32 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).state as i32
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_pick_entity_editor(scene: *mut std::ffi::c_void,
                                           ox: f32, oy: f32, oz: f32,
                                           dx: f32, dy: f32, dz: f32) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let origin = hezhou_core::Vec3::new(ox, oy, oz);
        let dir = hezhou_core::Vec3::new(dx, dy, dz);
        match (*scene_ptr).pick_entity(origin, dir) {
            Some(e) => e.id,
            None => 0,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_select_entity_editor(scene: *mut std::ffi::c_void, entity_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        if entity_id == 0 {
            (*scene_ptr).clear_selection();
        } else {
            (*scene_ptr).select_entity(entity);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_add_to_selection_editor(scene: *mut std::ffi::c_void, entity_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).add_to_selection(hezhou_core::Entity::new(entity_id));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_remove_from_selection_editor(scene: *mut std::ffi::c_void, entity_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).remove_from_selection(hezhou_core::Entity::new(entity_id));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_toggle_selection_editor(scene: *mut std::ffi::c_void, entity_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).toggle_selection(hezhou_core::Entity::new(entity_id));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_first_selected_entity_id_editor(scene: *const std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *const hezhou_core::Scene;
        (*scene_ptr).selected_entities.first().map(|e| e.id).unwrap_or(0)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_update_editor(scene: *mut std::ffi::c_void, dt: f32) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).update(dt);
    }
}

/// 按渲染所用几何计算世界空间范围。仅接受本线程仍持有的场景。
///
/// # Safety
/// 非空 out 必须可连续写入六个 f32，顺序为 min.xyz、max.xyz。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn scene_world_bounds_editor(
    scene: *mut c_void,
    entity_id: u64,
    out: *mut f32,
) -> bool {
    if scene.is_null() || out.is_null() {
        return false;
    }
    let bounds = SCENES.with_borrow(|scenes| {
        scenes
            .iter()
            .find(|item| std::ptr::eq(item.as_ref(), scene.cast::<Scene>()))?
            .world_bounds(hezhou_core::Entity::new(entity_id))
    });
    let Some(bounds) = bounds else {
        return false;
    };
    let (min, max) = (bounds.min, bounds.max);
    let values = [min.x, min.y, min.z, max.x, max.y, max.z];
    unsafe { out.cast::<[f32; 6]>().write(values) };
    true
}

#[test]
fn world_bounds_follow_transform_and_reject_stale_scene_handles() {
    let scene = scene_create_editor();
    let cube = scene_create_cube_editor(scene);
    scene_set_entity_position_editor(scene, cube, 2., 3., -4.);
    let mut values = [0.; 6];
    assert!(unsafe { scene_world_bounds_editor(scene, cube, values.as_mut_ptr()) });
    for (axis, center) in [2., 3., -4.].iter().enumerate() {
        assert!(values[axis] < *center && values[axis + 3] > *center);
        assert!(((values[axis] + values[axis + 3]) * 0.5 - center).abs() < 1e-5);
    }
    assert!(!unsafe { scene_world_bounds_editor(scene, cube, std::ptr::null_mut()) });
    scene_destroy_editor(scene);
    assert!(!unsafe { scene_world_bounds_editor(scene, cube, values.as_mut_ptr()) });
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_position_editor(scene: *mut std::ffi::c_void, entity_id: u64,
                                                    out_x: *mut f32, out_y: *mut f32, out_z: *mut f32) {
    if scene.is_null() || out_x.is_null() || out_y.is_null() || out_z.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_get_entity_position(scene as *mut hezhou_core::Scene, entity_id, out_x, out_y, out_z);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_rotation_editor(scene: *mut std::ffi::c_void, entity_id: u64,
                                                    out_x: *mut f32, out_y: *mut f32, out_z: *mut f32, out_w: *mut f32) {
    if scene.is_null() || out_x.is_null() || out_y.is_null() || out_z.is_null() || out_w.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_get_entity_rotation(scene as *mut hezhou_core::Scene, entity_id, out_x, out_y, out_z, out_w);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_scale_editor(scene: *mut std::ffi::c_void, entity_id: u64,
                                                 out_x: *mut f32, out_y: *mut f32, out_z: *mut f32) {
    if scene.is_null() || out_x.is_null() || out_y.is_null() || out_z.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_get_entity_scale(scene as *mut hezhou_core::Scene, entity_id, out_x, out_y, out_z);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_entity_position_editor(scene: *mut std::ffi::c_void, entity_id: u64, x: f32, y: f32, z: f32) {
    if scene.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_set_entity_position(scene as *mut hezhou_core::Scene, entity_id, x, y, z);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_entity_scale_editor(scene: *mut std::ffi::c_void, entity_id: u64, x: f32, y: f32, z: f32) {
    if scene.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_set_entity_scale(scene as *mut hezhou_core::Scene, entity_id, x, y, z);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_rotate_entity_editor(scene: *mut std::ffi::c_void, entity_id: u64, angle_degrees: f32) {
    if scene.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_rotate_entity(scene as *mut hezhou_core::Scene, entity_id, angle_degrees);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_entity_name_editor(scene: *mut std::ffi::c_void, entity_id: u64, name_ptr: *const i8) {
    if scene.is_null() || name_ptr.is_null() {
        return;
    }
    unsafe {
        hezhou_core::scene_set_entity_name(scene as *mut hezhou_core::Scene, entity_id, name_ptr);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_name_editor(scene: *mut std::ffi::c_void, entity_id: u64, buffer_ptr: *mut i8, buffer_size: usize) -> usize {
    if scene.is_null() || buffer_ptr.is_null() || buffer_size == 0 {
        return 0;
    }
    unsafe {
        hezhou_core::scene_get_entity_name(scene as *mut hezhou_core::Scene, entity_id, buffer_ptr, buffer_size)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_attach_script_binding_editor(scene: *mut std::ffi::c_void, entity_id: u64,
                                                      script_path: *const i8, class_name: *const i8) {
    if scene.is_null() {
        return;
    }
    let script_path_str = unsafe {
        std::ffi::CStr::from_ptr(script_path).to_string_lossy().into_owned()
    };
    let class_name_str = unsafe {
        std::ffi::CStr::from_ptr(class_name).to_string_lossy().into_owned()
    };
    
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).attach_script_binding(entity, script_path_str, class_name_str);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_remove_script_binding_editor(scene: *mut std::ffi::c_void, entity_id: u64, script_index: usize) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).remove_script_binding(entity, script_index);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_script_binding_count_editor(scene: *mut std::ffi::c_void, entity_id: u64) -> usize {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).get_script_binding_count(entity)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_script_binding_info_editor(scene: *mut std::ffi::c_void, entity_id: u64, index: usize,
                                                         path_buffer: *mut i8, path_buffer_size: usize,
                                                         class_buffer: *mut i8, class_buffer_size: usize,
                                                         out_enabled: *mut bool) -> bool {
    if scene.is_null() || path_buffer.is_null() || class_buffer.is_null() || out_enabled.is_null() {
        return false;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        if let Some(binding) = (*scene_ptr).get_script_binding(entity, index) {
            let path_bytes = binding.script_path.as_bytes();
            let path_copy_len = path_bytes.len().min(path_buffer_size - 1);
            std::ptr::copy_nonoverlapping(path_bytes.as_ptr(), path_buffer as *mut u8, path_copy_len);
            *path_buffer.add(path_copy_len) = 0;
            
            let class_bytes = binding.class_name.as_bytes();
            let class_copy_len = class_bytes.len().min(class_buffer_size - 1);
            std::ptr::copy_nonoverlapping(class_bytes.as_ptr(), class_buffer as *mut u8, class_copy_len);
            *class_buffer.add(class_copy_len) = 0;
            
            *out_enabled = binding.enabled;
            true
        } else {
            false
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_script_binding_enabled_editor(scene: *mut std::ffi::c_void, entity_id: u64, index: usize, enabled: bool) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).set_script_binding_enabled(entity, index, enabled);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_script_binding_instance_id_editor(scene: *mut std::ffi::c_void, entity_id: u64, index: usize, instance_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).set_script_binding_instance_id(entity, index, instance_id);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_script_binding_instance_id_editor(scene: *mut std::ffi::c_void, entity_id: u64, index: usize) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *const hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).get_script_binding(entity, index).map(|b| b.instance_id).unwrap_or(0)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_create_entity_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = (*scene_ptr).create_entity();
        entity.id
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_count_editor(scene: *mut std::ffi::c_void) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        (*scene_ptr).entity_count() as u64
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_entity_id_editor(scene: *mut std::ffi::c_void, index: u64) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        let scene = &*scene.cast::<hezhou_core::Scene>();
        usize::try_from(index)
            .ok()
            .and_then(|index| scene.world.entity_at(index))
            .map_or(0, |entity| entity.id)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_remove_entity_editor(scene: *mut std::ffi::c_void, entity_id: u64) {
    if scene.is_null() {
        return;
    }
    unsafe {
        let scene_ptr = scene as *mut hezhou_core::Scene;
        let entity = hezhou_core::Entity::new(entity_id);
        (*scene_ptr).remove_entity(entity);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn asset_library_create_mesh_entity_editor(scene: *mut std::ffi::c_void, mesh_type: u32) -> u64 {
    if scene.is_null() {
        return 0;
    }
    unsafe {
        hezhou_core::asset_library_create_mesh_entity(scene as *mut hezhou_core::Scene, mesh_type)
    }
}

// Property reflection FFI wrappers

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_count_editor() -> u32 {
    hezhou_core::ui_entity_get_property_count()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_name_editor(index: u32) -> *const std::ffi::c_char {
    hezhou_core::ui_entity_get_property_name(index)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_type_editor(index: u32) -> u32 {
    hezhou_core::ui_entity_get_property_type(index)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_category_editor(index: u32) -> *const std::ffi::c_char {
    hezhou_core::ui_entity_get_property_category(index)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_read_only_editor(index: u32) -> bool {
    hezhou_core::ui_entity_get_property_read_only(index)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_float3_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    out_x: *mut f32,
    out_y: *mut f32,
    out_z: *mut f32,
) -> bool {
    if scene.is_null() {
        return false;
    }
    hezhou_core::ui_entity_get_property_value_float3(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        out_x,
        out_y,
        out_z,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_string_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    out_buf: *mut std::ffi::c_char,
    buf_len: u32,
) -> u32 {
    if scene.is_null() {
        return 0;
    }
    hezhou_core::ui_entity_get_property_value_string(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        out_buf,
        buf_len,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_float3_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    x: f32,
    y: f32,
    z: f32,
) -> bool {
    if scene.is_null() {
        return false;
    }
    hezhou_core::ui_entity_set_property_value_float3(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        x,
        y,
        z,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_string_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    value: *const std::ffi::c_char,
) -> bool {
    if scene.is_null() {
        return false;
    }
    hezhou_core::ui_entity_set_property_value_string(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        value,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_float_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    out_value: *mut f32,
) -> bool {
    if scene.is_null() {
        return false;
    }
    hezhou_core::ui_entity_get_property_value_float(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        out_value,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_float_editor(
    scene: *mut std::ffi::c_void,
    entity_id: u64,
    property_name: *const std::ffi::c_char,
    value: f32,
) -> bool {
    if scene.is_null() {
        return false;
    }
    hezhou_core::ui_entity_set_property_value_float(
        scene as *mut hezhou_core::Scene,
        entity_id,
        property_name,
        value,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_set_parent_editor(scene: *mut std::ffi::c_void, entity_id: u64, parent_id: u64) {
    if scene.is_null() {
        return;
    }
    hezhou_core::scene_set_parent(
        scene as *mut hezhou_core::Scene,
        entity_id,
        parent_id,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_parent_editor(scene: *mut std::ffi::c_void, entity_id: u64) -> u64 {
    if scene.is_null() {
        return 0;
    }
    hezhou_core::scene_get_parent(
        scene as *mut hezhou_core::Scene,
        entity_id,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_child_count_editor(scene: *mut std::ffi::c_void, parent_id: u64) -> usize {
    if scene.is_null() {
        return 0;
    }
    hezhou_core::scene_get_child_count(
        scene as *mut hezhou_core::Scene,
        parent_id,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn scene_get_child_id_editor(scene: *mut std::ffi::c_void, parent_id: u64, index: usize) -> u64 {
    if scene.is_null() {
        return 0;
    }
    hezhou_core::scene_get_child_id(
        scene as *mut hezhou_core::Scene,
        parent_id,
        index,
    )
}
/// Shared editor command entry point. Request and response are NUL-terminated UTF-8.
/// The managed client supplies a 4 KiB reply buffer for single-cell operations.
///
/// # Safety
/// request must point to a valid C string and response must be writable for capacity bytes.
pub unsafe extern "C" fn voxel_command(
    request: *const std::ffi::c_char,
    response: *mut std::ffi::c_char,
    capacity: i32,
) -> i32 {
    unsafe { scene_command(request, response, capacity, false) }
}

/// 2D 与体素共用 UTF-8 缓冲区约定，命令和场景状态相互隔离。
/// # Safety
/// 请求须以 NUL 结尾，返回缓冲区必须可写且至少为 capacity 字节。
pub unsafe extern "C" fn pixel_command(
    request: *const std::ffi::c_char,
    response: *mut std::ffi::c_char,
    capacity: i32,
) -> i32 {
    unsafe { scene_command(request, response, capacity, true) }
}

unsafe fn scene_command(
    request: *const std::ffi::c_char,
    response: *mut std::ffi::c_char,
    capacity: i32,
    pixel: bool,
) -> i32 {
    use serde_json::{json, Value};
    if response.is_null() || capacity < 1 {
        return -1;
    }
    unsafe { *response = 0 };
    if request.is_null() || capacity < 4096 {
        return -1;
    }
    let run = || -> Result<Value, String> {
        let bytes = unsafe { std::ffi::CStr::from_ptr(request) }.to_bytes();
        if bytes.len() > 512 * 1024 {
            return Err("请求过长".into());
        }
        let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if pixel {
            return SCENES.with_borrow_mut(|scenes| {
                let scene = scenes.last_mut().ok_or("场景尚未初始化")?;
                if value["op"] == "detach" {
                    scene.pixel = None;
                    return Ok(json!({"detached":true}));
                }
                scene.pixel.as_mut().ok_or("当前场景没有 2D 关卡")?.command(&value)
            });
        }
        #[cfg(feature = "mcp")]
        if value["op"] == "take_retired_instance" {
            let (class_name, instance_id) = hezhou_mcp::take_retired_instance()
                .ok_or("没有待清理的实例")?;
            return Ok(json!({"class_name":class_name,"instance_id":instance_id}));
        }
        #[cfg(feature = "mcp")]
        if value["op"] == "take_camera" {
            let [yaw, pitch, distance, x, y, z] = super::mcp_init::take_camera()
                .ok_or("没有待处理的相机请求")?;
            return Ok(json!({"yaw":yaw,"pitch":pitch,"distance":distance,"x":x,"y":y,"z":z}));
        }
        SCENES.with_borrow_mut(|scenes| {
            let scene = scenes.last_mut().ok_or("场景尚未初始化")?;
            if value["op"] == "detach" {
                scene.set_voxel(None);
                return Ok(json!({"detached":true}));
            }
            scene.voxel_command(value)
        })
    };
    let result = std::panic::catch_unwind(run).unwrap_or_else(|_| Err("场景操作已中断".into()));
    let (mut status, mut text) = match result {
        Ok(value) => (0, value.to_string()),
        Err(error) => (-1, json!({"error":error}).to_string()),
    };
    if text.len() >= capacity as usize {
        status = -1;
        text = json!({"error":"结果过长，请缩小查询区域"}).to_string();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), response.cast(), text.len());
        *response.add(text.len()) = 0;
    }
    status
}
