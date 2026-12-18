//! 实体组合。普通系统使用组件元组，场景与各资产格式共用同一套默认组件和脚本装配规则。

use super::{
    Component, DirectionalLightComponent, Entity, EntityId, LocalTransform, PbrMaterial,
    RenderableComponent, Scene, ScriptBinding, SelectionComponent, World,
};

/// 系统可直接组合自定义组件，如 `world.spawn((transform, player, lifetime))`。
pub trait ComponentBundle {
    fn insert_into(self, world: &mut World, entity: Entity);
}

macro_rules! component_tuple {
    ($($field:tt: $component:ident),+) => {
        impl<$($component: Component),+> ComponentBundle for ($($component,)+) {
            fn insert_into(self, world: &mut World, entity: Entity) {
                $(world.add_component(entity, self.$field);)+
            }
        }
    };
}

component_tuple!(0: A);
component_tuple!(0: A, 1: B);
component_tuple!(0: A, 1: B, 2: C);
component_tuple!(0: A, 1: B, 2: C, 3: D);
component_tuple!(0: A, 1: B, 2: C, 3: D, 4: E);
component_tuple!(0: A, 1: B, 2: C, 3: D, 4: E, 5: F);

impl World {
    pub fn spawn(&mut self, components: impl ComponentBundle) -> Entity {
        let entity = self.create_entity();
        components.insert_into(self, entity);
        entity
    }
}

#[derive(Clone, Debug, Default)]
pub struct EntityBundle {
    pub name: Option<String>,
    pub transform: LocalTransform,
    pub renderable: Option<RenderableComponent>,
    pub light: Option<DirectionalLightComponent>,
    pub scripts: Vec<ScriptBinding>,
}

impl Scene {
    pub fn spawn(&mut self, bundle: EntityBundle) -> Entity {
        let entity = self.world.create_entity();
        self.assemble(entity, bundle);
        entity
    }

    /// 恢复指定实体 ID。ID 无效或已存在时不修改任何组件。
    pub fn spawn_with_id(&mut self, id: EntityId, bundle: EntityBundle) -> Option<Entity> {
        let entity = self.world.create_entity_with_id(id)?;
        self.assemble(entity, bundle);
        Some(entity)
    }

    fn assemble(&mut self, entity: Entity, bundle: EntityBundle) {
        self.sync_world_changes();
        if let Some(name) = bundle.name {
            self.entity_names.insert(entity.id, name);
        }
        (bundle.transform, SelectionComponent::default()).insert_into(&mut self.world, entity);
        if let Some(mut renderable) = bundle.renderable {
            renderable.pbr_material = renderable.pbr_material.map(PbrMaterial::sanitized);
            let bounds = self
                .local_mesh_bounds(&renderable.mesh_path)
                .unwrap_or_default();
            (renderable, bounds).insert_into(&mut self.world, entity);
        }
        if let Some(light) = bundle.light {
            self.world.add_component(entity, light);
        }
        for binding in bundle.scripts {
            self.install_binding(entity, binding);
        }
    }

    pub fn create_entity(&mut self) -> Entity {
        self.spawn(EntityBundle::default())
    }

    pub fn create_entity_with_id(&mut self, id: EntityId) -> Option<Entity> {
        self.spawn_with_id(id, EntityBundle::default())
    }

    pub fn create_render_entity(&mut self, mesh_path: String) -> Entity {
        self.spawn(EntityBundle {
            renderable: Some(RenderableComponent::new(mesh_path)),
            ..EntityBundle::default()
        })
    }

    pub fn create_cube(&mut self) -> Entity {
        self.create_render_entity("builtin://cube".into())
    }

    pub fn create_plane(&mut self) -> Entity {
        self.create_render_entity("builtin://plane".into())
    }

    pub fn create_bunny(&mut self) -> Entity {
        self.create_render_entity("builtin://bunny".into())
    }

    pub fn create_cornell_box(&mut self) -> Entity {
        self.create_render_entity("builtin://cornell_box".into())
    }

    pub fn create_directional_light(&mut self) -> Entity {
        self.spawn(EntityBundle {
            light: Some(DirectionalLightComponent::default()),
            ..EntityBundle::default()
        })
    }
}
