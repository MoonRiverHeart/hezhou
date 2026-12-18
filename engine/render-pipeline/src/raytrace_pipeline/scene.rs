//! 将编辑器与运行时共享的可见场景转为光追数据。仅场景内容变化时构建 BVH。

use super::{EmissiveTriangle, RayTracePushConstant};
use crate::{pbr::AlphaMode, scene_draw, Bvh, PbrMaterial, RenderContext};
use bytemuck::{Pod, Zeroable};
use hezhou_core::{
    ecs::primitives::{get_primitive_meshes, IndexedMesh, MeshVertex},
    Mat4, MeshType, Vec3,
};
use hezhou_geometry::{MeshData, Vertex};
use std::{collections::HashMap, sync::Arc, time::SystemTime};

fn file_path(path: &str) -> &str {
    path.strip_prefix("asset://")
        .or_else(|| path.strip_prefix("custom://"))
        .unwrap_or(path)
}

/// 文件被替换时即使纹理路径没有改变，也要重新采样并清除累积。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Texture {
    path: String,
    modified: Option<SystemTime>,
    size: u64,
}

impl Texture {
    fn new(path: &str) -> Self {
        let path = file_path(path);
        let metadata = std::fs::metadata(path).ok();
        Self {
            path: path.to_owned(),
            modified: metadata.as_ref().and_then(|m| m.modified().ok()),
            size: metadata.map_or(0, |m| m.len()),
        }
    }
}

enum Geometry {
    Builtin(MeshType),
    Indexed(Arc<IndexedMesh>),
}

impl PartialEq for Geometry {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Builtin(a), Self::Builtin(b)) => a == b,
            // 注册网格为不可变快照。重新注册后即使顶点数相同也必须重建。
            (Self::Indexed(a), Self::Indexed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

#[derive(PartialEq)]
pub(super) struct Instance {
    geometry: Geometry,
    model: [[f32; 4]; 4],
    material: PbrMaterial,
    texture: Option<Texture>,
    cast_shadow: bool,
    receive_shadow: bool,
}

pub(super) fn instances(ctx: &RenderContext) -> Vec<Instance> {
    let fallback = ctx.render_settings.default_material.sanitized();
    let Some(scene) = (unsafe { ctx.scene.as_ref() }) else {
        return ctx
            .fallback_model
            .into_iter()
            .map(|model| Instance {
                geometry: Geometry::Builtin(MeshType::Cube),
                model: model.data,
                material: fallback,
                texture: None,
                cast_shadow: true,
                receive_shadow: true,
            })
            .collect();
    };
    scene_draw::visible_meshes(scene)
        .filter_map(|item| {
            let render = item.renderable;
            let (material, texture) =
                ctx.pbr_material_overrides
                    .resolve_renderable(item.entity.id, render, fallback);
            if material.alpha_mode() == AlphaMode::Invisible
                || item.model.data.iter().flatten().any(|v| !v.is_finite())
            {
                return None;
            }
            let geometry = match crate::mesh_type_from_path(&render.mesh_path) {
                MeshType::Custom => {
                    let mesh = scene.mesh(&render.mesh_path).or_else(|| {
                        let (_, mesh) =
                            scene_draw::load_obj_mesh(file_path(&render.mesh_path)).ok()?;
                        scene
                            .register_mesh(&render.mesh_path, mesh.clone())
                            .then_some(mesh)
                    })?;
                    Geometry::Indexed(mesh)
                }
                shape => Geometry::Builtin(shape),
            };
            Some(Instance {
                geometry,
                model: item.model.data,
                material: material.sanitized(),
                texture: texture.filter(|p| !p.is_empty()).map(Texture::new),
                cast_shadow: render.cast_shadow,
                receive_shadow: render.receive_shadow,
            })
        })
        .collect()
}

pub(super) fn camera(ctx: &RenderContext) -> RayTracePushConstant {
    let lens = ctx.camera;
    let fov = if lens.fov > 0. && lens.fov < std::f32::consts::PI {
        lens.fov
    } else {
        60f32.to_radians()
    };
    RayTracePushConstant {
        camera_pos: lens.position,
        camera_yaw: lens.yaw,
        camera_pitch: lens.pitch,
        viewport_size: [
            ctx.viewport_extent.width as f32,
            ctx.viewport_extent.height as f32,
        ],
        fov,
        ..Default::default()
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct Environment {
    direction_near: [f32; 4],
    radiance: [f32; 4],
    sky_top_enabled: [f32; 4],
    sky_bottom_far: [f32; 4],
    ambient_geometry: [f32; 4],
    tone: [f32; 4],
}

fn pack([x, y, z]: [f32; 3], w: f32) -> [f32; 4] {
    [x, y, z, w]
}

impl Environment {
    pub fn new(ctx: &RenderContext, has_geometry: bool) -> Self {
        let light = scene_draw::scene_light(unsafe { ctx.scene.as_ref() });
        let near = ctx.camera.near.max(0.0);
        let far = if ctx.camera.far > near {
            ctx.camera.far
        } else {
            1e30
        };
        let tone = ctx.render_settings.tonemap.validate();
        let grid = crate::environment::SkyPushConstant::grid(ctx).is_some() as u32 as f32;
        Self {
            direction_near: pack(light.light_dir(), near),
            radiance: pack(light.color, light.intensity.max(0.)),
            sky_top_enabled: pack(ctx.sky_top, ctx.sky_enabled as u32 as f32),
            sky_bottom_far: pack(ctx.sky_bottom, far),
            ambient_geometry: pack(light.ambient, has_geometry as u32 as f32),
            // 旧质量档沿用光追预览的 Reinhard 映射。
            tone: if ctx.render_settings.effective_tonemap() {
                [tone.operator.as_u32() as f32, tone.exposure, tone.gamma, grid]
            } else {
                [1., 1., 2.2, grid]
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Surface {
    base: [f32; 4],
    emission: [f32; 4],
    normal_roughness: [f32; 4],
    uv_metal_ao: [f32; 4],
    texture_flags: [u32; 4],
}

pub(super) struct TraceScene {
    pub bvh: Bvh,
    pub positions: Vec<[f32; 4]>,
    pub surfaces: Vec<Surface>,
    pub emitters: Vec<EmissiveTriangle>,
    pub texels: Vec<u32>,
}

impl TraceScene {
    pub fn build(instances: &[Instance]) -> Self {
        let mut mesh = MeshData::empty();
        let mut surfaces = Vec::new();
        let mut emitters = Vec::new();
        let mut texels = Vec::new();
        let mut textures = HashMap::new();
        let builtins = get_primitive_meshes();
        for instance in instances {
            let (vertices, indices, colors): (&[MeshVertex], Option<&[u32]>, Option<&[[f32; 4]]>) =
                match &instance.geometry {
                    Geometry::Builtin(kind) => {
                        let Some(vertices) = builtins.vertices_for(*kind) else {
                            continue;
                        };
                        (vertices, None, builtins.colors_for(*kind))
                    }
                    Geometry::Indexed(data) => (&data.vertices, Some(&data.indices), None),
                };
            let base = mesh.vertices.len() as u32;
            let m = instance.material;
            let [offset, w, h] = instance.texture.as_ref().map_or([0; 3], |key| {
                *textures
                    .entry(key)
                    .or_insert_with(|| append_texture(&mut texels, key))
            });
            let flags = u32::from(instance.cast_shadow) | (u32::from(instance.receive_shadow) << 1);
            let model = Mat4 {
                data: instance.model,
            };
            let normals = normal_transform(&model);
            for (i, vertex) in vertices.iter().enumerate() {
                let position = model.transform_point(vertex.position.into());
                mesh.vertices.push(Vertex::new(position.into()));
                let color = colors.and_then(|c| c.get(i)).copied().unwrap_or([1.; 4]);
                // CornellBox 的旧面灯仍可与 ECS 材质的独立自发光通道并用。
                let mut base_color = m.base_color;
                let mut emission = [0.; 4];
                for channel in 0..3 {
                    base_color[channel] *= color[channel];
                    emission[channel] = m.emissive[channel] * m.emissive_strength;
                    if color[3] > 1.5 {
                        emission[channel] += 8. * color[channel];
                    }
                }
                surfaces.push(Surface {
                    base: base_color,
                    emission,
                    normal_roughness: pack(normals(vertex.normal), m.roughness),
                    uv_metal_ao: [vertex.uv[0], vertex.uv[1], m.metallic, m.ao],
                    texture_flags: [offset, w, h, flags],
                });
            }
            if let Some(indices) = indices {
                mesh.indices.extend(indices.iter().map(|i| base + i));
            } else {
                mesh.indices.extend(base..mesh.vertices.len() as u32);
            }
        }

        let bvh = Bvh::build(&mesh);
        for tri in bvh.triangle_indices.chunks_exact(3) {
            let [i, j, k] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let average = |channel: usize| {
                (surfaces[i].emission[channel]
                    + surfaces[j].emission[channel]
                    + surfaces[k].emission[channel])
                    / 3.
            };
            let emission = [average(0), average(1), average(2)];
            if emission == [0.; 3] {
                continue;
            }
            let a = Vec3::from(mesh.vertices[i].position);
            let b = Vec3::from(mesh.vertices[j].position);
            let c = Vec3::from(mesh.vertices[k].position);
            let cross = Vec3::cross(&(b - a), &(c - a));
            let area = cross.magnitude() * 0.5;
            if area <= 1e-10 {
                continue;
            }
            emitters.push(EmissiveTriangle {
                v0_area: pack(a.into(), area),
                v1_pad: pack(b.into(), 0.),
                v2_pad: pack(c.into(), 0.),
                normal_pad: pack(cross.normalized().into(), 0.),
                color_int: pack(emission, surfaces[i].base[3]),
            });
        }
        let positions = mesh.vertices.iter().map(|v| pack(v.position, 0.)).collect();
        Self {
            bvh,
            positions,
            surfaces,
            emitters,
            texels,
        }
    }
}

// 用余子式矩阵变换法线。归一化后只需保留行列式符号，支持非均匀缩放与镜像。
fn normal_transform(model: &Mat4) -> impl Fn([f32; 3]) -> [f32; 3] {
    let axis = |i: usize| {
        let [x, y, z, _] = model.data[i];
        Vec3::new(x, y, z)
    };
    let x = Vec3::cross(&axis(1), &axis(2));
    let y = Vec3::cross(&axis(2), &axis(0));
    let z = Vec3::cross(&axis(0), &axis(1));
    let sign = Vec3::dot(&axis(0), &x).signum();
    move |[a, b, c]| ((x * a + y * b + z * c) * sign).normalized().into()
}

fn append_texture(texels: &mut Vec<u32>, texture: &Texture) -> [u32; 3] {
    let Ok(image) = image::open(&texture.path) else {
        return [0; 3];
    };
    let pixels = image.into_rgba8();
    let info = [texels.len() as u32, pixels.width(), pixels.height()];
    texels.extend(pixels.pixels().map(|p| u32::from_le_bytes(p.0)));
    info
}
