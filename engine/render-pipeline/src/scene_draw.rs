//! 从同一份场景提取可绘制网格。所有管线与拾取共用世界变换，实体按 ID 稳定遍历。

use crate::{LightUboData, PbrLight};
use hezhou_core::{DirectionalLightComponent, Entity, Mat4, RenderableComponent, Scene, Vec3};

/// 轴的两片交叉箭头各有三组三角形，双面渲染。
pub const GIZMO_VERTICES_PER_AXIS: u32 = 2 * 3 * 3 * 2;

pub struct SceneMesh<'a> {
    pub entity: Entity,
    pub model: Mat4,
    pub renderable: &'a RenderableComponent,
}

pub fn visible_meshes(scene: &Scene) -> impl Iterator<Item = SceneMesh<'_>> {
    scene.world.entities().filter_map(|entity| {
        let renderable = scene
            .world
            .get_component_ref::<RenderableComponent>(entity)?;
        if !renderable.visible {
            return None;
        }
        Some(SceneMesh {
            entity,
            model: scene.world_matrix(entity)?,
            renderable,
        })
    })
}

/// 先在模型空间做轮廓膨胀，以免缩放世界平移。
pub fn outline_model(model: Mat4) -> Mat4 {
    Mat4::scale(Vec3::new(1.05, 1.05, 1.05)) * model
}

/// 脚本中的位置可能是父级局部坐标，且可能滞后一帧。
/// 优先使用最新选中的实体，不绑定场景的宿主才需要显式提供坐标。
pub fn gizmo_position(scene: Option<&Scene>, fallback: [f32; 3]) -> [f32; 3] {
    let Some(scene) = scene else { return fallback };
    let Some(model) = scene
        .get_selected_entities()
        .last()
        .and_then(|id| scene.world_matrix(*id))
    else {
        return fallback;
    };
    let p = model.transform_point(Vec3::zero());
    [p.x, p.y, p.z]
}

pub fn first_light(scene: &Scene) -> Option<&DirectionalLightComponent> {
    scene
        .world
        .entities()
        .find_map(|entity| scene.world.get_component_ref(entity))
}

pub fn scene_light(scene: Option<&Scene>) -> PbrLight {
    let Some(light) = scene.and_then(first_light) else {
        return PbrLight::default();
    };
    PbrLight {
        direction: [light.direction.x, light.direction.y, light.direction.z],
        color: [light.color.x, light.color.y, light.color.z],
        intensity: light.intensity,
        ..Default::default()
    }
}

impl From<PbrLight> for LightUboData {
    fn from(light: PbrLight) -> Self {
        Self {
            direction: light.direction,
            color: light.color,
            intensity: light.intensity,
            _pad0: 0.,
        }
    }
}

/// 加载全部 OBJ 对象，保持每个对象独立的顶点属性与索引范围。
/// 光栅、拾取、光追共享同一份只读网格。
pub fn load_obj_mesh(
    path: &str,
) -> Result<
    (
        String,
        std::sync::Arc<hezhou_core::ecs::primitives::IndexedMesh>,
    ),
    String,
> {
    use hezhou_core::ecs::primitives::{IndexedMesh, MeshVertex};
    let options = tobj::LoadOptions {
        single_index: true,
        triangulate: true,
        ignore_lines: true,
        ignore_points: true,
    };
    let (models, _) =
        tobj::load_obj(path, &options).map_err(|error| format!("加载 OBJ {path} 失败：{error}"))?;
    let name = models.first().map(|m| m.name.clone()).unwrap_or_default();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for model in models {
        let mesh = model.mesh;
        let count = mesh.positions.len() / 3;
        let base = vertices.len();
        if base + count > u32::MAX as usize
            || mesh.indices.iter().any(|&id| id as usize >= count)
            || mesh.indices.len() % 3 != 0
            || mesh.positions.iter().any(|f| !f.is_finite())
        {
            return Err(format!("OBJ {path} 的位置或索引无效"));
        }
        let has_normals = mesh.normals.len() == count * 3;
        vertices.extend(
            mesh.positions
                .chunks_exact(3)
                .enumerate()
                .map(|(i, p)| MeshVertex {
                    position: [p[0], p[1], p[2]],
                    normal: if has_normals {
                        [
                            mesh.normals[i * 3],
                            mesh.normals[i * 3 + 1],
                            mesh.normals[i * 3 + 2],
                        ]
                    } else {
                        [0.; 3]
                    },
                    uv: if mesh.texcoords.len() == count * 2 {
                        [mesh.texcoords[i * 2], mesh.texcoords[i * 2 + 1]]
                    } else {
                        [0.; 2]
                    },
                }),
        );
        if !has_normals {
            let part = &mut vertices[base..];
            for triangle in mesh.indices.chunks_exact(3) {
                let point = |n: usize| Vec3::from(part[triangle[n] as usize].position);
                let cross = Vec3::cross(&(point(1) - point(0)), &(point(2) - point(0)));
                for &i in triangle {
                    let normal = &mut part[i as usize].normal;
                    *normal = (Vec3::from(*normal) + cross).into();
                }
            }
            for v in part {
                v.normal = Vec3::from(v.normal).normalized().into();
            }
        }
        indices.extend(mesh.indices.into_iter().map(|id| id + base as u32));
    }
    if indices.is_empty() {
        return Err(format!("OBJ {path} 缺少三角形"));
    }
    Ok((name, std::sync::Arc::new(IndexedMesh { vertices, indices })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hezhou_core::LocalTransform;

    #[test]
    fn child_mesh_and_outline_share_the_picking_transform() {
        let mut scene = Scene::new();
        let parent = scene.world.create_entity();
        let child = scene.world.create_entity();
        let hidden = scene.world.create_entity();
        scene.world.add_component(
            parent,
            LocalTransform {
                position: Vec3::new(3., 4., 5.),
                scale: Vec3::new(2., 3., 4.),
                ..Default::default()
            },
        );
        for entity in [child, hidden] {
            scene.world.set_parent(entity, Some(parent));
            scene
                .world
                .add_component(entity, LocalTransform::at_position(Vec3::one()));
            let mut mesh = RenderableComponent::new("builtin://cube".into());
            mesh.visible = entity != hidden;
            scene.world.add_component(entity, mesh);
        }
        let stale = [99., 44., 11.];
        assert_eq!(gizmo_position(None, stale), stale);
        scene.select_entity(child);
        assert_eq!(gizmo_position(Some(&scene), stale), [5., 7., 9.]);
        let meshes: Vec<_> = visible_meshes(&scene).collect();
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].entity, child);
        for model in [meshes[0].model, outline_model(meshes[0].model)] {
            let center = model.transform_point(Vec3::zero());
            assert_eq!([center.x, center.y, center.z], [5., 7., 9.]);
        }
    }

    #[test]
    fn lighting_is_consistent_across_renderers() {
        let mut scene = Scene::new();
        assert_eq!(
            scene_light(None).direction,
            scene_light(Some(&scene)).direction
        );
        let parent = scene.world.create_entity();
        let light = scene.world.create_entity();
        scene.world.set_parent(light, Some(parent));
        scene.world.add_component(
            light,
            DirectionalLightComponent::new(Vec3::up(), Vec3::one(), 4.),
        );
        let pbr = scene_light(Some(&scene));
        let ubo = LightUboData::from(pbr);
        assert_eq!(ubo.intensity, 4.);
        assert_eq!(ubo.direction, [0., 1., 0.]);
        assert_eq!(std::mem::size_of_val(&ubo), 32);
    }
}
