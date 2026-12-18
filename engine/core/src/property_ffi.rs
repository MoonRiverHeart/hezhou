use crate::ecs::property::*;
use crate::ecs::{Entity, Scene};
use std::ffi::{c_char, CStr, CString};
use std::sync::LazyLock;

/// 地址在整个进程中保持有效，刷新检查器时不重复分配。
static LABELS: LazyLock<Vec<(CString, CString)>> = LazyLock::new(|| {
    PROPERTIES
        .iter()
        .map(|field| {
            (
                CString::new(field.name).unwrap(),
                CString::new(field.category).unwrap(),
            )
        })
        .collect()
});

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_count() -> u32 {
    PROPERTIES.len() as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_name(index: u32) -> *const c_char {
    LABELS
        .get(index as usize)
        .map_or(c"".as_ptr(), |(name, _)| name.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_type(index: u32) -> u32 {
    PROPERTIES
        .get(index as usize)
        .map_or(0, |field| field.property_type as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_category(index: u32) -> *const c_char {
    LABELS
        .get(index as usize)
        .map_or(c"".as_ptr(), |(_, category)| category.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_read_only(index: u32) -> bool {
    PROPERTIES
        .get(index as usize)
        .is_none_or(Property::read_only)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_float3(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    out_x: *mut f32,
    out_y: *mut f32,
    out_z: *mut f32,
) -> bool {
    if scene.is_null()
        || property_name.is_null()
        || out_x.is_null()
        || out_y.is_null()
        || out_z.is_null()
    {
        return false;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let value = get_entity_property_value(&*scene, entity, &name_str);
        match value {
            Some(PropertyValue::Float3 { x, y, z }) => {
                *out_x = x;
                *out_y = y;
                *out_z = z;
                true
            }
            _ => false,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_string(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    out_buf: *mut c_char,
    buf_len: u32,
) -> u32 {
    if scene.is_null() || property_name.is_null() || out_buf.is_null() || buf_len == 0 {
        return 0;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let value = get_entity_property_value(&*scene, entity, &name_str);
        let text = match value {
            Some(PropertyValue::String(text)) => text,
            // Rust 的 PropertyValue::Int 需维持 i32 接口，字符串读取可保留完整 ID。
            Some(PropertyValue::Int(_)) if name_str == "id" => entity_id.to_string(),
            Some(PropertyValue::Int(number)) => number.to_string(),
            Some(PropertyValue::Bool(enabled)) => enabled.to_string(),
            _ => String::new(),
        };
        // 调用方会按返回字节数读取缓冲区。为终止符预留空间，不能截断 UTF-8 字符。
        let count = text.floor_char_boundary(buf_len as usize - 1);
        std::ptr::copy_nonoverlapping(text.as_ptr(), out_buf.cast(), count);
        *out_buf.add(count) = 0;
        count as u32
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_float3(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    x: f32,
    y: f32,
    z: f32,
) -> bool {
    if scene.is_null() || property_name.is_null() {
        return false;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let value = PropertyValue::Float3 { x, y, z };
        set_entity_property_value(&mut *scene, entity, &name_str, &value)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_string(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    value: *const c_char,
) -> bool {
    if scene.is_null() || property_name.is_null() || value.is_null() {
        return false;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    let value_str = unsafe { CStr::from_ptr(value).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let value = match find_property(&name_str).map(|field| field.property_type) {
            Some(PropertyType::Bool) => match value_str.parse() {
                Ok(enabled) => PropertyValue::Bool(enabled),
                Err(_) => return false,
            },
            Some(PropertyType::String) => PropertyValue::String(value_str.into_owned()),
            _ => return false,
        };
        set_entity_property_value(&mut *scene, entity, &name_str, &value)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_get_property_value_float(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    out_value: *mut f32,
) -> bool {
    if scene.is_null() || property_name.is_null() || out_value.is_null() {
        return false;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let value = get_entity_property_value(&*scene, entity, &name_str);
        match value {
            Some(PropertyValue::Float(f)) => {
                *out_value = f;
                true
            }
            _ => false,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_entity_set_property_value_float(
    scene: *mut Scene,
    entity_id: u64,
    property_name: *const c_char,
    value: f32,
) -> bool {
    if scene.is_null() || property_name.is_null() {
        return false;
    }
    let name_str = unsafe { CStr::from_ptr(property_name).to_string_lossy() };
    unsafe {
        let entity = Entity::new(entity_id);
        let pv = PropertyValue::Float(value);
        set_entity_property_value(&mut *scene, entity, &name_str, &pv)
    }
}
