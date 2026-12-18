//! ECS 材质 → PBR 绘制队列 → HDR 混合 → 离屏截图的逐像素验证。

use hezhou_core::{Entity, LocalTransform, PbrMaterial, RenderableComponent, Scene, Vec3};
use hezhou_render_pipeline::{RenderQualityPreset, RenderSettings, TonemapOperator};
use hezhou_rhi_vulkan::UIVulkanRenderer;

fn cube(scene: &mut Scene, z: f32) -> Entity {
    let entity = scene.world.create_entity();
    scene
        .world
        .add_component(entity, LocalTransform::at_position(Vec3::new(0., 0., z)));
    scene
        .world
        .add_component(entity, RenderableComponent::new("builtin://cube".into()));
    entity
}

fn render(
    renderer: &mut UIVulkanRenderer,
    scene: &mut Scene,
    cubes: [Entity; 3],
    alpha: [f32; 3],
) -> Result<[u8; 3], String> {
    for (i, cube) in cubes.into_iter().enumerate() {
        let mut albedo = [0., 0., 0., alpha[i]];
        albedo[i] = 1.;
        assert!(scene.set_entity_pbr_material(
            cube,
            Some(PbrMaterial {
                albedo,
                roughness: 1.,
                normal_scale: 0.,
                ..Default::default()
            })
        ));
    }
    assert_eq!(renderer.sync_scene_materials(scene), 3);
    let rgb = center(renderer)?;
    eprintln!("alpha={alpha:?} rgb={rgb:?}");
    Ok(rgb)
}

fn center(renderer: &mut UIVulkanRenderer) -> Result<[u8; 3], String> {
    assert!(renderer.draw_prepared_frame(16.)?);
    assert!(renderer.pbr_forward_active());

    let path = std::env::temp_dir().join(format!("hezhou-pbr-alpha-{}.png", std::process::id()));
    renderer.capture_preview_screenshot(path.to_str().unwrap())?;
    let image = image::open(&path).map_err(|err| err.to_string())?.to_rgb8();
    std::fs::remove_file(path).map_err(|err| err.to_string())?;
    Ok(image.get_pixel(image.width() / 2, image.height() / 2).0)
}

fn assert_layers(pixel: [u8; 3], near: [u8; 3], far: [u8; 3], background: [u8; 3]) {
    // 两层 alpha=0.5 的非预乘混合。允许各通道 ±3 以容纳 HDR 和截图量化误差。
    for i in 0..3 {
        let expected =
            0.5 * f32::from(near[i]) + 0.25 * (f32::from(far[i]) + f32::from(background[i]));
        assert!(
            (f32::from(pixel[i]) - expected).abs() <= 3.,
            "实际 {pixel:?}，通道 {i} 期望 {expected}"
        );
    }
}

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn transparent_surfaces_blend_in_view_order_and_respect_opaque_depth() -> Result<(), String> {
    let mut scene = Scene::new();
    // 红色先加入场景，但距离最近，必须最后绘制。
    let cubes = [
        cube(&mut scene, 1.5),
        cube(&mut scene, 0.),
        cube(&mut scene, -1.5),
    ];
    let mut renderer = UIVulkanRenderer::new(320, 240, "PBR transparency")?;
    renderer.setup_ui_for_script();
    renderer.set_scene(&mut scene);
    renderer.set_skybox([0.; 3], [0.; 3]);
    renderer.set_camera_params(0., 0., 0., 0., 5.);
    let mut settings = RenderSettings::for_preset(RenderQualityPreset::Low);
    settings.tonemap.operator = TonemapOperator::None;
    settings.tonemap.gamma = 1.;
    renderer.set_render_settings(settings);
    renderer.set_game_preview_extent(256, 192)?;

    // 同一相机、光源下读取三种不透明底色，避免依赖 BRDF 具体常量。
    let red = render(&mut renderer, &mut scene, cubes, [1., 0., 0.])?;
    let green = render(&mut renderer, &mut scene, cubes, [0., 1., 0.])?;
    let blue = render(&mut renderer, &mut scene, cubes, [0., 0., 1.])?;
    assert!(red[0] > 20 && green[1] > 20 && blue[2] > 20);
    let layers = [0.5, 0.5, 1.];
    assert_layers(
        render(&mut renderer, &mut scene, cubes, layers)?,
        red,
        green,
        blue,
    );

    // 两个表面完全重合。LESS 深度测试下，透明层误写深度将阻挡第二层。
    scene.set_entity_position(cubes[1], Vec3::new(0., 0., 1.5));
    assert_layers(
        render(&mut renderer, &mut scene, cubes, layers)?,
        green,
        red,
        blue,
    );
    scene.set_entity_position(cubes[0], Vec3::new(0., 0., 0.));
    assert_layers(
        render(&mut renderer, &mut scene, cubes, layers)?,
        green,
        red,
        blue,
    );

    // 把不透明的蓝色移到前方，透明层应通过已有的深度缓冲被完全遮挡。
    scene.set_entity_position(cubes[2], Vec3::new(0., 0., 3.));
    assert_eq!(render(&mut renderer, &mut scene, cubes, layers)?, blue);
    // 移除显式覆盖，不再调用 sync_scene_materials，改为直接读取 ECS 自发光参数。
    assert!(renderer.remove_entity_pbr_material(cubes[2].id));
    let mut surface = scene.get_entity_pbr_material(cubes[2]).unwrap();
    surface.emissive = [0.125, 0.25, 0.];
    for strength in [0., 1., 3.] {
        surface.emissive_strength = strength;
        assert!(scene.set_entity_pbr_material(cubes[2], Some(surface.clone())));
        let rgb = center(&mut renderer)?;
        eprintln!("emission={strength} rgb={rgb:?}");
        for i in 0..3 {
            let expected = f32::from(blue[i]) + 255. * surface.emissive[i] * strength;
            assert!(
                (f32::from(rgb[i]) - expected).abs() <= 3.,
                "实际 {rgb:?}，通道 {i} 期望 {expected}"
            );
        }
    }
    renderer.cleanup();
    Ok(())
}
