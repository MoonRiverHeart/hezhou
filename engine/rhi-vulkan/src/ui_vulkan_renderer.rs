use ash::vk::{self, Handle};
use ash::khr::surface::Instance as SurfaceLoader;
use ash::khr::swapchain::Device as SwapchainLoader;
use glfw::{Glfw, PWindow, GlfwReceiver, WindowEvent, WindowMode, Action, Key};
use std::ffi::CString;


use std::collections::HashMap;
use hezhou_ui::{UISystem, UIInputHandler, Panel, Button, Label, TextEdit, Layout, Widget, Style, Color, TextStyle, ffi::WidgetTreeHandle, ffi::ui_set_primary_button_id};
use hezhou_platform::{MouseAction, MouseEvent, MouseButton, CharEvent, KeyEvent, KeyAction, KeyModifiers, KeyCode, convert_glfw_key};
use hezhou_dfx::{DfxSystem, LogLevel, dfx_debug};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use hezhou_core::asset_library::MeshType;
use crate::primitive_meshes::{self, MeshRange};
use crate::pbr_forward::{
    camera_projection_matrix, camera_view_matrix, MeshDraw, PbrDrawItem,
    PbrTextureBinding, LEGACY_FAR, LEGACY_FOV_DEGREES, LEGACY_NEAR,
};
use crate::skinned_mesh::{
    identity_palette_bytes, validate_palette_bytes, SkinnedMeshRegistry, SkinnedMeshUpload,
    MAX_PALETTE_BYTES, MAX_PALETTE_JOINTS,
};


mod game_pass;
mod ui_pass;
use hezhou_ui::render_plan::{UiRenderPlan, UiVertex};

pub struct CachedGlyph {
    x: f32,
    y: f32,
    w: usize,
    h: usize,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
}

pub struct GlyphCache {
    glyphs: HashMap<String, Vec<CachedGlyph>>,
}

impl GlyphCache {
    pub fn new() -> Self {
        Self {
            glyphs: HashMap::new(),
        }
    }
    
    pub fn get(&self, text: &str) -> Option<&Vec<CachedGlyph>> {
        self.glyphs.get(text)
    }
    
    pub fn insert(&mut self, text: String, glyphs: Vec<CachedGlyph>) {
        self.glyphs.insert(text, glyphs);
    }
}

impl Default for GlyphCache {
    fn default() -> Self {
        Self::new()
    }
}

use hezhou_render_pipeline::{scene_draw, CustomMeshInfo, TextureCacheEntry};

/// 真实上传蒙皮网格的 GPU 资源（每实体）
struct SkinnedMeshGpu {
    /// 顶点 buffer（host visible，64B stride）
    vertex_buffer: vk::Buffer,
    /// 顶点 buffer memory
    vertex_memory: vk::DeviceMemory,
    /// 索引 buffer（u32）
    index_buffer: vk::Buffer,
    /// 索引 buffer memory
    index_memory: vk::DeviceMemory,
    /// palette buffer（固定 16KB，HOST_VISIBLE|HOST_COHERENT）
    palette_buffer: vk::Buffer,
    /// palette buffer memory
    palette_memory: vk::DeviceMemory,
    /// 索引数量
    index_count: u32,
    /// 顶点数量
    vertex_count: u32,
}

// Hezhou 和 Luma 的主题值已经是 sRGB。优先选择 UNORM，避免交换链
// 在写入时再次做线性到 sRGB 的转换，导致控件对比度下降。
fn ui_surface_format(formats: &[vk::SurfaceFormatKHR]) -> Option<vk::SurfaceFormatKHR> {
    formats.iter().find(|f| {
        f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            && matches!(f.format, vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM)
    }).or_else(|| formats.first()).copied()
}

fn ui_swapchain_usage(caps: &vk::SurfaceCapabilitiesKHR) -> vk::ImageUsageFlags {
    vk::ImageUsageFlags::COLOR_ATTACHMENT
        | (caps.supported_usage_flags & vk::ImageUsageFlags::TRANSFER_SRC)
}

fn screenshot_rgba(format: vk::Format, bytes: &mut [u8]) {
    if matches!(format, vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB) {
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
    }
}

pub struct UIVulkanRenderer {
    glfw: Glfw,
    window: PWindow,
    event_receiver: GlfwReceiver<(f64, WindowEvent)>,
    instance: ash::Instance,
    device: ash::Device,
    queue: vk::Queue,
    command_pool: vk::CommandPool,
    render_pass: vk::RenderPass,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    swapchain_images: Vec<vk::Image>,
    swapchain_image_views: Vec<vk::ImageView>,
    framebuffers: Vec<vk::Framebuffer>,
    command_buffers: Vec<vk::CommandBuffer>,
    image_available_semaphores: Vec<vk::Semaphore>,
    render_finished_semaphores: Vec<vk::Semaphore>,
    in_flight_fences: Vec<vk::Fence>,
    current_frame: usize,
    extent: vk::Extent2D,
    surface_loader: SurfaceLoader,
    swapchain_loader: SwapchainLoader,
    vertex_buffers: [vk::Buffer; 2],
    vertex_buffer_memories: [vk::DeviceMemory; 2],
    font_texture: vk::Image,
    font_texture_memory: vk::DeviceMemory,
    font_texture_view: vk::ImageView,
    font_sampler: vk::Sampler,
    descriptor_set_layout: vk::DescriptorSetLayout,
    descriptor_pool: vk::DescriptorPool,
    descriptor_set: vk::DescriptorSet,
    ui_system: Arc<Mutex<UISystem>>,
    input_handler: Arc<Mutex<UIInputHandler>>,
    dfx: Arc<Mutex<DfxSystem>>,
    frame_count: u64,
    button_id: u64,
    space_pressed: bool,
    s_pressed: bool,
    p_pressed: bool,  // P键 — 截取预览窗画面
    // Player 键盘持续按键状态（process_events 中维护，Player host 每帧查询）
    key_state: crate::key_state::KeyState,
    ui_plan: UiRenderPlan,
    atlas_revision: Option<u64>,
    button_clicked: Arc<AtomicBool>,
    needs_resize: bool,
    new_extent: vk::Extent2D,
    pending_offscreen_resize: Option<vk::Extent2D>,  // Deferred FBO recreation to avoid mid-frame device_wait_idle
    swapchain_format: vk::Format,
    swapchain_color_space: vk::ColorSpaceKHR,
    swapchain_usage: vk::ImageUsageFlags,
    physical_device: vk::PhysicalDevice,
    first_frame: bool,  // Track first frame for correct image layout transitions
    triangle_angle: f32,
    last_frame_time: f64,
    content_scale: f32,
    
    // Game preview rendering (offscreen + FXAA)
    game_render_pass: vk::RenderPass,
    sky_pipeline: vk::Pipeline,
    sky_pipeline_layout: vk::PipelineLayout,
    game_pipeline: vk::Pipeline,
    game_pipeline_layout: vk::PipelineLayout,
    texture_descriptor_set_layout: vk::DescriptorSetLayout,
    texture_descriptor_pool: vk::DescriptorPool,
    default_texture_descriptor_set: vk::DescriptorSet,
    default_texture_image: vk::Image,
    default_texture_memory: vk::DeviceMemory,
    default_texture_view: vk::ImageView,
    default_texture_sampler: vk::Sampler,
    outline_pipeline: vk::Pipeline,  // for rendering selection outline
    offscreen_image: vk::Image,
    offscreen_image_memory: vk::DeviceMemory,
    offscreen_image_view: vk::ImageView,
    offscreen_framebuffer: vk::Framebuffer,
    offscreen_extent: vk::Extent2D,
    offscreen_format: vk::Format,
    depth_image: vk::Image,
    depth_image_memory: vk::DeviceMemory,
    depth_image_view: vk::ImageView,
    
    // FXAA output (offscreen image after FXAA processing)
    offscreen_fxaa_image: vk::Image,
    offscreen_fxaa_image_memory: vk::DeviceMemory,
    offscreen_fxaa_image_view: vk::ImageView,
    offscreen_fxaa_framebuffer: vk::Framebuffer,
    
    // Preview texture descriptor (for UI to sample FXAA output)
    preview_descriptor_set: vk::DescriptorSet,
    raster_preview_descriptor_set: vk::DescriptorSet,
    preview_sampler: vk::Sampler,
    
    // FXAA post-processing
    fxaa_pipeline: vk::Pipeline,
    fxaa_pipeline_layout: vk::PipelineLayout,
    fxaa_descriptor_set_layout: vk::DescriptorSetLayout,
    fxaa_descriptor_pool: vk::DescriptorPool,
    fxaa_descriptor_set: vk::DescriptorSet,
    fxaa_sampler: vk::Sampler,
    
    // Camera parameters
    camera_yaw: f32,
    camera_pitch: f32,
    camera_x: f32,
    camera_y: f32,
    camera_z: f32,
    
    // Game state: 0=Editing, 1=Running, 2=Paused
    game_state: i32,
    
    // Entity transforms for rendering (simple: single cube for now)
    entity_position: [f32; 3],
    entity_rotation: [f32; 4],  // quaternion (x, y, z, w)
    entity_scale: [f32; 3],
    entity_angle: f32,  // rotation angle in degrees (for simple rotation)
    
    // Selection highlight
    selected_entity_id: u64,
    is_entity_selected: bool,
    highlight_color: [f32; 4],  // RGBA (orange: 1.0, 0.6, 0.3, 1.0)
    
    // Game mesh buffer (separate from UI vertex buffer)
    game_mesh_buffer: vk::Buffer,
    game_mesh_buffer_memory: vk::DeviceMemory,
    primitive_ranges: HashMap<MeshType, MeshRange>,
    
    // 动态mesh管理（自定义OBJ模型）
    custom_meshes: HashMap<String, CustomMeshInfo>,
    texture_cache: HashMap<String, TextureCacheEntry>,
    // 动态数据脏标记 — custom_meshes/texture_cache变更时设为true，
    // 仅在flag=true时重建管线同步HashMap，避免每帧无意义克隆
    dirty_dynamic_data: bool,
    game_index_buffer: vk::Buffer,
    game_index_buffer_memory: vk::DeviceMemory,
    
    // Scene pointer for multi-entity rendering
    scene_ptr: Option<*mut hezhou_core::Scene>,
    
    // 首帧或宿主显式启用时创建，统一管理游戏预览。
    pipeline_registry: Option<hezhou_render_pipeline::PipelineRegistry>,
    gizmo_vertex_buffer: Option<vk::Buffer>,
    gizmo_vertex_memory: Option<vk::DeviceMemory>,
    gizmo_visible: bool,
    gizmo_position: [f32; 3],
    sky_enabled: bool,
    sky_top: [f32; 3],
    sky_bottom: [f32; 3],
    
    // 0.2 渲染设置（PBR / Shadow Map / Tonemap / Bloom / 质量档）
    // 默认值 = legacy Blinn-Phong 路径（不改变 0.1 视觉），编辑器通过
    // set_render_quality_preset / set_render_settings 选择质量档
    render_settings: hezhou_render_pipeline::RenderSettings,
    // 每实体 PBR 材质覆盖（EntityId → 材质 + 可选纹理路径），无覆盖回退 render_settings.default_material
    pbr_material_overrides: hezhou_render_pipeline::PbrMaterialOverrides,

    // 0.2 PBR/Shadow/Post 实际绘制通道（仅 PBR 质量档创建；默认 None 走 legacy）
    pbr_forward: Option<crate::pbr_forward::PbrForwardPass>,
    pbr_skinned: Option<crate::pbr_forward::SkinnedPipelineState>,
    // 延迟到 cleanup 销毁的旧 PBR 通道（运行期销毁 Vulkan 资源会触发驱动 HEAP_CORRUPTION）
    retired_pbr: Vec<(
        crate::pbr_forward::PbrForwardPass,
        Option<crate::pbr_forward::SkinnedPipelineState>,
    )>,

    // === 0.2 真实蒙皮网格上传（task-28） ===
    // CPU 侧 EntityId → SkinnedMeshUpload 注册表
    skinned_meshes: SkinnedMeshRegistry,
    // EntityId → GPU buffer（顶点/索引/palette）
    skinned_gpu: HashMap<hezhou_core::ecs::EntityId, SkinnedMeshGpu>,
    // EntityId → 最近一次上传的 palette 字节（调试/重传保留用）
    skinned_palette_bytes: HashMap<hezhou_core::ecs::EntityId, Vec<u8>>,
    // 延迟到 cleanup 销毁的蒙皮 buffer（避免运行期销毁 Vulkan 资源）
    retired_skinned_buffers: Vec<(vk::Buffer, vk::DeviceMemory)>,
    
    // 截图源图像 — 记录当前帧实际渲染结果的image和extent
    // rasterization模式: offscreen_image(经FXAA后)
    // ray_tracing模式: RayTracePipeline.output_image
    screenshot_source_image: vk::Image,
    screenshot_source_extent: vk::Extent2D,
    
    // 延迟销毁列表 — resize时不能立即销毁的Vulkan资源（framebuffer等）
    // GPU可能还在使用旧帧的command buffer引用这些资源，必须延迟到确认GPU空闲后再销毁
    // 每项记录(退役帧号, handle) — 只销毁帧号 >= 当前帧-DEFERRED_DESTROY_FRAMES 的资源
    deferred_destroy_framebuffers: Vec<(u64, vk::Framebuffer)>,
    deferred_destroy_image_views: Vec<(u64, vk::ImageView)>,
    deferred_destroy_images: Vec<(u64, vk::Image)>,
    deferred_destroy_memories: Vec<(u64, vk::DeviceMemory)>,
    
    // 帧计数器 — 用于延迟销毁的帧号判断
    frame_counter: u64,
    
    // Light UBO (directional light data for fragment shader)
    light_ubo: vk::Buffer,
    light_ubo_memory: vk::DeviceMemory,
    light_descriptor_set_layout: vk::DescriptorSetLayout,
    light_descriptor_pool: vk::DescriptorPool,
    light_descriptor_set: vk::DescriptorSet,
}

impl UIVulkanRenderer {
    pub fn new(width: u32, height: u32, title: &str) -> Result<Self, String> {
        let dfx = Arc::new(Mutex::new(DfxSystem::new()));
        let logger = dfx.lock().get_logger();
        
        logger.lock().log(LogLevel::Info, "Vulkan", &format!("Creating window {}x{}", width, height), file!(), line!());
        
        unsafe {
            let mut glfw = glfw::init(glfw::fail_on_errors)
                .map_err(|e| format!("GLFW init failed: {}", e))?;
            
            glfw.window_hint(glfw::WindowHint::ClientApi(glfw::ClientApiHint::NoApi));
            
            let (mut window, event_receiver) = glfw
                .create_window(width, height, title, WindowMode::Windowed)
                .expect("Failed to create GLFW window");
            
            window.set_all_polling(true);
            
            let (scale_x, scale_y) = window.get_content_scale();
            let content_scale = scale_x;
            logger.lock().log(LogLevel::Info, "Vulkan", &format!("Content scale: {} (DPI: {})", content_scale, content_scale * 96.0), file!(), line!());
            
            logger.lock().log(LogLevel::Info, "Vulkan", &format!("Window created {}x{}", width, height), file!(), line!());
            
            let entry = ash::Entry::load().map_err(|e| format!("Failed to load Vulkan: {}", e))?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Instance created", file!(), line!());
            
            let app_name = CString::new(title).unwrap();
            let app_info = vk::ApplicationInfo {
                p_application_name: app_name.as_ptr(),
                application_version: 1,
                p_engine_name: c"Hezhou UI".as_ptr(),
                engine_version: 1,
                api_version: vk::API_VERSION_1_2,
                ..Default::default()
            };
            
            let glfw_extensions = glfw.get_required_instance_extensions()
                .expect("Failed to get extensions");
            let mut extension_names: Vec<CString> = glfw_extensions
                .iter()
                .map(|s| CString::new(s.as_str()).expect("Invalid extension"))
                .collect();
            let extensions: Vec<*const i8> = extension_names.iter().map(|s| s.as_ptr()).collect();
            
            let instance = entry.create_instance(&vk::InstanceCreateInfo {
                p_application_info: &app_info,
                pp_enabled_extension_names: extensions.as_ptr(),
                enabled_extension_count: extensions.len() as u32,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create instance: {}", e))?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Instance created", file!(), line!());
            
            let surface_loader = SurfaceLoader::new(&entry, &instance);
            
            let mut surface: vk::SurfaceKHR = vk::SurfaceKHR::null();
            let result = window.create_window_surface(
                instance.handle().as_raw() as glfw::ffi::VkInstance,
                std::ptr::null(),
                &mut surface as *mut vk::SurfaceKHR as *mut glfw::ffi::VkSurfaceKHR,
            );
            if result != 0 {
                return Err(format!("Failed to create surface: {}", result));
            }
            
            let physical_devices = instance.enumerate_physical_devices()
                .map_err(|e| format!("Failed to enumerate devices: {}", e))?;
            let physical_device = physical_devices[0];
            
            // Log physical device limits — critical for push constant sizing
            let device_props = instance.get_physical_device_properties(physical_device);
            let dev_name = unsafe { std::ffi::CStr::from_ptr(device_props.device_name.as_ptr()) }
                .to_string_lossy().to_string();
            logger.lock().log(LogLevel::Info, "Vulkan", 
                &format!("Physical device: {}", dev_name),
                file!(), line!());
            
            
            let queue_families = instance.get_physical_device_queue_family_properties(physical_device);
            let graphics_queue_family = queue_families.iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .unwrap() as u32;
            
            let queue_priority = 1.0f32;
            let device = instance.create_device(physical_device, &vk::DeviceCreateInfo {
                p_queue_create_infos: &vk::DeviceQueueCreateInfo {
                    queue_family_index: graphics_queue_family,
                    queue_count: 1,
                    p_queue_priorities: &queue_priority,
                    ..Default::default()
                },
                queue_create_info_count: 1,
                pp_enabled_extension_names: &[vk::KHR_SWAPCHAIN_NAME.as_ptr()] as *const _,
                enabled_extension_count: 1,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create device: {}", e))?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Device created", file!(), line!());
            
            let queue = device.get_device_queue(graphics_queue_family, 0);
            let swapchain_loader = SwapchainLoader::new(&instance, &device);
            
            let surface_formats = surface_loader.get_physical_device_surface_formats(physical_device, surface)
                .map_err(|e| format!("Failed to get surface formats: {}", e))?;
            let vk::SurfaceFormatKHR { format, color_space } = ui_surface_format(&surface_formats)
                .ok_or_else(|| "当前设备没有可用的交换链格式".to_string())?;
            
            let surface_caps = surface_loader.get_physical_device_surface_capabilities(physical_device, surface)
                .map_err(|e| format!("Failed to get surface caps: {}", e))?;
            
            let extent = if surface_caps.current_extent.width != u32::MAX {
                surface_caps.current_extent
            } else {
                vk::Extent2D { width, height }
            };
            
            let swapchain = swapchain_loader.create_swapchain(&vk::SwapchainCreateInfoKHR {
                surface,
                min_image_count: 2,
                image_format: format,
                image_color_space: color_space,
                image_extent: extent,
                image_array_layers: 1,
                image_usage: ui_swapchain_usage(&surface_caps),
                image_sharing_mode: vk::SharingMode::EXCLUSIVE,
                pre_transform: surface_caps.current_transform,
                composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
                present_mode: vk::PresentModeKHR::FIFO,
                clipped: vk::TRUE,
                old_swapchain: vk::SwapchainKHR::null(),
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create swapchain: {}", e))?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", &format!("Swapchain created {}x{}", extent.width, extent.height), file!(), line!());
            
            let swapchain_images = swapchain_loader.get_swapchain_images(swapchain)
                .map_err(|e| format!("Failed to get swapchain images: {}", e))?;
            
            let swapchain_image_views: Vec<vk::ImageView> = swapchain_images.iter()
                .map(|image| {
                    device.create_image_view(&vk::ImageViewCreateInfo {
                        image: *image,
                        view_type: vk::ImageViewType::TYPE_2D,
                        format,
                        subresource_range: vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        ..Default::default()
                    }, None)
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Failed to create image views: {}", e))?;
            
            let render_pass = device.create_render_pass(&vk::RenderPassCreateInfo {
                attachment_count: 1,
                p_attachments: &vk::AttachmentDescription {
                    format,
                    samples: vk::SampleCountFlags::TYPE_1,
                    load_op: vk::AttachmentLoadOp::CLEAR,
                    store_op: vk::AttachmentStoreOp::STORE,
                    stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
                    stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
                    initial_layout: vk::ImageLayout::UNDEFINED,
                    final_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                    ..Default::default()
                },
                subpass_count: 1,
                p_subpasses: &vk::SubpassDescription {
                    pipeline_bind_point: vk::PipelineBindPoint::GRAPHICS,
                    color_attachment_count: 1,
                    p_color_attachments: &vk::AttachmentReference {
                        attachment: 0,
                        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    },
                    ..Default::default()
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create render pass: {}", e))?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Render pass created", file!(), line!());
            
            let framebuffers: Vec<vk::Framebuffer> = swapchain_image_views.iter()
                .map(|view| {
                    device.create_framebuffer(&vk::FramebufferCreateInfo {
                        render_pass,
                        attachment_count: 1,
                        p_attachments: view,
                        width: extent.width,
                        height: extent.height,
                        layers: 1,
                        ..Default::default()
                    }, None)
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Failed to create framebuffers: {}", e))?;
            
            let vert_shader = Self::create_shader_module(&device, include_bytes!("../../shaders/ui/ui.vert.spv"))?;
            let frag_shader = Self::create_shader_module(&device, include_bytes!("../../shaders/ui/ui.frag.spv"))?;
            
            let main_name = CString::new("main").unwrap();
            
            let descriptor_set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo {
                binding_count: 1,
                p_bindings: &vk::DescriptorSetLayoutBinding {
                    binding: 0,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptor_count: 1,
                    stage_flags: vk::ShaderStageFlags::FRAGMENT,
                    p_immutable_samplers: std::ptr::null(),
                    ..Default::default()
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create descriptor set layout: {}", e))?;
            
            let descriptor_pool = device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo {
                max_sets: 2,
                pool_size_count: 1,
                p_pool_sizes: &vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptor_count: 2,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create descriptor pool: {}", e))?;
            
            let descriptor_set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate descriptor set: {}", e))?[0];
            
            let (font_texture, font_texture_memory) = Self::create_font_texture(&instance, &device, physical_device)?;
            
            let font_texture_view = device.create_image_view(&vk::ImageViewCreateInfo {
                image: font_texture,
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
            }, None).map_err(|e| format!("Failed to create font texture view: {}", e))?;
            
            let font_sampler = device.create_sampler(&vk::SamplerCreateInfo {
                mag_filter: vk::Filter::LINEAR,
                min_filter: vk::Filter::LINEAR,
                address_mode_u: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_v: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_w: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                mip_lod_bias: 0.0,
                max_anisotropy: 1.0,
                compare_op: vk::CompareOp::NEVER,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
                unnormalized_coordinates: 0,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create font sampler: {}", e))?;
            
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        sampler: font_sampler,
                        image_view: font_texture_view,
                        image_layout: vk::ImageLayout::GENERAL,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            let pipeline_layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo {
                set_layout_count: 1,
                p_set_layouts: &descriptor_set_layout,
                push_constant_range_count: 1,
                p_push_constant_ranges: &vk::PushConstantRange {
                    stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    offset: 0,
                    size: 24,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create pipeline layout: {}", e))?;
            
            let pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), &[vk::GraphicsPipelineCreateInfo {
                stage_count: 2,
                p_stages: &[
                    vk::PipelineShaderStageCreateInfo {
                        stage: vk::ShaderStageFlags::VERTEX,
                        module: vert_shader,
                        p_name: main_name.as_ptr(),
                        ..Default::default()
                    },
                    vk::PipelineShaderStageCreateInfo {
                        stage: vk::ShaderStageFlags::FRAGMENT,
                        module: frag_shader,
                        p_name: main_name.as_ptr(),
                        ..Default::default()
                    },
                ] as *const _,
                p_vertex_input_state: &vk::PipelineVertexInputStateCreateInfo {
                    vertex_binding_description_count: 1,
                    p_vertex_binding_descriptions: &vk::VertexInputBindingDescription {
                        binding: 0,
                        stride: std::mem::size_of::<UiVertex>() as u32,
                        input_rate: vk::VertexInputRate::VERTEX,
                    },
                    vertex_attribute_description_count: 3,
                    p_vertex_attribute_descriptions: &[
                        vk::VertexInputAttributeDescription {
                            binding: 0,
                            location: 0,
                            format: vk::Format::R32G32_SFLOAT,
                            offset: 0,
                        },
                        vk::VertexInputAttributeDescription {
                            binding: 0,
                            location: 1,
                            format: vk::Format::R32G32B32A32_SFLOAT,
                            offset: 8,
                        },
                        vk::VertexInputAttributeDescription {
                            binding: 0,
                            location: 2,
                            format: vk::Format::R32G32_SFLOAT,
                            offset: 24,
                        },
                    ] as *const _,
                    ..Default::default()
                },
p_input_assembly_state: &vk::PipelineInputAssemblyStateCreateInfo {
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        primitive_restart_enable: vk::FALSE,
                        ..Default::default()
                    },
p_viewport_state: &vk::PipelineViewportStateCreateInfo {
                        viewport_count: 1,
                        scissor_count: 1,
                        ..Default::default()
                    },
p_rasterization_state: &vk::PipelineRasterizationStateCreateInfo {
                        polygon_mode: vk::PolygonMode::FILL,
                        cull_mode: vk::CullModeFlags::NONE,
                        front_face: vk::FrontFace::CLOCKWISE,
                        line_width: 1.0,
                        ..Default::default()
                    },
                    p_depth_stencil_state: &vk::PipelineDepthStencilStateCreateInfo {
                        depth_test_enable: vk::FALSE,  // UI render pass没有depth attachment，启用depth test是Vulkan验证错误(VUID-04864)和未定义行为
                        depth_write_enable: vk::FALSE,  // 2D UI不需要depth write，用painter's algorithm(绘制顺序)处理重叠
                        depth_compare_op: vk::CompareOp::NEVER,  // depth_test=FALSE时compare op无意义，设NEVER明确
                        depth_bounds_test_enable: vk::FALSE,
                        stencil_test_enable: vk::FALSE,
                        min_depth_bounds: 0.0,
                        max_depth_bounds: 1.0,
                        ..Default::default()
                    },
p_multisample_state: &vk::PipelineMultisampleStateCreateInfo {
                        rasterization_samples: vk::SampleCountFlags::TYPE_1,
                        ..Default::default()
                    },
                    p_color_blend_state: &vk::PipelineColorBlendStateCreateInfo {
                    logic_op_enable: vk::FALSE,
                    attachment_count: 1,
                    p_attachments: &vk::PipelineColorBlendAttachmentState {
                        color_write_mask: vk::ColorComponentFlags::RGBA,
                        blend_enable: vk::TRUE,
                        src_color_blend_factor: vk::BlendFactor::SRC_ALPHA,
                        dst_color_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
                        color_blend_op: vk::BlendOp::ADD,
                        src_alpha_blend_factor: vk::BlendFactor::ONE,
                        dst_alpha_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
                        alpha_blend_op: vk::BlendOp::ADD,
                    },
                    ..Default::default()
                },
                p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
                    dynamic_state_count: 2,
                    p_dynamic_states: &[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR] as *const _,
                    ..Default::default()
                },
                layout: pipeline_layout,
                render_pass,
                subpass: 0,
                ..Default::default()
            }], None)
                .map_err(|(_, e)| format!("Failed to create pipeline: {}", e))?[0];
            
            device.destroy_shader_module(vert_shader, None);
            device.destroy_shader_module(frag_shader, None);
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Pipeline created", file!(), line!());
            
            let command_pool = device.create_command_pool(&vk::CommandPoolCreateInfo {
                flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create command pool: {}", e))?;
            
            // === Game Preview Rendering Setup ===
            logger.lock().log(LogLevel::Info, "Vulkan", "Creating game preview resources...", file!(), line!());
            
            // Offscreen image for game preview (use fixed size 512x512)
            let offscreen_extent = vk::Extent2D { width: 512, height: 512 };
            let offscreen_format = vk::Format::R8G8B8A8_UNORM;
            
            let (offscreen_image, offscreen_image_memory) = Self::create_offscreen_image(
                &instance, &device, physical_device, offscreen_extent, offscreen_format
            )?;
            
            let offscreen_image_view = device.create_image_view(&vk::ImageViewCreateInfo {
                image: offscreen_image,
                view_type: vk::ImageViewType::TYPE_2D,
                format: offscreen_format,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create offscreen image view: {}", e))?;
            
            // Game render pass (render to offscreen)
            // initialLayout=COLOR_ATTACHMENT_OPTIMAL because we use explicit begin barriers
            // to transition from UNDEFINED/SHADER_READ_ONLY to COLOR_ATTACHMENT before render pass.
            // This prevents the render pass from doing an implicit begin transition that
            // conflicts with our explicit barriers (VUID-01197 fix).
            // Subpass dependencies ensure the implicit end transition (COLOR_ATTACHMENT →
            // SHADER_READ_ONLY, per finalLayout) is properly synchronized.
            let game_subpass_dependencies = [
                // External → Subpass 0: wait for previous shader reads before writing color
                vk::SubpassDependency {
                    src_subpass: vk::SUBPASS_EXTERNAL,
                    dst_subpass: 0,
                    src_stage_mask: vk::PipelineStageFlags::FRAGMENT_SHADER | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
                    dst_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
                    src_access_mask: vk::AccessFlags::SHADER_READ | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ,
                    dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                    dependency_flags: vk::DependencyFlags::empty(),
                    ..Default::default()
                },
                // Subpass 0 → External: make color/depth output visible to subsequent shader reads
                vk::SubpassDependency {
                    src_subpass: 0,
                    dst_subpass: vk::SUBPASS_EXTERNAL,
                    src_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
                    dst_stage_mask: vk::PipelineStageFlags::FRAGMENT_SHADER,
                    src_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                    dst_access_mask: vk::AccessFlags::SHADER_READ,
                    dependency_flags: vk::DependencyFlags::empty(),
                    ..Default::default()
                },
            ];
            let game_render_pass = device.create_render_pass(&vk::RenderPassCreateInfo {
                attachment_count: 2,
                p_attachments: &[
                    // Color attachment
                    vk::AttachmentDescription {
                        format: offscreen_format,
                        samples: vk::SampleCountFlags::TYPE_1,
                        load_op: vk::AttachmentLoadOp::CLEAR,
                        store_op: vk::AttachmentStoreOp::STORE,
                        stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
                        stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
                        initial_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                        final_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        ..Default::default()
                    },
                    // Depth attachment (load_op=CLEAR allows initialLayout=UNDEFINED)
                    vk::AttachmentDescription {
                        format: vk::Format::D32_SFLOAT,
                        samples: vk::SampleCountFlags::TYPE_1,
                        load_op: vk::AttachmentLoadOp::CLEAR,
                        store_op: vk::AttachmentStoreOp::DONT_CARE,
                        stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
                        stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
                        initial_layout: vk::ImageLayout::UNDEFINED,
                        final_layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                        ..Default::default()
                    }
                ] as *const _,
                subpass_count: 1,
                p_subpasses: &vk::SubpassDescription {
                    pipeline_bind_point: vk::PipelineBindPoint::GRAPHICS,
                    color_attachment_count: 1,
                    p_color_attachments: &vk::AttachmentReference {
                        attachment: 0,
                        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    },
                    p_depth_stencil_attachment: &vk::AttachmentReference {
                        attachment: 1,
                        layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                    },
                    ..Default::default()
                },
                dependency_count: game_subpass_dependencies.len() as u32,
                p_dependencies: game_subpass_dependencies.as_ptr(),
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create game render pass: {}", e))?;

            let (sky_pipeline, sky_pipeline_layout) =
                Self::create_sky_pipeline(&device, game_render_pass)?;
            
            // Create depth image
            let (depth_image, depth_image_memory) = Self::create_depth_image(
                &instance, &device, physical_device, offscreen_extent
            ).map_err(|e| format!("Failed to create depth image: {}", e))?;
            
            let depth_image_view = device.create_image_view(&vk::ImageViewCreateInfo {
                image: depth_image,
                view_type: vk::ImageViewType::TYPE_2D,
                format: vk::Format::D32_SFLOAT,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::DEPTH,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create depth image view: {}", e))?;
            
            let offscreen_framebuffer = device.create_framebuffer(&vk::FramebufferCreateInfo {
                render_pass: game_render_pass,
                attachment_count: 2,
                p_attachments: &[offscreen_image_view, depth_image_view] as *const _,
                width: offscreen_extent.width,
                height: offscreen_extent.height,
                layers: 1,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create offscreen framebuffer: {}", e))?;
            
            // FXAA output image (same size/format as game offscreen)
            let (offscreen_fxaa_image, offscreen_fxaa_image_memory) = Self::create_offscreen_image(
                &instance, &device, physical_device, offscreen_extent, offscreen_format
            )?;
            
            let offscreen_fxaa_image_view = device.create_image_view(&vk::ImageViewCreateInfo {
                image: offscreen_fxaa_image,
                view_type: vk::ImageViewType::TYPE_2D,
                format: offscreen_format,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create FXAA offscreen image view: {}", e))?;
            
            // FXAA framebuffer (uses same game_render_pass with 2 attachments)
            let offscreen_fxaa_framebuffer = device.create_framebuffer(&vk::FramebufferCreateInfo {
                render_pass: game_render_pass,
                attachment_count: 2,
                p_attachments: &[offscreen_fxaa_image_view, depth_image_view] as *const _,
                width: offscreen_extent.width,
                height: offscreen_extent.height,
                layers: 1,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create FXAA framebuffer: {}", e))?;
            
            // Game pipeline (simple triangle shader, reuse rotation.vert/frag)
            let game_vert_code = include_bytes!("../../shaders/rotation.vert.spv");
            let game_frag_code = include_bytes!("../../shaders/rotation.frag.spv");
            
            let game_vert_shader = Self::create_shader_module(&device, game_vert_code)?;
            let game_frag_shader = Self::create_shader_module(&device, game_frag_code)?;
            
            // Light UBO descriptor set layout (for directional light data in fragment shader)
            let light_descriptor_set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo {
                binding_count: 1,
                p_bindings: &vk::DescriptorSetLayoutBinding {
                    binding: 0,
                    descriptor_type: vk::DescriptorType::UNIFORM_BUFFER,
                    descriptor_count: 1,
                    stage_flags: vk::ShaderStageFlags::FRAGMENT,
                    p_immutable_samplers: std::ptr::null(),
                    ..Default::default()
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create light descriptor set layout: {}", e))?;
            
            // Texture descriptor set layout (for combined image sampler in fragment shader)
            let texture_descriptor_set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo {
                binding_count: 1,
                p_bindings: &[
                    vk::DescriptorSetLayoutBinding {
                        binding: 0,
                        descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                        descriptor_count: 1,
                        stage_flags: vk::ShaderStageFlags::FRAGMENT,
                        p_immutable_samplers: std::ptr::null(),
                        ..Default::default()
                    },
                ] as *const _,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create texture descriptor set layout: {}", e))?;
            
            let game_pipeline_layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo {
                set_layout_count: 2,
                p_set_layouts: &[light_descriptor_set_layout, texture_descriptor_set_layout] as *const _,
                push_constant_range_count: 1,
                p_push_constant_ranges: &vk::PushConstantRange {
                    stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    offset: 0,
                    size: 144, // mat4(64) + outline_color(12) + is_selected(4) + viewport_size(8) + _pad(8) + camera_pos(12) + camera_yaw(4) + camera_pitch(4) + _pad(4) + has_texture(4) + specular_strength(4) + ambient_strength(4) + shininess(4) = 144
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create game pipeline layout: {}", e))?;
            
            // Main game pipeline (FILL mode)
            let game_pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), &[
                vk::GraphicsPipelineCreateInfo {
                    stage_count: 2,
                    p_stages: &[
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::VERTEX,
                            module: game_vert_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::FRAGMENT,
                            module: game_frag_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                    ] as *const _,
                    p_vertex_input_state: &vk::PipelineVertexInputStateCreateInfo {
                        vertex_binding_description_count: 1,
                        p_vertex_binding_descriptions: &[vk::VertexInputBindingDescription {
                            binding: 0,
                            stride: 32,  // sizeof(MeshVertex) = position(12) + normal(12) + uv(8)
                            input_rate: vk::VertexInputRate::VERTEX,
                        }] as *const _,
                        vertex_attribute_description_count: 3,
                        p_vertex_attribute_descriptions: &[
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 0,
                                format: vk::Format::R32G32B32_SFLOAT,
                                offset: 0,
                            },
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 1,
                                format: vk::Format::R32G32B32_SFLOAT,
                                offset: 12,
                            },
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 2,
                                format: vk::Format::R32G32_SFLOAT,
                                offset: 24,  // UV coordinates
                            },
                        ] as *const _,
                        ..Default::default()
                    },
                    p_input_assembly_state: &vk::PipelineInputAssemblyStateCreateInfo {
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        primitive_restart_enable: vk::FALSE,
                        ..Default::default()
                    },
                    p_viewport_state: &vk::PipelineViewportStateCreateInfo {
                        viewport_count: 1,
                        p_viewports: &vk::Viewport {
                            x: 0.0,
                            y: 0.0,
                            width: offscreen_extent.width as f32,
                            height: offscreen_extent.height as f32,
                            min_depth: 0.0,
                            max_depth: 1.0,
                        },
                        scissor_count: 1,
                        p_scissors: &vk::Rect2D {
                            offset: vk::Offset2D { x: 0, y: 0 },
                            extent: offscreen_extent,
                        },
                        ..Default::default()
                    },
                    p_rasterization_state: &vk::PipelineRasterizationStateCreateInfo {
                        polygon_mode: vk::PolygonMode::FILL,
                        cull_mode: vk::CullModeFlags::NONE,
                        front_face: vk::FrontFace::CLOCKWISE,
                        line_width: 1.0,
                        ..Default::default()
                    },
                    p_multisample_state: &vk::PipelineMultisampleStateCreateInfo {
                        rasterization_samples: vk::SampleCountFlags::TYPE_1,
                        ..Default::default()
                    },
                    p_depth_stencil_state: &vk::PipelineDepthStencilStateCreateInfo {
                        depth_test_enable: vk::TRUE,
                        depth_write_enable: vk::TRUE,
                        depth_compare_op: vk::CompareOp::LESS,
                        depth_bounds_test_enable: vk::FALSE,
                        stencil_test_enable: vk::FALSE,
                        ..Default::default()
                    },
                    p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
                        dynamic_state_count: 2,
                        p_dynamic_states: &[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR] as *const _,
                        ..Default::default()
                    },
                    p_color_blend_state: &vk::PipelineColorBlendStateCreateInfo {
                        logic_op_enable: vk::FALSE,
                        attachment_count: 1,
                        p_attachments: &vk::PipelineColorBlendAttachmentState {
                            blend_enable: vk::FALSE,
                            src_color_blend_factor: vk::BlendFactor::ONE,
                            dst_color_blend_factor: vk::BlendFactor::ZERO,
                            color_blend_op: vk::BlendOp::ADD,
                            src_alpha_blend_factor: vk::BlendFactor::ONE,
                            dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                            alpha_blend_op: vk::BlendOp::ADD,
                            color_write_mask: vk::ColorComponentFlags::R | vk::ColorComponentFlags::G | vk::ColorComponentFlags::B | vk::ColorComponentFlags::A,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    layout: game_pipeline_layout,
                    render_pass: game_render_pass,
                    subpass: 0,
                    ..Default::default()
                }
            ], None).map_err(|(_, e)| format!("Failed to create game pipeline: {}", e))?[0];
            
            device.destroy_shader_module(game_vert_shader, None);
            device.destroy_shader_module(game_frag_shader, None);
            
            // Outline pipeline (render back faces with orange color)
            let outline_vert_shader = Self::create_shader_module(&device, game_vert_code)?;
            let outline_frag_shader = Self::create_shader_module(&device, game_frag_code)?;
            
            let outline_pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), &[
                vk::GraphicsPipelineCreateInfo {
                    stage_count: 2,
                    p_stages: &[
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::VERTEX,
                            module: outline_vert_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::FRAGMENT,
                            module: outline_frag_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                    ] as *const _,
                    p_vertex_input_state: &vk::PipelineVertexInputStateCreateInfo {
                        vertex_binding_description_count: 1,
                        p_vertex_binding_descriptions: &[vk::VertexInputBindingDescription {
                            binding: 0,
                            stride: 32,  // sizeof(MeshVertex) = position(12) + normal(12) + uv(8)
                            input_rate: vk::VertexInputRate::VERTEX,
                        }] as *const _,
                        vertex_attribute_description_count: 3,
                        p_vertex_attribute_descriptions: &[
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 0,
                                format: vk::Format::R32G32B32_SFLOAT,
                                offset: 0,
                            },
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 1,
                                format: vk::Format::R32G32B32_SFLOAT,
                                offset: 12,
                            },
                            vk::VertexInputAttributeDescription {
                                binding: 0,
                                location: 2,
                                format: vk::Format::R32G32_SFLOAT,
                                offset: 24,  // UV coordinates
                            },
                        ] as *const _,
                        ..Default::default()
                    },
                    p_input_assembly_state: &vk::PipelineInputAssemblyStateCreateInfo {
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        primitive_restart_enable: vk::FALSE,
                        ..Default::default()
                    },
                    p_viewport_state: &vk::PipelineViewportStateCreateInfo {
                        viewport_count: 1,
                        p_viewports: &vk::Viewport {
                            x: 0.0,
                            y: 0.0,
                            width: offscreen_extent.width as f32,
                            height: offscreen_extent.height as f32,
                            min_depth: 0.0,
                            max_depth: 1.0,
                        },
                        scissor_count: 1,
                        p_scissors: &vk::Rect2D {
                            offset: vk::Offset2D { x: 0, y: 0 },
                            extent: offscreen_extent,
                        },
                        ..Default::default()
                    },
                    p_rasterization_state: &vk::PipelineRasterizationStateCreateInfo {
                        polygon_mode: vk::PolygonMode::FILL,
                        cull_mode: vk::CullModeFlags::FRONT, // 只画膨胀模型的背面，主体保留原材质。
                        front_face: vk::FrontFace::CLOCKWISE,
                        line_width: 1.0,
                        ..Default::default()
                    },
                    p_multisample_state: &vk::PipelineMultisampleStateCreateInfo {
                        rasterization_samples: vk::SampleCountFlags::TYPE_1,
                        ..Default::default()
                    },
                    p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
                        dynamic_state_count: 2,
                        p_dynamic_states: &[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR] as *const _,
                        ..Default::default()
                    },
                    p_depth_stencil_state: &vk::PipelineDepthStencilStateCreateInfo {
                        depth_test_enable: vk::TRUE,   // Do depth test for proper occlusion
                        depth_write_enable: vk::FALSE,  // Don't write depth (read-only)
                        depth_compare_op: vk::CompareOp::LESS_OR_EQUAL,  // Render at same depth or closer
                        depth_bounds_test_enable: vk::FALSE,
                        stencil_test_enable: vk::FALSE,
                        ..Default::default()
                    },
                    p_color_blend_state: &vk::PipelineColorBlendStateCreateInfo {
                        logic_op_enable: vk::FALSE,
                        attachment_count: 1,
                        p_attachments: &vk::PipelineColorBlendAttachmentState {
                            blend_enable: vk::TRUE,
                            src_color_blend_factor: vk::BlendFactor::SRC_ALPHA,
                            dst_color_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
                            color_blend_op: vk::BlendOp::ADD,
                            src_alpha_blend_factor: vk::BlendFactor::ONE,
                            dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                            alpha_blend_op: vk::BlendOp::ADD,
                            color_write_mask: vk::ColorComponentFlags::R | vk::ColorComponentFlags::G | vk::ColorComponentFlags::B | vk::ColorComponentFlags::A,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    layout: game_pipeline_layout,
                    render_pass: game_render_pass,
                    subpass: 0,
                    ..Default::default()
                }
            ], None).map_err(|(_, e)| format!("Failed to create outline pipeline: {}", e))?[0];
            
            device.destroy_shader_module(outline_vert_shader, None);
            device.destroy_shader_module(outline_frag_shader, None);
            
            // Light UBO buffer (32 bytes): shader uses std430 layout where vec3 occupies 12 bytes (not padded to vec4).
            // direction (vec3): offset 0, 12 bytes. Gap: offset 12-15 (4 bytes, alignment pad for next vec3).
            // color (vec3): offset 16, 12 bytes.
            // intensity (float): offset 28, 4 bytes.
            // Struct total = 32 bytes, rounded to multiple of largest alignment (16) = 32 bytes.
            // Data: [dir.x, dir.y, dir.z, pad, color.x, color.y, color.z, intensity] = 8 floats = 32 bytes
            let light_ubo_size: vk::DeviceSize = 32;
            let light_ubo = device.create_buffer(&vk::BufferCreateInfo {
                size: light_ubo_size,
                usage: vk::BufferUsageFlags::UNIFORM_BUFFER,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create light UBO buffer: {}", e))?;
            
            let light_ubo_mem_requirements = device.get_buffer_memory_requirements(light_ubo);
            let light_ubo_mem_properties = instance.get_physical_device_memory_properties(physical_device);
            let light_ubo_memory_type_index = Self::find_memory_type(
                light_ubo_mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                &light_ubo_mem_properties
            );
            
            let light_ubo_memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: light_ubo_mem_requirements.size,
                memory_type_index: light_ubo_memory_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate light UBO memory: {}", e))?;
            
            device.bind_buffer_memory(light_ubo, light_ubo_memory, 0)
                .map_err(|e| format!("Failed to bind light UBO memory: {}", e))?;
            
            // Write default light data to UBO: direction=(-0.5,-1.0,-0.5), color=(1,1,1), intensity=1.0
            // std430 layout: direction(3 floats, offset 0) + pad(1 float, offset 12) + color(3 floats, offset 16) + intensity(1 float, offset 28)
            // = 8 floats = 32 bytes. Intensity is at offset 28 (NOT 32 as in std140!)
            {
                let default_light_data: [f32; 8] = [-0.5, -1.0, -0.5, 0.0, 1.0, 1.0, 1.0, 1.0];
                let data_ptr = device.map_memory(light_ubo_memory, 0, light_ubo_size, vk::MemoryMapFlags::empty())
                    .map_err(|e| format!("Failed to map light UBO memory: {}", e))?;
                std::ptr::copy_nonoverlapping(
                    default_light_data.as_ptr() as *const u8,
                    data_ptr as *mut u8,
                    32,
                );
                device.unmap_memory(light_ubo_memory);
            }
            
            // Light descriptor pool and set
            let light_descriptor_pool = device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo {
                max_sets: 1,
                pool_size_count: 1,
                p_pool_sizes: &vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::UNIFORM_BUFFER,
                    descriptor_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create light descriptor pool: {}", e))?;
            
            // Texture descriptor pool (for combined image sampler)
            let texture_descriptor_pool = device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo {
                max_sets: 64,
                pool_size_count: 1,
                p_pool_sizes: &[
                    vk::DescriptorPoolSize {
                        ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                        descriptor_count: 64,
                        ..Default::default()
                    },
                ] as *const _,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create texture descriptor pool: {}", e))?;
            
            let light_descriptor_set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool: light_descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &light_descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate light descriptor set: {}", e))?[0];
            
            // Update light descriptor set with UBO buffer info
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: light_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::UNIFORM_BUFFER,
                    p_buffer_info: &vk::DescriptorBufferInfo {
                        buffer: light_ubo,
                        offset: 0,
                        range: light_ubo_size,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Light UBO and descriptor set created", file!(), line!());
            
 // Default texture (1x1 white, for entities without texture)
            let default_texture_data: [u8; 4] = [255, 255, 255, 255]; // 1x1 RGBA white
            let (default_texture_image, default_texture_memory) = Self::create_texture_2d_simple(
                &instance, &device, physical_device, 1, 1, &default_texture_data)?;
            
            // Transition default texture from PREINITIALIZED to SHADER_READ_ONLY_OPTIMAL
            // CRITICAL: create_texture_2d_simple creates image with PREINITIALIZED layout,
            // but descriptor set declares SHADER_READ_ONLY_OPTIMAL. Without this transition,
            // sampling the texture causes VUID-09600 → device lost → crash (0xcfffffff)
            unsafe {
                let transition_cmd = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo {
                    command_pool,
                    level: vk::CommandBufferLevel::PRIMARY,
                    command_buffer_count: 1,
                    ..Default::default()
                }).map_err(|e| format!("Failed to allocate default texture transition cmd: {}", e))?[0];
                
                device.begin_command_buffer(transition_cmd, &vk::CommandBufferBeginInfo::default())
                    .map_err(|e| format!("Failed to begin default texture transition cmd: {}", e))?;
                
                let default_texture_barrier = vk::ImageMemoryBarrier {
                    old_layout: vk::ImageLayout::PREINITIALIZED,
                    new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    src_access_mask: vk::AccessFlags::HOST_WRITE,
                    dst_access_mask: vk::AccessFlags::SHADER_READ,
                    src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                    dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                    image: default_texture_image,
                    subresource_range: vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    },
                    ..Default::default()
                };
                
                device.cmd_pipeline_barrier(
                    transition_cmd,
                    vk::PipelineStageFlags::HOST,
                    vk::PipelineStageFlags::FRAGMENT_SHADER,
                    vk::DependencyFlags::empty(),
                    &[] as &[vk::MemoryBarrier],
                    &[] as &[vk::BufferMemoryBarrier],
                    &[default_texture_barrier],
                );
                
                device.end_command_buffer(transition_cmd)
                    .map_err(|e| format!("Failed to end default texture transition cmd: {}", e))?;
                
                device.queue_submit(queue, &[vk::SubmitInfo {
                    command_buffer_count: 1,
                    p_command_buffers: &transition_cmd,
                    ..Default::default()
                }], vk::Fence::null())
                    .map_err(|e| format!("Failed to submit default texture transition: {}", e))?;
                
                device.queue_wait_idle(queue)
                    .map_err(|e| format!("Failed to wait for default texture transition: {}", e))?;
                
                device.free_command_buffers(command_pool, &[transition_cmd]);
            }
            
            let default_texture_view = device.create_image_view(&vk::ImageViewCreateInfo {
                view_type: vk::ImageViewType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image: default_texture_image,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create default texture view: {}", e))?;
            
            let default_texture_sampler = device.create_sampler(&vk::SamplerCreateInfo {
                mag_filter: vk::Filter::LINEAR,
                min_filter: vk::Filter::LINEAR,
                address_mode_u: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_v: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_w: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                mip_lod_bias: 0.0,
                max_anisotropy: 1.0,
                compare_op: vk::CompareOp::NEVER,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
                unnormalized_coordinates: 0,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create default texture sampler: {}", e))?;
            
            // Allocate texture descriptor set
            let default_texture_descriptor_set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool: texture_descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &texture_descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate default texture descriptor set: {}", e))?[0];
            
            // Update texture descriptor set with image info
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: default_texture_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        image_view: default_texture_view,
                        sampler: default_texture_sampler,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Default texture and descriptor set created", file!(), line!());
            
            // Preview texture sampler (for UI to sample offscreen image)
            let preview_sampler = device.create_sampler(&vk::SamplerCreateInfo {
                mag_filter: vk::Filter::LINEAR,
                min_filter: vk::Filter::LINEAR,
                address_mode_u: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_v: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                address_mode_w: vk::SamplerAddressMode::CLAMP_TO_EDGE,
                mip_lod_bias: 0.0,
                max_anisotropy: 1.0,
                compare_op: vk::CompareOp::NEVER,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
                unnormalized_coordinates: 0,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create preview sampler: {}", e))?;
            
            // Preview descriptor set (for UI to display offscreen texture)
            let preview_descriptor_set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate preview descriptor set: {}", e))?[0];
            
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: preview_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        sampler: preview_sampler,
                        image_view: offscreen_image_view,
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Game preview resources created", file!(), line!());
            
            // FXAA pipeline setup
            let fxaa_vert_code = include_bytes!("../../shaders/fxaa.vert.spv");
            let fxaa_frag_code = include_bytes!("../../shaders/fxaa.frag.spv");
            
            let fxaa_vert_shader = Self::create_shader_module(&device, fxaa_vert_code)?;
            let fxaa_frag_shader = Self::create_shader_module(&device, fxaa_frag_code)?;
            
            let fxaa_descriptor_set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo {
                binding_count: 1,
                p_bindings: &vk::DescriptorSetLayoutBinding {
                    binding: 0,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptor_count: 1,
                    stage_flags: vk::ShaderStageFlags::FRAGMENT,
                    p_immutable_samplers: std::ptr::null(),
                    ..Default::default()
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create FXAA descriptor set layout: {}", e))?;
            
            let fxaa_pipeline_layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo {
                set_layout_count: 1,
                p_set_layouts: &fxaa_descriptor_set_layout,
                push_constant_range_count: 1,
                p_push_constant_ranges: &vk::PushConstantRange {
                    stage_flags: vk::ShaderStageFlags::FRAGMENT,
                    offset: 0,
                    size: 8, // vec2 resolution (2 * 4 bytes)
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create FXAA pipeline layout: {}", e))?;
            
            let fxaa_pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), &[
                vk::GraphicsPipelineCreateInfo {
                    stage_count: 2,
                    p_stages: &[
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::VERTEX,
                            module: fxaa_vert_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                        vk::PipelineShaderStageCreateInfo {
                            stage: vk::ShaderStageFlags::FRAGMENT,
                            module: fxaa_frag_shader,
                            p_name: b"main\0".as_ptr() as *const i8,
                            ..Default::default()
                        },
                    ] as *const _,
                    p_vertex_input_state: &vk::PipelineVertexInputStateCreateInfo {
                        ..Default::default()
                    },
                    p_input_assembly_state: &vk::PipelineInputAssemblyStateCreateInfo {
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        primitive_restart_enable: vk::FALSE,
                        ..Default::default()
                    },
                    p_viewport_state: &vk::PipelineViewportStateCreateInfo {
                        viewport_count: 1,
                        p_viewports: &vk::Viewport {
                            x: 0.0,
                            y: 0.0,
                            width: offscreen_extent.width as f32,
                            height: offscreen_extent.height as f32,
                            min_depth: 0.0,
                            max_depth: 1.0,
                        },
                        scissor_count: 1,
                        p_scissors: &vk::Rect2D {
                            offset: vk::Offset2D { x: 0, y: 0 },
                            extent: offscreen_extent,
                        },
                        ..Default::default()
                    },
                    p_rasterization_state: &vk::PipelineRasterizationStateCreateInfo {
                        polygon_mode: vk::PolygonMode::FILL,
                        cull_mode: vk::CullModeFlags::NONE,
                        front_face: vk::FrontFace::CLOCKWISE,
                        line_width: 1.0,
                        ..Default::default()
                    },
                    p_multisample_state: &vk::PipelineMultisampleStateCreateInfo {
                        rasterization_samples: vk::SampleCountFlags::TYPE_1,
                        ..Default::default()
                    },
                    p_depth_stencil_state: &vk::PipelineDepthStencilStateCreateInfo {
                        depth_test_enable: vk::FALSE,
                        depth_write_enable: vk::FALSE,
                        depth_compare_op: vk::CompareOp::NEVER,
                        ..Default::default()
                    },
                    p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
                        dynamic_state_count: 2,
                        p_dynamic_states: &[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR] as *const _,
                        ..Default::default()
                    },
                    p_color_blend_state: &vk::PipelineColorBlendStateCreateInfo {
                        logic_op_enable: vk::FALSE,
                        attachment_count: 1,
                        p_attachments: &vk::PipelineColorBlendAttachmentState {
                            blend_enable: vk::FALSE,
                            src_color_blend_factor: vk::BlendFactor::ONE,
                            dst_color_blend_factor: vk::BlendFactor::ZERO,
                            color_blend_op: vk::BlendOp::ADD,
                            src_alpha_blend_factor: vk::BlendFactor::ONE,
                            dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                            alpha_blend_op: vk::BlendOp::ADD,
                            color_write_mask: vk::ColorComponentFlags::R | vk::ColorComponentFlags::G | vk::ColorComponentFlags::B | vk::ColorComponentFlags::A,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    layout: fxaa_pipeline_layout,
                    render_pass: game_render_pass,
                    subpass: 0,
                    ..Default::default()
                }
            ], None).map_err(|(_, e)| format!("Failed to create FXAA pipeline: {}", e))?[0];
            
            device.destroy_shader_module(fxaa_vert_shader, None);
            device.destroy_shader_module(fxaa_frag_shader, None);
            
            // FXAA descriptor set
            let fxaa_descriptor_pool = device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo {
                max_sets: 1,
                pool_size_count: 1,
                p_pool_sizes: &vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    descriptor_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create FXAA descriptor pool: {}", e))?;
            
            let fxaa_descriptor_set = device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool: fxaa_descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &fxaa_descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate FXAA descriptor set: {}", e))?[0];
            
            // Update FXAA descriptor set to sample from offscreen image (game output)
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: fxaa_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        sampler: preview_sampler,
                        image_view: offscreen_image_view,
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            let fxaa_sampler = preview_sampler; // reuse
            
            logger.lock().log(LogLevel::Info, "Vulkan", "FXAA pipeline created", file!(), line!());
            
            // Update preview descriptor set to point to FXAA output (offscreen_fxaa)
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: preview_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        sampler: preview_sampler,
                        image_view: offscreen_fxaa_image_view,
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    },
                    ..Default::default()
                }],
                &[]
            );
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Preview descriptor set updated for FXAA output", file!(), line!());
            
            let command_buffers = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo {
                command_pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: framebuffers.len() as u32,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate command buffers: {}", e))?;
            
            // 双缓冲vertex buffer：每帧使用current_frame索引对应的buffer，
            // 防止CPU写入buffer[N]时GPU还在读取buffer[N]（跨帧竞争条件）
            let (vb0, vbm0) = Self::create_vertex_buffer(
                &instance, &device, physical_device, ui_pass::VERTEX_BYTES
            )?;
            let (vb1, vbm1) = Self::create_vertex_buffer(
                &instance, &device, physical_device, ui_pass::VERTEX_BYTES
            )?;
            let vertex_buffers = [vb0, vb1];
            let vertex_buffer_memories = [vbm0, vbm1];
            
            logger.lock().log(LogLevel::Info, "Vulkan", "Vertex buffers created (2x 32MB, double-buffered)", file!(), line!());
            
            // Create game mesh buffer for primitive meshes + 预留1MB空间用于自定义mesh
            let primitive_meshes = primitive_meshes::get_primitive_meshes();
            let mesh_vertex_data: &[primitive_meshes::MeshVertex] = primitive_meshes.vertices();
            let primitive_data_size = (mesh_vertex_data.len() * std::mem::size_of::<primitive_meshes::MeshVertex>()) as vk::DeviceSize;  // MeshVertex = 32 bytes
            let mesh_buffer_total_size = primitive_data_size + (1024 * 1024) as vk::DeviceSize;  // 预留1MB
            
            let (game_mesh_buffer, game_mesh_buffer_memory) = Self::create_vertex_buffer(
                &instance, &device, physical_device, mesh_buffer_total_size
            )?;
            
            // Upload primitive mesh vertex data（只上传到buffer开头部分）
            unsafe {
                let data_ptr = device.map_memory(game_mesh_buffer_memory, 0, primitive_data_size, vk::MemoryMapFlags::empty())
                    .map_err(|e| format!("Failed to map game mesh buffer: {}", e))?;
                std::ptr::copy_nonoverlapping(
                    mesh_vertex_data.as_ptr() as *const u8,
                    data_ptr as *mut u8,
                    primitive_data_size as usize,
                );
                device.unmap_memory(game_mesh_buffer_memory);
            }
            
            let primitive_ranges = primitive_meshes.ranges().clone();
            
            // 创建初始index buffer（用于自定义mesh，初始4KB）
            let index_buffer_initial_size: vk::DeviceSize = 4096;
            let (game_index_buffer, game_index_buffer_memory) = Self::create_buffer_with_usage(
                &instance, &device, physical_device,
                index_buffer_initial_size,
                vk::BufferUsageFlags::INDEX_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            
            logger.lock().log(LogLevel::Info, "Vulkan", &format!("Game mesh buffer created ({}, {} vertices, total {} with 1MB reserve)", primitive_data_size, mesh_vertex_data.len(), mesh_buffer_total_size), file!(), line!());
            
            let image_available_semaphores = (0..2)
                .map(|_| device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Failed to create semaphores: {}", e))?;
            
            let render_finished_semaphores = (0..2)
                .map(|_| device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Failed to create semaphores: {}", e))?;
            
            let in_flight_fences = (0..2)
                .map(|_| device.create_fence(&vk::FenceCreateInfo {
                    flags: vk::FenceCreateFlags::SIGNALED,
                    ..Default::default()
                }, None))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("Failed to create fences: {}", e))?;
            
            let ui_system = Arc::new(Mutex::new(UISystem::new()));
            let dfx = ui_system.lock().get_dfx();
            let event_dispatcher = ui_system.lock().get_event_dispatcher();
            let widget_tree = ui_system.lock().get_widget_tree();
            event_dispatcher.lock().set_widget_tree(widget_tree);
            let input_handler = Arc::new(Mutex::new(UIInputHandler::new(event_dispatcher)));
            input_handler.lock().set_screen_size(extent.width as f32, extent.height as f32);
            
            dfx.lock().get_logger().lock().log(LogLevel::Info, "UI", "UI system initialized", file!(), line!());
            
            Ok(Self {
                glfw,
                window,
                event_receiver,
                instance,
                device,
                queue,
                command_pool,
                render_pass,
                pipeline_layout,
                pipeline,
                surface,
                swapchain,
                swapchain_images,
                swapchain_image_views,
                framebuffers,
                command_buffers,
                image_available_semaphores,
                render_finished_semaphores,
                in_flight_fences,
                current_frame: 0,
                extent,
                surface_loader,
                swapchain_loader,
                vertex_buffers,
                vertex_buffer_memories,
                font_texture,
                font_texture_memory,
                font_texture_view,
                font_sampler,
                descriptor_set_layout,
                descriptor_pool,
                descriptor_set,
                ui_system,
                input_handler,
                dfx,
                frame_count: 0,
                button_id: 0,
                space_pressed: false,
            s_pressed: false,
            p_pressed: false,
                key_state: crate::key_state::KeyState::new(),
                ui_plan: UiRenderPlan::default(),
                atlas_revision: None,
                button_clicked: Arc::new(AtomicBool::new(false)),
                needs_resize: false,
                new_extent: extent,
                pending_offscreen_resize: None,
                swapchain_format: format,
                swapchain_color_space: color_space,
                swapchain_usage: ui_swapchain_usage(&surface_caps),
                physical_device,
                triangle_angle: 0.0,
                last_frame_time: 0.0,
                content_scale,
                
                game_render_pass,
                sky_pipeline,
                sky_pipeline_layout,
                game_pipeline,
                game_pipeline_layout,
                texture_descriptor_set_layout,
                texture_descriptor_pool,
                default_texture_descriptor_set,
                default_texture_image,
                default_texture_memory,
                default_texture_view,
                default_texture_sampler,
                outline_pipeline,
                offscreen_image,
                offscreen_image_memory,
                offscreen_image_view,
                offscreen_framebuffer,
                offscreen_extent,
                offscreen_format,
                depth_image,
                depth_image_memory,
                depth_image_view,
                
                offscreen_fxaa_image,
                offscreen_fxaa_image_memory,
                offscreen_fxaa_image_view,
                offscreen_fxaa_framebuffer,
                
                preview_descriptor_set,
                raster_preview_descriptor_set: preview_descriptor_set,
                preview_sampler,
                
                fxaa_pipeline,
                fxaa_pipeline_layout,
                fxaa_descriptor_set_layout,
                fxaa_descriptor_pool,
                fxaa_descriptor_set,
                fxaa_sampler,
                
                camera_yaw: 0.0,
                camera_pitch: 0.0,
                camera_x: 0.0,
                camera_y: 0.0,
                camera_z: 3.0,
                game_state: 0,  // Editing
                entity_position: [0.0, 0.0, 0.0],
                entity_rotation: [0.0, 0.0, 0.0, 1.0],  // identity quaternion
                entity_scale: [1.0, 1.0, 1.0],
                entity_angle: 0.0,
                selected_entity_id: 0,
                is_entity_selected: false,
                highlight_color: [1.0, 0.6, 0.3, 0.3],  // orange with high transparency
                game_mesh_buffer,
                game_mesh_buffer_memory,
                primitive_ranges,
                custom_meshes: HashMap::new(),
                texture_cache: HashMap::new(),
                dirty_dynamic_data: true,  // 首帧必须同步
                first_frame: true,
                game_index_buffer,
                game_index_buffer_memory,
                scene_ptr: None,
                
                light_ubo,
                light_ubo_memory,
                light_descriptor_set_layout,
                light_descriptor_pool,
                light_descriptor_set,
                
                // 可扩展渲染管线系统（默认不启用，保持向后兼容）
                pipeline_registry: None,
                gizmo_vertex_buffer: None,
                gizmo_vertex_memory: None,
                gizmo_visible: false,
                gizmo_position: [0.0, 0.0, 0.0],
                sky_enabled: true,
                sky_top: [0.16, 0.32, 0.62],
                sky_bottom: [0.72, 0.82, 0.92],
                // 默认 legacy 兼容（Blinn-Phong + FXAA），质量档由编辑器显式切换
                render_settings: hezhou_render_pipeline::RenderSettings::default(),
                pbr_material_overrides: hezhou_render_pipeline::PbrMaterialOverrides::default(),
                pbr_forward: None,
                pbr_skinned: None,
                retired_pbr: Vec::new(),
                skinned_meshes: SkinnedMeshRegistry::new(),
                skinned_gpu: HashMap::new(),
                skinned_palette_bytes: HashMap::new(),
                retired_skinned_buffers: Vec::new(),
                // 截图源初始为offscreen_image（初始化时尚未渲染，后续draw_frame会更新）
                screenshot_source_image: offscreen_image,
                screenshot_source_extent: offscreen_extent,
            deferred_destroy_framebuffers: Vec::new(),
            deferred_destroy_image_views: Vec::new(),
            deferred_destroy_images: Vec::new(),
            deferred_destroy_memories: Vec::new(),
            frame_counter: 0,
            })
        }
    }
    
    pub fn set_skybox(&mut self, top: [f32; 3], bottom: [f32; 3]) {
        self.sky_top = top;
        self.sky_bottom = bottom;
        self.sky_enabled = true;
    }

    pub fn set_gizmo_3d(&mut self, visible: bool, x: f32, y: f32, z: f32) {
        self.gizmo_visible = visible;
        self.gizmo_position = [x, y, z];
    }

    // === 0.2 渲染设置（PBR / Shadow Map / Tonemap / Bloom / 质量档） ===

    /// 当前渲染设置
    pub fn render_settings(&self) -> &hezhou_render_pipeline::RenderSettings {
        &self.render_settings
    }

    /// 覆盖渲染设置（自动 validate 收敛非法值）
    ///
    /// 编辑器接入点：材质/光照面板可修改 `tonemap.exposure`、`bloom.intensity`、
    /// `shadows.*` 后调用本方法；默认值保持 legacy 行为。
    pub fn set_render_settings(&mut self, settings: hezhou_render_pipeline::RenderSettings) {
        self.render_settings = settings.validate();
    }

    /// 切换质量档（低/中/高）
    ///
    /// 同时同步着色模型（PBR/Blinn-Phong）、阴影/Bloom/Tonemap 开关、阴影级联数与分辨率。
    /// 编辑器接入点建议：C# 新增 `renderer_set_quality_preset(int)` FFI，
    /// 参数取值见 `RenderQualityPreset::as_u32`（0=Low,1=Medium,2=High,3=Custom）。
    pub fn set_render_quality_preset(
        &mut self,
        preset: hezhou_render_pipeline::RenderQualityPreset,
    ) {
        self.render_settings.set_quality_preset(preset);
        self.render_settings = self.render_settings.validated();
    }

    /// 按整数切换质量档（FFI 便捷入口，非法值回退中配）
    pub fn set_render_quality_preset_u32(&mut self, preset: u32) {
        self.set_render_quality_preset(hezhou_render_pipeline::RenderQualityPreset::from_u32(preset));
    }

    /// 当前质量档摘要（状态栏/日志）
    pub fn render_quality_summary(&self) -> String {
        crate::render_quality::quality_summary(&self.render_settings)
    }

    /// 当前帧渲染计划（pass 顺序 + 阴影/Bloom 资源配置）
    ///
    /// 供渲染后端/调试面板查询；GPU 资源创建由调用方在 resize/质量档切换时执行。
    pub fn render_plan(&self) -> crate::render_quality::RenderPlan {
        crate::render_quality::build_render_plan(
            hezhou_render_pipeline::ViewportExtent::new(
                self.offscreen_extent.width,
                self.offscreen_extent.height,
            ),
            &self.render_settings,
        )
    }

    // === 0.2 PBR/Shadow/Post 实际绘制通道状态与接入 API ===

    /// PBR 实际绘制通道是否已创建
    pub fn pbr_forward_active(&self) -> bool {
        self.pbr_forward.is_some()
    }

    /// PBR draw path 摘要（状态栏/日志/测试证据）
    pub fn pbr_draw_path_summary(&self) -> Option<String> {
        let pass = self.pbr_forward.as_ref()?;
        Some(format!(
            "PBR active: {} (shadow={}, bloom={}, tonemap={}, hdr={}x{}, sky_pipeline={}, outline_gizmo={}, skinned_pipeline={}, material_overrides={}, real_skinned_meshes={})",
            self.render_quality_summary(),
            pass.shadow_active(),
            pass.bloom_active(),
            pass.settings().effective_tonemap(),
            pass.extent.width,
            pass.extent.height,
            pass.sky_pipeline_ready(),
            pass.outline_pipeline_ready(),
            self.pbr_skinned.is_some(),
            self.pbr_material_overrides.len(),
            self.skinned_meshes.len()
        ))
    }

    /// 上传动画化 palette（合成 skinned mesh 自检专用）
    ///
    /// 真实蒙皮实体请用 [`UIVulkanRenderer::upload_skin_palette`]（按 entity 上传）。
    pub fn upload_synthetic_skin_palette(&self, bytes: &[u8]) -> Result<usize, String> {
        match &self.pbr_skinned {
            Some(skinned) => unsafe { skinned.upload_joint_palette(bytes) },
            None => Err("蒙皮 pipeline 未启用（需要 PBR 质量档）".to_string()),
        }
    }

    // === 真实蒙皮网格上传与绘制（task-28，Lead 定稿契约） ===

    /// 创建 host-visible buffer 并上传字节
    fn create_and_upload_buffer(
        &self,
        bytes: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> Result<(vk::Buffer, vk::DeviceMemory), String> {
        if bytes.is_empty() {
            return Err("上传 buffer 字节为空".to_string());
        }
        let (buffer, memory) = Self::create_buffer_with_usage(
            &self.instance,
            &self.device,
            self.physical_device,
            bytes.len() as vk::DeviceSize,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        unsafe {
            let ptr = self
                .device
                .map_memory(memory, 0, bytes.len() as u64, vk::MemoryMapFlags::empty())
                .map_err(|e| format!("map 上传 buffer 失败: {e}"))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
            self.device.unmap_memory(memory);
        }
        Ok((buffer, memory))
    }

    /// 写入 palette buffer（最多 16KB，host visible）
    unsafe fn write_palette_buffer(
        device: &ash::Device,
        memory: vk::DeviceMemory,
        bytes: &[u8],
    ) -> Result<(), String> {
        if bytes.len() > MAX_PALETTE_BYTES {
            return Err(format!(
                "palette 过大: {} > {} 字节",
                bytes.len(),
                MAX_PALETTE_BYTES
            ));
        }
        let ptr = device
            .map_memory(
                memory,
                0,
                MAX_PALETTE_BYTES as u64,
                vk::MemoryMapFlags::empty(),
            )
            .map_err(|e| format!("map palette buffer 失败: {e}"))?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
        device.unmap_memory(memory);
        Ok(())
    }

    /// 上传真实蒙皮网格（顶点 64B stride + u32 索引 + 每实体 palette buffer）
    ///
    /// `SkinnedMeshUpload` 不含 palette；先上传网格，再按帧调用
    /// [`UIVulkanRenderer::upload_skin_palette`] 更新该实体 palette。
    pub fn upload_skinned_mesh(&mut self, upload: SkinnedMeshUpload) -> Result<(), String> {
        upload.validate().map_err(|e| e.to_string())?;
        let entity_id = upload.entity_id;
        let vertex_bytes = upload.vertex_bytes();
        let index_bytes = upload.index_bytes().to_vec();
        let (vertex_buffer, vertex_memory) = self.create_and_upload_buffer(
            &vertex_bytes,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        let (index_buffer, index_memory) = self.create_and_upload_buffer(
            &index_bytes,
            vk::BufferUsageFlags::INDEX_BUFFER,
        )?;

        // palette buffer：同一实体复用已有 buffer（保证 palette descriptor 稳定）；
        // 新实体创建固定 16KB buffer 并填满单位矩阵
        let existing_gpu = self.skinned_gpu.remove(&entity_id);
        let (palette_buffer, palette_memory, reused_palette) = match &existing_gpu {
            Some(existing) => (existing.palette_buffer, existing.palette_memory, true),
            None => {
                let identity = identity_palette_bytes();
                let mut identity_palette = Vec::with_capacity(MAX_PALETTE_BYTES);
                for _ in 0..MAX_PALETTE_JOINTS {
                    identity_palette.extend_from_slice(&identity);
                }
                let (buffer, memory) = self.create_and_upload_buffer(
                    &identity_palette,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )?;
                (buffer, memory, false)
            }
        };
        // 新实体默认单位 palette（若调用方已先上传 palette 则保留）
        if !reused_palette && !self.skinned_palette_bytes.contains_key(&entity_id) {
            let identity = identity_palette_bytes();
            unsafe {
                Self::write_palette_buffer(&self.device, palette_memory, &identity)?;
            }
            self.skinned_palette_bytes.insert(entity_id, identity);
        }
        // 替换旧网格的 vertex/index buffer（延迟销毁；palette 复用不销毁）
        if let Some(old) = existing_gpu {
            self.retired_skinned_buffers
                .push((old.vertex_buffer, old.vertex_memory));
            self.retired_skinned_buffers
                .push((old.index_buffer, old.index_memory));
        }

        let index_count = upload.indices.len() as u32;
        let vertex_count = upload.vertices.len() as u32;
        self.skinned_meshes
            .insert(upload)
            .map_err(|e| e.to_string())?;
        self.skinned_gpu.insert(
            entity_id,
            SkinnedMeshGpu {
                vertex_buffer,
                vertex_memory,
                index_buffer,
                index_memory,
                palette_buffer,
                palette_memory,
                index_count,
                vertex_count,
            },
        );
        // 网格替换/新增后 palette descriptor 需要指向当前 buffer
        if let Some(skinned) = &self.pbr_skinned {
            skinned.forget_entity_palette(entity_id);
        }
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!(
                "上传蒙皮网格: entity={entity_id} vertices={vertex_count} indices={index_count} palette={}B",
                self.skinned_palette_bytes
                    .get(&entity_id)
                    .map(|bytes| bytes.len())
                    .unwrap_or(0)
            ),
            file!(),
            line!(),
        );
        Ok(())
    }

    /// 移除实体蒙皮网格（之后不再绘制、不再接受 palette；GPU buffer 延迟到 cleanup 销毁）
    pub fn remove_skinned_mesh(&mut self, entity_id: u64) -> bool {
        let removed = self.skinned_meshes.remove(entity_id).is_some();
        self.skinned_palette_bytes.remove(&entity_id);
        if let Some(skinned) = &self.pbr_skinned {
            skinned.forget_entity_palette(entity_id);
        }
        if let Some(gpu) = self.skinned_gpu.remove(&entity_id) {
            self.retired_skinned_buffers
                .push((gpu.vertex_buffer, gpu.vertex_memory));
            self.retired_skinned_buffers
                .push((gpu.index_buffer, gpu.index_memory));
            self.retired_skinned_buffers
                .push((gpu.palette_buffer, gpu.palette_memory));
        }
        removed
    }

    /// 当前已上传的真实蒙皮网格数量
    pub fn skinned_mesh_count(&self) -> usize {
        self.skinned_meshes.len()
    }

    /// 已上传蒙皮网格的实体列表（稳定排序）
    pub fn skinned_mesh_entity_ids(&self) -> Vec<hezhou_core::ecs::EntityId> {
        self.skinned_meshes.entity_ids()
    }

    /// 查询实体蒙皮网格上传数据
    pub fn skinned_mesh_upload(&self, entity_id: u64) -> Option<&SkinnedMeshUpload> {
        self.skinned_meshes.get(entity_id)
    }

    /// 按实体上传 joint palette（每关节 64B，mat4 列主序，最多 256 个）
    ///
    /// 实体必须已通过 [`UIVulkanRenderer::upload_skinned_mesh`] 上传网格；
    /// remove 之后调用返回错误。
    pub fn upload_skin_palette(&mut self, entity_id: u64, bytes: &[u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Err("joint palette 不能为空".to_string());
        }
        validate_palette_bytes(bytes).map_err(|e| e.to_string())?;
        let Some(gpu) = self.skinned_gpu.get(&entity_id) else {
            return Err(format!("实体 {entity_id} 未上传蒙皮网格"));
        };
        let memory = gpu.palette_memory;
        unsafe {
            Self::write_palette_buffer(&self.device, memory, bytes)?;
        }
        self.skinned_palette_bytes.insert(entity_id, bytes.to_vec());
        Ok(())
    }

    /// 查询实体最近上传的 palette 字节（调试/测试）
    pub fn skinned_palette_bytes(&self, entity_id: u64) -> Option<&[u8]> {
        self.skinned_palette_bytes
            .get(&entity_id)
            .map(|bytes| bytes.as_slice())
    }

    // === 每实体 PBR 材质覆盖（task-22） ===

    /// 在脚本和世界更新后提取同一帧的材质，编辑器和 Player 走相同路径。
    pub fn sync_scene_materials(&mut self, scene: &hezhou_core::Scene) -> usize {
        self.pbr_material_overrides.sync_scene(scene);
        self.pbr_material_overrides.len()
    }

    /// 设置/替换实体 PBR 材质（保留已有纹理槽）
    ///
    /// 编辑器接入点：`entity_id` 用 `EntityId`（u64）；材质参数非法值会在
    /// `PbrMaterialOverrides::set` 内收敛（NaN → 默认值，越界 clamp）。
    pub fn set_entity_pbr_material(
        &mut self,
        entity_id: u64,
        material: hezhou_render_pipeline::PbrMaterial,
    ) {
        let mut entry = match self.pbr_material_overrides.get(entity_id) {
            Some(existing) => existing.clone(),
            None => hezhou_render_pipeline::PbrMaterialOverride::new(
                entity_id,
                self.render_settings.default_material,
            ),
        };
        entry.material = material;
        self.pbr_material_overrides.set(entry);
    }

    /// FFI 友好入口：按扁平参数设置实体 PBR 材质
    #[allow(clippy::too_many_arguments)]
    pub fn set_entity_pbr_material_params(
        &mut self,
        entity_id: u64,
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        normal_scale: f32,
        ao: f32,
        emissive: [f32; 3],
        emissive_strength: f32,
    ) {
        let material = hezhou_render_pipeline::PbrMaterial {
            base_color,
            metallic,
            roughness,
            normal_scale,
            ao,
            emissive,
            emissive_strength,
        };
        self.set_entity_pbr_material(entity_id, material);
    }

    /// 设置/清除实体 PBR 纹理路径（None = 使用默认中性贴图）
    pub fn set_entity_pbr_texture(&mut self, entity_id: u64, texture_path: Option<&str>) {
        let mut entry = match self.pbr_material_overrides.get(entity_id) {
            Some(existing) => existing.clone(),
            None => hezhou_render_pipeline::PbrMaterialOverride::new(
                entity_id,
                self.render_settings.default_material,
            ),
        };
        entry.texture_path = texture_path.map(|path| path.to_string());
        self.pbr_material_overrides.set(entry);
    }

    /// 删除实体 PBR 材质覆盖（之后回退 `render_settings.default_material`）
    pub fn remove_entity_pbr_material(&mut self, entity_id: u64) -> bool {
        self.pbr_material_overrides.remove(entity_id)
    }

    /// 查询实体 PBR 覆盖（无覆盖返回 None）
    pub fn entity_pbr_material(
        &self,
        entity_id: u64,
    ) -> Option<&hezhou_render_pipeline::PbrMaterialOverride> {
        self.pbr_material_overrides.get(entity_id)
    }

    /// 已覆盖材质的实体数量
    pub fn pbr_material_override_count(&self) -> usize {
        self.pbr_material_overrides.len()
    }

    /// 解析实体当前实际使用的 PBR 材质（覆盖优先，否则默认材质）
    pub fn resolve_entity_pbr_material(
        &self,
        entity_id: u64,
    ) -> hezhou_render_pipeline::PbrMaterial {
        self.pbr_material_overrides
            .resolve_with_default(entity_id, &self.render_settings.default_material)
            .clone()
    }

    /// PBR 替代光栅化的场景阶段，光追或其他管线自行处理着色。
    fn pbr_path_active(&self) -> bool {
        self.pipeline_registry.as_ref().is_some_and(|r| r.active_pipeline_name() == "rasterization")
            && self.render_settings.shading == hezhou_render_pipeline::ShadingModel::Pbr
    }

    /// 按当前设置创建/重建 PBR/Shadow/Post 通道与蒙皮 pipeline
    fn ensure_pbr_forward(&mut self) -> Result<(), String> {
        if !self.pbr_path_active() {
            self.retire_pbr_forward();
            return Ok(());
        }
        let needs_recreate = match &self.pbr_forward {
            Some(pass) => {
                pass.settings() != &self.render_settings
                    || pass.extent.width != self.offscreen_extent.width
                    || pass.extent.height != self.offscreen_extent.height
            }
            None => true,
        };
        if !needs_recreate {
            return Ok(());
        }
        self.retire_pbr_forward();

        let extent = hezhou_render_pipeline::ViewportExtent::new(
            self.offscreen_extent.width,
            self.offscreen_extent.height,
        );
        let pass = unsafe {
            crate::pbr_forward::PbrForwardPass::create(
                &self.instance,
                &self.device,
                self.physical_device,
                self.command_pool,
                self.queue,
                extent,
                self.depth_image_view,
                self.offscreen_image_view,
                self.offscreen_format,
                &self.render_settings,
            )?
        };
        let skinned = match unsafe {
            crate::pbr_forward::SkinnedPipelineState::create(
                &self.instance,
                &self.device,
                self.physical_device,
                self.command_pool,
                self.queue,
                pass.hdr_render_pass(),
                extent,
            )
        } {
            Ok(skinned) => skinned,
            Err(err) => {
                // 创建失败的 pass 立即销毁（纹理上传 path 已 queue_wait_idle，GPU 空闲）
                unsafe { pass.destroy() };
                return Err(err);
            }
        };
        let summary = self.render_quality_summary();
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!(
                "PBR draw path enabled: {summary}; shadow={} bloom={} (HDR→Tonemap→FXAA→UI), skinned pipeline ready",
                pass.shadow_active(),
                pass.bloom_active()
            ),
            file!(),
            line!(),
        );
        self.pbr_forward = Some(pass);
        self.pbr_skinned = Some(skinned);
        Ok(())
    }

    /// 把当前 PBR 通道移入延迟销毁列表（cleanup 时统一销毁）
    fn retire_pbr_forward(&mut self) {
        if let Some(pass) = self.pbr_forward.take() {
            let skinned = self.pbr_skinned.take();
            self.retired_pbr.push((pass, skinned));
        }
    }

    /// 录制 PBR 实际 draw path：Shadow → Game(PBR/HDR) → Bloom → Tonemap
    ///
    /// 之后由 draw_frame 既有代码继续 FXAA → UI，保证 FXAA/UI 链路不变。
    fn record_pbr_scene(
        &self,
        pass: &crate::pbr_forward::PbrForwardPass,
        cmd: vk::CommandBuffer,
        ctx: &hezhou_render_pipeline::RenderContext,
    ) -> Result<(), String> {
        let settings = &self.render_settings;
        let extent = self.offscreen_extent;
        let aspect = if extent.height > 0 {
            extent.width as f32 / extent.height as f32
        } else {
            1.0
        };

        let scene = self.scene_ptr.and_then(|ptr| unsafe { ptr.as_ref() });
        let light = scene_draw::scene_light(scene);
        let camera = ctx.camera;

        // 3. 本帧 cascade 阴影数据
        let shadow = if settings.effective_shadows() {
            match settings.shadow_config() {
                Some(config) => match hezhou_render_pipeline::ShadowFrameData::from_camera(
                    &camera,
                    aspect,
                    light.direction,
                    config,
                ) {
                    Ok(frame) => Some(frame),
                    Err(err) => {
                        self.dfx.lock().get_logger().lock().log(
                            LogLevel::Warn,
                            "Vulkan",
                            &format!("PBR 阴影计算失败，本帧退回无阴影: {err}"),
                            file!(),
                            line!(),
                        );
                        None
                    }
                },
                None => None,
            }
        } else {
            None
        };

        let view = camera_view_matrix(camera.position, camera.yaw, camera.pitch);
        let proj = camera_projection_matrix(
            LEGACY_FOV_DEGREES,
            aspect,
            LEGACY_NEAR,
            LEGACY_FAR,
        );
        unsafe {
            pass.update_frame_ubo(&light, view, proj, camera.position, shadow.as_ref())?;
        }

        // 4. 构建 draw list（primitive + 自定义 mesh，数据源与 legacy 一致）
        //    同时收集选中实体的 outline（放大 1.05，与 legacy 一致）
        let mut draws: Vec<MeshDraw> = Vec::new();
        let mut outlines: Vec<MeshDraw> = Vec::new();
        // 每实体材质/纹理的 PBR draw item（覆盖优先，缺省默认材质）
        let mut pbr_items: Vec<PbrDrawItem> = Vec::new();
        if let Some(scene) = scene {
            for item in scene_draw::visible_meshes(scene) {
                let entity = item.entity;
                if self.skinned_meshes.contains(entity.id) {
                    continue;
                }
                let renderable = item.renderable;
                let model = item.model.data;
                let outline_model = scene.is_entity_selected(entity)
                    .then(|| scene_draw::outline_model(item.model).data);
                // 每实体材质解析：PbrMaterialOverride 优先，否则 render_settings.default_material
                let entity_id = entity.id;
                let material = self
                    .pbr_material_overrides
                    .resolve_with_default(entity_id, &settings.default_material)
                    .clone();
                // 纹理槽：覆盖配置优先，其次 renderable.texture_path（与 legacy 行为一致）
                let texture_path = self
                    .pbr_material_overrides
                    .resolve_texture_path(entity_id)
                    .or(renderable.texture_path.as_deref());
                let texture = texture_path
                    .and_then(|path| self.texture_cache.get(path))
                    .map(|entry| PbrTextureBinding {
                        cache_key: entry.view.as_raw() as u64,
                        view: entry.view,
                        sampler: entry.sampler,
                    });
                if hezhou_render_pipeline::is_custom_mesh(&renderable.mesh_path) {
                    if let Some(info) = self.custom_meshes.get(&renderable.mesh_path) {
                        let mesh = MeshDraw::indexed(
                            info.vertex_offset,
                            info.vertex_count,
                            info.index_offset,
                            info.index_count,
                            model,
                        );
                        draws.push(mesh);
                        pbr_items.push(match texture {
                            Some(texture) => PbrDrawItem::with_texture(mesh, material, texture),
                            None => PbrDrawItem::new(mesh, material),
                        });
                        if let Some(outline) = outline_model {
                            outlines.push(MeshDraw::indexed(
                                info.vertex_offset,
                                info.vertex_count,
                                info.index_offset,
                                info.index_count,
                                outline,
                            ));
                        }
                    }
                } else {
                    let mesh_type =
                        hezhou_render_pipeline::mesh_type_from_path(&renderable.mesh_path);
                    if let Some(range) = self.primitive_ranges.get(&mesh_type) {
                        let mesh = MeshDraw::primitive(
                            range.vertex_offset,
                            range.vertex_count,
                            model,
                        );
                        draws.push(mesh);
                        pbr_items.push(match texture {
                            Some(texture) => PbrDrawItem::with_texture(mesh, material, texture),
                            None => PbrDrawItem::new(mesh, material),
                        });
                        if let Some(outline) = outline_model {
                            outlines.push(MeshDraw::primitive(
                                range.vertex_offset,
                                range.vertex_count,
                                outline,
                            ));
                        }
                    }
                }
            }
        }

        // 5. 更新 legacy light UBO（outline/gizmo 复用 legacy descriptor set）
        let light_ubo = hezhou_render_pipeline::LightUboData::from(light);
        let bytes = bytemuck::bytes_of(&light_ubo);
        unsafe {
            let ptr = self.device.map_memory(
                self.light_ubo_memory, 0, bytes.len() as u64, vk::MemoryMapFlags::empty(),
            ).map_err(|e| format!("PBR 光照缓冲映射失败 {e}"))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            self.device.unmap_memory(self.light_ubo_memory);
        }

        let base = crate::pbr_forward::LegacyPushBase {
            viewport: [extent.width as f32, extent.height as f32],
            camera_pos: camera.position,
            camera_yaw: camera.yaw,
            camera_pitch: camera.pitch,
        };

        // 6. 录制 Shadow → Game(PBR) →（天空盒/实体/outline/gizmo/合成蒙皮）→ Bloom → Tonemap
        unsafe {
            if let Some(shadow) = &shadow {
                pass.record_shadow(
                    cmd,
                    shadow,
                    self.game_mesh_buffer,
                    self.game_index_buffer,
                    &draws,
                );
            }
            // 有天空盒时全屏天空覆盖，clear color 用天空底色保证过渡一致
            let clear_color = if self.sky_enabled {
                [
                    self.sky_bottom[0],
                    self.sky_bottom[1],
                    self.sky_bottom[2],
                    1.0,
                ]
            } else {
                [0.05, 0.05, 0.1, 1.0]
            };
            pass.begin_scene(cmd, clear_color);
            if self.sky_enabled {
                pass.record_sky(cmd, self.sky_top, self.sky_bottom);
            }
            pass.record_scene_draws_with_materials(
                cmd,
                self.game_mesh_buffer,
                self.game_index_buffer,
                &pbr_items,
            );
            // 真实上传的蒙皮网格（按实体 transform + 每实体 palette）
            let skinned_entities = self.skinned_meshes.entity_ids();
            if !skinned_entities.is_empty() {
                if let Some(skinned) = &self.pbr_skinned {
                    let identity_model = [
                        [1.0, 0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                        [0.0, 0.0, 0.0, 1.0],
                    ];
                    for entity_id in &skinned_entities {
                        let Some(gpu) = self.skinned_gpu.get(entity_id) else {
                            continue;
                        };
                        // 实体 transform 来自 Scene；无 transform 时用单位矩阵
                        let model = scene
                            .and_then(|s| s.world_matrix(hezhou_core::Entity::new(*entity_id)))
                            .map(|matrix| matrix.data)
                            .unwrap_or(identity_model);
                        skinned.record_mesh(
                            cmd,
                            *entity_id,
                            gpu.vertex_buffer,
                            gpu.index_buffer,
                            gpu.index_count,
                            gpu.palette_buffer,
                            model,
                            &base,
                        );
                    }
                }
            }
            if !outlines.is_empty() {
                pass.record_outline(
                    cmd,
                    Some(self.light_descriptor_set),
                    Some(self.default_texture_descriptor_set),
                    self.game_mesh_buffer,
                    self.game_index_buffer,
                    &outlines,
                    &base,
                );
            }
            if self.gizmo_visible {
                if let Some(gizmo_buffer) = self.gizmo_vertex_buffer {
                    pass.record_gizmo(
                        cmd,
                        Some(self.light_descriptor_set),
                        Some(self.default_texture_descriptor_set),
                        gizmo_buffer,
                        ctx.gizmo_position,
                        &base,
                    );
                }
            }
            // 合成蒙皮只用于独立演示，避免在编辑器和 Player 的真实场景中插入测试网格。
            if scene.is_none() && self.skinned_meshes.is_empty() {
                if let Some(skinned) = &self.pbr_skinned {
                    let time = self.glfw.get_time() as f32;
                    skinned.update_palette_animated(time)?;
                    let skinned_model = crate::pbr_forward::synthetic_skinned_model_matrix(
                        camera.position,
                        camera.yaw,
                        camera.pitch,
                        time,
                    );
                    skinned.record_synthetic(cmd, skinned_model, &base);
                }
            }
            pass.end_scene(cmd);
            pass.record_post(cmd);
        }

        // 7. Trace 日志：实际 draw path 证据（draw 数/开关/每实体材质数）
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Trace,
            "Vulkan",
            &format!(
                "PBR draw path: {} draws={} outlines={} materials={} textured={} real_skinned={} synthetic_skinned={} sky={} gizmo={} shadow={} bloom={} tonemap={}",
                settings.quality_label(),
                draws.len(),
                outlines.len(),
                self.pbr_material_overrides.len(),
                pbr_items.iter().filter(|item| item.texture.is_some()).count(),
                self.skinned_meshes.len(),
                scene.is_none() && self.skinned_meshes.is_empty() && self.pbr_skinned.is_some(),
                self.sky_enabled,
                self.gizmo_visible,
                pass.shadow_active(),
                pass.bloom_active(),
                settings.effective_tonemap()
            ),
            file!(),
            line!(),
        );
        Ok(())
    }

    /// 兼容宿主显式启用。未显式启用时，首帧会初始化相同的管线。
    pub fn enable_pipeline_system(&mut self) {
        self.ensure_registry().expect("初始化渲染管线失败");
    }

    fn ensure_registry(&mut self) -> Result<(), String> {
        if self.pipeline_registry.is_some() {
            return Ok(());
        }
        let vertices = crate::pbr_forward::gizmo_vertex_data();
        let (gizmo_buf, memory) = self.create_and_upload_buffer(
            bytemuck::cast_slice(&vertices), vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        self.gizmo_vertex_buffer = Some(gizmo_buf);
        self.gizmo_vertex_memory = Some(memory);

        let raster_pipeline = hezhou_render_pipeline::RasterPipeline::new(
            self.game_pipeline,
            self.game_pipeline_layout,
            self.outline_pipeline,
            self.fxaa_pipeline,
            self.fxaa_pipeline_layout,
            self.fxaa_descriptor_set_layout,
            self.fxaa_descriptor_pool,
            self.fxaa_descriptor_set,
            self.fxaa_sampler,
            self.game_render_pass,
            self.sky_pipeline,
            self.sky_pipeline_layout,
            self.light_ubo,
            self.light_ubo_memory,
            self.light_descriptor_set,
            self.default_texture_descriptor_set,
            self.texture_descriptor_set_layout,
            self.texture_descriptor_pool,
            self.light_descriptor_set_layout,
            self.light_descriptor_pool,
            self.game_mesh_buffer,
            self.game_mesh_buffer_memory,
            self.game_index_buffer,
            self.game_index_buffer_memory,
            gizmo_buf,
            self.offscreen_fxaa_image,
            self.offscreen_fxaa_image_memory,
            self.offscreen_fxaa_image_view,
            self.offscreen_fxaa_framebuffer,
            self.raster_preview_descriptor_set,
            self.preview_sampler,
            self.device.clone(),
        );
        
        // 获取物理设备内存属性
        let memory_properties = unsafe {
            self.instance.get_physical_device_memory_properties(self.physical_device)
        };
        
        // 创建PipelineRegistry
        let mut registry = hezhou_render_pipeline::PipelineRegistry::new(
            self.device.handle(),
            memory_properties,
        );
        
        // 注册RasterPipeline（自动设为活跃管线）
        registry.register(Box::new(raster_pipeline));
        
        // 用UIVulkanRenderer的现有offscreen资源覆盖PipelineResources的null handle
        // PipelineResources由register()分配，但初始为null handle
        // 需要填入真实handle，因为RasterPipeline::record()使用resources.offscreen_framebuffer等
        {
            let resources = registry.active_resources_mut();
            resources.offscreen_image = Some(self.offscreen_image);
            resources.offscreen_memory = Some(self.offscreen_image_memory);
            resources.offscreen_view = Some(self.offscreen_image_view);
            resources.offscreen_framebuffer = Some(self.offscreen_framebuffer);
            resources.depth_image = Some(self.depth_image);
            resources.depth_memory = Some(self.depth_image_memory);
            resources.depth_view = Some(self.depth_image_view);
            resources.fxaa_image = Some(self.offscreen_fxaa_image);
            resources.fxaa_memory = Some(self.offscreen_fxaa_image_memory);
            resources.fxaa_view = Some(self.offscreen_fxaa_image_view);
            resources.fxaa_framebuffer = Some(self.offscreen_fxaa_framebuffer);
            resources.vertex_buffer = Some(self.game_mesh_buffer);
            resources.vertex_buffer_memory = Some(self.game_mesh_buffer_memory);
            resources.index_buffer = Some(self.game_index_buffer);
            resources.index_buffer_memory = Some(self.game_index_buffer_memory);
        }
        
        self.pipeline_registry = Some(registry);
        self.sync_raster_assets();
        Ok(())
    }

    /// 获取pipeline_registry的只读引用
    pub fn pipeline_registry(&self) -> Option<&hezhou_render_pipeline::PipelineRegistry> {
        self.pipeline_registry.as_ref()
    }
    
    /// 获取pipeline_registry的可变引用
    pub fn pipeline_registry_mut(&mut self) -> Option<&mut hezhou_render_pipeline::PipelineRegistry> {
        self.pipeline_registry.as_mut()
    }
    
    /// 切换活跃渲染管线
    ///
    /// **重要**: 内部会调用device_wait_idle()确保GPU不再使用旧管线资源，
    /// 否则可能导致VK_ERROR_DEVICE_LOST。
    ///
    /// 切换流程:
    /// 1. device_wait_idle() — 硬性约束
    /// 2. 如果pipeline_name=="ray_tracing"且尚未注册，创建并注册RayTracePipeline
    /// 3. 构建临时RenderContext
    /// 4. registry.switch_pipeline(pipeline_name, &render_ctx)
    /// 5. take_pending_destroy() — 销毁旧管线资源
    ///
    /// 返回true表示切换成功，false表示失败（管线不存在等）
    pub fn switch_pipeline(&mut self, pipeline_name: &str) -> bool {
        let render_ctx = self.render_context();
        let registry = match self.pipeline_registry.as_mut() {
            Some(r) => r,
            None => return false,
        };
        
        // 2. device_wait_idle() — 硬性约束，否则VK_ERROR_DEVICE_LOST
        unsafe {
            self.device.device_wait_idle().expect("device_wait_idle failed before pipeline switch");
        }
        
        // 3. 如果pipeline_name=="ray_tracing"且尚未注册，创建并注册RayTracePipeline
        if pipeline_name == "ray_tracing" && !registry.pipeline_names().contains(&"ray_tracing") {
            let memory_properties = unsafe {
                self.instance.get_physical_device_memory_properties(self.physical_device)
            };
            let raytrace_pipeline = hezhou_render_pipeline::RayTracePipeline::new(
                self.device.clone(),
                memory_properties,
                self.offscreen_extent.width,
                self.offscreen_extent.height,
            );
            registry.register(Box::new(raytrace_pipeline));
        }
        
        if !registry.pipeline_names().contains(&pipeline_name) {
            return false;
        }

        // 5. 在switch_pipeline前，从active_resources取出renderer自有资源
        //    这些资源(offscreen/depth/fxaa/vertex/index)是renderer层拥有的核心渲染资源，
        //    不应被mark_for_destroy收集和销毁。
        //    .take()设为None，防止std::mem::take把它们带走→mark_for_destroy销毁
        let saved_offscreen_image = registry.active_resources_mut().offscreen_image.take();
        let saved_offscreen_memory = registry.active_resources_mut().offscreen_memory.take();
        let saved_offscreen_view = registry.active_resources_mut().offscreen_view.take();
        let saved_offscreen_framebuffer = registry.active_resources_mut().offscreen_framebuffer.take();
        let saved_depth_image = registry.active_resources_mut().depth_image.take();
        let saved_depth_memory = registry.active_resources_mut().depth_memory.take();
        let saved_depth_view = registry.active_resources_mut().depth_view.take();
        let saved_fxaa_image = registry.active_resources_mut().fxaa_image.take();
        let saved_fxaa_memory = registry.active_resources_mut().fxaa_memory.take();
        let saved_fxaa_view = registry.active_resources_mut().fxaa_view.take();
        let saved_fxaa_framebuffer = registry.active_resources_mut().fxaa_framebuffer.take();
        let saved_vertex_buffer = registry.active_resources_mut().vertex_buffer.take();
        let saved_vertex_buffer_memory = registry.active_resources_mut().vertex_buffer_memory.take();
        let saved_index_buffer = registry.active_resources_mut().index_buffer.take();
        let saved_index_buffer_memory = registry.active_resources_mut().index_buffer_memory.take();
        
        // 6. registry.switch_pipeline(pipeline_name, &render_ctx)
        let success = registry.switch_pipeline(pipeline_name, &render_ctx);
        
        // 7. take_pending_destroy() — 销毁旧管线资源（不含renderer自有资源）
        if success {
            let pending = registry.resource_manager_mut().take_pending_destroy();
            unsafe {
                for framebuffer in pending.framebuffers {
                    self.device.destroy_framebuffer(framebuffer, None);
                }
                for view in pending.image_views {
                    self.device.destroy_image_view(view, None);
                }
                for image in pending.images {
                    self.device.destroy_image(image, None);
                }
                for buffer in pending.buffers {
                    self.device.destroy_buffer(buffer, None);
                }
                for memory in pending.memories {
                    self.device.free_memory(memory, None);
                }
            }
        }

        // 8. 把renderer自有资源填回新的active_resources
        //    无论新管线是否needs_offscreen_target/needs_depth_attachment，
        //    draw_frame始终需要这些资源（预览窗渲染、UI pass等）
        if success {
            let resources = registry.active_resources_mut();
            resources.offscreen_image = saved_offscreen_image;
            resources.offscreen_memory = saved_offscreen_memory;
            resources.offscreen_view = saved_offscreen_view;
            resources.offscreen_framebuffer = saved_offscreen_framebuffer;
            resources.depth_image = saved_depth_image;
            resources.depth_memory = saved_depth_memory;
            resources.depth_view = saved_depth_view;
            resources.fxaa_image = saved_fxaa_image;
            resources.fxaa_memory = saved_fxaa_memory;
            resources.fxaa_view = saved_fxaa_view;
            resources.fxaa_framebuffer = saved_fxaa_framebuffer;
            resources.vertex_buffer = saved_vertex_buffer;
            resources.vertex_buffer_memory = saved_vertex_buffer_memory;
            resources.index_buffer = saved_index_buffer;
            resources.index_buffer_memory = saved_index_buffer_memory;
        }
        
        success
    }
    
    fn create_offscreen_image(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<(vk::Image, vk::DeviceMemory), String> {
        unsafe {
            let image = device.create_image(&vk::ImageCreateInfo {
                image_type: vk::ImageType::TYPE_2D,
                format,
                extent: vk::Extent3D {
                    width: extent.width,
                    height: extent.height,
                    depth: 1,
                },
                mip_levels: 1,
                array_layers: 1,
                samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::OPTIMAL,
                usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create offscreen image: {}", e))?;
            
            let mem_requirements = device.get_image_memory_requirements(image);
            let mem_properties = instance.get_physical_device_memory_properties(physical_device);
            
            let memory_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
                &mem_properties
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate offscreen memory: {}", e))?;
            
            device.bind_image_memory(image, memory, 0)
                .map_err(|e| format!("Failed to bind offscreen memory: {}", e))?;
            
            Ok((image, memory))
        }
    }
    
    fn create_depth_image(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        extent: vk::Extent2D,
    ) -> Result<(vk::Image, vk::DeviceMemory), String> {
        unsafe {
            let image = device.create_image(&vk::ImageCreateInfo {
                image_type: vk::ImageType::TYPE_2D,
                format: vk::Format::D32_SFLOAT,
                extent: vk::Extent3D {
                    width: extent.width,
                    height: extent.height,
                    depth: 1,
                },
                mip_levels: 1,
                array_layers: 1,
                samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::OPTIMAL,
                usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create depth image: {}", e))?;
            
            let mem_requirements = device.get_image_memory_requirements(image);
            let mem_properties = instance.get_physical_device_memory_properties(physical_device);
            
            let memory_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
                &mem_properties
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate depth memory: {}", e))?;
            
            device.bind_image_memory(image, memory, 0)
                .map_err(|e| format!("Failed to bind depth memory: {}", e))?;
            
            Ok((image, memory))
        }
    }
    
    fn create_sky_pipeline(device: &ash::Device, render_pass: vk::RenderPass) -> Result<(vk::Pipeline, vk::PipelineLayout), String> {
        let vert = Self::create_shader_module(device, include_bytes!("../../shaders/sky.vert.spv"))?;
        let frag = Self::create_shader_module(device, include_bytes!("../../shaders/sky.frag.spv"))?;
        unsafe {
            let layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo {
                push_constant_range_count: 1,
                p_push_constant_ranges: &vk::PushConstantRange {
                    stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    offset: 0,
                    size: 32,
                },
                ..Default::default()
            }, None).map_err(|e| format!("sky layout: {}", e))?;
            let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let pipeline = device.create_graphics_pipelines(vk::PipelineCache::null(), &[
                vk::GraphicsPipelineCreateInfo {
                    stage_count: 2,
                    p_stages: &[
                        vk::PipelineShaderStageCreateInfo { stage: vk::ShaderStageFlags::VERTEX, module: vert, p_name: b"main\0".as_ptr() as *const i8, ..Default::default() },
                        vk::PipelineShaderStageCreateInfo { stage: vk::ShaderStageFlags::FRAGMENT, module: frag, p_name: b"main\0".as_ptr() as *const i8, ..Default::default() },
                    ] as *const _,
                    p_vertex_input_state: &vk::PipelineVertexInputStateCreateInfo::default(),
                    p_input_assembly_state: &vk::PipelineInputAssemblyStateCreateInfo {
                        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                        ..Default::default()
                    },
                    p_viewport_state: &vk::PipelineViewportStateCreateInfo {
                        viewport_count: 1,
                        scissor_count: 1,
                        ..Default::default()
                    },
                    p_rasterization_state: &vk::PipelineRasterizationStateCreateInfo {
                        polygon_mode: vk::PolygonMode::FILL,
                        cull_mode: vk::CullModeFlags::NONE,
                        front_face: vk::FrontFace::COUNTER_CLOCKWISE,
                        line_width: 1.0,
                        ..Default::default()
                    },
                    p_multisample_state: &vk::PipelineMultisampleStateCreateInfo {
                        rasterization_samples: vk::SampleCountFlags::TYPE_1,
                        ..Default::default()
                    },
                    p_color_blend_state: &vk::PipelineColorBlendStateCreateInfo {
                        attachment_count: 1,
                        p_attachments: &vk::PipelineColorBlendAttachmentState {
                            blend_enable: vk::FALSE,
                            color_write_mask: vk::ColorComponentFlags::RGBA,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    p_dynamic_state: &vk::PipelineDynamicStateCreateInfo {
                        dynamic_state_count: dynamic_states.len() as u32,
                        p_dynamic_states: dynamic_states.as_ptr(),
                        ..Default::default()
                    },
                    layout,
                    render_pass,
                    subpass: 0,
                    ..Default::default()
                },
            ], None).map_err(|e| format!("sky pipeline: {:?}", e.1))?[0];
            device.destroy_shader_module(vert, None);
            device.destroy_shader_module(frag, None);
            Ok((pipeline, layout))
        }
    }

    fn create_shader_module(device: &ash::Device, spirv: &[u8]) -> Result<vk::ShaderModule, String> {
        let code: Vec<u32> = spirv.chunks_exact(4)
            .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
        
        unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo {
                code_size: code.len() * 4,
                p_code: code.as_ptr(),
                ..Default::default()
            }, None)
        }.map_err(|e| format!("Failed to create shader module: {}", e))
    }
    
    fn create_vertex_buffer(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        size: vk::DeviceSize,
    ) -> Result<(vk::Buffer, vk::DeviceMemory), String> {
        unsafe {
            let buffer = device.create_buffer(&vk::BufferCreateInfo {
                size,
                usage: vk::BufferUsageFlags::VERTEX_BUFFER,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create buffer: {}", e))?;
            
            let mem_requirements = device.get_buffer_memory_requirements(buffer);
            let mem_properties = instance.get_physical_device_memory_properties(physical_device);
            
            let mem_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                &mem_properties
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index: mem_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate memory: {}", e))?;
            
            device.bind_buffer_memory(buffer, memory, 0)
                .map_err(|e| format!("Failed to bind memory: {}", e))?;
            
            Ok((buffer, memory))
        }
    }
    
    /// 通用buffer创建方法（支持自定义usage flags和memory properties）
    fn create_buffer_with_usage(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        memory_properties: vk::MemoryPropertyFlags,
    ) -> Result<(vk::Buffer, vk::DeviceMemory), String> {
        unsafe {
            let buffer = device.create_buffer(&vk::BufferCreateInfo {
                size,
                usage,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create buffer: {}", e))?;
            
            let mem_requirements = device.get_buffer_memory_requirements(buffer);
            let mem_props = instance.get_physical_device_memory_properties(physical_device);
            
            let mem_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                memory_properties,
                &mem_props
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index: mem_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate memory: {}", e))?;
            
            device.bind_buffer_memory(buffer, memory, 0)
                .map_err(|e| format!("Failed to bind memory: {}", e))?;
            
            Ok((buffer, memory))
        }
    }
    
    fn create_font_texture(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
    ) -> Result<(vk::Image, vk::DeviceMemory), String> {
        unsafe {
            let image = device.create_image(&vk::ImageCreateInfo {
                image_type: vk::ImageType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                extent: vk::Extent3D { width: hezhou_ui::FontAtlas::SIZE, height: hezhou_ui::FontAtlas::SIZE, depth: 1 },
                mip_levels: 1,
                array_layers: 1,
                samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::LINEAR,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                initial_layout: vk::ImageLayout::PREINITIALIZED,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create font image: {}", e))?;
            
            let mem_requirements = device.get_image_memory_requirements(image);
            let mem_properties = instance.get_physical_device_memory_properties(physical_device);
            
            let mem_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                &mem_properties
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index: mem_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate font texture memory: {}", e))?;
            
            device.bind_image_memory(image, memory, 0)
                .map_err(|e| format!("Failed to bind font texture memory: {}", e))?;
            
            Ok((image, memory))
        }
    }
    
    /// 创建简单的2D纹理（LINEAR tiling + HOST_VISIBLE内存，适合小纹理如1x1 default texture）
    fn create_texture_2d_simple(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> Result<(vk::Image, vk::DeviceMemory), String> {
        unsafe {
            let image = device.create_image(&vk::ImageCreateInfo {
                image_type: vk::ImageType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                extent: vk::Extent3D { width, height, depth: 1 },
                mip_levels: 1,
                array_layers: 1,
                samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::LINEAR,
                usage: vk::ImageUsageFlags::SAMPLED,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                initial_layout: vk::ImageLayout::PREINITIALIZED,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create texture image: {}", e))?;
            
            let mem_requirements = device.get_image_memory_requirements(image);
            let mem_properties = instance.get_physical_device_memory_properties(physical_device);
            
            let mem_type_index = Self::find_memory_type(
                mem_requirements.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                &mem_properties
            );
            
            let memory = device.allocate_memory(&vk::MemoryAllocateInfo {
                allocation_size: mem_requirements.size,
                memory_type_index: mem_type_index,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to allocate texture memory: {}", e))?;
            
            device.bind_image_memory(image, memory, 0)
                .map_err(|e| format!("Failed to bind texture memory: {}", e))?;
            
            // 上传像素数据
            let data_ptr = device.map_memory(memory, 0, mem_requirements.size, vk::MemoryMapFlags::empty())
                .map_err(|e| format!("Failed to map texture memory: {}", e))?;
            
            // LINEAR tiling的image需要考虑row pitch对齐
            // 对于1x1纹理，row pitch通常等于4字节（R8G8B8A8），但Vulkan可能要求更大对齐
            // 安全做法：逐行拷贝，考虑可能的pitch差异
            let row_pitch = mem_requirements.size / height as u64;  // Vulkan保证size >= height * row_pitch
            if row_pitch == (width as u64 * 4) {
                // 无对齐padding，直接拷贝
                std::ptr::copy_nonoverlapping(data.as_ptr(), data_ptr as *mut u8, data.len());
            } else {
                // 有对齐padding，逐行拷贝
                for y in 0..height as usize {
                    let src_offset = y * width as usize * 4;
                    let dst_offset = y * row_pitch as usize;
                    std::ptr::copy_nonoverlapping(
                        data.as_ptr().add(src_offset),
                        (data_ptr as *mut u8).add(dst_offset),
                        width as usize * 4,
                    );
                }
            }
            
            device.unmap_memory(memory);
            
            Ok((image, memory))
        }
    }
    
    fn find_memory_type(type_filter: u32, properties: vk::MemoryPropertyFlags, mem_properties: &vk::PhysicalDeviceMemoryProperties) -> u32 {
        for i in 0..mem_properties.memory_type_count {
            if (type_filter & (1 << i)) != 0 
                && mem_properties.memory_types[i as usize].property_flags.contains(properties) {
                return i;
            }
        }
        0
    }
    
    pub fn setup_ui(&mut self) {
        let ui = self.ui_system.lock();
        let tree = ui.get_widget_tree();
        
        let mut tree_guard = tree.lock();
        
        let mut root_panel = Panel::new();
        // Root panel uses extent dimensions directly.
        // Widget tree coordinates share the same pixel space as extent.
        root_panel.set_layout(Layout::new(0.0, 0.0, self.extent.width as f32, self.extent.height as f32));
        root_panel.set_style(Style::new().with_background(Color::transparent()));
        tree_guard.set_root(Box::new(root_panel));
        
        if let Some(root_id) = tree_guard.root {
            let mut vstack = hezhou_ui::widgets::VStack::new()
                .with_spacing(16.0);
            vstack.set_layout(Layout::new(
                (self.extent.width as f32 - 200.0) / 2.0,
                (self.extent.height as f32 - 150.0) / 2.0,
                0.0,
                0.0,
            ));
            let vstack_id = vstack.id();
            tree_guard.add_widget(Box::new(vstack), root_id);
            
            let mut button = Button::new("Click Me");
            button.set_layout(Layout::new(0.0, 0.0, 150.0, 40.0));
            self.button_id = button.id().id;
            
            ui_set_primary_button_id(self.button_id);
            
            self.dfx.lock().get_logger().lock().log(
                LogLevel::Info,
                "UI",
                &format!("Button created with id={}", self.button_id),
                file!(),
                line!()
            );
            
            let clicked_flag = Arc::clone(&self.button_clicked);
            
            button.set_on_click(Box::new(move || {
                clicked_flag.store(true, Ordering::SeqCst);
            }));
            
            tree_guard.add_widget(Box::new(button), vstack_id);
            
            let mut label = Label::new("Welcome to Hezhou UI!");
            label.set_text_style(TextStyle::new().with_size(16.0).with_color(Color::white()));
            tree_guard.add_widget(Box::new(label), vstack_id);
            
            let mut text_edit = TextEdit::new();
            text_edit.set_text("Type here...");
            text_edit.set_layout(Layout::new(0.0, 0.0, 200.0, 40.0));
            tree_guard.add_widget(Box::new(text_edit), vstack_id);
            
            let mut hint_label = Label::new("Press SPACE to change text");
            hint_label.set_text_style(TextStyle::new().with_size(16.0).with_color(Color::new(1.0, 1.0, 0.0, 1.0)));
            hint_label.set_layout(Layout::new(10.0, 10.0, 500.0, 30.0));
            tree_guard.add_widget(Box::new(hint_label), root_id);
            
            self.dfx.lock().get_logger().lock().log(LogLevel::Info, "UI", "VStack created with Button and Label", file!(), line!());
            
            let mut atlas = ui.get_font_atlas().lock();
            tree_guard.ensure_text_rasterized(&mut atlas);
            tree_guard.perform_layout(&atlas);
            tree_guard.recenter_widget(vstack_id, self.extent.width as f32, self.extent.height as f32);
            tree_guard.perform_layout(&atlas);
        }
    }

    pub fn get_button_id(&self) -> u64 {
        self.button_id
    }

    /// 脚本将控件挂到根面板，首帧统一上传图集。
    pub fn setup_ui_for_script(&mut self) {
        let tree = self.ui_system.lock().get_widget_tree();
        let mut root = Panel::new();
        root.set_layout(Layout::new(0., 0., self.extent.width as f32, self.extent.height as f32));
        root.set_style(Style::new().with_background(Color::transparent()));
        tree.lock().set_root(Box::new(root));
    }

    pub fn get_widget_tree_handle(&self) -> WidgetTreeHandle {
        let ui = self.ui_system.lock();
        let tree = ui.get_widget_tree();
        Box::into_raw(Box::new(tree)) as WidgetTreeHandle
    }
    
    pub fn get_event_dispatcher_handle(&self) -> hezhou_ui::ffi::EventDispatcherHandle {
        let ui = self.ui_system.lock();
        let dispatcher = ui.get_event_dispatcher();
        Box::into_raw(Box::new(dispatcher)) as hezhou_ui::ffi::EventDispatcherHandle
    }
    
    pub fn get_ui_system(&self) -> Arc<Mutex<UISystem>> {
        Arc::clone(&self.ui_system)
    }
    
    pub fn get_content_scale(&self) -> f32 {
        self.content_scale
    }
    
    pub fn is_space_pressed(&self) -> bool {
        self.space_pressed || self.window.get_key(Key::Space) == Action::Press
    }
    
    pub fn consume_space_press(&mut self) {
        self.space_pressed = false;
    }
    
    pub fn is_s_pressed(&self) -> bool {
        self.s_pressed || self.window.get_key(Key::S) == Action::Press
    }
    
    pub fn consume_s_press(&mut self) {
        self.s_pressed = false;
    }
    
    pub fn is_p_pressed(&self) -> bool {
        self.p_pressed || self.window.get_key(Key::P) == Action::Press
    }
    
    pub fn consume_p_press(&mut self) {
        self.p_pressed = false;
    }

    // === Player 键盘持续按键状态（task-58） ===

    /// 查询按键是否持续按下（Player host 每帧调用）
    ///
    /// `keycode` 为 `hezhou_platform::KeyCode as u32`
    /// （A=1, D=4, S=19, W=23, Space=37, Escape=39）；未知键（0）始终返回 false。
    pub fn is_key_down(&self, keycode: u32) -> bool {
        self.key_state.is_down(keycode)
    }

    /// 清空按键状态（窗口失焦/切场景时由宿主调用）
    pub fn clear_key_state(&mut self) {
        self.key_state.clear();
    }

    /// 当前按下的键码列表（升序，供测试/调试）
    pub fn pressed_keys(&self) -> Vec<u32> {
        self.key_state.pressed_keys()
    }

    /// 只读 KeyState（纯逻辑结构，可在无窗口测试中直接复用）
    pub fn key_state(&self) -> &crate::key_state::KeyState {
        &self.key_state
    }
    
unsafe fn recreate_swapchain(&mut self) -> Result<(), String> {
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "recreate_swapchain: calling device_wait_idle...", file!(), line!());
        self.device.device_wait_idle()
            .map_err(|e| format!("Failed to wait for device idle: {}", e))?;
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "recreate_swapchain: device_wait_idle done, destroying old framebuffers...", file!(), line!());
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "recreate_swapchain: device_wait_idle done", file!(), line!());
        
        for (i, framebuffer) in self.framebuffers.iter().enumerate() {
            self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", &format!("recreate_swapchain: destroying framebuffer {}...", i), file!(), line!());
            self.device.destroy_framebuffer(*framebuffer, None);
        }
        for (i, view) in self.swapchain_image_views.iter().enumerate() {
            self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", &format!("recreate_swapchain: destroying image_view {}...", i), file!(), line!());
            self.device.destroy_image_view(*view, None);
        }
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "recreate_swapchain: old swapchain resources destroyed, creating new swapchain...", file!(), line!());
        
        let surface_caps = self.surface_loader.get_physical_device_surface_capabilities(self.physical_device, self.surface)
            .map_err(|e| format!("Failed to get surface caps: {}", e))?;
        
        let extent = if surface_caps.current_extent.width != u32::MAX {
            surface_caps.current_extent
        } else {
            self.new_extent
        };
        
        let old_swapchain = self.swapchain;
        
        let swapchain = self.swapchain_loader.create_swapchain(&vk::SwapchainCreateInfoKHR {
            surface: self.surface,
            min_image_count: 2,
            image_format: self.swapchain_format,
            image_color_space: self.swapchain_color_space,
            image_extent: extent,
            image_array_layers: 1,
            image_usage: ui_swapchain_usage(&surface_caps),
            image_sharing_mode: vk::SharingMode::EXCLUSIVE,
            pre_transform: surface_caps.current_transform,
            composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
            present_mode: vk::PresentModeKHR::FIFO,
            clipped: vk::TRUE,
            old_swapchain,
            ..Default::default()
        }, None).map_err(|e| format!("Failed to recreate swapchain: {}", e))?;
        
        self.swapchain_usage = ui_swapchain_usage(&surface_caps);
        self.swapchain_loader.destroy_swapchain(old_swapchain, None);
        
        let swapchain_images = self.swapchain_loader.get_swapchain_images(swapchain)
            .map_err(|e| format!("Failed to get swapchain images: {}", e))?;
        
        let swapchain_image_views: Vec<vk::ImageView> = swapchain_images.iter()
            .map(|image| {
                self.device.create_image_view(&vk::ImageViewCreateInfo {
                    image: *image,
                    view_type: vk::ImageViewType::TYPE_2D,
                    format: self.swapchain_format,
                    subresource_range: vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    },
                    ..Default::default()
                }, None)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Failed to create image views: {}", e))?;
        
        let framebuffers: Vec<vk::Framebuffer> = swapchain_image_views.iter()
            .map(|view| {
                self.device.create_framebuffer(&vk::FramebufferCreateInfo {
                    render_pass: self.render_pass,
                    attachment_count: 1,
                    p_attachments: view,
                    width: extent.width,
                    height: extent.height,
                    layers: 1,
                    ..Default::default()
                }, None)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Failed to create framebuffers: {}", e))?;
        
        self.swapchain = swapchain;
        self.swapchain_images = swapchain_images;
        self.swapchain_image_views = swapchain_image_views;
        self.framebuffers = framebuffers;
        self.extent = extent;
        
        self.input_handler.lock().set_screen_size(extent.width as f32, extent.height as f32);
        
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!("Swapchain recreated {}x{}", extent.width, extent.height),
            file!(),
            line!()
        );
        
        Ok(())
    }
    
    fn update_ui_layout(&mut self) {
        let (w, h) = (self.extent.width as f32, self.extent.height as f32);
        hezhou_ui::thunk::ui_set_screen_size(w, h);
        // 脚本的 resize 回调会立即读取预览大小。先完成布局并释放所有锁。
        {
            let ui = self.ui_system.lock();
            let tree = ui.get_widget_tree();
            let mut tree = tree.lock();
            if let Some(root) = tree.root {
                if let Some(panel) = tree.get_widget_mut(root) {
                    panel.set_layout(Layout::new(0., 0., w, h));
                }
            }
            let mut atlas = ui.get_font_atlas().lock();
            tree.ensure_text_rasterized(&mut atlas);
            tree.perform_layout(&atlas);
        }
        hezhou_ui::ffi::ui_trigger_resize(w, h);
    }

    unsafe fn wait_for_other_frames(&self) -> Result<(), String> {
        for (i, fence) in self.in_flight_fences.iter().enumerate() {
            if i != self.current_frame {
                self.device.wait_for_fences(std::slice::from_ref(fence), true, u64::MAX)
                    .map_err(|e| format!("等待第 {i} 帧完成失败 {e}"))?;
            }
        }
        Ok(())
    }

    pub fn should_close(&self) -> bool {
        self.window.should_close()
    }

    /// 兼容独立窗口。由宿主调度更新的编辑器与 Player 直接调用 draw_prepared_frame。
    pub fn draw_frame(&mut self) -> Result<bool, String> {
        if self.should_close() {
            return Ok(false);
        }
        
        let current_time = self.glfw.get_time();
        let delta_time = if self.last_frame_time > 0.0 {
            (current_time - self.last_frame_time) as f32 * 1000.0
        } else {
            16.0
        };
        self.last_frame_time = current_time;
        
        hezhou_ui::ffi::ui_trigger_update(delta_time);
        self.draw_prepared_frame(delta_time)
    }

    pub fn draw_prepared_frame(&mut self, delta_ms: f32) -> Result<bool, String> {
        if self.should_close() {
            return Ok(false);
        }
        
        if self.needs_resize {
            unsafe {
                self.recreate_swapchain()?;
                self.update_ui_layout();
            }
            self.needs_resize = false;
        }
        
        if self.button_clicked.swap(false, Ordering::SeqCst) {
            let tree = self.ui_system.lock().get_widget_tree();
            let mut tree = tree.lock();
            let id = hezhou_ui::WidgetId::from_raw(self.button_id);
            if let Some(button) = tree.get_widget_mut(id)
                .and_then(|widget| widget.as_any_mut().downcast_mut::<Button>()) {
                button.set_text("hello");
            }
        }

        unsafe {
            let Some(image_index) = self.begin_frame()? else {
                return Ok(true);
            };
            self.record_game_pass(image_index as usize, delta_ms)?;
            self.record_ui_pass(image_index as usize)?;
            self.submit_frame(image_index)?;
        }
        Ok(true)
    }

    /// 等待复用当前帧资源。交换链失效时保留已发信号的栅栏，下一帧再分配。
    unsafe fn begin_frame(&mut self) -> Result<Option<u32>, String> {
        let frame = self.current_frame;
        self.device.wait_for_fences(&[self.in_flight_fences[frame]], true, u64::MAX)
            .map_err(|e| format!("等待帧栅栏失败 {e}"))?;
        if self.pending_offscreen_resize.is_some() {
            self.wait_for_other_frames()?;
            self.apply_pending_offscreen_resize()?;
        }
        let (image, suboptimal) = match self.swapchain_loader.acquire_next_image(
            self.swapchain, u64::MAX, self.image_available_semaphores[frame], vk::Fence::null(),
        ) {
            Ok(result) => result,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.needs_resize = true;
                return Ok(None);
            }
            Err(e) => return Err(format!("获取交换链图像失败 {e}")),
        };
        self.needs_resize |= suboptimal;
        let cmd = self.command_buffers[image as usize];
        self.device.reset_command_buffer(cmd, vk::CommandBufferResetFlags::RELEASE_RESOURCES)
            .map_err(|e| format!("重置命令缓冲失败 {e}"))?;
        self.device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())
            .map_err(|e| format!("开始记录命令缓冲失败 {e}"))?;
        Ok(Some(image))
    }

    unsafe fn submit_frame(&mut self, image: u32) -> Result<(), String> {
        let frame = self.current_frame;
        let cmd = self.command_buffers[image as usize];
        self.device.end_command_buffer(cmd)
            .map_err(|e| format!("结束记录命令缓冲失败 {e}"))?;
        let wait = [self.image_available_semaphores[frame]];
        let signal = [self.render_finished_semaphores[frame]];
        let fence = self.in_flight_fences[frame];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&wait)
            .wait_dst_stage_mask(&[vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT])
            .command_buffers(std::slice::from_ref(&cmd))
            .signal_semaphores(&signal);
        self.device.reset_fences(&[fence])
            .map_err(|e| format!("重置帧栅栏失败 {e}"))?;
        self.device.queue_submit(self.queue, &[submit], fence)
            .map_err(|e| format!("提交渲染命令失败 {e}"))?;
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&signal)
            .swapchains(std::slice::from_ref(&self.swapchain))
            .image_indices(std::slice::from_ref(&image));
        match self.swapchain_loader.queue_present(self.queue, &present) {
            Ok(suboptimal) => self.needs_resize |= suboptimal,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.needs_resize = true,
            Err(e) => return Err(format!("呈现交换链图像失败 {e}")),
        }
        self.current_frame = (frame + 1) % self.image_available_semaphores.len();
        self.frame_counter += 1;
        self.frame_count += 1;
        self.first_frame = false;
        Ok(())
    }
    
pub fn process_events(&mut self) {
        self.glfw.poll_events();
        
        let events: Vec<_> = glfw::flush_messages(&self.event_receiver).collect();
        
        for (_, event) in events {
            match event {
                WindowEvent::MouseButton(button, action, _) => {
                    let x = self.window.get_cursor_pos().0 as f32;
                    let y = self.window.get_cursor_pos().1 as f32;
                    
                    let ui_button = match button {
                        glfw::MouseButtonLeft => MouseButton::Left,
                        glfw::MouseButtonRight => MouseButton::Right,
                        glfw::MouseButtonMiddle => MouseButton::Middle,
                        _ => MouseButton::Left,
                    };
                    
                    let ui_action = match action {
                        glfw::Action::Press => MouseAction::Press,
                        glfw::Action::Release => MouseAction::Release,
                        glfw::Action::Repeat => MouseAction::Press,
                    };
                    
                    let mouse_event = MouseEvent {
                        action: ui_action,
                        button: ui_button,
                        x,
                        y,
                        dx: 0.0,
                        dy: 0.0,
                    };
                    
                    self.input_handler.lock().on_mouse_event(&mouse_event, self.frame_count);
                }
                WindowEvent::CursorPos(x, y) => {
                    let mouse_event = MouseEvent {
                        action: MouseAction::Move,
                        button: MouseButton::Left,
                        x: x as f32,
                        y: y as f32,
                        dx: 0.0,
                        dy: 0.0,
                    };
                    
                    self.input_handler.lock().on_mouse_event(&mouse_event, self.frame_count);
                }
                WindowEvent::Scroll(dx, dy) => {
                    let (x, y) = self.window.get_cursor_pos();
                    let mouse_event = MouseEvent {
                        action: MouseAction::Scroll,
                        button: MouseButton::None,
                        x: x as f32,
                        y: y as f32,
                        dx: dx as f32,
                        dy: dy as f32,
                    };
                    self.input_handler.lock().on_mouse_event(&mouse_event, self.frame_count);
                }
                WindowEvent::Key(key, _, action, mods) => {
                    let action_raw = match action {
                        glfw::Action::Press => 1,
                        glfw::Action::Release => 0,
                        glfw::Action::Repeat => 2,
                    };
                    
                    // Space 和 S 只在 Press 时处理
                    if action_raw == 1 {  // GLFW Press
                        if key == Key::Space {
                            self.space_pressed = true;
                        }
                        if key == Key::S {
                            self.s_pressed = true;
                        }
                        if key == Key::P {
                            self.p_pressed = true;
                        }
                        if key == Key::F12 {
                            // Take diagnostic screenshot
                            let _ = self.capture_screenshot("screenshots/layout_diagnostic.png");
                        }
                    }
                    
                    // Generic key event handler: dispatch ALL keys with proper modifier state
                    let keycode = convert_glfw_key(key);
                    if keycode != KeyCode::Unknown {
                        let key_action = match action_raw {
                            1 => KeyAction::Press,
                            0 => KeyAction::Release,
                            2 => KeyAction::Repeat,
                            _ => KeyAction::Press,
                        };
                        let key_modifiers = KeyModifiers {
                            shift: mods.contains(glfw::Modifiers::Shift),
                            ctrl: mods.contains(glfw::Modifiers::Control),
                            alt: mods.contains(glfw::Modifiers::Alt),
                        };
                        self.input_handler.lock().on_key_event(&KeyEvent {
                            action: key_action,
                            keycode,
                            modifiers: key_modifiers,
                        }, self.frame_count);
                        // 维护持续按键状态（Press/Repeat 置位，Release 清位）
                        self.key_state
                            .apply(crate::key_state::keycode_to_u32(keycode), key_action);
                    }
                }
                WindowEvent::Char(codepoint) => {
                    if codepoint >= ' ' {
                        self.input_handler.lock().on_char_event(&CharEvent {
                            codepoint: codepoint as u32,
                        }, self.frame_count);
                    }
                }
                WindowEvent::Close => {
                    self.window.set_should_close(true);
                }
                WindowEvent::Size(width, height) => {
                    if width > 0 && height > 0 {
                        self.needs_resize = true;
                        self.new_extent = vk::Extent2D { 
                            width: width as u32, 
                            height: height as u32 
                        };
                        self.dfx.lock().get_logger().lock().log(
                            LogLevel::Info, 
                            "GLFW", 
                            &format!("Window resized to {}x{}", width, height), 
                            file!(), 
                            line!()
                        );
                    }
                }
                _ => {}
            }
        }
        
        hezhou_ui::thunk::flush_pending_callbacks();
    }
    
    pub fn get_frame_count(&self) -> u64 {
        self.frame_count
    }
    
    pub fn get_extent(&self) -> (u32, u32) {
        (self.extent.width, self.extent.height)
    }
    
    pub fn get_glfw_time(&self) -> f64 {
        self.glfw.get_time()
    }
    
    pub fn capture_screenshot(&mut self, filepath: &str) -> Result<(), String> {
        if !self.swapchain_usage.contains(vk::ImageUsageFlags::TRANSFER_SRC)
            || !matches!(self.swapchain_format, vk::Format::R8G8B8A8_UNORM | vk::Format::R8G8B8A8_SRGB
                | vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB)
        {
            return Err("当前交换链不支持读取 8 位 RGBA/BGRA 截图".to_string());
        }
        unsafe {
            self.device.device_wait_idle()
                .map_err(|e| format!("Failed to wait for device idle: {}", e))?;
            
            let fence = self.device.create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| format!("Failed to create fence: {}", e))?;
            
            let (image_index, _suboptimal) = self.swapchain_loader.acquire_next_image(
                self.swapchain,
                u64::MAX,
                vk::Semaphore::null(),
                fence
            ).map_err(|e| format!("Failed to acquire image: {}", e))?;
            
            self.device.wait_for_fences(&[fence], true, u64::MAX)
                .map_err(|e| format!("Failed to wait for fence: {}", e))?;
            self.device.destroy_fence(fence, None);
            
            let image_index_usize = image_index as usize;
            let swapchain_image = self.swapchain_images[image_index_usize];
            
            let width = self.extent.width;
            let height = self.extent.height;
            let buffer_size = (width * height * 4) as usize;
            
            let buffer_create_info = vk::BufferCreateInfo {
                size: buffer_size as u64,
                usage: vk::BufferUsageFlags::TRANSFER_DST,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                flags: vk::BufferCreateFlags::empty(),
                queue_family_index_count: 0,
                p_queue_family_indices: std::ptr::null(),
                _marker: std::marker::PhantomData,
                s_type: vk::StructureType::BUFFER_CREATE_INFO,
                p_next: std::ptr::null(),
            };
            
            let buffer = self.device.create_buffer(&buffer_create_info, None)
                .map_err(|e| format!("Failed to create buffer: {}", e))?;
            
            let memory_requirements = self.device.get_buffer_memory_requirements(buffer);
            
            let memory_properties = self.instance.get_physical_device_memory_properties(self.physical_device);
            let memory_type_index = memory_properties.memory_types.iter().enumerate()
                .find(|(i, mem_type)| {
                    (memory_requirements.memory_type_bits & (1 << i)) != 0
                        && mem_type.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)
                })
                .map(|(i, _)| i as u32)
                .expect("Failed to find suitable memory type");
            
            let allocate_info = vk::MemoryAllocateInfo {
                allocation_size: memory_requirements.size,
                memory_type_index,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::MEMORY_ALLOCATE_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let buffer_memory = self.device.allocate_memory(&allocate_info, None)
                .map_err(|e| format!("Failed to allocate buffer memory: {}", e))?;
            
            self.device.bind_buffer_memory(buffer, buffer_memory, 0)
                .map_err(|e| format!("Failed to bind buffer memory: {}", e))?;
            
            let command_buffer_allocate_info = vk::CommandBufferAllocateInfo {
                command_pool: self.command_pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: 1,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::COMMAND_BUFFER_ALLOCATE_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let command_buffers = self.device.allocate_command_buffers(&command_buffer_allocate_info)
                .map_err(|e| format!("Failed to allocate command buffers: {}", e))?;
            let command_buffer = command_buffers[0];
            
            let begin_info = vk::CommandBufferBeginInfo {
                flags: vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT,
                p_inheritance_info: std::ptr::null(),
                p_next: std::ptr::null(),
                s_type: vk::StructureType::COMMAND_BUFFER_BEGIN_INFO,
                _marker: std::marker::PhantomData,
            };
            
            self.device.begin_command_buffer(command_buffer, &begin_info)
                .map_err(|e| format!("Failed to begin command buffer: {}", e))?;
            
            let image_barrier = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                new_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: swapchain_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: vk::AccessFlags::MEMORY_READ,
                dst_access_mask: vk::AccessFlags::TRANSFER_READ,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::IMAGE_MEMORY_BARRIER,
                _marker: std::marker::PhantomData,
            };
            
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[image_barrier]
            );
            
            let buffer_image_copy = vk::BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
                image_extent: vk::Extent3D { width, height, depth: 1 },
            };
            
            self.device.cmd_copy_image_to_buffer(
                command_buffer,
                swapchain_image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer,
                &[buffer_image_copy]
            );
            
            let image_barrier2 = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                new_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: swapchain_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: vk::AccessFlags::TRANSFER_READ,
                dst_access_mask: vk::AccessFlags::MEMORY_READ,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::IMAGE_MEMORY_BARRIER,
                _marker: std::marker::PhantomData,
            };
            
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[image_barrier2]
            );
            
            self.device.end_command_buffer(command_buffer)
                .map_err(|e| format!("Failed to end command buffer: {}", e))?;
            
            let submit_info = vk::SubmitInfo {
                wait_semaphore_count: 0,
                p_wait_semaphores: std::ptr::null(),
                p_wait_dst_stage_mask: std::ptr::null(),
                command_buffer_count: 1,
                p_command_buffers: &command_buffer,
                signal_semaphore_count: 0,
                p_signal_semaphores: std::ptr::null(),
                p_next: std::ptr::null(),
                s_type: vk::StructureType::SUBMIT_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let fence = self.device.create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| format!("Failed to create fence: {}", e))?;
            
            self.device.queue_submit(self.queue, &[submit_info], fence)
                .map_err(|e| format!("Failed to submit queue: {}", e))?;
            
            self.device.wait_for_fences(&[fence], true, u64::MAX)
                .map_err(|e| format!("Failed to wait for fence: {}", e))?;
            
            self.device.destroy_fence(fence, None);
            
            let data_ptr = self.device.map_memory(buffer_memory, 0, buffer_size as u64, vk::MemoryMapFlags::empty())
                .map_err(|e| format!("Failed to map memory: {}", e))?;
            
            let data_slice = std::slice::from_raw_parts(data_ptr as *const u8, buffer_size);
            
            // 全窗口截图读取交换链，与使用固定 RGBA 格式的场景预览分开处理。
            let mut pixels = data_slice.to_vec();
            screenshot_rgba(self.swapchain_format, &mut pixels);

            self.device.unmap_memory(buffer_memory);
            
            let img_buffer: image::ImageBuffer<image::Rgba<u8>, Vec<u8>> = 
                image::ImageBuffer::from_raw(width, height, pixels)
                    .expect("Failed to create image buffer");
            
            img_buffer.save(filepath)
                .map_err(|e| format!("Failed to save image: {}", e))?;
            
            self.device.free_command_buffers(self.command_pool, &command_buffers);
            self.device.destroy_buffer(buffer, None);
            self.device.free_memory(buffer_memory, None);
            
            self.device.device_wait_idle()
                .map_err(|e| format!("Failed to wait for device idle after screenshot: {}", e))?;
            
            let present_info = vk::PresentInfoKHR {
                wait_semaphore_count: 0,
                p_wait_semaphores: std::ptr::null(),
                swapchain_count: 1,
                p_swapchains: &self.swapchain,
                p_image_indices: &image_index,
                p_results: std::ptr::null_mut(),
                p_next: std::ptr::null(),
                s_type: vk::StructureType::PRESENT_INFO_KHR,
                _marker: std::marker::PhantomData,
            };
            
            self.swapchain_loader.queue_present(self.queue, &present_info).ok();
            
            self.dfx.lock().get_logger().lock().log(
                LogLevel::Info,
                "Screenshot",
                &format!("Screenshot saved to {}", filepath),
                file!(),
                line!()
            );
            
            Ok(())
        }
    }
    
    /// 截取预览窗(game preview)画面并保存为PNG文件
    ///
    /// 从offscreen_image读取像素数据（即game pass渲染结果 — 3D场景），
    /// 不同于capture_screenshot截取的是swapchain全窗口画面。
    /// offscreen_image当前在SHADER_READ_ONLY_OPTIMAL layout，
    /// 需要先transition到TRANSFER_SRC_OPTIMAL再复制到host buffer。
    pub fn capture_preview_screenshot(&mut self, filepath: &str) -> Result<(), String> {
        unsafe {
            self.device.device_wait_idle()
                .map_err(|e| format!("Failed to wait for device idle: {}", e))?;
            
            // 截图源：使用当前帧实际渲染结果的image
            // rasterization: offscreen_image (经FXAA后)
            // ray_tracing: RayTracePipeline.output_image (compute shader输出)
            let source_image = self.screenshot_source_image;
            let width = self.screenshot_source_extent.width;
            let height = self.screenshot_source_extent.height;
            let buffer_size = (width * height * 4) as usize;
            
            // 创建host可见buffer用于接收像素数据
            let buffer_create_info = vk::BufferCreateInfo {
                size: buffer_size as u64,
                usage: vk::BufferUsageFlags::TRANSFER_DST,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                flags: vk::BufferCreateFlags::empty(),
                queue_family_index_count: 0,
                p_queue_family_indices: std::ptr::null(),
                _marker: std::marker::PhantomData,
                s_type: vk::StructureType::BUFFER_CREATE_INFO,
                p_next: std::ptr::null(),
            };
            
            let buffer = self.device.create_buffer(&buffer_create_info, None)
                .map_err(|e| format!("Failed to create buffer: {}", e))?;
            
            let memory_requirements = self.device.get_buffer_memory_requirements(buffer);
            
            let memory_properties = self.instance.get_physical_device_memory_properties(self.physical_device);
            let memory_type_index = memory_properties.memory_types.iter().enumerate()
                .find(|(i, mem_type)| {
                    (memory_requirements.memory_type_bits & (1 << i)) != 0
                        && mem_type.property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)
                })
                .map(|(i, _)| i as u32)
                .expect("Failed to find suitable memory type");
            
            let allocate_info = vk::MemoryAllocateInfo {
                allocation_size: memory_requirements.size,
                memory_type_index,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::MEMORY_ALLOCATE_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let buffer_memory = self.device.allocate_memory(&allocate_info, None)
                .map_err(|e| format!("Failed to allocate buffer memory: {}", e))?;
            
            self.device.bind_buffer_memory(buffer, buffer_memory, 0)
                .map_err(|e| format!("Failed to bind buffer memory: {}", e))?;
            
            // 分配command buffer用于copy操作
            let command_buffer_allocate_info = vk::CommandBufferAllocateInfo {
                command_pool: self.command_pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: 1,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::COMMAND_BUFFER_ALLOCATE_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let command_buffers = self.device.allocate_command_buffers(&command_buffer_allocate_info)
                .map_err(|e| format!("Failed to allocate command buffers: {}", e))?;
            let command_buffer = command_buffers[0];
            
            let begin_info = vk::CommandBufferBeginInfo {
                flags: vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT,
                p_inheritance_info: std::ptr::null(),
                p_next: std::ptr::null(),
                s_type: vk::StructureType::COMMAND_BUFFER_BEGIN_INFO,
                _marker: std::marker::PhantomData,
            };
            
            self.device.begin_command_buffer(command_buffer, &begin_info)
                .map_err(|e| format!("Failed to begin command buffer: {}", e))?;
            
            // Transition截图源image → TRANSFER_SRC_OPTIMAL
            // 必须考虑first_frame: resize后或初始帧，image可能是UNDEFINED layout
            // ray_tracing模式下output_image的layout是SHADER_READ_ONLY_OPTIMAL
            let (old_layout, src_access, src_stage) = if self.first_frame {
                (vk::ImageLayout::UNDEFINED, vk::AccessFlags::empty(), vk::PipelineStageFlags::TOP_OF_PIPE)
            } else {
                (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::FRAGMENT_SHADER)
            };
            let image_barrier = vk::ImageMemoryBarrier {
                old_layout,
                new_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: source_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: src_access,
                dst_access_mask: vk::AccessFlags::TRANSFER_READ,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::IMAGE_MEMORY_BARRIER,
                _marker: std::marker::PhantomData,
            };
            
            self.device.cmd_pipeline_barrier(
                command_buffer,
                src_stage,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[image_barrier]
            );
            
            // Copy截图源image → buffer
            let buffer_image_copy = vk::BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
                image_extent: vk::Extent3D { width, height, depth: 1 },
            };
            
            self.device.cmd_copy_image_to_buffer(
                command_buffer,
                source_image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer,
                &[buffer_image_copy]
            );
            
            // Transition截图源image back: TRANSFER_SRC_OPTIMAL → SHADER_READ_ONLY_OPTIMAL
            let image_barrier2 = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: source_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_access_mask: vk::AccessFlags::TRANSFER_READ,
                dst_access_mask: vk::AccessFlags::SHADER_READ,
                p_next: std::ptr::null(),
                s_type: vk::StructureType::IMAGE_MEMORY_BARRIER,
                _marker: std::marker::PhantomData,
            };
            
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[image_barrier2]
            );
            
            self.device.end_command_buffer(command_buffer)
                .map_err(|e| format!("Failed to end command buffer: {}", e))?;
            
            // Submit + wait
            let submit_info = vk::SubmitInfo {
                wait_semaphore_count: 0,
                p_wait_semaphores: std::ptr::null(),
                p_wait_dst_stage_mask: std::ptr::null(),
                command_buffer_count: 1,
                p_command_buffers: &command_buffer,
                signal_semaphore_count: 0,
                p_signal_semaphores: std::ptr::null(),
                p_next: std::ptr::null(),
                s_type: vk::StructureType::SUBMIT_INFO,
                _marker: std::marker::PhantomData,
            };
            
            let fence = self.device.create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| format!("Failed to create fence: {}", e))?;
            
            self.device.queue_submit(self.queue, &[submit_info], fence)
                .map_err(|e| format!("Failed to submit queue: {}", e))?;
            
            self.device.wait_for_fences(&[fence], true, u64::MAX)
                .map_err(|e| format!("Failed to wait for fence: {}", e))?;
            
            self.device.destroy_fence(fence, None);
            
            // 读取像素数据
            let data_ptr = self.device.map_memory(buffer_memory, 0, buffer_size as u64, vk::MemoryMapFlags::empty())
                .map_err(|e| format!("Failed to map memory: {}", e))?;
            
            let data_slice = std::slice::from_raw_parts(data_ptr as *const u8, buffer_size);
            let pixels: Vec<u8> = data_slice.to_vec();
            
            // offscreen格式是R8G8B8A8_UNORM，像素数据已经是RGBA顺序，无需转换
            
            self.device.unmap_memory(buffer_memory);
            
            // 保存PNG
            let img_buffer: image::ImageBuffer<image::Rgba<u8>, Vec<u8>> = 
                image::ImageBuffer::from_raw(width, height, pixels)
                    .expect("Failed to create image buffer");
            
            img_buffer.save(filepath)
                .map_err(|e| format!("Failed to save image: {}", e))?;
            
            // 清理临时资源
            self.device.free_command_buffers(self.command_pool, &command_buffers);
            self.device.destroy_buffer(buffer, None);
            self.device.free_memory(buffer_memory, None);
            
            self.dfx.lock().get_logger().lock().log(
                LogLevel::Info,
                "Screenshot",
                &format!("Preview screenshot saved to {} ({}x{})", filepath, width, height),
                file!(),
                line!()
            );
            
            Ok(())
        }
    }
    
    pub fn set_game_preview_extent(&mut self, width: u32, height: u32) -> Result<(), String> {
        let new_extent = vk::Extent2D { width, height };
        
        if new_extent.width == 0 || new_extent.height == 0 {
            return Err("Invalid preview extent".to_string());
        }
        
        if new_extent.width == self.offscreen_extent.width && new_extent.height == self.offscreen_extent.height {
            self.dfx.lock().get_logger().lock().log(
                LogLevel::Info,
                "Vulkan",
                &format!("Preview extent unchanged: {}x{}", width, height),
                file!(),
                line!()
            );
            return Ok(());
        }
        
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!("Deferring game preview resize: {}x{} -> {}x{}", 
                self.offscreen_extent.width, self.offscreen_extent.height, width, height),
            file!(),
            line!()
        );
        
        // Store the new extent for deferred recreation at the start of next frame.
        // This avoids a mid-frame device_wait_idle() that causes visible delay/jitter.
        self.pending_offscreen_resize = Some(new_extent);
        
        Ok(())
    }
    
    /// cleanup时调用的最终销毁 — device_wait_idle + 销毁所有剩余资源
    unsafe fn flush_deferred_destroy(&mut self) {
        if self.deferred_destroy_framebuffers.is_empty() 
            && self.deferred_destroy_image_views.is_empty()
            && self.deferred_destroy_images.is_empty()
            && self.deferred_destroy_memories.is_empty() {
            return;
        }
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", 
            &format!("Final deferred destroy: destroying all remaining {} fbs, {} ivs, {} imgs, {} mems", 
                self.deferred_destroy_framebuffers.len(),
                self.deferred_destroy_image_views.len(),
                self.deferred_destroy_images.len(),
                self.deferred_destroy_memories.len()),
            file!(), line!());
        
        // cleanup时确保GPU完全空闲再销毁所有资源
        self.device.device_wait_idle()
            .expect("Failed to wait for device idle before final deferred flush");
        
        // 销毁顺序: framebuffer → image_view → image → memory
        for (_, fb) in &self.deferred_destroy_framebuffers {
            self.device.destroy_framebuffer(*fb, None);
        }
        for (_, iv) in &self.deferred_destroy_image_views {
            self.device.destroy_image_view(*iv, None);
        }
        for (_, img) in &self.deferred_destroy_images {
            self.device.destroy_image(*img, None);
        }
        for (_, mem) in &self.deferred_destroy_memories {
            self.device.free_memory(*mem, None);
        }
        
        self.deferred_destroy_framebuffers.clear();
        self.deferred_destroy_image_views.clear();
        self.deferred_destroy_images.clear();
        self.deferred_destroy_memories.clear();
}
    
    /// Recreate offscreen FBO resources with a pending extent.
    /// Called at the start of draw_frame after acquiring the swapchain image and
    /// waiting for the in-flight fence — at this point the GPU is idle for this frame
    /// so we can safely destroy and recreate Vulkan objects without a full device_wait_idle.
    unsafe fn apply_pending_offscreen_resize(&mut self) -> Result<(), String> {
        let new_extent = self.pending_offscreen_resize.take()
            .expect("apply_pending_offscreen_resize called without pending extent");

        // 0.2: PBR 通道引用了旧 depth/ldr view，先退役（cleanup 统一销毁），下一帧重建
        self.retire_pbr_forward();
        
        // NOTE: 不在resize中调用flush_deferred_destroy() — 运行时销毁旧Vulkan资源
        // 会触发HEAP_CORRUPTION（即使device_wait_idle后也崩溃）。
        // 旧资源只累积在延迟列表中，在cleanup()时一次性销毁。
        // GPU资源暂时累积但resize不频繁，不会无限增长。
        
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!("Applying deferred game preview resize: {}x{} -> {}x{}", 
                self.offscreen_extent.width, self.offscreen_extent.height, 
                new_extent.width, new_extent.height),
            file!(),
            line!()
        );
        
        // 将旧offscreen资源推入延迟销毁列表 — 不能立即销毁，
        // 因为Vulkan驱动在GPU使用完framebuffer后可能有延迟的内部清理操作，
        // 立即销毁可能导致ACCESS_VIOLATION/HEAP_CORRUPTION。
        // cleanup 时等待设备空闲，再按资源依赖关系销毁。
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Deferring old offscreen resources for later destruction...", file!(), line!());
        let retire_frame = self.frame_counter;  // 资源在此帧退役，延迟DEFERRED_DESTROY_FRAMES帧后销毁
        self.deferred_destroy_framebuffers.push((retire_frame, self.offscreen_framebuffer));
        self.deferred_destroy_image_views.push((retire_frame, self.offscreen_image_view));
        self.deferred_destroy_images.push((retire_frame, self.offscreen_image));
        self.deferred_destroy_memories.push((retire_frame, self.offscreen_image_memory));
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Deferring old depth resources for later destruction...", file!(), line!());
        self.deferred_destroy_image_views.push((retire_frame, self.depth_image_view));
        self.deferred_destroy_images.push((retire_frame, self.depth_image));
        self.deferred_destroy_memories.push((retire_frame, self.depth_image_memory));
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Deferring old FXAA resources for later destruction...", file!(), line!());
        self.deferred_destroy_framebuffers.push((retire_frame, self.offscreen_fxaa_framebuffer));
        self.deferred_destroy_image_views.push((retire_frame, self.offscreen_fxaa_image_view));
        self.deferred_destroy_images.push((retire_frame, self.offscreen_fxaa_image));
        self.deferred_destroy_memories.push((retire_frame, self.offscreen_fxaa_image_memory));
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Old FBO resources deferred, creating new...", file!(), line!());
        
        // Create new offscreen image (game output)
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Creating new offscreen image...", file!(), line!());
        let (offscreen_image, offscreen_image_memory) = Self::create_offscreen_image(
            &self.instance, &self.device, self.physical_device, new_extent, self.offscreen_format
        )?;
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Creating new offscreen image_view...", file!(), line!());
        
        let offscreen_image_view = self.device.create_image_view(&vk::ImageViewCreateInfo {
            image: offscreen_image,
            view_type: vk::ImageViewType::TYPE_2D,
            format: self.offscreen_format,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            ..Default::default()
        }, None).map_err(|e| format!("Failed to create offscreen image view: {}", e))?;
        
        // Create new depth image
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Creating new depth image...", file!(), line!());
        let (depth_image, depth_image_memory) = Self::create_depth_image(
            &self.instance, &self.device, self.physical_device, new_extent
        )?;
        
        let depth_image_view = self.device.create_image_view(&vk::ImageViewCreateInfo {
            image: depth_image,
            view_type: vk::ImageViewType::TYPE_2D,
            format: vk::Format::D32_SFLOAT,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::DEPTH,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            ..Default::default()
        }, None).map_err(|e| format!("Failed to create depth image view: {}", e))?;
        
        let offscreen_framebuffer = self.device.create_framebuffer(&vk::FramebufferCreateInfo {
            render_pass: self.game_render_pass,
            attachment_count: 2,
            p_attachments: &[offscreen_image_view, depth_image_view] as *const _,
            width: new_extent.width,
            height: new_extent.height,
            layers: 1,
            ..Default::default()
        }, None).map_err(|e| format!("Failed to create offscreen framebuffer: {}", e))?;
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Creating FXAA resources...", file!(), line!());
        
        // Create new FXAA output image
        let (offscreen_fxaa_image, offscreen_fxaa_image_memory) = Self::create_offscreen_image(
            &self.instance, &self.device, self.physical_device, new_extent, self.offscreen_format
        )?;
        
        let offscreen_fxaa_image_view = self.device.create_image_view(&vk::ImageViewCreateInfo {
            image: offscreen_fxaa_image,
            view_type: vk::ImageViewType::TYPE_2D,
            format: self.offscreen_format,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            ..Default::default()
        }, None).map_err(|e| format!("Failed to create FXAA image view: {}", e))?;
        
        let offscreen_fxaa_framebuffer = self.device.create_framebuffer(&vk::FramebufferCreateInfo {
            render_pass: self.game_render_pass,
            attachment_count: 2,
            p_attachments: &[offscreen_fxaa_image_view, depth_image_view] as *const _,
            width: new_extent.width,
            height: new_extent.height,
            layers: 1,
            ..Default::default()
        }, None).map_err(|e| format!("Failed to create FXAA framebuffer: {}", e))?;
        
        // Update FXAA descriptor set to sample from new offscreen image
        self.device.update_descriptor_sets(
            &[vk::WriteDescriptorSet {
                dst_set: self.fxaa_descriptor_set,
                dst_binding: 0,
                dst_array_element: 0,
                descriptor_count: 1,
                descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                p_image_info: &vk::DescriptorImageInfo {
                    sampler: self.fxaa_sampler,
                    image_view: offscreen_image_view,
                    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                },
                ..Default::default()
            }],
            &[]
        );
        
        // 调整光栅化预览，不覆盖光追管线持有的描述符。
        self.device.update_descriptor_sets(
            &[vk::WriteDescriptorSet {
                dst_set: self.raster_preview_descriptor_set,
                dst_binding: 0,
                dst_array_element: 0,
                descriptor_count: 1,
                descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                p_image_info: &vk::DescriptorImageInfo {
                    sampler: self.preview_sampler,
                    image_view: offscreen_fxaa_image_view,
                    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                },
                ..Default::default()
            }],
            &[]
        );
        
        // Update struct fields
        self.offscreen_image = offscreen_image;
        self.offscreen_image_memory = offscreen_image_memory;
        self.offscreen_image_view = offscreen_image_view;
        self.offscreen_framebuffer = offscreen_framebuffer;
        self.offscreen_extent = new_extent;
        
        self.depth_image = depth_image;
        self.depth_image_memory = depth_image_memory;
        self.depth_image_view = depth_image_view;
        
        self.offscreen_fxaa_image = offscreen_fxaa_image;
        self.offscreen_fxaa_image_memory = offscreen_fxaa_image_memory;
        self.offscreen_fxaa_image_view = offscreen_fxaa_image_view;
        self.offscreen_fxaa_framebuffer = offscreen_fxaa_framebuffer;
        
        // 同步新offscreen handle到PipelineRegistry（防止resize后pipeline使用失效handle）
        if let Some(ref mut registry) = self.pipeline_registry {
            registry.update_offscreen_resources(
                self.offscreen_image,
                self.offscreen_image_memory,
                self.offscreen_image_view,
                self.offscreen_framebuffer,
                self.depth_image,
                self.depth_image_memory,
                self.depth_image_view,
                self.offscreen_fxaa_image,
                self.offscreen_fxaa_image_memory,
                self.offscreen_fxaa_image_view,
                self.offscreen_fxaa_framebuffer,
            );
        }
        
        // Resize pipeline专属资源（如raytrace的output image）
        // 通过trait resize()方法调用，避免downcast_mut路径
        // pipeline内部将旧资源推入自己的deferred列表（不再立即销毁）
        // 此处drain转移到renderer的统一延迟销毁列表，在cleanup()时由flush_deferred_destroy()统一释放
        let retire_frame = self.frame_counter;
        if let Some(ref mut registry) = self.pipeline_registry {
            self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Resizing pipeline output resources...", file!(), line!());
            if let Some(pipeline) = registry.active_pipeline_mut() {
                pipeline.resize(new_extent.width, new_extent.height);
                
                // 将pipeline的延迟销毁资源转移到renderer的统一延迟列表
                // 使用as_any_mut()获取RayTracePipeline特有方法
                let (deferred_ivs, deferred_imgs, deferred_mems) = {
                    let any_ref = pipeline.as_any_mut();
                    if let Some(rt_pipeline) = any_ref.downcast_mut::<hezhou_render_pipeline::RayTracePipeline>() {
                        rt_pipeline.drain_deferred_destroys()
                    } else {
                        (Vec::new(), Vec::new(), Vec::new())
                    }
                };
                for iv in deferred_ivs {
                    self.deferred_destroy_image_views.push((retire_frame, iv));
                }
                for img in deferred_imgs {
                    self.deferred_destroy_images.push((retire_frame, img));
                }
                for mem in deferred_mems {
                    self.deferred_destroy_memories.push((retire_frame, mem));
                }
            }
            self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Pipeline output resources resized", file!(), line!());
        }
        
        self.dfx.lock().get_logger().lock().log(
            LogLevel::Info,
            "Vulkan",
            &format!("Game preview resources recreated: {}x{}", new_extent.width, new_extent.height),
            file!(),
            line!()
        );
        
        // New images start in UNDEFINED layout, so next frame must use UNDEFINED as old_layout
        self.first_frame = true;
        
        Ok(())
    }
    
    pub fn set_camera_params(&mut self, yaw: f32, pitch: f32, x: f32, y: f32, z: f32) {
        self.camera_yaw = yaw;
        self.camera_pitch = pitch;
        self.camera_x = x;
        self.camera_y = y;
        self.camera_z = z;

        // 相机移动时重置帧累积 — ray_tracing模式下accumulation buffer需要清空
        if let Some(ref mut registry) = self.pipeline_registry {
            if let Some(pipeline) = registry.active_pipeline_mut() {
                let any_ref = pipeline.as_any_mut();
                if let Some(rt_pipeline) = any_ref.downcast_mut::<hezhou_render_pipeline::RayTracePipeline>() {
                    rt_pipeline.reset_accumulation();
                }
            }
        }
    }
    
    pub fn set_game_state(&mut self, state: i32) {
        self.game_state = state;
    }
    
    pub fn get_game_state(&self) -> i32 {
        self.game_state
    }
    
    pub fn set_entity_transform(&mut self, px: f32, py: f32, pz: f32, 
                                  rx: f32, ry: f32, rz: f32, rw: f32,
                                  sx: f32, sy: f32, sz: f32) {
        self.entity_position = [px, py, pz];
        self.entity_rotation = [rx, ry, rz, rw];
        self.entity_scale = [sx, sy, sz];
    }
    
    pub fn set_entity_angle(&mut self, angle: f32) {
        self.entity_angle = angle;
    }
    
    pub fn get_entity_angle(&self) -> f32 {
        self.entity_angle
    }
    
    pub fn set_selected_entity(&mut self, entity_id: u64, selected: bool) {
        self.selected_entity_id = entity_id;
        self.is_entity_selected = selected;
        dfx_debug!("Vulkan", "Selected entity: id={}, selected={}", entity_id, selected);
    }
    
    pub fn set_scene(&mut self, scene: *mut hezhou_core::Scene) {
        self.scene_ptr = (!scene.is_null()).then_some(scene);
    }
    
    /// 加载OBJ模型到GPU mesh buffer
    /// 返回自定义mesh路径字符串（asset://前缀），用于RenderableComponent的mesh_path
    pub fn load_obj_mesh(&mut self, obj_path: &str) -> Result<String, String> {
        // 1. 解析OBJ文件
        let obj_data = crate::mesh_loader::load_obj_file(obj_path)?;
        
        // 2. 计算vertex offset（在primitive数据之后追加）
        let vertex_offset = self.next_custom_mesh_vertex_offset();
        let vertex_data_bytes = obj_data.vertices.len() * std::mem::size_of::<primitive_meshes::MeshVertex>();
        
        // 3. 上传vertex数据到game_mesh_buffer的预留区域
        unsafe {
            let byte_offset = vertex_offset as vk::DeviceSize * std::mem::size_of::<primitive_meshes::MeshVertex>() as vk::DeviceSize;
            let data_ptr = self.device.map_memory(
                self.game_mesh_buffer_memory,
                byte_offset,
                vertex_data_bytes as vk::DeviceSize,
                vk::MemoryMapFlags::empty()
            ).map_err(|e| format!("Failed to map mesh buffer: {}", e))?;
            
            std::ptr::copy_nonoverlapping(
                obj_data.vertices.as_ptr() as *const u8,
                data_ptr as *mut u8,
                vertex_data_bytes,
            );
            self.device.unmap_memory(self.game_mesh_buffer_memory);
        }
        
        // 4. 计算index offset
        let index_offset = self.next_custom_mesh_index_offset();
        let index_data_bytes = obj_data.indices.len() * std::mem::size_of::<u32>();
        
        // 5. 上传index数据到game_index_buffer
        unsafe {
            let byte_offset = index_offset as vk::DeviceSize * std::mem::size_of::<u32>() as vk::DeviceSize;
            let data_ptr = self.device.map_memory(
                self.game_index_buffer_memory,
                byte_offset,
                index_data_bytes as vk::DeviceSize,
                vk::MemoryMapFlags::empty()
            ).map_err(|e| format!("Failed to map index buffer: {}", e))?;
            
            std::ptr::copy_nonoverlapping(
                obj_data.indices.as_ptr() as *const u8,
                data_ptr as *mut u8,
                index_data_bytes,
            );
            self.device.unmap_memory(self.game_index_buffer_memory);
        }
        
        // 6. 存储CustomMeshInfo
        let mesh_path = format!("asset://{}", obj_path);
        self.custom_meshes.insert(mesh_path.clone(), CustomMeshInfo {
            vertex_offset,
            vertex_count: obj_data.vertices.len() as u32,
            index_offset,
            index_count: obj_data.indices.len() as u32,
            has_texture: false,  // 初始无纹理
            texture_descriptor_set: None,
            specular_strength: 0.3,    // 默认高光强度
            ambient_strength: 0.15,    // 默认环境光强度
            shininess: 32.0,           // 默认高光指数
        });
        self.dirty_dynamic_data = true;
        
        Ok(mesh_path)
    }
    
    /// 加载纹理文件到GPU，创建descriptor set并存入texture_cache
    /// path: 纹理文件路径（PNG/JPEG等）
    pub fn load_texture_from_file(&mut self, path: &str) -> Result<(), String> {
        // 如果已缓存，直接返回
        if self.texture_cache.contains_key(path) {
            return Ok(());
        }
        
        // 1. 使用image crate解码纹理文件
        let img = image::open(path)
            .map_err(|e| format!("Failed to load texture '{}': {}", path, e))?;
        let rgba_img = img.to_rgba8();
        let (width, height) = rgba_img.dimensions();
        let data = rgba_img.as_raw();
        
        // 2. 创建Vulkan image (使用create_texture_2d_simple)
        let (texture_image, texture_memory) = Self::create_texture_2d_simple(
            &self.instance, &self.device, self.physical_device, 
            width, height, data
        )?;
        
        // 3. 转换image layout到SHADER_READ_ONLY_OPTIMAL
        unsafe {
            let transition_cmd = self.device.allocate_command_buffers(&vk::CommandBufferAllocateInfo {
                command_pool: self.command_pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: 1,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate transition command buffer for '{}': {}", path, e))?[0];
            
            self.device.begin_command_buffer(transition_cmd, &vk::CommandBufferBeginInfo::default())
                .map_err(|e| format!("Failed to begin transition command buffer for '{}': {}", path, e))?;
            
            let barrier = vk::ImageMemoryBarrier {
                old_layout: vk::ImageLayout::PREINITIALIZED,
                new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                src_access_mask: vk::AccessFlags::HOST_WRITE,
                dst_access_mask: vk::AccessFlags::SHADER_READ,
                image: texture_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                ..Default::default()
            };
            
            self.device.cmd_pipeline_barrier(
                transition_cmd,
                vk::PipelineStageFlags::HOST,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[] as &[vk::MemoryBarrier],
                &[] as &[vk::BufferMemoryBarrier],
                &[barrier],
            );
            
            self.device.end_command_buffer(transition_cmd)
                .map_err(|e| format!("Failed to end transition command buffer for '{}': {}", path, e))?;
            
            self.device.queue_submit(self.queue, &[vk::SubmitInfo {
                command_buffer_count: 1,
                p_command_buffers: &transition_cmd,
                ..Default::default()
            }], vk::Fence::null())
                .map_err(|e| format!("Failed to submit transition for '{}': {}", path, e))?;
            
            self.device.queue_wait_idle(self.queue)
                .map_err(|e| format!("Failed to wait for transition for '{}': {}", path, e))?;
            
            self.device.free_command_buffers(self.command_pool, &[transition_cmd]);
        }
        
        // 4. 创建image view
        let texture_view = unsafe {
            self.device.create_image_view(&vk::ImageViewCreateInfo {
                view_type: vk::ImageViewType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                image: texture_image,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create texture view for '{}': {}", path, e))?
        };
        
        // 5. 创建sampler
        let texture_sampler = unsafe {
            self.device.create_sampler(&vk::SamplerCreateInfo {
                mag_filter: vk::Filter::LINEAR,
                min_filter: vk::Filter::LINEAR,
                address_mode_u: vk::SamplerAddressMode::REPEAT,
                address_mode_v: vk::SamplerAddressMode::REPEAT,
                address_mode_w: vk::SamplerAddressMode::REPEAT,
                mip_lod_bias: 0.0,
                max_anisotropy: 1.0,
                compare_op: vk::CompareOp::NEVER,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
                unnormalized_coordinates: 0,
                ..Default::default()
            }, None).map_err(|e| format!("Failed to create texture sampler for '{}': {}", path, e))?
        };
        
        // 6. 分配descriptor set
        let texture_descriptor_set = unsafe {
            self.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo {
                descriptor_pool: self.texture_descriptor_pool,
                descriptor_set_count: 1,
                p_set_layouts: &self.texture_descriptor_set_layout,
                ..Default::default()
            }).map_err(|e| format!("Failed to allocate texture descriptor set for '{}': {}", path, e))?[0]
        };
        
        // 7. 更新descriptor set
        unsafe {
            self.device.update_descriptor_sets(
                &[vk::WriteDescriptorSet {
                    dst_set: texture_descriptor_set,
                    dst_binding: 0,
                    dst_array_element: 0,
                    descriptor_count: 1,
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    p_image_info: &vk::DescriptorImageInfo {
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        image_view: texture_view,
                        sampler: texture_sampler,
                    },
                    ..Default::default()
                }],
                &[] as &[vk::CopyDescriptorSet],
            );
        }
        
        // 8. 存入texture_cache
        self.texture_cache.insert(path.to_string(), TextureCacheEntry {
            image: texture_image,
            memory: texture_memory,
            view: texture_view,
            sampler: texture_sampler,
            descriptor_set: texture_descriptor_set,
        });
        self.dirty_dynamic_data = true;
        
        Ok(())
    }
    
    /// 计算下一个自定义mesh的vertex offset（primitive数据之后）
    fn next_custom_mesh_vertex_offset(&self) -> u32 {
        // primitive meshes占用前面的空间
        let primitive_vertex_count = self.primitive_ranges.values()
            .map(|r| r.vertex_count)
            .sum::<u32>();
        
        // 自定义mesh追加在后面
        let custom_vertex_count = self.custom_meshes.values()
            .map(|m| m.vertex_count)
            .sum::<u32>();
        
        primitive_vertex_count + custom_vertex_count
    }
    
    /// 计算下一个自定义mesh的index offset
    fn next_custom_mesh_index_offset(&self) -> u32 {
        self.custom_meshes.values()
            .map(|m| m.index_count)
            .sum::<u32>()
    }
    
    pub fn cleanup(&mut self) {
        unsafe {
            self.device.device_wait_idle().expect("Failed to wait for device idle");
            
            // 光追管线在 Drop 中释放其自有资源，必须先于设备销毁。
            drop(self.pipeline_registry.take());

            // 0.2 PBR/Shadow/Post 通道（创建/切换时保留到 cleanup，避免运行期销毁驱动崩溃）
            self.retire_pbr_forward();
            for (pass, skinned) in self.retired_pbr.drain(..) {
                pass.destroy();
                if let Some(skinned) = skinned {
                    skinned.destroy();
                }
            }

            // PBR 的 framebuffer 引用旧图像视图，销毁通道之后才能回收视图。
            self.flush_deferred_destroy();

            // 0.2 真实蒙皮网格 GPU buffer（active + retired，cleanup 时统一销毁）
            for gpu in self.skinned_gpu.values() {
                self.retired_skinned_buffers
                    .push((gpu.vertex_buffer, gpu.vertex_memory));
                self.retired_skinned_buffers
                    .push((gpu.index_buffer, gpu.index_memory));
                self.retired_skinned_buffers
                    .push((gpu.palette_buffer, gpu.palette_memory));
            }
            self.skinned_gpu.clear();
            self.skinned_palette_bytes.clear();
            self.skinned_meshes.clear();
            let skinned_buffers = std::mem::take(&mut self.retired_skinned_buffers);
            for (buffer, memory) in skinned_buffers {
                self.device.destroy_buffer(buffer, None);
                self.device.free_memory(memory, None);
            }
            
            // Cleanup game preview resources
            self.device.destroy_framebuffer(self.offscreen_framebuffer, None);
            self.device.destroy_image_view(self.offscreen_image_view, None);
            self.device.destroy_image(self.offscreen_image, None);
            self.device.free_memory(self.offscreen_image_memory, None);
            
            self.device.destroy_image_view(self.depth_image_view, None);
            self.device.destroy_image(self.depth_image, None);
            self.device.free_memory(self.depth_image_memory, None);
            
            self.device.destroy_framebuffer(self.offscreen_fxaa_framebuffer, None);
            self.device.destroy_image_view(self.offscreen_fxaa_image_view, None);
            self.device.destroy_image(self.offscreen_fxaa_image, None);
            self.device.free_memory(self.offscreen_fxaa_image_memory, None);
            
            self.device.destroy_sampler(self.preview_sampler, None);
            
            self.device.destroy_pipeline(self.outline_pipeline, None);
            self.device.destroy_pipeline(self.sky_pipeline, None);
            self.device.destroy_pipeline_layout(self.sky_pipeline_layout, None);
            self.device.destroy_pipeline(self.game_pipeline, None);
            self.device.destroy_pipeline_layout(self.game_pipeline_layout, None);
            self.device.destroy_render_pass(self.game_render_pass, None);
            
            // Cleanup light UBO resources
            self.device.destroy_descriptor_pool(self.light_descriptor_pool, None);
            self.device.destroy_descriptor_set_layout(self.light_descriptor_set_layout, None);
            self.device.destroy_buffer(self.light_ubo, None);
            self.device.free_memory(self.light_ubo_memory, None);
            
            // Cleanup texture descriptor resources
            // Cleanup texture cache resources (per-entity textures)
            for entry in self.texture_cache.values() {
                self.device.destroy_sampler(entry.sampler, None);
                self.device.destroy_image_view(entry.view, None);
                self.device.destroy_image(entry.image, None);
                self.device.free_memory(entry.memory, None);
            }
            self.device.destroy_descriptor_pool(self.texture_descriptor_pool, None);
            self.device.destroy_descriptor_set_layout(self.texture_descriptor_set_layout, None);
            self.device.destroy_sampler(self.default_texture_sampler, None);
            self.device.destroy_image_view(self.default_texture_view, None);
            self.device.destroy_image(self.default_texture_image, None);
            self.device.free_memory(self.default_texture_memory, None);
            
            self.device.destroy_buffer(self.game_mesh_buffer, None);
            self.device.free_memory(self.game_mesh_buffer_memory, None);
            
            self.device.destroy_buffer(self.game_index_buffer, None);
            self.device.free_memory(self.game_index_buffer_memory, None);

            // 3D Gizmo 顶点缓冲（PBR/registry 路径创建）
            if let Some(gizmo_buffer) = self.gizmo_vertex_buffer.take() {
                self.device.destroy_buffer(gizmo_buffer, None);
            }
            if let Some(gizmo_memory) = self.gizmo_vertex_memory.take() {
                self.device.free_memory(gizmo_memory, None);
            }
            
            self.device.destroy_pipeline(self.fxaa_pipeline, None);
            self.device.destroy_pipeline_layout(self.fxaa_pipeline_layout, None);
            self.device.destroy_descriptor_pool(self.fxaa_descriptor_pool, None);
            self.device.destroy_descriptor_set_layout(self.fxaa_descriptor_set_layout, None);
            // fxaa_sampler 和 preview_sampler 指向同一个采样器，已释放。
            
            for vb in &self.vertex_buffers {
                self.device.destroy_buffer(*vb, None);
            }
            for vbm in &self.vertex_buffer_memories {
                self.device.free_memory(*vbm, None);
            }
            
            for semaphore in &self.image_available_semaphores {
                self.device.destroy_semaphore(*semaphore, None);
            }
            for semaphore in &self.render_finished_semaphores {
                self.device.destroy_semaphore(*semaphore, None);
            }
            for fence in &self.in_flight_fences {
                self.device.destroy_fence(*fence, None);
            }
            
            for framebuffer in &self.framebuffers {
                self.device.destroy_framebuffer(*framebuffer, None);
            }
            for view in &self.swapchain_image_views {
                self.device.destroy_image_view(*view, None);
            }
            
            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.device.destroy_descriptor_pool(self.descriptor_pool, None);
            self.device.destroy_descriptor_set_layout(self.descriptor_set_layout, None);
            self.device.destroy_sampler(self.font_sampler, None);
            self.device.destroy_image_view(self.font_texture_view, None);
            self.device.destroy_image(self.font_texture, None);
            self.device.free_memory(self.font_texture_memory, None);
            self.device.destroy_command_pool(self.command_pool, None);
            
            self.surface_loader.destroy_surface(self.surface, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
        
        self.dfx.lock().get_logger().lock().log(LogLevel::Info, "Vulkan", "Cleanup complete", file!(), line!());
    }
}

#[cfg(test)]
mod ui_color_tests {
    use super::*;

    #[test]
    fn keep_srgb_theme_values_and_read_back_blue_accent() {
        let srgb = vk::SurfaceFormatKHR {
            format: vk::Format::B8G8R8A8_SRGB,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
        };
        let unorm = vk::SurfaceFormatKHR { format: vk::Format::B8G8R8A8_UNORM, ..srgb };
        assert_eq!(ui_surface_format(&[srgb, unorm]).unwrap().format, unorm.format);
        assert_eq!(ui_surface_format(&[srgb]).unwrap().format, srgb.format);
        assert!(ui_surface_format(&[]).is_none());

        let mut pixels = [255, 141, 76, 255, 22, 17, 14, 128];
        screenshot_rgba(unorm.format, &mut pixels);
        assert_eq!(pixels, [76, 141, 255, 255, 14, 17, 22, 128]);
        screenshot_rgba(vk::Format::R8G8B8A8_UNORM, &mut pixels);
        assert_eq!(pixels, [76, 141, 255, 255, 14, 17, 22, 128]);
    }
}
