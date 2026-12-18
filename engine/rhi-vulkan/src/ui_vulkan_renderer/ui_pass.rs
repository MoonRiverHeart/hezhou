//! UI 通道只处理图集上传、顶点缓冲和设备指令。绘制顺序和几何均来自 UiRenderPlan。

use super::UIVulkanRenderer;
use ash::vk;
use hezhou_ui::{render_plan::UiTexture, AtlasRegion, FontAtlas};

pub(super) const VERTEX_BYTES: vk::DeviceSize = 32 * 1024 * 1024;

impl UIVulkanRenderer {
    pub(super) fn prepare_ui_pass(&mut self) {
        let (tree, atlas) = {
            let ui = self.ui_system.lock();
            (ui.get_widget_tree(), ui.get_font_atlas())
        };
        let mut tree = tree.lock();
        let mut atlas = atlas.lock();
        let extent = [self.extent.width, self.extent.height];
        if let Some([width, height]) = self.ui_plan.prepare(&mut tree, &mut atlas, extent) {
            let size = vk::Extent2D { width, height };
            self.pending_offscreen_resize = (size != self.offscreen_extent).then_some(size);
        }
    }

    pub(super) unsafe fn record_ui_pass(&mut self, image: usize) -> Result<(), String> {
        let cmd = self.command_buffers[image];
        let mut atlas = self.ui_system.lock().get_font_atlas().lock();
        if let Some(region) = atlas.changes_since(self.atlas_revision) {
            self.upload_atlas(cmd, &atlas, region.with_filter_border())?;
            self.atlas_revision = Some(atlas.revision());
            atlas.clear_atlas_dirty();
        }
        drop(atlas);

        let bytes = bytemuck::cast_slice(self.ui_plan.vertices());
        if bytes.len() as u64 > VERTEX_BYTES {
            return Err(format!(
                "UI 顶点缓冲不足，需要 {} 字节，容量为 {VERTEX_BYTES}",
                bytes.len()
            ));
        }
        if !bytes.is_empty() {
            let memory = self.vertex_buffer_memories[self.current_frame];
            let ptr = self
                .device
                .map_memory(memory, 0, bytes.len() as u64, vk::MemoryMapFlags::empty())
                .map_err(|e| format!("映射 UI 顶点缓冲失败 {e}"))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            self.device.unmap_memory(memory);
        }
        self.draw_ui_batches(cmd, self.framebuffers[image]);
        Ok(())
    }

    unsafe fn draw_ui_batches(&self, cmd: vk::CommandBuffer, framebuffer: vk::Framebuffer) {
        let width = self.extent.width as f32;
        let height = self.extent.height as f32;
        let area = vk::Rect2D {
            extent: self.extent,
            ..Default::default()
        };
        let clear = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [0.1, 0.1, 0.15, 1.],
            },
        };
        let begin = vk::RenderPassBeginInfo::default()
            .render_pass(self.render_pass)
            .framebuffer(framebuffer)
            .render_area(area)
            .clear_values(std::slice::from_ref(&clear));
        self.device
            .cmd_begin_render_pass(cmd, &begin, vk::SubpassContents::INLINE);
        let graphics = vk::PipelineBindPoint::GRAPHICS;
        self.device.cmd_bind_pipeline(cmd, graphics, self.pipeline);
        let viewport = vk::Viewport {
            width,
            height,
            max_depth: 1.,
            ..Default::default()
        };
        self.device.cmd_set_viewport(cmd, 0, &[viewport]);
        self.device.cmd_set_scissor(cmd, 0, &[area]);
        self.device.cmd_bind_vertex_buffers(
            cmd,
            0,
            &[self.vertex_buffers[self.current_frame]],
            &[0],
        );
        let mut bound = None;
        let mut scissor = area;
        for batch in self.ui_plan.batches() {
            if bound != Some(batch.texture) {
                let (set, px_range) = match batch.texture {
                    UiTexture::Atlas => (self.descriptor_set, 4.),
                    UiTexture::Preview => (self.preview_descriptor_set, 0.),
                };
                self.device.cmd_bind_descriptor_sets(
                    cmd,
                    graphics,
                    self.pipeline_layout,
                    0,
                    &[set],
                    &[],
                );
                let constants = [width, height, 0., 0., px_range, 0.];
                self.device.cmd_push_constants(
                    cmd,
                    self.pipeline_layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    0,
                    bytemuck::cast_slice(&constants),
                );
                bound = Some(batch.texture);
            }
            let clip = batch.clip;
            let rect = vk::Rect2D {
                offset: vk::Offset2D {
                    x: clip.x as i32,
                    y: clip.y as i32,
                },
                extent: vk::Extent2D {
                    width: clip.width,
                    height: clip.height,
                },
            };
            if rect != scissor {
                self.device.cmd_set_scissor(cmd, 0, &[rect]);
                scissor = rect;
            }
            self.device
                .cmd_draw(cmd, batch.vertex_count, 1, batch.first_vertex, 0);
        }
        self.device.cmd_end_render_pass(cmd);
    }

    unsafe fn upload_atlas(
        &self,
        cmd: vk::CommandBuffer,
        atlas: &FontAtlas,
        region: AtlasRegion,
    ) -> Result<(), String> {
        // 双缓冲共用一张图集，写入前必须等上次采样结束。当前帧已在采集交换链图像前等待。
        if self.atlas_revision.is_some() {
            self.wait_for_other_frames()?;
        }
        let layout = self.device.get_image_subresource_layout(
            self.font_texture,
            vk::ImageSubresource {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                ..Default::default()
            },
        );
        let size = self
            .device
            .get_image_memory_requirements(self.font_texture)
            .size;
        let pixels = atlas.get_atlas_texture();
        let rows = UploadRows::new(atlas.get_atlas_dimensions(), region, layout, size)?;
        let ptr = self
            .device
            .map_memory(
                self.font_texture_memory,
                0,
                size,
                vk::MemoryMapFlags::empty(),
            )
            .map_err(|e| format!("映射图集失败 {e}"))?;
        // LINEAR 布局可能包含首地址偏移和行尾填充，不能假定紧密排列。
        for i in 0..rows.count {
            let src = pixels.as_ptr().add(rows.src + i * rows.src_pitch);
            let dst = ptr.cast::<u8>().add(rows.dst + i * rows.dst_pitch);
            std::ptr::copy_nonoverlapping(src, dst, rows.bytes);
        }
        self.device.unmap_memory(self.font_texture_memory);

        // 初次写入使用 PREINITIALIZED，后续 CPU 写入和 GPU 采样均为 GENERAL。
        let old_layout = if self.atlas_revision.is_none() {
            vk::ImageLayout::PREINITIALIZED
        } else {
            vk::ImageLayout::GENERAL
        };
        let barrier = vk::ImageMemoryBarrier {
            src_access_mask: vk::AccessFlags::HOST_WRITE,
            dst_access_mask: vk::AccessFlags::SHADER_READ,
            old_layout,
            new_layout: vk::ImageLayout::GENERAL,
            src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            image: self.font_texture,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        self.device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::HOST,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
        Ok(())
    }
}

#[derive(Debug, Eq, PartialEq)]
struct UploadRows {
    src: usize,
    dst: usize,
    src_pitch: usize,
    dst_pitch: usize,
    bytes: usize,
    count: usize,
}

impl UploadRows {
    fn new(
        (width, height): (u32, u32),
        region: AtlasRegion,
        layout: vk::SubresourceLayout,
        capacity: u64,
    ) -> Result<Self, String> {
        let AtlasRegion {
            x,
            y,
            width: w,
            height: h,
        } = region;
        let stride = u64::from(width) * 4;
        let pitch = layout.row_pitch;
        if w == 0
            || h == 0
            || w > width
            || h > height
            || x > width - w
            || y > height - h
            || pitch < stride
            || layout.offset > capacity
            || capacity > isize::MAX as u64
            || u64::from(height) > (capacity - layout.offset) / pitch
        {
            return Err("无效的图集区域或设备行距".into());
        }
        let left = u64::from(x) * 4;
        let top = u64::from(y);
        Ok(Self {
            src: (top * stride + left) as usize,
            dst: (layout.offset + top * pitch + left) as usize,
            src_pitch: stride as usize,
            dst_pitch: pitch as usize,
            bytes: w as usize * 4,
            count: h as usize,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_upload_obeys_row_padding_offset_and_bounds() {
        let region = AtlasRegion {
            x: 2,
            y: 1,
            width: 2,
            height: 3,
        };
        let layout = vk::SubresourceLayout {
            offset: 16,
            row_pitch: 32,
            ..Default::default()
        };
        let plan = UploadRows::new((4, 4), region, layout, 144).unwrap();
        assert_eq!(
            plan,
            UploadRows {
                src: 24,
                dst: 56,
                src_pitch: 16,
                dst_pitch: 32,
                bytes: 8,
                count: 3
            }
        );
        assert!(UploadRows::new((4, 4), region, layout, 120).is_err());
        assert!(UploadRows::new(
            (4, 4),
            AtlasRegion {
                x: u32::MAX,
                ..region
            },
            layout,
            144
        )
        .is_err());
        assert!(UploadRows::new((4, 4), region, vk::SubresourceLayout::default(), 144).is_err());
    }
}
