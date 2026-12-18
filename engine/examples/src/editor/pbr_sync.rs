//! 属性编辑后可请求立即同步，普通帧与 Player 复用渲染器的场景提取逻辑。
#[unsafe(no_mangle)]
pub extern "C" fn editor_sync_pbr_materials_now() -> i32 {
    unsafe {
        let (Some(scene), Some(renderer)) = (super::scene_ffi_impl::current(), super::RENDERER.get()) else {
            return 0;
        };
        (*renderer).sync_scene_materials(&*scene) as i32
    }
}

/// # Safety
/// 非空 path 必须是调用期间有效、以 NUL 结尾的 UTF-8 字符串。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn editor_prepare_pbr_texture(path: *const std::ffi::c_char) -> bool {
    let Some(renderer) = super::RENDERER.get() else {
        return false;
    };
    if path.is_null() {
        return false;
    }
    let Ok(path) = (unsafe { std::ffi::CStr::from_ptr(path) }).to_str() else {
        return false;
    };
    unsafe { (*renderer).load_texture_from_file(path).is_ok() }
}
