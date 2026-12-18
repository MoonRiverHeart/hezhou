//! 验证布局变化后的第一帧使用新视口和投影，而非延后一帧调整。
use hezhou_render_pipeline::{RenderQualityPreset, RenderSettings};
use hezhou_rhi_vulkan::UIVulkanRenderer;
use hezhou_ui::{Layout, PreviewWindow};

#[test]
#[ignore = "需要 Vulkan 与显示服务，支持 Xvfb 和 Lavapipe"]
fn preview_texture_matches_current_viewport_without_a_stale_frame() -> Result<(), String> {
    let mut renderer = UIVulkanRenderer::new(480, 320, "Hezhou viewport")?;
    renderer.setup_ui_for_script();
    renderer.set_skybox([0.05, 0.1, 0.25], [0.25, 0.1, 0.05]);
    let tree = renderer.get_ui_system().lock().get_widget_tree();
    let mut preview = PreviewWindow::new(1);
    let id = preview.id();
    preview.set_layout(Layout::new(10., 40., 1., 1.));
    {
        let mut tree = tree.lock();
        let root = tree.root.unwrap();
        tree.add_widget(Box::new(preview), root);
    }
    let file = std::env::temp_dir().join(format!("hezhou-view-{}.png", std::process::id()));
    for (mode, expected) in [
        (0, (460, 270)),
        (1, (460, 259)),
        (2, (360, 270)),
        (3, (270, 270)),
        (0, (460, 270)),
    ] {
        let mut guard = tree.lock();
        let p = guard
            .get_widget_mut(id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<PreviewWindow>()
            .unwrap();
        assert!(p.set_aspect_mode(mode));
        drop(guard);
        assert!(renderer.draw_prepared_frame(16.)?);
        renderer.capture_preview_screenshot(file.to_str().unwrap())?;
        assert_eq!(
            image::image_dimensions(&file).map_err(|e| e.to_string())?,
            expected
        );
        if mode == 3 {
            renderer.capture_screenshot(file.to_str().unwrap())?;
            let color = image::open(&file).map_err(|e| e.to_string())?.to_rgb8();
            assert_eq!(color.get_pixel(28, 110).0, [0; 3]);
            assert_ne!(color.get_pixel(130, 110).0, [0; 3]);
        }
    }
    // 连续改变画幅和着色质量，不在帧间截图或等待 GPU。
    // 同一尺寸的相邻帧只换质量，覆盖未重建附件的旧通道退役路径。
    let mut last_size = (0, 0);
    for step in 0..32 {
        let margin = 10 + (step / 2 * 7) % 47;
        let top = 40 + (step / 2 * 11) % 53;
        let mut guard = tree.lock();
        guard.get_widget_mut(id).unwrap().set_layout(Layout::new(
            margin as f32,
            top as f32,
            1.,
            1.,
        ));
        drop(guard);
        let quality = match step % 4 {
            0 => Some(RenderQualityPreset::Low),
            1 => Some(RenderQualityPreset::High),
            2 => Some(RenderQualityPreset::Medium),
            _ => None,
        };
        if let Some(preset) = quality {
            renderer.set_render_quality_preset(preset);
        } else {
            renderer.set_render_settings(RenderSettings::default());
        }
        assert!(renderer.draw_prepared_frame(16.)?);
        assert_eq!(renderer.pbr_forward_active(), quality.is_some());
        last_size = (480 - margin * 2, 320 - top - margin);
    }
    // 不再 resize 时也必须回收最后一代资源。
    assert!(renderer.draw_prepared_frame(16.)?);
    renderer.capture_preview_screenshot(file.to_str().unwrap())?;
    assert_eq!(
        image::image_dimensions(&file).map_err(|e| e.to_string())?,
        last_size
    );
    renderer.cleanup();
    let _ = std::fs::remove_file(file);
    Ok(())
}
