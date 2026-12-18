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
