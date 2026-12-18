//! RayTracePipeline — ray tracing compute shader管线实现
//!
//! 使用BVH加速结构 + Möller-Trumbore ray-triangle intersection，
//! 在compute shader中逐像素生成光线并追踪，输出到storage image。
//!
//! 实现 RenderPipeline trait 的5个hook点:
//! - prepare: 从scene收集mesh数据，构建BVH，上传到GPU SSBO
//! - record: 绑定compute pipeline + descriptor sets，cmd_dispatch
//! - post_process: 直接返回input（ray tracing不需要额外后处理）
//! - composite: 返回preview_descriptor_set供UI采样
//! - cleanup: 空操作
//!
//! **重要约束**:
//! - push constant布局严格匹配GLSL std430对齐规则（40 bytes）
//! - compute pipeline使用vk::PipelineBindPoint::COMPUTE（不是GRAPHICS）
//! - pipeline barrier: HOST→COMPUTE和COMPUTE→FRAGMENT必须正确设置
//! - BVH数据动态分配buffer（不假设固定节点数量）

use ash::vk;
use bytemuck::{Pod, Zeroable};

use crate::{
    PipelineResourceDesc, PipelineResources, RenderContext, RenderPassOutput, RenderPipeline,
};

mod scene;
use scene::{Environment, Instance, TraceScene};

// 对应 raytrace.comp 的 set 0：BVH、位置、索引、环境、表面、面光、纹素。
const STORAGE_BINDINGS: usize = 7;

#[derive(Default)]
struct Storage {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    capacity: usize,
    size: usize,
}

// === EmissiveTriangle数据布局 — 80 bytes, vec4 packing, 严格匹配GLSL std430 ===
//
// GLSL EmissiveTriangle struct布局:
// ```glsl
// struct EmissiveTriangle {
//     vec4 v0_area;    // v0.xyz + triangle_area (offset 0, 16 bytes)
//     vec4 v1_pad;     // v1.xyz + 0(pad) (offset 16, 16 bytes)
//     vec4 v2_pad;     // v2.xyz + 0(pad) (offset 32, 16 bytes)
//     vec4 normal_pad; // normal.xyz + 0(pad) (offset 48, 16 bytes)
//     vec4 color_int;  // color.xyz + intensity (offset 64, 16 bytes)
// };
// // 总计: 80 bytes per emissive triangle
// ```
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct EmissiveTriangle {
    /// 顶点v0坐标 + 三角形面积 [v0.x, v0.y, v0.z, area]
    v0_area: [f32; 4],
    /// 顶点v1坐标 + padding [v1.x, v1.y, v1.z, 0.0]
    v1_pad: [f32; 4],
    /// 顶点v2坐标 + padding [v2.x, v2.y, v2.z, 0.0]
    v2_pad: [f32; 4],
    /// 面法线 + padding [normal.x, normal.y, normal.z, 0.0]
    normal_pad: [f32; 4],
    /// 光源颜色 + 强度 [color.x, color.y, color.z, intensity]
    color_int: [f32; 4],
}

// === Push Constant数据布局 — 40 bytes, 严格匹配GLSL std430 ===
//
// GLSL PushConstants struct布局:
// ```glsl
// layout(push_constant) uniform PushConstants {
//     vec3 camera_pos;    // offset 0, size 12
//     float camera_yaw;   // offset 12, size 4 (填充vec3→vec4空隙)
//     float camera_pitch; // offset 16, size 4
//     float emissive_count; // offset 20, size 4 (原_pad1改为emissive三角形数量)
//     vec2 viewport_size; // offset 24, size 8
//     float fov;          // offset 32, size 4
//     float frame_index;  // offset 36, size 4 (帧累积索引，相机移动时重置为0)
// };
// ```
//
// **对齐验证**:
// - camera_pos(vec3): offset 0, size 12 ✓
// - camera_yaw(float): offset 12, size 4 ✓ (填充vec3空隙)
// - camera_pitch(float): offset 16, size 4 ✓
// - emissive_count(float): offset 20, size 4 ✓ (原_pad1字段，布局不变)
// - viewport_size(vec2): offset 24, alignment 8 → 24 % 8 == 0 ✓
// - fov(float): offset 32, size 4 ✓
// - frame_index(float): offset 36, size 4 ✓ (原_pad2字段，布局不变)
// - 总计: 40 bytes, struct alignment 8 (vec2最大成员), 40 % 8 == 0 ✓
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct RayTracePushConstant {
    /// 摄像机世界坐标位置 [x, y, z] — GLSL vec3 camera_pos
    /// offset 0-11, 12 bytes
    pub camera_pos: [f32; 3],
    /// 摄像机yaw角度（弧度） — GLSL float camera_yaw
    /// offset 12-15, 4 bytes (填充vec3→vec4空隙)
    pub camera_yaw: f32,
    /// 摄像机pitch角度（弧度） — GLSL float camera_pitch
    /// offset 16-19, 4 bytes
    pub camera_pitch: f32,
    /// emissive三角形数量 — GLSL float emissive_count
    /// offset 20-23, 4 bytes (原_pad1字段，用于路径追踪NEE)
    pub emissive_count: f32,
    /// 视口尺寸（像素） — GLSL vec2 viewport_size
    /// offset 24-31, 8 bytes
    pub viewport_size: [f32; 2],
    /// 视场角（弧度） — GLSL float fov
    /// offset 32-35, 4 bytes
    pub fov: f32,
    /// 帧累积索引 — GLSL float frame_index
    /// offset 36-39, 4 bytes (原_pad2字段，相机移动时重置为0)
    pub frame_index: f32,
}

/// RayTracePipeline — ray tracing compute shader管线
///
/// 持有compute pipeline、descriptor layouts/pool/sets、
/// storage buffers（BVH + vertices + indices + light）、
/// output storage image、preview sampler等GPU资源。
///
/// BVH数据在prepare阶段从scene mesh数据构建并上传到GPU。
/// record阶段绑定compute pipeline并dispatch。
/// 输出直接写入storage image（不需要offscreen FBO）。
pub struct RayTracePipeline {
    // === Vulkan handles ===
    /// Compute pipeline
    compute_pipeline: vk::Pipeline,
    /// Compute pipeline layout（push constant + descriptor set布局）
    compute_pipeline_layout: vk::PipelineLayout,
    /// Vulkan device（用于cmd_*操作和资源分配）
    device: ash::Device,

    // === Descriptor layouts ===
    /// Scene descriptor set layout (set 0: BVH + vertices + indices + light)
    scene_descriptor_set_layout: vk::DescriptorSetLayout,
    /// Output descriptor set layout (set 2: output image)
    output_descriptor_set_layout: vk::DescriptorSetLayout,

    // === Descriptor pool + sets ===
    /// Descriptor pool（分配scene + output descriptor sets）
    descriptor_pool: vk::DescriptorPool,
    /// Scene descriptor set (BVH + vertices + indices + light)
    scene_descriptor_set: vk::DescriptorSet,
    /// Output descriptor set (output image)
    output_descriptor_set: vk::DescriptorSet,

    storage: [Storage; STORAGE_BINDINGS],
    instances: Option<Vec<Instance>>,
    environment: Option<Environment>,
    camera: RayTracePushConstant,
    has_geometry: bool,
    emissive_count: u32,

    // === Output storage image ===
    /// 输出storage image (rgba8)
    output_image: vk::Image,
    /// 输出image内存
    output_image_memory: vk::DeviceMemory,
    /// 输出image view
    output_image_view: vk::ImageView,

    // === Accumulation storage image (帧累积降噪) ===
    /// 累积storage image (rgba32f) — 存储帧累积的HDR颜色
    accumulation_image: vk::Image,
    /// 累积image内存
    accumulation_image_memory: vk::DeviceMemory,
    /// 累积image view
    accumulation_image_view: vk::ImageView,

    // === Preview (UI采样输出) ===
    /// Preview sampler（UI采样ray tracing输出）
    preview_sampler: vk::Sampler,
    /// Preview descriptor set（UI preview采样用）
    preview_descriptor_set: vk::DescriptorSet,
    /// Preview descriptor set layout
    preview_descriptor_set_layout: vk::DescriptorSetLayout,

    // === Resize support ===
    /// 物理设备内存属性（resize output_image和storage buffer时需要分配新memory）
    memory_properties: vk::PhysicalDeviceMemoryProperties,

    // === Layout transition ===
    /// 首帧标记：output_image刚创建或刚resize时，layout barrier必须用UNDEFINED作为old_layout
    /// 否则barrier误用SHADER_READ_ONLY_OPTIMAL → VK验证错误 → 崩溃
    first_frame: bool,

    // === 帧累积 ===
    /// 帧累积索引 — 每帧递增，相机移动或场景变化时重置为0
    frame_index: u32,

    // === 延迟销毁列表 — resize时不能立即销毁的旧output image资源 ===
    /// GPU可能还在使用旧image（通过descriptor set引用），必须延迟到确认GPU空闲后再销毁
    /// 通过drain_deferred_destroys()转移到ui_vulkan_renderer的统一延迟销毁列表
    deferred_destroy_image_views: Vec<vk::ImageView>,
    deferred_destroy_images: Vec<vk::Image>,
    deferred_destroy_memories: Vec<vk::DeviceMemory>,
}

impl RayTracePipeline {
    /// 创建RayTracePipeline
    ///
    /// 需要Vulkan device、物理设备内存属性、视口尺寸。
    /// 创建compute pipeline、descriptor layouts/pool/sets、
    /// storage buffers、output image、preview sampler等所有GPU资源。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: ash::Device,
        memory_properties: vk::PhysicalDeviceMemoryProperties,
        viewport_width: u32,
        viewport_height: u32,
    ) -> Self {
        // 与光栅化管线一样内嵌着色器，切换工作目录不会影响管线创建。
        let bytes = include_bytes!("../../shaders/raytrace.comp.spv");
        let spirv =
            ash::util::read_spv(&mut std::io::Cursor::new(bytes)).expect("光追着色器格式无效");
        let shader_module = unsafe {
            device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spirv), None)
                .expect("RayTracePipeline: 创建shader module失败")
        };
        // 3. 创建descriptor set layouts
        let scene_descriptor_set_layout = Self::create_scene_descriptor_set_layout(&device);
        let output_descriptor_set_layout = Self::create_output_descriptor_set_layout(&device);
        let preview_descriptor_set_layout = Self::create_preview_descriptor_set_layout(&device);
        // 4. 创建pipeline layout (push constant range + descriptor set layouts)
        let push_constant_range = vk::PushConstantRange {
            stage_flags: vk::ShaderStageFlags::COMPUTE,
            offset: 0,
            size: 40, // 40 bytes, 严格匹配GLSL std430
        };

        // set 0: scene data, set 1: 空（与raster pipeline兼容），set 2: output image
        let empty_set_layout = Self::create_empty_descriptor_set_layout(&device);

        let set_layouts = [
            scene_descriptor_set_layout,  // set 0
            empty_set_layout,             // set 1 (空)
            output_descriptor_set_layout, // set 2
        ];

        let pipeline_layout = unsafe {
            device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo {
                        set_layout_count: set_layouts.len() as u32,
                        p_set_layouts: &set_layouts as *const _,
                        push_constant_range_count: 1,
                        p_push_constant_ranges: &[push_constant_range] as *const _,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建pipeline layout失败")
        };
        // 5. 创建compute pipeline
        let compute_pipeline = unsafe {
            let pipeline_info = vk::ComputePipelineCreateInfo {
                stage: vk::PipelineShaderStageCreateInfo {
                    stage: vk::ShaderStageFlags::COMPUTE,
                    module: shader_module,
                    p_name: c"main".as_ptr(),
                    ..Default::default()
                },
                layout: pipeline_layout,
                ..Default::default()
            };

            device
                .create_compute_pipelines(vk::PipelineCache::null(), &[pipeline_info], None)
                .expect("RayTracePipeline: 创建compute pipeline失败")[0]
        };
        unsafe {
            device.destroy_shader_module(shader_module, None);
            device.destroy_descriptor_set_layout(empty_set_layout, None);
        }

        // 7. 创建output storage image (rgba8)
        let (output_image, output_image_memory, output_image_view) =
            Self::create_output_image(&device, &memory_properties, viewport_width, viewport_height);

        // 7b. 创建accumulation storage image (rgba32f) — 帧累积降噪缓冲区
        let (accumulation_image, accumulation_image_memory, accumulation_image_view) =
            Self::create_accumulation_image(
                &device,
                &memory_properties,
                viewport_width,
                viewport_height,
            );

        // 8. 创建descriptor pool + allocate descriptor sets
        let descriptor_pool = Self::create_descriptor_pool(&device);
        let (scene_descriptor_set, output_descriptor_set, preview_descriptor_set) =
            Self::allocate_descriptor_sets(
                &device,
                descriptor_pool,
                scene_descriptor_set_layout,
                output_descriptor_set_layout,
                preview_descriptor_set_layout,
            );

        // 场景缓冲区在首次 prepare 时按实际尺寸分配。
        Self::update_output_descriptor_set(
            &device,
            output_descriptor_set,
            output_image_view,
            accumulation_image_view,
        );

        // 10. 创建preview sampler + 更新preview descriptor set
        let preview_sampler = Self::create_preview_sampler(&device);
        Self::update_preview_descriptor_set(
            &device,
            preview_descriptor_set,
            output_image_view,
            preview_sampler,
        );

        Self {
            compute_pipeline,
            compute_pipeline_layout: pipeline_layout,
            device,
            scene_descriptor_set_layout,
            output_descriptor_set_layout,
            descriptor_pool,
            scene_descriptor_set,
            output_descriptor_set,
            storage: std::array::from_fn(|_| Storage::default()),
            instances: None,
            environment: None,
            camera: RayTracePushConstant::default(),
            has_geometry: false,
            emissive_count: 0,
            output_image,
            output_image_memory,
            output_image_view,
            accumulation_image,
            accumulation_image_memory,
            accumulation_image_view,
            preview_sampler,
            preview_descriptor_set,
            preview_descriptor_set_layout,
            memory_properties,
            first_frame: true, // 初始帧output_image从UNDEFINED layout开始
            frame_index: 0,    // 帧累积索引，初始为0
            deferred_destroy_image_views: Vec::new(),
            deferred_destroy_images: Vec::new(),
            deferred_destroy_memories: Vec::new(),
        }
    }

    /// Resize output storage image to match new viewport dimensions
    ///
    /// **重要**: 旧资源不再立即销毁，而是推入deferred列表，由调用方
    /// 通过drain_deferred_destroys()转移到ui_vulkan_renderer的统一延迟销毁机制。
    /// 这样避免了resize时的device_wait_idle stall，GPU资源在3帧后安全释放。
    pub fn resize_output_image(&mut self, width: u32, height: u32) {
        // 1. 将旧output image资源推入延迟销毁列表 — 不立即销毁
        // GPU可能还在通过旧descriptor set引用旧image，立即销毁可能导致崩溃
        self.deferred_destroy_image_views
            .push(self.output_image_view);
        self.deferred_destroy_images.push(self.output_image);
        self.deferred_destroy_memories
            .push(self.output_image_memory);

        // 1b. 将旧accumulation image资源推入延迟销毁列表
        self.deferred_destroy_image_views
            .push(self.accumulation_image_view);
        self.deferred_destroy_images.push(self.accumulation_image);
        self.deferred_destroy_memories
            .push(self.accumulation_image_memory);

        // 2. 创建新output image
        let (new_image, new_memory, new_view) =
            Self::create_output_image(&self.device, &self.memory_properties, width, height);

        // 2b. 创建新accumulation image
        let (new_accum_image, new_accum_memory, new_accum_view) =
            Self::create_accumulation_image(&self.device, &self.memory_properties, width, height);

        // 3. 更新struct字段
        self.output_image = new_image;
        self.output_image_memory = new_memory;
        self.output_image_view = new_view;
        self.accumulation_image = new_accum_image;
        self.accumulation_image_memory = new_accum_memory;
        self.accumulation_image_view = new_accum_view;

        // 4. 更新output descriptor set（compute shader的STORAGE_IMAGE — output + accumulation）
        Self::update_output_descriptor_set(
            &self.device,
            self.output_descriptor_set,
            self.output_image_view,
            self.accumulation_image_view,
        );

        // 5. 更新preview descriptor set（UI的COMBINED_IMAGE_SAMPLER）
        Self::update_preview_descriptor_set(
            &self.device,
            self.preview_descriptor_set,
            self.output_image_view,
            self.preview_sampler,
        );

        // 6. 标记first_frame + 重置frame_index：新image从UNDEFINED layout开始
        self.first_frame = true;
        self.frame_index = 0;
    }

    /// 取出所有延迟销毁资源 — 转移到ui_vulkan_renderer的统一延迟销毁列表
    ///
    /// 调用方在pipeline.resize()后调用此方法，将pipeline的deferred资源
    /// 推入renderer的帧级延迟销毁列表（附带退役帧号），
    /// 由flush_deferred_destroy_periodic()在3帧后安全释放。
    pub fn drain_deferred_destroys(
        &mut self,
    ) -> (Vec<vk::ImageView>, Vec<vk::Image>, Vec<vk::DeviceMemory>) {
        let ivs = self.deferred_destroy_image_views.drain(..).collect();
        let imgs = self.deferred_destroy_images.drain(..).collect();
        let mems = self.deferred_destroy_memories.drain(..).collect();
        (ivs, imgs, mems)
    }

    /// 丢弃采样历史。重置后图像仍保留当前布局，首个新样本不读旧历史。
    pub fn reset_accumulation(&mut self) {
        self.frame_index = 0;
    }
}

impl Drop for RayTracePipeline {
    /// 清理所有Vulkan资源 — pipeline销毁时必须释放GPU资源
    fn drop(&mut self) {
        unsafe {
            for slot in &self.storage {
                self.device.destroy_buffer(slot.buffer, None);
                self.device.free_memory(slot.memory, None);
            }

            // Output image + memory + view
            self.device.destroy_image_view(self.output_image_view, None);
            self.device.destroy_image(self.output_image, None);
            self.device.free_memory(self.output_image_memory, None);

            // Accumulation image + memory + view
            self.device
                .destroy_image_view(self.accumulation_image_view, None);
            self.device.destroy_image(self.accumulation_image, None);
            self.device
                .free_memory(self.accumulation_image_memory, None);

            // 延迟销毁列表中的残留资源（resize后未被drain转移的旧资源）
            for iv in &self.deferred_destroy_image_views {
                self.device.destroy_image_view(*iv, None);
            }
            for img in &self.deferred_destroy_images {
                self.device.destroy_image(*img, None);
            }
            for mem in &self.deferred_destroy_memories {
                self.device.free_memory(*mem, None);
            }

            // Preview sampler
            self.device.destroy_sampler(self.preview_sampler, None);

            // Descriptor layouts + pool
            self.device
                .destroy_descriptor_set_layout(self.scene_descriptor_set_layout, None);
            self.device
                .destroy_descriptor_set_layout(self.output_descriptor_set_layout, None);
            self.device
                .destroy_descriptor_set_layout(self.preview_descriptor_set_layout, None);
            self.device
                .destroy_descriptor_pool(self.descriptor_pool, None);

            // Compute pipeline + layout
            self.device.destroy_pipeline(self.compute_pipeline, None);
            self.device
                .destroy_pipeline_layout(self.compute_pipeline_layout, None);
        }
    }
}

impl RayTracePipeline {
    /// 创建scene descriptor set layout (set 0)
    fn create_scene_descriptor_set_layout(device: &ash::Device) -> vk::DescriptorSetLayout {
        let bindings: [_; STORAGE_BINDINGS] = std::array::from_fn(|index| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(index as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        unsafe {
            device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .expect("创建光追场景描述符布局失败")
        }
    }

    /// 创建空descriptor set layout (set 1)
    fn create_empty_descriptor_set_layout(device: &ash::Device) -> vk::DescriptorSetLayout {
        unsafe {
            device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo {
                        binding_count: 0,
                        p_bindings: &[] as *const _,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建空descriptor set layout失败")
        }
    }

    /// 创建output descriptor set layout (set 2: output image + accumulation image)
    fn create_output_descriptor_set_layout(device: &ash::Device) -> vk::DescriptorSetLayout {
        let bindings = [
            // binding 0: output storage image (rgba8)
            vk::DescriptorSetLayoutBinding {
                binding: 0,
                descriptor_type: vk::DescriptorType::STORAGE_IMAGE,
                descriptor_count: 1,
                stage_flags: vk::ShaderStageFlags::COMPUTE,
                p_immutable_samplers: std::ptr::null(),
                ..Default::default()
            },
            // binding 1: accumulation storage image (rgba32f)
            vk::DescriptorSetLayoutBinding {
                binding: 1,
                descriptor_type: vk::DescriptorType::STORAGE_IMAGE,
                descriptor_count: 1,
                stage_flags: vk::ShaderStageFlags::COMPUTE,
                p_immutable_samplers: std::ptr::null(),
                ..Default::default()
            },
        ];

        unsafe {
            device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo {
                        binding_count: bindings.len() as u32,
                        p_bindings: &bindings as *const _,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建output descriptor set layout失败")
        }
    }

    /// 创建preview descriptor set layout
    fn create_preview_descriptor_set_layout(device: &ash::Device) -> vk::DescriptorSetLayout {
        let bindings = [vk::DescriptorSetLayoutBinding {
            binding: 0,
            descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            descriptor_count: 1,
            stage_flags: vk::ShaderStageFlags::FRAGMENT,
            p_immutable_samplers: std::ptr::null(),
            ..Default::default()
        }];

        unsafe {
            device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo {
                        binding_count: bindings.len() as u32,
                        p_bindings: &bindings as *const _,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建preview descriptor set layout失败")
        }
    }

    /// 创建storage buffer + 分配device memory
    fn create_storage_buffer(
        device: &ash::Device,
        memory_properties: &vk::PhysicalDeviceMemoryProperties,
        size: usize,
    ) -> (vk::Buffer, vk::DeviceMemory) {
        let buffer = unsafe {
            device
                .create_buffer(
                    &vk::BufferCreateInfo {
                        size: size as u64,
                        usage: vk::BufferUsageFlags::STORAGE_BUFFER
                            | vk::BufferUsageFlags::TRANSFER_DST,
                        sharing_mode: vk::SharingMode::EXCLUSIVE,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建storage buffer失败")
        };

        let memory_requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let memory_type_index = Self::find_memory_type(
            memory_properties,
            memory_requirements.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        );

        let buffer_memory = unsafe {
            device
                .allocate_memory(
                    &vk::MemoryAllocateInfo {
                        allocation_size: memory_requirements.size,
                        memory_type_index,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 分配buffer memory失败")
        };

        unsafe {
            device
                .bind_buffer_memory(buffer, buffer_memory, 0)
                .expect("RayTracePipeline: 绑定buffer memory失败");
        }

        (buffer, buffer_memory)
    }

    /// 创建output storage image (rgba8)
    fn create_output_image(
        device: &ash::Device,
        memory_properties: &vk::PhysicalDeviceMemoryProperties,
        width: u32,
        height: u32,
    ) -> (vk::Image, vk::DeviceMemory, vk::ImageView) {
        let image = unsafe {
            device
                .create_image(
                    &vk::ImageCreateInfo {
                        image_type: vk::ImageType::TYPE_2D,
                        format: vk::Format::R8G8B8A8_UNORM,
                        extent: vk::Extent3D {
                            width,
                            height,
                            depth: 1,
                        },
                        mip_levels: 1,
                        array_layers: 1,
                        samples: vk::SampleCountFlags::TYPE_1,
                        tiling: vk::ImageTiling::OPTIMAL,
                        usage: vk::ImageUsageFlags::STORAGE
                            | vk::ImageUsageFlags::SAMPLED
                            | vk::ImageUsageFlags::TRANSFER_SRC,
                        sharing_mode: vk::SharingMode::EXCLUSIVE,
                        initial_layout: vk::ImageLayout::UNDEFINED,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建output image失败")
        };

        let memory_requirements = unsafe { device.get_image_memory_requirements(image) };
        let memory_type_index = Self::find_memory_type(
            memory_properties,
            memory_requirements.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        );

        let image_memory = unsafe {
            device
                .allocate_memory(
                    &vk::MemoryAllocateInfo {
                        allocation_size: memory_requirements.size,
                        memory_type_index,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 分配output image memory失败")
        };

        unsafe {
            device
                .bind_image_memory(image, image_memory, 0)
                .expect("RayTracePipeline: 绑定output image memory失败");
        }

        let image_view = unsafe {
            device
                .create_image_view(
                    &vk::ImageViewCreateInfo {
                        image,
                        view_type: vk::ImageViewType::TYPE_2D,
                        format: vk::Format::R8G8B8A8_UNORM,
                        subresource_range: vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建output image view失败")
        };

        (image, image_memory, image_view)
    }

    /// 创建accumulation storage image (rgba32f) — 帧累积降噪缓冲区
    fn create_accumulation_image(
        device: &ash::Device,
        memory_properties: &vk::PhysicalDeviceMemoryProperties,
        width: u32,
        height: u32,
    ) -> (vk::Image, vk::DeviceMemory, vk::ImageView) {
        let image = unsafe {
            device
                .create_image(
                    &vk::ImageCreateInfo {
                        image_type: vk::ImageType::TYPE_2D,
                        format: vk::Format::R32G32B32A32_SFLOAT,
                        extent: vk::Extent3D {
                            width,
                            height,
                            depth: 1,
                        },
                        mip_levels: 1,
                        array_layers: 1,
                        samples: vk::SampleCountFlags::TYPE_1,
                        tiling: vk::ImageTiling::OPTIMAL,
                        usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_SRC,
                        sharing_mode: vk::SharingMode::EXCLUSIVE,
                        initial_layout: vk::ImageLayout::UNDEFINED,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建accumulation image失败")
        };

        let memory_requirements = unsafe { device.get_image_memory_requirements(image) };
        let memory_type_index = Self::find_memory_type(
            memory_properties,
            memory_requirements.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        );

        let image_memory = unsafe {
            device
                .allocate_memory(
                    &vk::MemoryAllocateInfo {
                        allocation_size: memory_requirements.size,
                        memory_type_index,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 分配accumulation image memory失败")
        };

        unsafe {
            device
                .bind_image_memory(image, image_memory, 0)
                .expect("RayTracePipeline: 绑定accumulation image memory失败");
        }

        let image_view = unsafe {
            device
                .create_image_view(
                    &vk::ImageViewCreateInfo {
                        image,
                        view_type: vk::ImageViewType::TYPE_2D,
                        format: vk::Format::R32G32B32A32_SFLOAT,
                        subresource_range: vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建accumulation image view失败")
        };

        (image, image_memory, image_view)
    }

    /// 创建descriptor pool
    fn create_descriptor_pool(device: &ash::Device) -> vk::DescriptorPool {
        let pool_sizes = [
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_BUFFER,
                descriptor_count: STORAGE_BINDINGS as u32,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_IMAGE,
                descriptor_count: 6, // output + accumulation + preview + resize备用
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                descriptor_count: 4,
            },
        ];

        unsafe {
            device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo {
                        max_sets: 8,
                        pool_size_count: pool_sizes.len() as u32,
                        p_pool_sizes: &pool_sizes as *const _,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建descriptor pool失败")
        }
    }

    /// 分配descriptor sets (scene + output + preview)
    fn allocate_descriptor_sets(
        device: &ash::Device,
        descriptor_pool: vk::DescriptorPool,
        scene_layout: vk::DescriptorSetLayout,
        output_layout: vk::DescriptorSetLayout,
        preview_layout: vk::DescriptorSetLayout,
    ) -> (vk::DescriptorSet, vk::DescriptorSet, vk::DescriptorSet) {
        let layouts = [scene_layout, output_layout, preview_layout];

        let descriptor_sets = unsafe {
            device
                .allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                    descriptor_pool,
                    descriptor_set_count: layouts.len() as u32,
                    p_set_layouts: &layouts as *const _,
                    ..Default::default()
                })
                .expect("RayTracePipeline: 分配descriptor sets失败")
        };

        (descriptor_sets[0], descriptor_sets[1], descriptor_sets[2])
    }

    fn upload_scene(&mut self, scene: Option<&TraceScene>, environment: &Environment) {
        // 已提交帧与本次装配共用描述符。只有场景或环境变化才覆盖这些资源。
        if self.environment.is_some() {
            unsafe {
                self.device
                    .device_wait_idle()
                    .expect("等待光追场景资源释放失败");
            }
        }
        let mut packets: [Option<&[u8]>; STORAGE_BINDINGS] = [None; STORAGE_BINDINGS];
        packets[3] = Some(bytemuck::bytes_of(environment));
        if let Some(scene) = scene {
            packets[0] = Some(scene.bvh.nodes_as_bytes());
            packets[1] = Some(bytemuck::cast_slice(&scene.positions));
            packets[2] = Some(bytemuck::cast_slice(&scene.bvh.triangle_indices));
            packets[4] = Some(bytemuck::cast_slice(&scene.surfaces));
            packets[5] = Some(bytemuck::cast_slice(&scene.emitters));
            packets[6] = Some(bytemuck::cast_slice(&scene.texels));
        }
        let mut dirty = false;
        for (slot, bytes) in self.storage.iter_mut().zip(packets) {
            let Some(bytes) = bytes else { continue };
            // Vulkan 不允许长度为零的描述符或 map_memory。
            let size = bytes.len().max(4);
            if size > slot.capacity {
                let cap = size.checked_next_power_of_two().unwrap_or(size);
                let (buffer, memory) =
                    Self::create_storage_buffer(&self.device, &self.memory_properties, cap);
                unsafe {
                    self.device.destroy_buffer(slot.buffer, None);
                    self.device.free_memory(slot.memory, None);
                }
                slot.buffer = buffer;
                slot.memory = memory;
                slot.capacity = cap;
            }
            if !bytes.is_empty() {
                Self::upload_to_buffer(&self.device, slot.memory, bytes);
            }
            dirty |= slot.size != size;
            slot.size = size;
        }
        if dirty {
            let infos = self.storage.each_ref().map(|slot| {
                vk::DescriptorBufferInfo::default()
                    .buffer(slot.buffer)
                    .range(slot.size as u64)
            });
            let writes: [_; STORAGE_BINDINGS] = std::array::from_fn(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.scene_descriptor_set)
                    .dst_binding(i as u32)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(std::slice::from_ref(&infos[i]))
            });
            unsafe {
                self.device.update_descriptor_sets(&writes, &[]);
            }
        }
    }

    /// 更新output descriptor set — 绑定output storage image + accumulation storage image
    fn update_output_descriptor_set(
        device: &ash::Device,
        descriptor_set: vk::DescriptorSet,
        output_image_view: vk::ImageView,
        accumulation_image_view: vk::ImageView,
    ) {
        let image_infos = [
            // binding 0: output image (rgba8)
            vk::DescriptorImageInfo {
                image_layout: vk::ImageLayout::GENERAL,
                image_view: output_image_view,
                sampler: vk::Sampler::null(),
            },
            // binding 1: accumulation image (rgba32f)
            vk::DescriptorImageInfo {
                image_layout: vk::ImageLayout::GENERAL,
                image_view: accumulation_image_view,
                sampler: vk::Sampler::null(),
            },
        ];

        let writes = [
            vk::WriteDescriptorSet {
                dst_set: descriptor_set,
                dst_binding: 0,
                dst_array_element: 0,
                descriptor_count: 1,
                descriptor_type: vk::DescriptorType::STORAGE_IMAGE,
                p_image_info: &image_infos[0],
                ..Default::default()
            },
            vk::WriteDescriptorSet {
                dst_set: descriptor_set,
                dst_binding: 1,
                dst_array_element: 0,
                descriptor_count: 1,
                descriptor_type: vk::DescriptorType::STORAGE_IMAGE,
                p_image_info: &image_infos[1],
                ..Default::default()
            },
        ];

        unsafe {
            device.update_descriptor_sets(&writes, &[]);
        }
    }

    /// 更新preview descriptor set — 绑定combined image sampler
    fn update_preview_descriptor_set(
        device: &ash::Device,
        descriptor_set: vk::DescriptorSet,
        image_view: vk::ImageView,
        sampler: vk::Sampler,
    ) {
        let image_info = [vk::DescriptorImageInfo {
            image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            image_view,
            sampler,
        }];

        let write_descriptor = vk::WriteDescriptorSet {
            dst_set: descriptor_set,
            dst_binding: 0,
            dst_array_element: 0,
            descriptor_count: 1,
            descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            p_image_info: &image_info[0],
            ..Default::default()
        };

        unsafe {
            device.update_descriptor_sets(&[write_descriptor], &[]);
        }
    }

    /// 创建preview sampler
    fn create_preview_sampler(device: &ash::Device) -> vk::Sampler {
        unsafe {
            device
                .create_sampler(
                    &vk::SamplerCreateInfo {
                        mag_filter: vk::Filter::LINEAR,
                        min_filter: vk::Filter::LINEAR,
                        mipmap_mode: vk::SamplerMipmapMode::LINEAR,
                        address_mode_u: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                        address_mode_v: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                        address_mode_w: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                        min_lod: 0.0,
                        max_lod: 0.0,
                        ..Default::default()
                    },
                    None,
                )
                .expect("RayTracePipeline: 创建preview sampler失败")
        }
    }

    /// 查找合适的memory type index
    fn find_memory_type(
        memory_properties: &vk::PhysicalDeviceMemoryProperties,
        memory_type_bits: u32,
        flags: vk::MemoryPropertyFlags,
    ) -> u32 {
        for i in 0..memory_properties.memory_type_count {
            if (memory_type_bits & (1 << i)) != 0
                && (memory_properties.memory_types[i as usize].property_flags & flags) == flags
            {
                return i;
            }
        }
        panic!("RayTracePipeline: 找不到合适的memory type");
    }

    /// 上传数据到storage buffer（HOST_VISIBLE + HOST_COHERENT）
    fn upload_to_buffer(device: &ash::Device, buffer_memory: vk::DeviceMemory, data: &[u8]) {
        unsafe {
            let data_ptr = device
                .map_memory(
                    buffer_memory,
                    0,
                    data.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )
                .expect("RayTracePipeline: map_memory失败");
            std::ptr::copy_nonoverlapping(data.as_ptr(), data_ptr as *mut u8, data.len());
            device.unmap_memory(buffer_memory);
        }
    }
}

impl RenderPipeline for RayTracePipeline {
    fn name(&self) -> &str {
        "ray_tracing"
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    /// 通过trait方法调用resize，避免downcast_mut路径
    fn resize(&mut self, width: u32, height: u32) {
        self.resize_output_image(width, height);
    }

    fn resource_requirements(&self) -> PipelineResourceDesc {
        PipelineResourceDesc {
            vertex_buffer_size: 0,
            index_buffer_size: 0,
            texture_count: 1,
            needs_depth_attachment: false,
            needs_offscreen_target: false,
            push_constant_size: 40,
            uniform_buffer_size: 0,
        }
    }

    fn prepare(&mut self, ctx: &RenderContext, _resources: &mut PipelineResources) {
        let instances = scene::instances(ctx);
        let changed = self.instances.as_ref() != Some(&instances);
        let data = changed.then(|| TraceScene::build(&instances));
        if let Some(data) = &data {
            self.has_geometry = !data.bvh.nodes.is_empty();
            self.emissive_count = data.emitters.len() as u32;
            self.instances = Some(instances);
        }
        let environment = Environment::new(ctx, self.has_geometry);
        let camera = scene::camera(ctx);
        if changed || self.environment.as_ref() != Some(&environment) {
            self.upload_scene(data.as_ref(), &environment);
            self.environment = Some(environment);
            self.reset_accumulation();
        }
        if self.camera != camera {
            self.camera = camera;
            self.reset_accumulation();
        }
    }

    fn record(
        &mut self,
        ctx: &RenderContext,
        _resources: &PipelineResources,
        cmd_buffer: vk::CommandBuffer,
    ) -> RenderPassOutput {
        let width = ctx.viewport_extent.width;
        let height = ctx.viewport_extent.height;
        let extent = vk::Extent2D { width, height };

        // 1. Pipeline barrier: HOST_WRITE → COMPUTE_READ
        let host_to_compute_barrier = vk::MemoryBarrier {
            src_access_mask: vk::AccessFlags::HOST_WRITE,
            dst_access_mask: vk::AccessFlags::SHADER_READ,
            ..Default::default()
        };

        // 2. Pipeline barrier: output image → GENERAL layout
        // 使用first_frame标记而非frame_index：resize后output_image从UNDEFINED开始，
        // 采样重置不改变实际布局。
        let image_old_layout = if self.first_frame {
            vk::ImageLayout::UNDEFINED
        } else {
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        };
        let image_src_stage = if self.first_frame {
            vk::PipelineStageFlags::TOP_OF_PIPE
        } else {
            vk::PipelineStageFlags::FRAGMENT_SHADER
        };
        let image_src_access = if self.first_frame {
            vk::AccessFlags::empty()
        } else {
            vk::AccessFlags::SHADER_READ
        };

        // accumulation image: 首帧从UNDEFINED→GENERAL，后续帧保持GENERAL
        let accum_old_layout = if self.first_frame {
            vk::ImageLayout::UNDEFINED
        } else {
            vk::ImageLayout::GENERAL
        };
        let accum_src_access = if self.first_frame {
            vk::AccessFlags::empty()
        } else {
            vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ
        };

        let output_image_barrier = vk::ImageMemoryBarrier {
            old_layout: image_old_layout,
            new_layout: vk::ImageLayout::GENERAL,
            src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            image: self.output_image,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            src_access_mask: image_src_access,
            dst_access_mask: vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ,
            ..Default::default()
        };

        let accumulation_image_barrier = vk::ImageMemoryBarrier {
            old_layout: accum_old_layout,
            new_layout: vk::ImageLayout::GENERAL,
            src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
            image: self.accumulation_image,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            src_access_mask: accum_src_access,
            dst_access_mask: vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ,
            ..Default::default()
        };

        unsafe {
            // HOST→COMPUTE barrier + output image + accumulation image layout transition
            self.device.cmd_pipeline_barrier(
                cmd_buffer,
                vk::PipelineStageFlags::HOST
                    | image_src_stage
                    | vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[host_to_compute_barrier],
                &[],
                &[output_image_barrier, accumulation_image_barrier],
            );

            // 3. Bind compute pipeline — 使用COMPUTE bind point
            self.device.cmd_bind_pipeline(
                cmd_buffer,
                vk::PipelineBindPoint::COMPUTE,
                self.compute_pipeline,
            );

            // 4. Bind descriptor sets (scene set 0 + output set 2)
            self.device.cmd_bind_descriptor_sets(
                cmd_buffer,
                vk::PipelineBindPoint::COMPUTE,
                self.compute_pipeline_layout,
                0,
                &[self.scene_descriptor_set],
                &[],
            );
            self.device.cmd_bind_descriptor_sets(
                cmd_buffer,
                vk::PipelineBindPoint::COMPUTE,
                self.compute_pipeline_layout,
                2,
                &[self.output_descriptor_set],
                &[],
            );

            // 5. Push constants: 40 bytes
            let push_data = RayTracePushConstant {
                emissive_count: self.emissive_count as f32,
                frame_index: self.frame_index as f32,
                ..self.camera
            };
            self.device.cmd_push_constants(
                cmd_buffer,
                self.compute_pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&[push_data]),
            );

            // 6. cmd_dispatch — 每个workgroup处理8×8像素
            let dispatch_x = (width + 7) / 8;
            let dispatch_y = (height + 7) / 8;
            self.device
                .cmd_dispatch(cmd_buffer, dispatch_x, dispatch_y, 1);

            // 7. Pipeline barrier: COMPUTE_WRITE → FRAGMENT_READ
            let compute_to_fragment_barrier = vk::MemoryBarrier {
                src_access_mask: vk::AccessFlags::SHADER_WRITE,
                dst_access_mask: vk::AccessFlags::SHADER_READ,
                ..Default::default()
            };

            let output_to_shader_read_barrier = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::GENERAL,
                new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: self.output_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: vk::AccessFlags::SHADER_WRITE,
                dst_access_mask: vk::AccessFlags::SHADER_READ,
                ..Default::default()
            };

            // accumulation image保持GENERAL layout — compute shader每帧读写它
            let accumulation_barrier = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::GENERAL,
                new_layout: vk::ImageLayout::GENERAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: self.accumulation_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ,
                dst_access_mask: vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ,
                ..Default::default()
            };

            self.device.cmd_pipeline_barrier(
                cmd_buffer,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::FRAGMENT_SHADER | vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[compute_to_fragment_barrier],
                &[],
                &[output_to_shader_read_barrier, accumulation_barrier],
            );
        }

        // 8. 重置first_frame标记（output_image已成功从UNDEFINED→GENERAL→SHADER_READ_ONLY）
        self.first_frame = false;

        // 9. 递增frame_index（帧累积降噪）
        self.frame_index = self.frame_index.saturating_add(1);

        // 9. 返回RenderPassOutput
        RenderPassOutput {
            color_image: self.output_image,
            color_image_view: self.output_image_view,
            extent,
            descriptor_set: self.preview_descriptor_set,
        }
    }

    fn post_process(
        &mut self,
        _ctx: &RenderContext,
        _resources: &PipelineResources,
        input: &RenderPassOutput,
        _cmd_buffer: vk::CommandBuffer,
    ) -> RenderPassOutput {
        input.clone()
    }

    fn composite(
        &mut self,
        _ctx: &RenderContext,
        _output: &RenderPassOutput,
        _cmd_buffer: vk::CommandBuffer,
    ) -> Option<vk::DescriptorSet> {
        Some(self.preview_descriptor_set)
    }

    // cleanup使用默认实现（空操作）
}
#[cfg(test)]
mod tests;
