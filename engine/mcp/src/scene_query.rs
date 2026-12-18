//! Read the live ECS on the editor thread. Both bridges must agree even for
//! unsaved changes, custom names and long Unicode labels.
use crate::bridge::{EntityInfo, SceneTreeNode, SchemaF32, SchemaU64, build_scene_tree};
use anyhow::{Result, ensure};
use hezhou_core::{
    Scene,
    asset_library::MeshType,
    ecs::{
        DirectionalLightComponent, Entity, RenderableComponent, primitives::mesh_type_from_path,
    },
    math::Vec3,
};

fn name(scene: &Scene, id: u64) -> String {
    scene
        .entity_names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Entity_{id}"))
}

pub fn tree(scene: &Scene) -> Result<Vec<SceneTreeNode>> {
    build_scene_tree(scene.root_entities.iter().map(|root| root.id), |id| {
        let children = scene
            .world
            .children(Entity::new(id))
            .iter()
            .map(|child| child.id)
            .collect();
        (name(scene, id), children)
    })
}

pub fn list(scene: &Scene) -> Vec<EntityInfo> {
    scene
        .world
        .entities()
        .map(|entity| describe(scene, entity))
        .collect()
}

pub fn one(scene: &Scene, id: u64) -> Result<EntityInfo> {
    let entity = Entity::new(id);
    ensure!(scene.world.entity_exists(entity), "Entity {id} not found");
    Ok(describe(scene, entity))
}

fn describe(scene: &Scene, entity: Entity) -> EntityInfo {
    let kind = if let Some(mesh) = scene.world.get_component_ref::<RenderableComponent>(entity) {
        match mesh_type_from_path(&mesh.mesh_path) {
            MeshType::Cube => "Cube",
            MeshType::Sphere => "Sphere",
            MeshType::Plane => "Plane",
            MeshType::Cylinder => "Cylinder",
            MeshType::Cone => "Cone",
            MeshType::Bunny => "Bunny",
            MeshType::CornellBox => "CornellBox",
            MeshType::Custom => "Mesh",
        }
    } else if scene
        .world
        .has_component::<DirectionalLightComponent>(entity)
    {
        "Light"
    } else {
        "Empty"
    };
    let xyz = |v: Vec3| [SchemaF32(v.x), SchemaF32(v.y), SchemaF32(v.z)];
    // Heading projected on XZ preserves turns past 90 degrees.
    let yaw = scene
        .get_entity_rotation(entity)
        .map(|q| {
            let x = 2.0 * (q.w * q.y + q.x * q.z);
            let z = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
            x.atan2(z).to_degrees()
        })
        .unwrap_or_default();
    EntityInfo {
        id: SchemaU64(entity.id),
        name: name(scene, entity.id),
        entity_type: kind.to_owned(),
        position: scene
            .get_entity_position(entity)
            .map(xyz)
            .unwrap_or([SchemaF32(0.0); 3]),
        scale: scene
            .get_entity_scale(entity)
            .map(xyz)
            .unwrap_or([SchemaF32(1.0); 3]),
        rotation_y_degrees: SchemaF32(yaw),
    }
}

#[test]
fn component_types_and_unicode_names_survive_renaming() {
    let mut scene = Scene::new();
    let sun = scene.world.create_entity();
    scene
        .world
        .add_component(sun, DirectionalLightComponent::default());
    let alias = "Cube灯光".repeat(100);
    scene.entity_names.insert(sun.id, alias.clone());
    assert_eq!(one(&scene, sun.id).unwrap().entity_type, "Light");
    assert_eq!(list(&scene)[0].name, alias);
    let model = scene.world.create_entity();
    scene.entity_names.insert(model.id, "Plane".into());
    assert_eq!(one(&scene, model.id).unwrap().entity_type, "Empty");
    scene.world.add_component(
        model,
        RenderableComponent::new("assets/cube_statue.glb".into()),
    );
    assert_eq!(one(&scene, model.id).unwrap().entity_type, "Mesh");
    scene
        .world
        .add_component(model, RenderableComponent::new("builtin://sphere".into()));
    assert_eq!(one(&scene, model.id).unwrap().entity_type, "Sphere");
}
