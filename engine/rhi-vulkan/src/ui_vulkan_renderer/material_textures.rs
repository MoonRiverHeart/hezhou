//! 场景中的纹理路径可以有多个别名，实际 GPU 图像只由 uploads 持有和释放。
use super::{LogLevel, TextureCacheEntry, UIVulkanRenderer};
use crate::pbr_forward::{run_one_shot, transition_image};
use ash::vk;
use hezhou_render_pipeline::{AssetSources, AssetVersion};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct MaterialTextures {
    pub(super) sources: Arc<AssetSources>,
    failed: HashSet<String>,
    pub(super) uploads: HashMap<AssetVersion, TextureCacheEntry>,
    last_check: Option<Instant>,
}

impl UIVulkanRenderer {
    /// Player 提供包内 assets 目录和源路径到烘焙输出的映射。
    pub fn set_packaged_textures(&mut self, root: &Path, outputs: HashMap<String, String>) {
        self.reset_texture_sources(AssetSources::packaged(root, outputs));
    }

    fn reset_texture_sources(&mut self, sources: AssetSources) {
        self.release_old_textures(true);
        self.material_textures.sources = Arc::new(sources);
        self.material_textures.failed.clear();
        self.texture_cache.clear();
        self.dirty_dynamic_data = true;
    }

    /// 工程切换或文件替换时，等待旧帧结束，再移除所有别名和对应的 GPU 资源。
    fn release_old_textures(&mut self, all: bool) {
        let retired: Vec<_> = self
            .material_textures
            .uploads
            .keys()
            .filter(|version| all || version.changed())
            .cloned()
            .collect();
        if retired.is_empty() {
            return;
        }
        unsafe {
            if self.device.device_wait_idle().is_err() {
                return;
            }
            for version in retired {
                let Some(entry) = self.material_textures.uploads.remove(&version) else {
                    continue;
                };
                self.texture_cache
                    .retain(|_, alias| alias.image != entry.image);
                let _ = self
                    .device
                    .free_descriptor_sets(self.texture_descriptor_pool, &[entry.descriptor_set]);
                self.device.destroy_sampler(entry.sampler, None);
                self.device.destroy_image_view(entry.view, None);
                self.device.destroy_image(entry.image, None);
                self.device.free_memory(entry.memory, None);
            }
        }
        self.dirty_dynamic_data = true;
    }

    fn update_texture_root(&mut self, force: bool) {
        let Some(root) = self.material_textures.sources.project_root() else {
            return;
        };
        let next = hezhou_core::project::get_project()
            .lock()
            .ok()
            .and_then(|project| {
                (project.get_path() != root).then(|| AssetSources::project(project.get_path()))
            });
        if let Some(sources) = next {
            self.reset_texture_sources(sources);
        } else if force
            || self
                .material_textures
                .last_check
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(1))
        {
            // 仅在编辑器每秒检查一次文件版本，不在每帧或每个实体上访问磁盘。
            self.release_old_textures(false);
            self.material_textures.last_check = Some(Instant::now());
        }
    }

    pub(super) fn sync_material_textures(&mut self, scene: &hezhou_core::Scene) {
        self.update_texture_root(false);
        for (entity, renderable) in scene.world.query::<hezhou_core::RenderableComponent>() {
            let (_, texture) = self.pbr_material_overrides.resolve_renderable(
                entity.id,
                renderable,
                self.render_settings.default_material,
            );
            let Some(key) = texture else { continue };
            if self.texture_cache.contains_key(key) || self.material_textures.failed.contains(key) {
                continue;
            }
            let key = key.to_owned();
            if let Err(error) = self.prepare_texture(&key) {
                // 文件丢失时仍保留 ECS 材质和基色，后续帧不反复读盘或写日志。
                self.dfx.lock().get_logger().lock().log(
                    LogLevel::Warn,
                    "Material",
                    &format!("纹理 {key} 未加载，使用材质基色。{error}"),
                    file!(),
                    line!(),
                );
                self.material_textures.failed.insert(key);
            }
        }
    }

    /// 手动绑定可重试此前缺失的文件。先验证上传成功，再由编辑器写入 ECS。
    pub fn load_texture_from_file(&mut self, key: &str) -> Result<(), String> {
        self.update_texture_root(true);
        if !self.texture_cache.contains_key(key) {
            self.prepare_texture(key)?;
            self.material_textures.failed.remove(key);
        }
        Ok(())
    }

    fn prepare_texture(&mut self, key: &str) -> Result<(), String> {
        let file = AssetVersion::new(self.material_textures.sources.resolve(key)?);
        let texture = match self.material_textures.uploads.get(&file) {
            Some(texture) => texture.clone(),
            None => {
                let image = image::open(file.path())
                    .map_err(|e| e.to_string())?
                    .into_rgba8();
                let texture = self.upload_material_texture(&image)?;
                self.material_textures.uploads.insert(file, texture.clone());
                texture
            }
        };
        self.texture_cache.insert(key.into(), texture);
        self.dirty_dynamic_data = true;
        Ok(())
    }

    fn upload_material_texture(
        &self,
        rgba: &image::RgbaImage,
    ) -> Result<TextureCacheEntry, String> {
        let (image, memory) = Self::create_texture_2d_simple(
            &self.instance,
            &self.device,
            self.physical_device,
            rgba.width(),
            rgba.height(),
            rgba.as_raw(),
        )?;
        let mut entry = TextureCacheEntry {
            image,
            memory,
            view: vk::ImageView::null(),
            sampler: vk::Sampler::null(),
            descriptor_set: vk::DescriptorSet::null(),
        };
        let device = &self.device;
        unsafe {
            let result = (|| -> Result<(), String> {
                run_one_shot(device, self.command_pool, self.queue, |cmd| {
                    transition_image(
                        device,
                        cmd,
                        image,
                        vk::ImageAspectFlags::COLOR,
                        vk::ImageLayout::PREINITIALIZED,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        vk::PipelineStageFlags::HOST,
                        vk::PipelineStageFlags::FRAGMENT_SHADER,
                        vk::AccessFlags::HOST_WRITE,
                        vk::AccessFlags::SHADER_READ,
                    );
                })?;
                let range = vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1);
                entry.view = device
                    .create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(image)
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(vk::Format::R8G8B8A8_UNORM)
                            .subresource_range(range),
                        None,
                    )
                    .map_err(|e| format!("创建纹理视图失败 {e}"))?;
                entry.sampler = device
                    .create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .min_filter(vk::Filter::LINEAR)
                            .mag_filter(vk::Filter::LINEAR),
                        None,
                    )
                    .map_err(|e| format!("创建纹理采样器失败 {e}"))?;
                entry.descriptor_set = device
                    .allocate_descriptor_sets(
                        &vk::DescriptorSetAllocateInfo::default()
                            .descriptor_pool(self.texture_descriptor_pool)
                            .set_layouts(std::slice::from_ref(&self.texture_descriptor_set_layout)),
                    )
                    .map_err(|e| format!("分配纹理描述符失败 {e}"))?[0];
                Ok(())
            })();
            if let Err(error) = result {
                device.destroy_sampler(entry.sampler, None);
                device.destroy_image_view(entry.view, None);
                device.destroy_image(image, None);
                device.free_memory(memory, None);
                return Err(error);
            }
            let info = vk::DescriptorImageInfo::default()
                .sampler(entry.sampler)
                .image_view(entry.view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(entry.descriptor_set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(std::slice::from_ref(&info))],
                &[],
            );
        }
        Ok(entry)
    }
}
