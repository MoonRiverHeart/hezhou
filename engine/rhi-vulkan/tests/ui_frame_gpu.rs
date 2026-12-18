//! 真实窗口、两次不同的图集上传、共享控件、预览合成与管线切换。

use hezhou_core::{LocalTransform, RenderableComponent, Scene};
use hezhou_render_pipeline::RenderQualityPreset;
use hezhou_rhi_vulkan::UIVulkanRenderer;
use hezhou_ui::{
    get_font_atlas, Checkbox, Image, Layout, PreviewWindow, Rect, RenderLayer, Widget,
};

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn prepared_frame_composites_luma_over_preview_and_uploads_changed_atlas() -> Result<(), String> {
    let mut scene = Scene::new();
    let cube = scene.world.create_entity();
    scene.world.add_component(cube, LocalTransform::default());
    scene
        .world
        .add_component(cube, RenderableComponent::new("builtin://cube".into()));

    scene.select_entity(cube);
    let mut renderer = UIVulkanRenderer::new(480, 320, "Hezhou GPU test")?;
    renderer.setup_ui_for_script();
    renderer.set_scene(&mut scene);
    renderer.set_skybox([0., 0., 0.25], [0.25, 0., 0.]);
    renderer.set_camera_params(0., 0., 0., 0., 4.);
    // 传入过期坐标，三维操作轴仍应以场景选中实体为原点。
    renderer.set_gizmo_3d(true, 100., 100., 100.);
    let tree = renderer.get_ui_system().lock().get_widget_tree();
    {
        let mut tree = tree.lock();
        let root = tree.root.unwrap();
        let mut preview = PreviewWindow::new(1);
        preview.set_selected(true);
        tree.add_widget(Box::new(preview), root);
        let mut check = Checkbox::new("");
        check.set_checked(true);
        check.set_layout(Layout::new(20., 20., 60., 30.));
        let id = check.id();
        tree.add_widget(Box::new(check), root);
        tree.set_widget_layer(id, RenderLayer::Popup);
    }
    assert!(renderer.draw_frame()?);
    assert!(!renderer.switch_pipeline("unknown"));
    let mut image = Image::new(24., 24.);
    let id = image.id();
    {
        let mut atlas = get_font_atlas().lock();
        let before = atlas.revision();
        let texture = atlas
            .register_image_rgba(8, 8, &[0, 255, 0, 255].repeat(64))
            .unwrap();
        let region = atlas.changes_since(Some(before)).unwrap();
        assert_eq!((region.width, region.height), (8, 8));
        let uv = atlas.image_region(texture).unwrap();
        image.set_texture_id(texture);
        image.set_uv(Rect::new(uv.uv_x, uv.uv_y, uv.uv_w, uv.uv_h));
    }
    image.set_layout(Layout::new(100., 60., 24., 24.));
    {
        let mut tree = tree.lock();
        let root = tree.root.unwrap();
        tree.add_widget(Box::new(image), root);
        tree.set_widget_layer(id, RenderLayer::Overlay);
    }

    for _ in 0..4 {
        assert!(renderer.draw_prepared_frame(16.)?);
    }
    let path = std::env::temp_dir().join(format!("hezhou-frame-{}.png", std::process::id()));
    renderer.capture_screenshot(path.to_str().unwrap())?;
    let pixels = image::open(&path).map_err(|err| err.to_string())?.to_rgb8();
    renderer.capture_preview_screenshot(path.to_str().unwrap())?;
    let preview = image::open(&path).map_err(|err| err.to_string())?.to_rgb8();
    let _ = std::fs::remove_file(path);
    renderer.set_render_quality_preset(RenderQualityPreset::High);
    assert!(renderer.draw_prepared_frame(16.)?);
    assert!(renderer.pbr_forward_active());
    renderer.set_render_settings(hezhou_render_pipeline::RenderSettings::legacy_compatible());
    assert!(renderer.draw_prepared_frame(16.)?);
    assert!(!renderer.pbr_forward_active());
    assert!(renderer.switch_pipeline("ray_tracing"));
    assert!(renderer.draw_prepared_frame(16.)?);
    assert!(renderer.switch_pipeline("rasterization"));
    assert!(renderer.draw_prepared_frame(16.)?);
    renderer.cleanup();

    let green = pixels.get_pixel(112, 72).0;
    assert!(
        green[1] > 240 && green[0] < 20 && green[2] < 20,
        "图集图标像素 {green:?}"
    );
    assert!(
        pixels
            .enumerate_pixels()
            .any(|(x, y, p)| x < 70 && y < 70 && p[2] > 120),
        "预览上应能看到 Luma 复选框"
    );
    let top = preview.get_pixel(8, 8);
    let bottom = preview.get_pixel(8, preview.height() - 8);
    assert!(
        top[2] > 50 && top[0] < 10 && bottom[0] > 50 && bottom[2] < 10,
        "场景的天空颜色必须来自本帧参数 {top:?} {bottom:?}"
    );
    let (x, y) = (preview.width() / 2, preview.height() / 2);
    let x_axis = preview.get_pixel(x + 100, y);
    let y_axis = preview.get_pixel(x, y - 100);
    assert!(
        x_axis[0] > 200 && x_axis[1] < 100,
        "X 轴未沿选中实体中心向右延伸 {x_axis:?}"
    );
    assert!(
        y_axis[1] > 200 && y_axis[0] < 100,
        "Y 轴未沿选中实体中心向上延伸 {y_axis:?}"
    );
    let ordinary_pixel = preview.get_pixel(x - 10, y - 10);
    assert!(
        ordinary_pixel[0] < 200 || ordinary_pixel[2] > 10,
        "主体不应被填充成橙色 {ordinary_pixel:?}"
    );
    Ok(())
}
