//! 从同一份场景提取可绘制网格。所有管线与拾取共用世界变换，实体按 ID 稳定遍历。

use crate::{LightUboData, PbrLight};
use hezhou_core::{DirectionalLightComponent, Entity, Mat4, RenderableComponent, Scene, Vec3};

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
