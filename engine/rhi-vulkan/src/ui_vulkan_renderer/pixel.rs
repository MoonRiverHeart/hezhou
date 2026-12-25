//! 把 Luma 的 RGBA 图像直接送入已有预览纹理。每个在途帧有独立上传缓冲。
use super::{PlayerInputFrame, UIVulkanRenderer};
use ash::vk;
use hezhou_core::pixel::{Input, Stage};
use hezhou_platform::KeyCode;
use hezhou_ui::{pixel::PixelView, Point};

#[derive(Default)]
pub(super) struct PixelPass {
    view: Option<PixelView>,
    uploads: [Option<(vk::Buffer, vk::DeviceMemory, u64)>; 2],
}
impl PixelPass {
    pub(super) unsafe fn cleanup(&mut self, device: &ash::Device) {
        for slot in &mut self.uploads {
            if let Some((buffer, memory, _)) = slot.take() {
                device.destroy_buffer(buffer, None);
                device.free_memory(memory, None);
            }
        }
    }
}
impl UIVulkanRenderer {
    pub fn pixel_input(&self, frame: &PlayerInputFrame) -> Input {
        use KeyCode::*;
        if !frame.focused || frame.focus_lost {
            return Input::default();
        }
        let down = |k: KeyCode| self.is_key_down(k as u32);
        let pressed = |k| frame.pressed.contains(&k);
        Input {
            axis: i32::from(down(Right) || down(D)) as f32
                - i32::from(down(Left) || down(A)) as f32,
            jump: pressed(Space) || pressed(Up) || pressed(W),
            held: down(Space) || down(Up) || down(W),
            restart: pressed(R),
        }
    }

    pub(super) fn pixel_pointer(&mut self, x: f32, y: f32, edge: Option<bool>) {
        let Some(view) = &mut self.pixel_pass.view else {
            return;
        };
        let p = Point::new(x, y);
        let tree = self.ui_system.lock().get_widget_tree();
        let tree = tree.lock();
        let uv = tree.hit_test(p).and_then(|id| tree.preview_pick(id, p));
        drop(tree);
        view.pointer(uv, edge);
    }

    pub(super) unsafe fn record_pixel(
        &mut self,
        index: usize,
        stage: &Stage,
    ) -> Result<(), String> {
        let size = self.offscreen_extent;
        let target = self.offscreen_fxaa_image;
        let changed = self.screenshot_source_image != target;
        self.preview_descriptor_set = self.raster_preview_descriptor_set;
        self.screenshot_source_image = target;
        self.screenshot_source_extent = size;
        let view = self.pixel_pass.view.get_or_insert_with(PixelView::default);
        let Some(bytes) = view.draw(stage, size.width, size.height, changed)? else {
            return Ok(());
        };
        let len = bytes.len() as u64;
        let slot = &mut self.pixel_pass.uploads[self.current_frame];
        // begin_frame 已等待该槽的帧栅栏，扩容时无须让整台设备空闲。
        if slot.is_none_or(|(_, _, cap)| cap < len) {
            let cap = len.next_power_of_two();
            let (buffer, memory) = Self::create_buffer_with_usage(
                &self.instance,
                &self.device,
                self.physical_device,
                cap,
                vk::BufferUsageFlags::TRANSFER_SRC,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            if let Some((old, mem, _)) = slot.replace((buffer, memory, cap)) {
                self.device.destroy_buffer(old, None);
                self.device.free_memory(mem, None);
            }
        }
        let (buffer, memory, _) = slot.unwrap();
        let ptr = self
            .device
            .map_memory(memory, 0, len, vk::MemoryMapFlags::empty())
            .map_err(|e| format!("映射 2D 上传缓冲失败 {e}"))?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
        self.device.unmap_memory(memory);
        let cmd = self.command_buffers[index];
        let mut barrier = vk::ImageMemoryBarrier {
            image: target,
            old_layout: vk::ImageLayout::UNDEFINED,
            new_layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            },
            dst_access_mask: vk::AccessFlags::TRANSFER_WRITE,
            ..Default::default()
        };
        self.device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
        let region = vk::BufferImageCopy {
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                layer_count: 1,
                ..Default::default()
            },
            image_extent: vk::Extent3D {
                width: size.width,
                height: size.height,
                depth: 1,
            },
            ..Default::default()
        };
        self.device.cmd_copy_buffer_to_image(
            cmd,
            buffer,
            target,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[region],
        );
        barrier.old_layout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        barrier.new_layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        barrier.src_access_mask = vk::AccessFlags::TRANSFER_WRITE;
        barrier.dst_access_mask = vk::AccessFlags::SHADER_READ;
        self.device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
        Ok(())
    }
    pub(super) fn detach_pixel(&mut self) {
        self.pixel_pass.view = None;
    }
}
