use super::*;
use hezhou_core::{GameState, Scene};

#[test]
fn surface_size_uses_pixels_respects_limits_and_defers_minimized_windows() {
    let mut caps = vk::SurfaceCapabilitiesKHR {
        current_extent: vk::Extent2D {
            width: u32::MAX,
            height: u32::MAX,
        },
        min_image_extent: vk::Extent2D {
            width: 32,
            height: 32,
        },
        max_image_extent: vk::Extent2D {
            width: 1920,
            height: 1080,
        },
        ..Default::default()
    };
    assert_eq!(surface_extent(&caps, (0, 720)), None);
    assert_eq!(
        surface_extent(&caps, (2560, 12)),
        Some(vk::Extent2D {
            width: 1920,
            height: 32
        })
    );
    caps.current_extent = vk::Extent2D {
        width: 1280,
        height: 720,
    };
    assert_eq!(surface_extent(&caps, (640, 360)), Some(caps.current_extent));
    caps.current_extent = vk::Extent2D::default();
    assert_eq!(surface_extent(&caps, (640, 360)), None);
}

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn player_swapchain_shows_scene_without_widgets_after_camera_and_resize() -> Result<(), String> {
    let mut scene = Scene::new();
    scene.create_render_entity("builtin://cube".into());
    scene.set_state(GameState::Running);
    let mut renderer = UIVulkanRenderer::for_player(480, 320, "Hezhou Player GPU test")?;
    renderer.set_scene(&mut scene);
    renderer.sync_scene_materials(&scene);
    renderer.set_game_state(GameState::Running as i32);
    renderer.set_render_quality_preset_u32(0);
    renderer.set_skybox([0., 0., 0.7], [0.7, 0., 0.]);

    // 取交换链合成结果，单独读取离屏纹理无法发现窗口只有清屏色的问题。
    let capture = |renderer: &mut UIVulkanRenderer, x: f32| -> Result<image::RgbImage, String> {
        renderer.set_camera_params(0., 0., x, 0., 4.);
        assert!(renderer.draw_prepared_frame(16.)?);
        assert_eq!(renderer.offscreen_extent, renderer.extent);
        let path = std::env::temp_dir().join(format!("hezhou-player-{}.png", std::process::id()));
        renderer.capture_screenshot(path.to_str().unwrap())?;
        let image = image::open(&path).map_err(|e| e.to_string())?.into_rgb8();
        let _ = std::fs::remove_file(&path);
        assert_eq!(image.dimensions(), renderer.get_extent());
        let (w, h) = image.dimensions();
        let top = image.get_pixel(w - 8, 8);
        let bottom = image.get_pixel(8, h - 8);
        assert!(
            top[2] > top[0] && bottom[0] > bottom[2],
            "天空没有覆盖窗口 {top:?} {bottom:?}"
        );
        Ok(image)
    };
    for size in [(480, 320), (340, 410)] {
        if renderer.window.get_size() != size {
            renderer.window.set_size(size.0, size.1);
            // GLFW 按平台异步通知帧缓冲尺寸变更。
            for _ in 0..100 {
                renderer.process_events();
                if renderer.needs_resize && renderer.window.get_size() == size {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(renderer.needs_resize);
        }
        let cube = capture(&mut renderer, 0.)?;
        let sky = capture(&mut renderer, 4.)?;
        let (width, height) = cube.dimensions();
        assert_eq!(width > height, size.0 > size.1);
        let changed = cube
            .enumerate_pixels()
            .filter(|(x, y, p)| {
                x.abs_diff(width / 2) < width / 12
                    && y.abs_diff(height / 2) < height / 12
                    && p.0
                        .iter()
                        .zip(sky.get_pixel(*x, *y).0)
                        .any(|(a, b)| a.abs_diff(b) > 15)
            })
            .count();
        assert!(
            changed as u32 > width * height / 200,
            "移动相机后窗口中心没有变化"
        );
    }
    renderer.cleanup();
    Ok(())
}

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn obj_reimport_and_buffer_growth_keep_existing_draws_intact(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write;
    use std::fs;
    let dir = std::env::temp_dir().join(format!("hezhou-obj-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let a = dir.join("a.obj");
    let b = dir.join("b.obj");
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    let on_screen = "v -1 -1 0\nv 1 -1 0\nv 0 1 0\nf 1 2 3\nf 3 2 1\n";
    let off_screen = "v 12 -1 0\nv 14 -1 0\nv 13 1 0\nf 1 2 3\nf 3 2 1\n";
    fs::write(a, on_screen)?;
    fs::write(b, off_screen)?;

    let mut scene = Scene::new();
    scene.create_render_entity(format!("asset://{a}"));
    scene.set_state(GameState::Running);
    let mut renderer = UIVulkanRenderer::for_player(320, 240, "Hezhou OBJ GPU test")?;
    renderer.set_scene(&mut scene);
    renderer.sync_scene_materials(&scene);
    renderer.set_game_state(GameState::Running as i32);
    renderer.set_camera_params(0., 0., 0., 0., 5.);
    renderer.set_render_quality_preset_u32(0);
    let capture = |renderer: &mut UIVulkanRenderer| -> Result<image::RgbImage, String> {
        assert!(renderer.draw_prepared_frame(0.)?);
        let path = dir.join("frame.png");
        renderer.capture_screenshot(path.to_str().unwrap())?;
        Ok(image::open(&path).map_err(|e| e.to_string())?.into_rgb8())
    };

    let empty = capture(&mut renderer)?;
    let key = renderer.load_obj_mesh(a)?;
    let visible = capture(&mut renderer)?;
    assert!(empty != visible, "首次导入没有绘制模型");
    let used = renderer.mesh_used;
    assert_eq!(renderer.load_obj_mesh(a)?, key);
    assert_eq!(renderer.mesh_used, used);
    renderer.load_obj_mesh(b)?;
    assert!(visible == capture(&mut renderer)?, "A → A → B 覆盖了 A");

    // 强制同时超过 1 MiB 顶点预留和 4 KiB 索引容量，检查已创建的旧管线也更新绑定。
    renderer.set_render_settings(hezhou_render_pipeline::RenderSettings::legacy_compatible());
    let legacy = capture(&mut renderer)?;
    let capacity = renderer.mesh_capacity;
    let mut large = "v 12 -1 0\nv 14 -1 0\nv 13 1 0\n".repeat(11_000);
    for i in (1..33_000).step_by(3) {
        writeln!(large, "f {i} {} {}", i + 1, i + 2)?;
    }
    fs::write(b, large)?;
    renderer.load_obj_mesh(b)?;
    assert!(renderer.mesh_capacity.vertex_bytes() > capacity.vertex_bytes());
    assert!(renderer.mesh_capacity.index_bytes() > capacity.index_bytes());
    assert!(
        legacy == capture(&mut renderer)?,
        "扩容后光栅管线丢失原模型"
    );
    renderer.set_render_quality_preset_u32(0);
    assert!(
        visible == capture(&mut renderer)?,
        "扩容后 PBR 管线丢失原模型"
    );

    fs::write(a, "")?;
    assert!(renderer.load_obj_mesh(a).is_err());
    assert!(visible == capture(&mut renderer)?, "无效文件覆盖已有模型");
    fs::write(a, off_screen)?;
    renderer.load_obj_mesh(a)?;
    assert!(visible != capture(&mut renderer)?, "同路径修改未更新绘制");
    renderer.cleanup();
    fs::remove_dir_all(&dir)?;
    Ok(())
}

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn camera_and_joints_use_the_submitted_frame_snapshot() -> Result<(), String> {
    use hezhou_core::Vec3;

    // 左侧模型走相机 UBO，右侧模型使用独立的骨骼 SSBO。
    let mut scene = Scene::new();
    let rigid = scene.create_cube();
    let skin = scene.create_cube();
    scene.set_entity_position(rigid, Vec3::new(-1., 0., 0.));
    scene.set_entity_position(skin, Vec3::new(1., 0., 0.));
    scene.set_state(GameState::Running);
    let mut renderer = UIVulkanRenderer::for_player(320, 240, "Hezhou frame data test")?;
    renderer.set_scene(&mut scene);
    renderer.sync_scene_materials(&scene);
    renderer.set_game_state(GameState::Running as i32);
    renderer.set_render_quality_preset_u32(0);
    renderer.set_skybox([0.; 3], [0.; 3]);
    let (vertices, indices) = crate::pbr_forward::synthetic_skinned_cube();
    renderer.upload_skinned_mesh(SkinnedMeshUpload::from_parts(skin.id, vertices, indices))?;

    let rest = identity_palette_bytes().repeat(2);
    let mut raised = rest.clone();
    for joint in raised.chunks_exact_mut(64) {
        joint[52..56].copy_from_slice(&1.25_f32.to_le_bytes());
    }
    let stage = |renderer: &mut UIVulkanRenderer, second: bool| -> Result<(), String> {
        let (x, pose) = if second { (0.5, &raised) } else { (0., &rest) };
        renderer.set_camera_params(0., 0., x, 0., 5.);
        renderer.upload_skin_palette(skin.id, pose)?;
        assert_eq!(
            renderer.skinned_palette_bytes(skin.id),
            Some(pose.as_slice())
        );
        Ok(())
    };
    let path = std::env::temp_dir().join(format!("hezhou-frame-{}.png", std::process::id()));
    let capture = |renderer: &mut UIVulkanRenderer| -> Result<image::RgbImage, String> {
        renderer.capture_screenshot(path.to_str().unwrap())?;
        Ok(image::open(&path).map_err(|e| e.to_string())?.into_rgb8())
    };
    stage(&mut renderer, false)?;
    assert!(renderer.draw_prepared_frame(0.)?);
    let first = capture(&mut renderer)?;
    renderer.upload_skin_palette(skin.id, &raised)?;
    assert!(renderer.draw_prepared_frame(0.)?);
    let pose_only = capture(&mut renderer)?;
    stage(&mut renderer, true)?;
    assert!(!renderer.skinned_gpu[&skin.id].palette_dirty);
    assert!(renderer.draw_prepared_frame(0.)?);
    let second = capture(&mut renderer)?;
    let changed = |x, image: &image::RgbImage| {
        pose_only
            .enumerate_pixels()
            .filter(|(px, y, pixel)| {
                (x..x + 160).contains(px) && **pixel != *image.get_pixel(*px, *y)
            })
            .count()
    };
    assert_eq!(changed(0, &first), 0, "仅更新骨骼时左侧静态模型发生变化");
    assert!(changed(160, &first) > 300, "右侧模型未响应骨骼姿态");
    assert!(changed(0, &second) > 300, "左侧模型未响应相机");

    // 连续提交，不在帧间截图或等待设备。提交后立即准备下一帧，核对仍在显示的上一帧。
    for expected in [false, true] {
        for index in 0..13 {
            stage(&mut renderer, expected ^ (index % 2 == 1))?;
            assert!(renderer.draw_prepared_frame(0.)?);
            assert!(!renderer.skinned_gpu[&skin.id].palette_dirty);
        }
        stage(&mut renderer, !expected)?;
        assert!(renderer.skinned_gpu[&skin.id].palette_dirty);
        let actual = capture(&mut renderer)?;
        assert!(
            &actual == if expected { &second } else { &first },
            "机位或骨骼姿态串帧"
        );
    }
    renderer.cleanup();
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
#[ignore = "需要窗口和 Vulkan 设备，可在 Xvfb 和 Lavapipe 下运行"]
fn voxel_chunk_seam_updates_both_frames_and_removes_old_world() -> Result<(), String> {
    use hezhou_voxel::{Sandbox, AIR, BRICK, LEAF};

    let mut scene = Scene::new();
    let mut terrain = Sandbox::new(87);
    // The red cell hides the green face in the adjacent chunk. Only the
    // outward surface should be visible when the camera looks down the Z axis.
    let cell = [3, 28, 0];
    assert!(terrain.world.set(cell, BRICK));
    assert!(terrain.world.set([3, 28, -1], LEAF));
    // Keep the front chunk in the frustum when its center cell is removed.
    assert!(terrain.world.set([4, 28, 0], BRICK));
    let chunk_count = terrain.world.chunks().len();
    scene.set_voxel(Some(terrain));
    let mut renderer = UIVulkanRenderer::for_player(320, 240, "Hezhou voxel test")?;
    renderer.set_scene(&mut scene);
    renderer.set_camera_params(0., 0., 3.5, 28.5, 3.5);
    renderer.set_skybox([0., 0., 1.], [0., 0., 1.]);
    renderer.set_scene_view_mode(1);
    let path = std::env::temp_dir().join(format!("hezhou-voxel-{}.png", std::process::id()));
    let center = |renderer: &mut UIVulkanRenderer| -> Result<[u8; 3], String> {
        renderer.capture_screenshot(path.to_str().unwrap())?;
        let image = image::open(&path).map_err(|e| e.to_string())?.into_rgb8();
        Ok(image.get_pixel(image.width() / 2, image.height() / 2).0)
    };
    // The default legacy settings must still show a voxel world.
    assert!(renderer.draw_prepared_frame(0.)?);
    assert_eq!(renderer.voxel_render_stats().remeshed_chunks, chunk_count);
    let first = center(&mut renderer)?;
    assert!(
        first[0] > first[1] && first[0] > first[2],
        "砖块不可见 {first:?}"
    );
    assert!(renderer.draw_prepared_frame(0.)?);
    assert!(renderer.draw_prepared_frame(0.)?);
    assert_eq!(renderer.voxel_render_stats().remeshed_chunks, 0);
    assert_eq!(renderer.voxel_render_stats().uploaded_chunks, 0);

    assert!(scene.voxel_mut().unwrap().world.set(cell, AIR));
    assert!(renderer.draw_prepared_frame(0.)?);
    assert_eq!(renderer.voxel_render_stats().remeshed_chunks, 2);
    assert_eq!(renderer.voxel_render_stats().uploaded_chunks, 2);
    let behind = center(&mut renderer)?;
    assert!(
        behind[1] > behind[0] && behind[1] > behind[2],
        "相邻块未更新 {behind:?}"
    );
    for i in 0..9 {
        let block = if i % 2 == 0 { BRICK } else { AIR };
        assert!(scene.voxel_mut().unwrap().world.set(cell, block));
        assert!(renderer.draw_prepared_frame(0.)?);
    }
    assert_eq!(center(&mut renderer)?, first);
    // Running mode uses the same PBR mesh with world lighting and shadows.
    renderer.set_game_state(1);
    renderer.set_render_quality_preset_u32(1);
    assert!(renderer.draw_prepared_frame(0.)?);
    assert_eq!(renderer.voxels.target, Some(cell));
    assert!(renderer.voxel_render_stats().visible_quads > 0);
    assert!(renderer.voxel_render_stats().visible_chunks <= chunk_count);
    scene.set_voxel(None);
    assert!(renderer.draw_prepared_frame(0.)?);
    assert_eq!(renderer.voxel_render_stats().visible_chunks, 0);
    let sky = center(&mut renderer)?;
    assert!(
        sky[2] > sky[0] && sky[2] > sky[1],
        "场景切换残留体素 {sky:?}"
    );
    renderer.cleanup();
    let _ = std::fs::remove_file(path);
    Ok(())
}
