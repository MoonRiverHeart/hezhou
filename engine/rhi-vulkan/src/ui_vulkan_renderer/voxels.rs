//! Greedy faces go directly into chunk meshes. No per-block entities, temporary
//! files, GPU readback or changes to the shared OBJ arena are needed.
use super::{MeshDraw, UIVulkanRenderer};
use ash::vk;
use hezhou_render_pipeline::{shadow::camera_basis, CameraParams, RenderContext};
use hezhou_voxel::{Chunk, World};
use std::collections::BTreeMap;

#[derive(Default)]
struct Geometry {
    revision: u64,
    // 32-byte PBR vertex stream followed by u32 indices in the same buffer.
    words: Vec<u32>,
    vertices: u32,
    min: [f32; 3],
    max: [f32; 3],
}

impl Geometry {
    fn refresh(&mut self, world: &World, chunk: Chunk) -> bool {
        let revision = world.chunk_revision(chunk);
        if self.revision == revision {
            return false;
        }
        let faces = world.mesh(chunk);
        let count = faces.len() as u32;
        self.words.clear();
        self.words.reserve(faces.len() * (4 * 8 + 6));
        self.vertices = count * 4;
        self.min = [f32::INFINITY; 3];
        self.max = [f32::NEG_INFINITY; 3];
        for face in faces {
            let [nx, ny, nz] = face.normal;
            for point in face.corners {
                for (axis, value) in point.into_iter().enumerate() {
                    self.min[axis] = self.min[axis].min(value);
                    self.max[axis] = self.max[axis].max(value);
                }
                let [x, y, z] = point;
                let vertex = [x, y, z, nx, ny, nz, f32::from(face.block), 0.0];
                self.words.extend(vertex.map(f32::to_bits));
            }
        }
        for i in 0..count {
            let v = i * 4;
            self.words.extend([v, v + 1, v + 2, v, v + 2, v + 3]);
        }
        self.revision = revision;
        true
    }

    fn draw(&self) -> MeshDraw {
        MeshDraw::indexed(
            0,
            self.vertices,
            self.vertices * 8,
            self.vertices / 4 * 6,
            hezhou_core::Mat4::identity().data,
        )
    }
}

struct Frustum {
    eye: [f32; 3],
    planes: [([f32; 3], f32); 6],
}

impl Frustum {
    fn new(camera: CameraParams, aspect: f32) -> Self {
        let (right, up, fwd) = camera_basis(camera.yaw, camera.pitch);
        let v = (camera.fov * 0.5).tan();
        let h = v * aspect;
        let side = |axis: [f32; 3], sign: f32, half: f32| {
            (std::array::from_fn(|i| half * fwd[i] + sign * axis[i]), 0.)
        };
        Self {
            eye: camera.position,
            planes: [
                (fwd, -camera.near),
                (fwd.map(|x| -x), camera.far),
                side(right, 1., h),
                side(right, -1., h),
                side(up, 1., v),
                side(up, -1., v),
            ],
        }
    }

    fn intersects(&self, mesh: &Geometry) -> bool {
        // A chunk disappears only if all eight corners are outside one plane.
        self.planes.iter().all(|(normal, offset)| {
            let mut distance = *offset;
            for (i, &n) in normal.iter().enumerate() {
                let far = if n >= 0. { mesh.max[i] } else { mesh.min[i] };
                distance += n * (far - self.eye[i]);
            }
            distance >= -0.001
        })
    }
}

#[derive(Default)]
struct ChunkBuffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    capacity: u64,
    revision: u64,
}

impl ChunkBuffer {
    unsafe fn release(&mut self, device: &ash::Device) {
        if self.capacity > 0 {
            device.destroy_buffer(self.buffer, None);
            device.free_memory(self.memory, None);
            *self = Self::default();
        }
    }

    // Only called on a frame slot whose fence has completed. No other slot
    // shares this memory, so a live edit never overwrites an in-flight draw.
    unsafe fn upload(
        &mut self,
        instance: &ash::Instance,
        device: &ash::Device,
        physical: vk::PhysicalDevice,
        mesh: &Geometry,
    ) -> Result<bool, String> {
        if self.revision == mesh.revision {
            return Ok(false);
        }
        let bytes = bytemuck::cast_slice::<u32, u8>(&mesh.words);
        let size = bytes.len() as u64;
        if self.capacity < size {
            let capacity = size.next_power_of_two();
            let (buffer, memory) = UIVulkanRenderer::create_buffer_with_usage(
                instance,
                device,
                physical,
                capacity,
                vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.release(device);
            self.buffer = buffer;
            self.memory = memory;
            self.capacity = capacity;
        }
        let dst = device
            .map_memory(self.memory, 0, size, vk::MemoryMapFlags::empty())
            .map_err(|e| format!("映射体素区块缓冲失败 {e}"))?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast::<u8>(), bytes.len());
        device.unmap_memory(self.memory);
        self.revision = mesh.revision;
        Ok(true)
    }
}

struct ChunkDraw {
    buffer: vk::Buffer,
    mesh: MeshDraw,
    visible: bool,
}

/// Per-frame counters, independent from scene entity and asset counts.
#[derive(Debug, Default, Clone, Copy)]
pub struct VoxelRenderStats {
    pub remeshed_chunks: usize,
    pub uploaded_chunks: usize,
    pub visible_chunks: usize,
    pub visible_quads: usize,
}

#[derive(Default)]
pub(super) struct VoxelCache {
    geometry: BTreeMap<Chunk, Geometry>,
    slots: Vec<BTreeMap<Chunk, ChunkBuffer>>,
    draws: Vec<ChunkDraw>,
    pub(super) target: Option<[i32; 3]>,
    stats: VoxelRenderStats,
}

impl VoxelCache {
    pub(super) fn shadows(
        &self,
    ) -> impl Iterator<Item = (vk::Buffer, vk::Buffer, &MeshDraw)> + Clone {
        self.draws.iter().map(|d| (d.buffer, d.buffer, &d.mesh))
    }

    pub(super) fn visible(&self) -> impl Iterator<Item = (vk::Buffer, &MeshDraw)> {
        self.draws
            .iter()
            .filter(|d| d.visible)
            .map(|d| (d.buffer, &d.mesh))
    }

    pub(super) unsafe fn destroy(&mut self, device: &ash::Device) {
        for frame in self.slots.drain(..) {
            for mut chunk in frame.into_values() {
                chunk.release(device);
            }
        }
        self.draws.clear();
        self.geometry.clear();
    }
}

impl UIVulkanRenderer {
    pub fn voxel_render_stats(&self) -> VoxelRenderStats {
        self.voxels.stats
    }

    pub(super) fn has_voxels(&self) -> bool {
        self.scene_ptr
            .and_then(|s| unsafe { s.as_ref() })
            .is_some_and(|scene| scene.voxel_world().is_some())
    }

    pub(super) unsafe fn prepare_voxels(&mut self, ctx: &RenderContext) -> Result<(), String> {
        let cache = &mut self.voxels;
        cache.stats = VoxelRenderStats::default();
        cache.draws.clear();
        cache.target = None;
        let Some(world) = ctx.scene.as_ref().and_then(|scene| scene.voxel_world()) else {
            cache.geometry.clear();
            // Reclaim the other slots when their fences signal on later frames.
            if let Some(frame) = cache.slots.get_mut(self.current_frame) {
                for mut chunk in std::mem::take(frame).into_values() {
                    chunk.release(&self.device);
                }
            }
            return Ok(());
        };
        self.pbr_forward
            .as_mut()
            .ok_or("体素世界需要光栅化渲染")?
            .ensure_voxel_pipeline()?;
        cache
            .slots
            .resize_with(self.in_flight_fences.len(), BTreeMap::new);
        let frame = &mut cache.slots[self.current_frame];
        let camera = ctx.camera;
        let (_, _, forward) = camera_basis(camera.yaw, camera.pitch);
        let aspect =
            self.offscreen_extent.width as f32 / self.offscreen_extent.height.max(1) as f32;
        let frustum = Frustum::new(camera, aspect);
        if self.game_state == 1 {
            cache.target = world
                .raycast(camera.position, forward, hezhou_voxel::REACH)
                .map(|hit| hit.cell);
        }
        for coord in world.chunks() {
            let geometry = cache.geometry.entry(coord).or_default();
            if geometry.refresh(world, coord) {
                cache.stats.remeshed_chunks += 1;
            }
            if geometry.vertices == 0 {
                continue;
            }
            let visible = frustum.intersects(geometry);
            // Offscreen terrain may still cast shadows into the visible region.
            if !visible && !ctx.render_settings.effective_shadows() {
                continue;
            }
            let gpu = frame.entry(coord).or_default();
            if gpu.upload(&self.instance, &self.device, self.physical_device, geometry)? {
                cache.stats.uploaded_chunks += 1;
            }
            if visible {
                cache.stats.visible_chunks += 1;
                cache.stats.visible_quads += geometry.vertices as usize / 4;
            }
            cache.draws.push(ChunkDraw {
                buffer: gpu.buffer,
                mesh: geometry.draw(),
                visible,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_mesh_updates_by_content_revision_and_indices_address_only_vertices() {
        let mut world = World::new(67);
        let mut geometry = Geometry::default();
        let chunk = [0, 0];
        assert!(geometry.refresh(&world, chunk));
        let mesh = geometry.draw();
        assert!(mesh.index_count > 0);
        assert_eq!(mesh.index_offset, mesh.vertex_count * 8);
        let indices = &geometry.words[mesh.index_offset as usize..];
        assert_eq!(indices.len(), mesh.index_count as usize);
        assert!(indices.iter().all(|&i| i < mesh.vertex_count));
        assert!(!geometry.refresh(&world, chunk));
        assert!(world.set([-4, 26, 3], hezhou_voxel::WOOD));
        assert!(!geometry.refresh(&world, chunk));
        assert!(world.set([-1, 26, 3], hezhou_voxel::WOOD));
        assert!(geometry.refresh(&world, chunk));
        assert!(!geometry.refresh(&world.clone(), chunk));
        assert!(geometry.refresh(&World::new(67), chunk));
    }

    #[test]
    fn frustum_keeps_crossing_boxes_and_handles_aspect_and_yaw() {
        let camera = CameraParams {
            position: [0., 2., 0.],
            yaw: 0.,
            pitch: 0.,
            near: 0.1,
            far: 50.,
            fov: std::f32::consts::FRAC_PI_2,
        };
        let front = Frustum::new(camera, 2.);
        let mut mesh = Geometry {
            min: [6., 1., -5.],
            max: [7., 3., -4.],
            ..Geometry::default()
        };
        assert!(front.intersects(&mesh));
        assert!(!Frustum::new(camera, 1.).intersects(&mesh));
        mesh.min[2] = -0.2;
        mesh.max[2] = 1.;
        assert!(!front.intersects(&mesh));
        let turned = Frustum::new(
            CameraParams {
                yaw: std::f32::consts::FRAC_PI_2,
                ..camera
            },
            2.,
        );
        assert!(turned.intersects(&mesh));
        mesh.min[0] = -1.;
        assert!(front.intersects(&mesh));
        mesh.min = [-1., 1., -60.];
        mesh.max = [1., 3., -51.];
        assert!(!front.intersects(&mesh));
    }
}
