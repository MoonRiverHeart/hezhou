//! 场景中的纹理路径可以有多个别名，实际 GPU 图像只由 uploads 持有和释放。
use super::{LogLevel, TextureCacheEntry, UIVulkanRenderer};
use crate::pbr_forward::{run_one_shot, transition_image};
use ash::vk;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct MaterialTextures {
    root: PathBuf,
    packaged: Option<HashMap<String, String>>,
    failed: HashSet<String>,
    pub(super) uploads: HashMap<PathBuf, TextureCacheEntry>,
}

impl MaterialTextures {
    fn resolve(&self, key: &str) -> Result<PathBuf, String> {
        let key = key.replace('\\', "/");
        let Some(outputs) = &self.packaged else {
            return Ok(self.root.join(key));
        };
        // 包内不允许回退到编辑器的绝对路径，也不允许通过符号链接跳出资产目录。
        let relative = key.strip_prefix("assets/").unwrap_or(&key);
        let output = outputs.get(&key).or_else(|| outputs.get(relative));
        let path = output.map(String::as_str).unwrap_or(relative);
        if !Path::new(path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err("包内纹理必须使用资产相对路径".into());
        }
        let root = self.root.canonicalize().map_err(|e| e.to_string())?;
        let file = root.join(path).canonicalize().map_err(|e| e.to_string())?;
        if !file.starts_with(root) {
            return Err("纹理位于包外".into());
        }
        Ok(file)
    }
}

impl UIVulkanRenderer {
    /// Player 提供包内 assets 目录和源路径到烘焙输出的映射。
    pub fn set_packaged_textures(&mut self, root: &Path, outputs: HashMap<String, String>) {
        self.material_textures.packaged = Some(outputs);
        self.reset_texture_sources(root);
    }

    fn reset_texture_sources(&mut self, root: &Path) {
        self.material_textures.root = root.to_owned();
        self.material_textures.failed.clear();
        self.texture_cache.clear();
        self.dirty_dynamic_data = true;
    }

    fn update_texture_root(&mut self) {
        if self.material_textures.packaged.is_none() {
            if let Ok(project) = hezhou_core::project::get_project().lock() {
                if project.get_path() != &self.material_textures.root {
                    self.reset_texture_sources(project.get_path());
                }
            }
        }
    }

    pub(super) fn sync_material_textures(&mut self, scene: &hezhou_core::Scene) {
        self.update_texture_root();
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
        self.update_texture_root();
        if !self.texture_cache.contains_key(key) {
            self.prepare_texture(key)?;
            self.material_textures.failed.remove(key);
        }
        Ok(())
    }

    fn prepare_texture(&mut self, key: &str) -> Result<(), String> {
        let file = self.material_textures.resolve(key)?;
        let texture = match self.material_textures.uploads.get(&file) {
            Some(texture) => texture.clone(),
            None => {
                let image = image::open(&file).map_err(|e| e.to_string())?.into_rgba8();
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
