//! 内置图元和 OBJ 共用两块缓冲。通常只追加新模型；扩容或重载改变拓扑时，
//! 先完整构造新的紧凑布局，成功后才替换两条渲染路径使用的句柄和偏移。
use super::{primitive_meshes, CustomMeshInfo, UIVulkanRenderer};
use ash::vk;
use primitive_meshes::{IndexedMesh, MeshVertex};
use std::mem::{size_of, size_of_val};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Counts {
    vertices: u32,
    indices: u32,
}

impl Counts {
    pub(super) fn primitives() -> Self {
        Self {
            vertices: primitive_meshes::get_primitive_meshes().vertices().len() as u32,
            indices: 0,
        }
    }

    pub(super) fn initial_capacity() -> Self {
        Self {
            vertices: Self::primitives().vertices + (1024 * 1024 / size_of::<MeshVertex>()) as u32,
            indices: 1024,
        }
    }

    fn for_mesh(mesh: &IndexedMesh) -> Result<Self, String> {
        Ok(Self {
            vertices: mesh.vertices.len().try_into().map_err(|_| "OBJ 顶点过多")?,
            indices: mesh.indices.len().try_into().map_err(|_| "OBJ 索引过多")?,
        })
    }

    fn end(self, size: Self) -> Result<Self, String> {
        // vkCmdDrawIndexed 的 vertexOffset 使用有符号 32 位，firstIndex 为无符号。
        let vertices = self
            .vertices
            .checked_add(size.vertices)
            .filter(|&n| n <= i32::MAX as u32)
            .ok_or("OBJ 顶点超出绘制范围")?;
        let indices = self
            .indices
            .checked_add(size.indices)
            .ok_or("OBJ 索引超出绘制范围")?;
        Ok(Self { vertices, indices })
    }

    fn fits(self, capacity: Self) -> bool {
        self.vertices <= capacity.vertices && self.indices <= capacity.indices
    }

    fn grow(self, required: Self) -> Self {
        let grow = |old: u32, count: u32| {
            if count > old {
                old.saturating_mul(2).max(count)
            } else {
                old
            }
        };
        Self {
            vertices: grow(self.vertices, required.vertices),
            indices: grow(self.indices, required.indices),
        }
    }

    pub(super) fn vertex_bytes(self) -> u64 {
        u64::from(self.vertices) * size_of::<MeshVertex>() as u64
    }
    pub(super) fn index_bytes(self) -> u64 {
        u64::from(self.indices) * size_of::<u32>() as u64
    }
}

// 仅在缓冲尾部或未发布的新缓冲上写入。第二次映射失败不影响已发布的模型。
unsafe fn upload<T: Copy>(
    device: &ash::Device,
    memory: vk::DeviceMemory,
    offset: u64,
    capacity: u64,
    data: &[T],
) -> Result<(), String> {
    let bytes = size_of_val(data);
    if bytes == 0
        || offset
            .checked_add(bytes as u64)
            .is_none_or(|end| end > capacity)
    {
        return Err(format!(
            "无效的网格上传区域 {offset} + {bytes}，容量 {capacity}"
        ));
    }
    let dest = device
        .map_memory(memory, offset, bytes as u64, vk::MemoryMapFlags::empty())
        .map_err(|e| format!("映射网格缓冲失败 {e}"))?;
    std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), dest.cast::<u8>(), bytes);
    device.unmap_memory(memory);
    Ok(())
}

impl UIVulkanRenderer {
    /// 按路径注册或重新加载 OBJ。加载失败时继续使用旧模型。
    pub fn load_obj_mesh(&mut self, obj_path: &str) -> Result<String, String> {
        let source = crate::mesh_loader::load_obj_file(obj_path)?.mesh;
        let key = format!("asset://{obj_path}");
        let old = self.mesh_sources.get(&key);
        if old.is_some_and(|m| m.vertices == source.vertices && m.indices == source.indices) {
            return Ok(key);
        }

        let size = Counts::for_mesh(&source)?;
        let mut offset = self.mesh_used;
        if let Some(old) = old {
            let previous = Counts::for_mesh(old)?;
            offset.vertices -= previous.vertices;
            offset.indices -= previous.indices;
        }
        let end = offset.end(size)?;
        if old.is_some() || !end.fits(self.mesh_capacity) {
            self.rebuild_mesh_buffers(&key, &source, end)?;
        } else {
            unsafe {
                upload(
                    &self.device,
                    self.game_mesh_buffer_memory,
                    offset.vertex_bytes(),
                    self.mesh_capacity.vertex_bytes(),
                    &source.vertices,
                )?;
                upload(
                    &self.device,
                    self.game_index_buffer_memory,
                    offset.index_bytes(),
                    self.mesh_capacity.index_bytes(),
                    &source.indices,
                )?;
            }
        }
        self.mesh_used = end;
        self.custom_meshes.insert(
            key.clone(),
            CustomMeshInfo {
                vertex_offset: offset.vertices,
                vertex_count: size.vertices,
                index_offset: offset.indices,
                index_count: size.indices,
                has_texture: false,
                texture_descriptor_set: None,
                specular_strength: 0.3,
                ambient_strength: 0.15,
                shininess: 32.,
            },
        );
        if let Some(scene) = self.scene_ptr.and_then(|ptr| unsafe { ptr.as_ref() }) {
            scene.register_mesh(&key, source.clone());
        }
        self.mesh_sources.insert(key.clone(), source);
        self.dirty_dynamic_data = true;
        Ok(key)
    }

    fn rebuild_mesh_buffers(
        &mut self,
        key: &str,
        mesh: &IndexedMesh,
        end: Counts,
    ) -> Result<(), String> {
        let capacity = self.mesh_capacity.grow(end);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        vertices
            .try_reserve_exact(end.vertices as usize)
            .map_err(|_| "OBJ 顶点内存不足")?;
        indices
            .try_reserve_exact(end.indices as usize)
            .map_err(|_| "OBJ 索引内存不足")?;
        vertices.extend_from_slice(primitive_meshes::get_primitive_meshes().vertices());
        let mut ranges = self.custom_meshes.clone();
        ranges.remove(key);
        for (path, info) in &mut ranges {
            let source = &self.mesh_sources[path];
            info.vertex_offset = vertices.len() as u32;
            info.index_offset = indices.len() as u32;
            vertices.extend_from_slice(&source.vertices);
            indices.extend_from_slice(&source.indices);
        }
        vertices.extend_from_slice(&mesh.vertices);
        indices.extend_from_slice(&mesh.indices);
        debug_assert_eq!(vertices.len(), end.vertices as usize);
        debug_assert_eq!(indices.len(), end.indices as usize);

        // 临时句柄的所有权在两次上传都成功之后转移给渲染器。
        let mut pending = hezhou_render_pipeline::resource::PendingDestroyResources::default();
        let mut create = |bytes, usage| {
            let (buffer, memory) = Self::create_buffer_with_usage(
                &self.instance,
                &self.device,
                self.physical_device,
                bytes,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            pending.buffers.push(buffer);
            pending.memories.push(memory);
            Ok::<_, String>((buffer, memory))
        };
        let staged = (|| unsafe {
            let v = create(capacity.vertex_bytes(), vk::BufferUsageFlags::VERTEX_BUFFER)?;
            let i = create(capacity.index_bytes(), vk::BufferUsageFlags::INDEX_BUFFER)?;
            upload(&self.device, v.1, 0, capacity.vertex_bytes(), &vertices)?;
            upload(&self.device, i.1, 0, capacity.index_bytes(), &indices)?;
            self.device
                .device_wait_idle()
                .map_err(|e| format!("等待网格使用结束失败 {e}"))?;
            Ok::<_, String>((v, i))
        })();
        let (v, i) = staged.map_err(|error| {
            unsafe { super::destroy_targets(&self.device, pending) };
            error
        })?;
        unsafe {
            self.device.destroy_buffer(self.game_mesh_buffer, None);
            self.device.free_memory(self.game_mesh_buffer_memory, None);
            self.device.destroy_buffer(self.game_index_buffer, None);
            self.device.free_memory(self.game_index_buffer_memory, None);
        }
        (self.game_mesh_buffer, self.game_mesh_buffer_memory) = v;
        (self.game_index_buffer, self.game_index_buffer_memory) = i;
        self.mesh_capacity = capacity;
        self.custom_meshes = ranges;
        if let Some(registry) = &mut self.pipeline_registry {
            let resources = registry.active_resources_mut();
            resources.vertex_buffer = Some(v.0);
            resources.vertex_buffer_memory = Some(v.1);
            resources.index_buffer = Some(i.0);
            resources.index_buffer_memory = Some(i.1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_and_validate_both_index_and_vertex_ranges() {
        let cap = Counts::initial_capacity();
        let next = cap
            .end(Counts {
                vertices: 1,
                indices: 3,
            })
            .unwrap();
        assert!(!next.fits(cap));
        assert!(next.fits(cap.grow(next)));
        assert!(cap
            .end(Counts {
                vertices: u32::MAX,
                indices: 0
            })
            .is_err());
        assert!(cap
            .end(Counts {
                vertices: i32::MAX as u32,
                indices: 0
            })
            .is_err());
        assert!(cap
            .end(Counts {
                vertices: 0,
                indices: u32::MAX
            })
            .is_err());
    }
}
