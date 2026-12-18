//! 从场景路径到实际像素，覆盖编辑器重试与 Player 烘焙路径。
use hezhou_core::{LocalTransform, PbrMaterial, RenderableComponent, Scene, Vec3};
use hezhou_render_pipeline::{RenderQualityPreset, RenderSettings, TonemapOperator};
use hezhou_rhi_vulkan::UIVulkanRenderer;
use image::{Rgb, RgbImage};

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn albedo_upload_retry_clear_and_cooked_mapping() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(format!("hezhou-textures-{}", std::process::id()));
    std::fs::create_dir_all(&root)?;
    let screenshot = root.join("frame.png");
    let source = root.join("纹理.png");
    let key = source.to_str().unwrap();
    let _ = std::fs::remove_file(&source);

    let mut scene = Scene::new();
    let cube = scene.world.create_entity();
    scene
        .world
        .add_component(cube, LocalTransform::at_position(Vec3::new(0., 0., 0.)));
    scene
        .world
        .add_component(cube, RenderableComponent::new("builtin://cube".into()));
    let mut renderer = UIVulkanRenderer::new(320, 240, "Material textures")?;
    renderer.setup_ui_for_script();
    renderer.set_editor_grid_visible(false);
    renderer.set_scene(&mut scene);
    renderer.set_camera_params(0., 0., 0., 0., 5.);
    let mut settings = RenderSettings::for_preset(RenderQualityPreset::Low);
    settings.tonemap.operator = TonemapOperator::None;
    settings.tonemap.gamma = 1.;
    renderer.set_render_settings(settings);
    renderer.set_game_preview_extent(256, 192)?;
    assert!(renderer.set_scene_view_mode(1));

    let mut center = |renderer: &mut UIVulkanRenderer,
                      path: Option<&str>|
     -> Result<[u8; 3], Box<dyn std::error::Error>> {
        assert!(scene.set_entity_pbr_material(
            cube,
            Some(PbrMaterial {
                albedo_texture_path: path.map(str::to_owned),
                ..Default::default()
            })
        ));
        assert_eq!(renderer.sync_scene_materials(&scene), 1);
        assert!(renderer.draw_prepared_frame(16.)?);
        assert!(renderer.pbr_forward_active());
        renderer.capture_preview_screenshot(screenshot.to_str().unwrap())?;
        let img = image::open(&screenshot)?.to_rgb8();
        let rgb = img.get_pixel(img.width() / 2, img.height() / 2).0;
        eprintln!("texture={path:?} center={rgb:?}");
        Ok(rgb)
    };
    let white = center(&mut renderer, None)?;
    assert!(white.iter().all(|&v| v > 240));
    assert_eq!(center(&mut renderer, Some(key))?, white);
    // 首次读取失败后，只有显式重试才会访问新文件。非对齐宽度也能正确采样。
    RgbImage::from_pixel(7, 5, Rgb([255, 0, 0])).save(&source)?;
    assert_eq!(center(&mut renderer, Some(key))?, white);
    renderer.load_texture_from_file(key)?;
    let red = center(&mut renderer, Some(key))?;
    assert!(red[0] > 240 && red[1] < 5 && red[2] < 5);
    // 同路径重新导入后，所有别名都应采样新版，旧描述符可以回收。
    let alias = format!("asset://{key}");
    assert_eq!(center(&mut renderer, Some(&alias))?, red);
    RgbImage::from_pixel(17, 9, Rgb([0, 255, 0])).save(&source)?;
    renderer.load_texture_from_file(key)?;
    let green = center(&mut renderer, Some(&alias))?;
    assert!(green[1] > 220 && green[0] < 30 && green[2] < 30);
    assert_eq!(center(&mut renderer, None)?, white);

    RgbImage::from_pixel(13, 7, Rgb([0, 0, 255])).save(root.join("cooked.png"))?;
    renderer.set_packaged_textures(
        &root,
        [("assets/sky.png".into(), "cooked.png".into())].into(),
    );
    assert!(renderer.load_texture_from_file(key).is_err());
    assert!(renderer.load_texture_from_file("../frame.png").is_err());
    let blue = center(&mut renderer, Some("assets/sky.png"))?;
    assert!(blue[2] > 240 && blue[0] < 5 && blue[1] < 5);
    // 切换到光追后，仍应读取清单映射的蓝色贴图。
    assert!(renderer.set_scene_view_mode(0));
    assert!(renderer.switch_pipeline("ray_tracing"));
    for _ in 0..4 {
        assert!(renderer.draw_prepared_frame(16.)?);
    }
    renderer.capture_preview_screenshot(screenshot.to_str().unwrap())?;
    let image = image::open(&screenshot)?.to_rgb8();
    let [r, g, b] = image.get_pixel(image.width() / 2, image.height() / 2).0;
    assert!(
        b > r.saturating_add(50) && b > g.saturating_add(50),
        "RT {r} {g} {b}"
    );
    renderer.cleanup();
    std::fs::remove_dir_all(&root)?;
    Ok(())
}
