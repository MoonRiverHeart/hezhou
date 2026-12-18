//! 帧内场景调度。编辑器与 Player 使用相同的光栅化、后处理和预览输出。

use super::UIVulkanRenderer;
use crate::pbr_forward::{LEGACY_FAR, LEGACY_FOV_DEGREES, LEGACY_NEAR};
use ash::vk;
use hezhou_core::{ecs::GameState, LocalTransform, Quaternion, Vec3};
use hezhou_render_pipeline::{
    CameraParams, PrimitiveMeshRange, RenderContext, RenderMode, RenderPassOutput, ViewportExtent,
};

impl UIVulkanRenderer {
    pub(super) fn camera_params(&self) -> CameraParams {
        CameraParams {
            position: [self.camera_x, self.camera_y, self.camera_z],
            yaw: self.camera_yaw,
            pitch: self.camera_pitch,
            fov: LEGACY_FOV_DEGREES.to_radians(),
            near: LEGACY_NEAR,
            far: LEGACY_FAR,
        }
    }

    pub(super) fn render_context(&self) -> RenderContext {
        let state = match self.game_state {
            0 => GameState::Editing,
            1 => GameState::Running,
            _ => GameState::Paused,
        };
        // 演示窗口没有绑定场景，但仍走与编辑器相同的网格提交路径。
        let fallback_model = self.scene_ptr.is_none().then(|| {
            let [x, y, z] = self.entity_position;
            let [sx, sy, sz] = self.entity_scale;
            LocalTransform {
                position: Vec3::new(x, y, z),
                rotation: Quaternion::from_axis_angle(Vec3::up(), self.entity_angle.to_radians()),
                scale: Vec3::new(sx, sy, sz),
            }
            .matrix()
        });
        let scene = self.scene_ptr.unwrap_or(std::ptr::null_mut());
        RenderContext {
            scene,
            asset_sources: self.material_textures.sources.clone(),
            fallback_model,
            mode: RenderMode::from_game_state(state),
            camera: self.camera_params(),
            viewport_extent: ViewportExtent::new(
                self.offscreen_extent.width,
                self.offscreen_extent.height,
            ),
            selected_entity_ids: unsafe { scene.as_ref() }
                .map(|s| s.get_selected_entity_ids())
                .unwrap_or_default(),
            frame_index: self.frame_count as u32,
            gizmo_visible: self.gizmo_visible && state == GameState::Editing,
            gizmo_position: hezhou_render_pipeline::scene_draw::gizmo_position(
                unsafe { scene.as_ref() },
                self.gizmo_position,
            ),
            sky_enabled: self.sky_enabled,
            editor_grid_visible: self.editor_grid_visible,
            sky_top: self.sky_top,
            sky_bottom: self.sky_bottom,
            render_settings: self.render_settings.clone(),
            pbr_material_overrides: self.pbr_material_overrides.clone(),
        }
    }

    pub(super) fn sync_raster_assets(&mut self) {
        if !self.dirty_dynamic_data {
            return;
        }
        let Some(registry) = &mut self.pipeline_registry else {
            return;
        };
        let ranges = self
            .primitive_ranges
            .iter()
            .map(|(kind, range)| {
                (
                    *kind,
                    PrimitiveMeshRange {
                        vertex_offset: range.vertex_offset,
                        vertex_count: range.vertex_count,
                        ..Default::default()
                    },
                )
            })
            .collect();
        registry.update_raster_dynamic_data(
            ranges,
            self.custom_meshes.clone(),
            self.texture_cache.clone(),
        );
        self.dirty_dynamic_data = false;
    }

    pub(super) unsafe fn record_game_pass(
        &mut self,
        image: usize,
        delta_ms: f32,
    ) -> Result<(), String> {
        if self.game_state == 1 {
            self.entity_angle = (self.entity_angle + 90. * delta_ms / 1000.).rem_euclid(360.);
        }
        self.ensure_registry()?;
        self.sync_raster_assets();
        self.ensure_pbr_forward()?;
        let cmd = self.command_buffers[image];
        let ctx = self.render_context();
        self.prepare_voxels(&ctx)?;
        let raster = self
            .pipeline_registry
            .as_ref()
            .is_some_and(|r| r.active_pipeline_name() == "rasterization");
        if raster {
            self.begin_offscreen(cmd);
        }
        let hdr_output = if let Some(pass) = &self.pbr_forward {
            self.record_pbr_scene(pass, cmd, &ctx)?;
            Some(RenderPassOutput {
                color_image: self.offscreen_image,
                color_image_view: self.offscreen_image_view,
                extent: self.offscreen_extent,
                descriptor_set: self.raster_preview_descriptor_set,
            })
        } else {
            None
        };
        let registry = self.pipeline_registry.as_mut().ok_or("未初始化渲染管线")?;
        let (set, output) = if let Some(output) = hdr_output {
            registry.composite_frame(&ctx, &output, cmd)
        } else {
            registry.render_frame(&ctx, cmd)
        }
        .ok_or("渲染管线未返回预览图像")?;
        self.preview_descriptor_set = set;
        self.screenshot_source_image = output.color_image;
        self.screenshot_source_extent = output.extent;
        Ok(())
    }

    unsafe fn begin_offscreen(&self, cmd: vk::CommandBuffer) {
        // 每帧清屏，丢弃上一帧颜色。光追切回或调整视口后也不依赖旧图像布局。
        let barrier = vk::ImageMemoryBarrier {
            old_layout: vk::ImageLayout::UNDEFINED,
            new_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            image: self.offscreen_image,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            },
            dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
            ..Default::default()
        };
        self.device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
    }
}
