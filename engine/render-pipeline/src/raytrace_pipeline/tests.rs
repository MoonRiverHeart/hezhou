use super::*;
use crate::{CameraParams, PbrMaterial, PbrMaterialOverride, ViewportExtent};
use hezhou_core::{Scene, Vec3};
use std::mem::size_of;

fn context(scene: &mut Scene) -> RenderContext {
    RenderContext {
        scene,
        camera: CameraParams {
            position: [0., 0., 4.],
            fov: 60f32.to_radians(),
            near: 0.1,
            far: 100.,
            ..Default::default()
        },
        viewport_extent: ViewportExtent::new(17, 17),
        sky_top: [1., 0., 0.],
        sky_bottom: [1., 0., 0.],
        ..Default::default()
    }
}

#[test]
fn snapshots_track_interior_mesh_and_distinguish_camera_from_geometry() {
    let mut scene = Scene::new();
    scene.create_cube();
    let parent = scene.create_entity();
    let child = scene.create_cube();
    scene.set_parent(child, Some(parent));
    scene.create_cube();
    let mut ctx = context(&mut scene);
    let previous = scene::instances(&ctx);
    let lens = scene::camera(&ctx);
    ctx.camera.yaw += 0.2;
    assert_ne!(lens, scene::camera(&ctx));
    assert!(previous == scene::instances(&ctx));
    scene.set_entity_position(parent, Vec3::new(5., 1., 0.));
    let edited = scene::instances(&ctx);
    assert!(previous != edited);
    let data = TraceScene::build(&edited);
    assert_eq!(data.positions.len(), data.surfaces.len());
    assert!(data.positions.iter().any(|p| p[0] > 4.));
    ctx.pbr_material_overrides.set(PbrMaterialOverride::new(
        child.id,
        PbrMaterial {
            base_color: [1., 1., 1., 0.],
            ..Default::default()
        },
    ));
    assert_eq!(scene::instances(&ctx).len(), 2);
}

#[test]
fn coincident_geometry_stays_balanced_and_all_leaves_are_addressable() {
    use hezhou_geometry::{MeshData, Vertex};
    let mesh = MeshData::new(
        vec![
            Vertex::new([0., 0., 0.]),
            Vertex::new([1., 0., 0.]),
            Vertex::new([0., 1., 0.]),
        ],
        [0, 1, 2].repeat(4096),
    );
    let bvh = crate::Bvh::build(&mesh);
    let mut stack = vec![(0usize, 1usize)];
    let mut leaves = vec![];
    while let Some((index, depth)) = stack.pop() {
        assert!(depth <= 13);
        let node = bvh.nodes[index];
        if node.is_leaf() {
            leaves.push(node.triangle_start_index());
        } else {
            stack.push((node.left_index() as usize, depth + 1));
            stack.push((node.right_index() as usize, depth + 1));
        }
    }
    leaves.sort_unstable();
    assert_eq!(leaves, (0..4096u32).map(|n| n * 3).collect::<Vec<_>>());
}

#[test]
fn obj_objects_keep_uv_and_relative_indices_and_register_for_picking() {
    let path = std::env::temp_dir().join(format!("hezhou-ray-{}.obj", std::process::id()));
    std::fs::write(&path,
        "o left\nv -2 0 0\nv -1 0 0\nv -1 1 0\nvt 0.25 0.75\nf 1/1 2/1 3/1\no right\nv 1 0 0\nv 2 0 0\nv 2 1 0\nf 4 5 6\n").unwrap();
    let key = format!("asset://{}", path.display());
    let mut scene = Scene::new();
    scene.create_render_entity(key.clone());
    let ctx = context(&mut scene);
    let data = TraceScene::build(&scene::instances(&ctx));
    std::fs::remove_file(path).unwrap();
    let mesh = scene.mesh(&key).unwrap();
    assert_eq!(mesh.vertices[0].uv, [0.25, 0.75]);
    assert_eq!(mesh.vertices[0].normal, [0., 0., 1.]);
    assert_eq!(mesh.indices, [0, 1, 2, 3, 4, 5]);
    assert_eq!(data.bvh.triangle_indices, mesh.indices);
    assert_eq!(scene::instances(&ctx).len(), 1);
}

#[test]
fn trace_uses_the_same_project_and_packaged_sources_as_rasterization() {
    use crate::AssetSources;
    use image::{Rgb, RgbImage};
    let root = std::env::temp_dir().join(format!("hezhou-rt-sources-{}", std::process::id()));
    let mut scene = Scene::new();
    let cube = scene.create_cube();
    let key = "assets/sky.png";
    scene.set_entity_pbr_material(
        cube,
        Some(hezhou_core::PbrMaterial {
            albedo_texture_path: Some(key.into()),
            ..Default::default()
        }),
    );
    let mut ctx = context(&mut scene);
    for (folder, color) in [("a", [255, 0, 0]), ("b", [0, 0, 255])] {
        let project = root.join(folder);
        std::fs::create_dir_all(project.join("assets")).unwrap();
        RgbImage::from_pixel(1, 1, Rgb(color)).save(project.join(key)).unwrap();
        ctx.asset_sources = AssetSources::project(&project).into();
        let data = TraceScene::build(&scene::instances(&ctx));
        let [r, g, b] = color;
        assert_eq!(data.texels, [u32::from_le_bytes([r, g, b, 255])]);
    }

    ctx.asset_sources = AssetSources::packaged(
        &root,
        [(key.to_owned(), "a/assets/sky.png".into())].into(),
    ).into();
    assert!(ctx.asset_sources.resolve("../other-project.png").is_err());
    let data = TraceScene::build(&scene::instances(&ctx));
    assert_eq!(data.texels, [u32::from_le_bytes([255, 0, 0, 255])]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn shader_layout_and_surface_emitters_are_consistent() {
    assert_eq!(size_of::<RayTracePushConstant>(), 40);
    assert_eq!(size_of::<Environment>(), 96);
    assert_eq!(size_of::<scene::Surface>(), 80);
    assert_eq!(size_of::<EmissiveTriangle>(), 80);
    let mut scene = Scene::new();
    scene.create_directional_light();
    let ctx = context(&mut scene);
    assert!(TraceScene::build(&scene::instances(&ctx))
        .emitters
        .is_empty());
    scene.create_cornell_box();
    let built = TraceScene::build(&scene::instances(&ctx));
    assert_eq!(built.emitters.len(), 2);
    assert!(built.emitters.iter().all(|e| e.v0_area[3] > 0.));
}

struct Gpu {
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    properties: vk::PhysicalDeviceMemoryProperties,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Gpu {
    fn new() -> Self {
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let instance = entry
                .create_instance(&vk::InstanceCreateInfo::default(), None)
                .unwrap();
            let (physical, family) = instance
                .enumerate_physical_devices()
                .unwrap()
                .into_iter()
                .find_map(|physical| {
                    let families = instance.get_physical_device_queue_family_properties(physical);
                    let family = families.iter().position(|family| {
                        family
                            .queue_flags
                            .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                    })?;
                    Some((physical, family as u32))
                })
                .expect("需要支持图形与计算的 Vulkan 设备");
            let properties = instance.get_physical_device_memory_properties(physical);
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.])];
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )
                .unwrap();
            let queue = device.get_device_queue(family, 0);
            let pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .unwrap();
            let command = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .command_buffer_count(1),
                )
                .unwrap()[0];
            let (buffer, memory) = RayTracePipeline::create_storage_buffer(&device, &properties, 4);
            Self {
                _entry: entry,
                instance,
                device,
                queue,
                pool,
                command,
                properties,
                buffer,
                memory,
            }
        }
    }

    /// 从实际渲染目标中心复制单个像素，通过相同图像布局返回下一帧。
    fn center(&self, pipeline: &mut RayTracePipeline, ctx: &RenderContext) -> [u8; 4] {
        let mut resources = PipelineResources::default();
        pipeline.prepare(ctx, &mut resources);
        let device = &self.device;
        unsafe {
            device
                .reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty())
                .unwrap();
            device
                .begin_command_buffer(self.command, &vk::CommandBufferBeginInfo::default())
                .unwrap();
            let output = pipeline.record(ctx, &resources, self.command);
            let barrier = vk::ImageMemoryBarrier::default()
                .image(output.color_image)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                )
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
            device.cmd_pipeline_barrier(
                self.command,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier
                    .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                    .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_READ)],
            );
            device.cmd_copy_image_to_buffer(
                self.command,
                output.color_image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: 1,
                        height: 1,
                        depth: 1,
                    })
                    .image_offset(vk::Offset3D {
                        x: (output.extent.width / 2) as i32,
                        y: (output.extent.height / 2) as i32,
                        z: 0,
                    })],
            );
            device.cmd_pipeline_barrier(
                self.command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::FRAGMENT_SHADER | vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)],
                &[],
                &[barrier
                    .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_access_mask(vk::AccessFlags::TRANSFER_READ)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ)],
            );
            device.end_command_buffer(self.command).unwrap();
            device
                .queue_submit(
                    self.queue,
                    &[vk::SubmitInfo::default().command_buffers(&[self.command])],
                    vk::Fence::null(),
                )
                .unwrap();
            device.queue_wait_idle(self.queue).unwrap();
            let data = device
                .map_memory(self.memory, 0, 4, vk::MemoryMapFlags::empty())
                .unwrap();
            let pixel = *data.cast::<[u8; 4]>();
            device.unmap_memory(self.memory);
            pixel
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

#[test]
#[ignore = "需要支持计算着色器的 Vulkan 设备，可使用 Mesa lavapipe"]
fn gpu_readback_tracks_material_sky_camera_lights_and_accumulation() {
    let gpu = Gpu::new();
    let mut pipeline = RayTracePipeline::new(gpu.device.clone(), gpu.properties, 17, 17);
    let mut scene = Scene::new();
    let mut ctx = context(&mut scene);
    let sky = gpu.center(&mut pipeline, &ctx);
    assert!(sky[0] > 150 && sky[1] == 0 && sky[2] == 0, "{sky:?}");
    gpu.center(&mut pipeline, &ctx);
    assert_eq!(pipeline.frame_index, 2);
    ctx.camera.yaw = 0.3;
    gpu.center(&mut pipeline, &ctx);
    assert_eq!(pipeline.frame_index, 1);
    ctx.camera.yaw = 0.;
    ctx.sky_top = [0., 0., 1.];
    ctx.sky_bottom = ctx.sky_top;
    let blue = gpu.center(&mut pipeline, &ctx);
    assert!(blue[2] > 150 && blue[0] == 0, "{blue:?}");
    let lamp = scene.create_directional_light();
    scene.set_light_direction(lamp, Vec3::new(0., 0., -1.));
    scene.set_light_intensity(lamp, 3.);
    let cube = scene.create_cube();
    let mut material = hezhou_core::PbrMaterial {
        albedo: [0., 1., 0., 1.],
        ao: 0.,
        roughness: 1.,
        emissive: [0.15, 0., 0.],
        ..Default::default()
    };
    scene.set_entity_pbr_material(cube, Some(material.clone()));
    let lit = gpu.center(&mut pipeline, &ctx);
    assert!(lit[1] > lit[0] && lit[0] > lit[2], "{lit:?}");
    scene.set_light_intensity(lamp, 0.);
    let glow = gpu.center(&mut pipeline, &ctx);
    assert!(glow[0] > 60 && glow[1] == 0, "{glow:?}");
    assert_eq!(pipeline.frame_index, 1);
    ctx.camera.far = 1.;
    assert_eq!(gpu.center(&mut pipeline, &ctx), blue);
    ctx.camera.far = 100.;
    ctx.camera.near = 7.;
    assert_eq!(gpu.center(&mut pipeline, &ctx), blue);
    ctx.camera.near = 0.1;
    material.albedo[3] = 0.;
    scene.set_entity_pbr_material(cube, Some(material));
    assert_eq!(gpu.center(&mut pipeline, &ctx), blue);
    let path = std::env::temp_dir().join(format!("hezhou-ray-{}.png", std::process::id()));
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0u8, 255, 0, 255]))
        .save(&path)
        .unwrap();
    scene.set_light_intensity(lamp, 2.);
    ctx.pbr_material_overrides.set(
        PbrMaterialOverride::new(
            cube.id,
            PbrMaterial {
                base_color: [1.; 4],
                ao: 0.,
                roughness: 1.,
                ..Default::default()
            },
        )
        .with_texture_path(path.to_str().unwrap()),
    );
    let textured = gpu.center(&mut pipeline, &ctx);
    std::fs::remove_file(path).unwrap();
    assert!(
        textured[1] > textured[0] + 80 && textured[1] > textured[2] + 80,
        "{textured:?}"
    );
    scene.remove_entity(cube);
    ctx.sky_enabled = false;
    pipeline.resize(9, 11);
    ctx.viewport_extent = ViewportExtent::new(9, 11);
    let background = gpu.center(&mut pipeline, &ctx);
    assert!(background[0] < 100 && background[2] < 120, "{background:?}");
    assert_eq!(pipeline.frame_index, 1);
}
