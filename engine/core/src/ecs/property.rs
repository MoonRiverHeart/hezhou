//! 场景属性反射。描述、读取和写入由同一张表定义，Rust 与脚本使用相同的字段规则。

use super::{DirectionalLightComponent, Entity, LocalTransform, RenderableComponent, Scene};
use crate::math::{Quaternion, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyType {
    Float = 0,
    Float3 = 1,
    String = 2,
    Bool = 3,
    Int = 4,
    Enum = 5,
}

#[repr(C)]
#[derive(Clone, Debug)]
pub enum PropertyValue {
    Float(f32),
    Float3 { x: f32, y: f32, z: f32 },
    String(String),
    Bool(bool),
    Int(i32),
    Enum { value: i32, names: Vec<String> },
}

impl From<Vec3> for PropertyValue {
    fn from(Vec3 { x, y, z }: Vec3) -> Self {
        Self::Float3 { x, y, z }
    }
}

#[repr(C)]
#[derive(Clone, Debug)]
pub struct PropertyDescriptor {
    pub name: String,
    pub display_name: String,
    pub property_type: PropertyType,
    pub category: String,
    pub read_only: bool,
}

type Getter = fn(&Scene, Entity) -> Option<PropertyValue>;
type Setter = fn(&mut Scene, Entity, &PropertyValue) -> bool;

pub(crate) struct Property {
    pub name: &'static str,
    display_name: &'static str,
    pub property_type: PropertyType,
    pub category: &'static str,
    read: Getter,
    write: Option<Setter>,
}

impl Property {
    pub fn read_only(&self) -> bool {
        self.write.is_none()
    }

    fn descriptor(&self) -> PropertyDescriptor {
        PropertyDescriptor {
            name: self.name.into(),
            display_name: self.display_name.into(),
            property_type: self.property_type,
            category: self.category.into(),
            read_only: self.read_only(),
        }
    }
}

// 描述顺序和类型编号属于脚本接口。无写入函数的字段自动标记为只读。
pub(crate) static PROPERTIES: &[Property] = &[
    Property {
        name: "name",
        display_name: "Name",
        category: "Identity",
        property_type: PropertyType::String,
        read: |scene, entity| {
            scene
                .get_entity_name(entity)
                .cloned()
                .map(PropertyValue::String)
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::String(name) = value else {
                return false;
            };
            scene.set_entity_name(entity, name.clone());
            true
        }),
    },
    Property {
        name: "position",
        display_name: "Position",
        category: "Transform",
        property_type: PropertyType::Float3,
        read: |scene, entity| scene.get_entity_position(entity).map(Into::into),
        write: Some(|scene, entity, value| {
            let PropertyValue::Float3 { x, y, z } = *value else {
                return false;
            };
            let Some(transform) = scene.world.get_component_mut::<LocalTransform>(entity) else {
                return false;
            };
            transform.position = Vec3::new(x, y, z);
            true
        }),
    },
    Property {
        name: "rotation",
        display_name: "Rotation",
        category: "Transform",
        property_type: PropertyType::Float3,
        read: |scene, entity| {
            let [x, y, z] = scene.get_entity_rotation(entity)?.to_euler_degrees();
            Some(PropertyValue::Float3 { x, y, z })
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::Float3 { x, y, z } = *value else {
                return false;
            };
            let Some(transform) = scene.world.get_component_mut::<LocalTransform>(entity) else {
                return false;
            };
            transform.rotation = Quaternion::from_euler_degrees(x, y, z);
            true
        }),
    },
    Property {
        name: "scale",
        display_name: "Scale",
        category: "Transform",
        property_type: PropertyType::Float3,
        read: |scene, entity| scene.get_entity_scale(entity).map(Into::into),
        write: Some(|scene, entity, value| {
            let PropertyValue::Float3 { x, y, z } = *value else {
                return false;
            };
            let Some(transform) = scene.world.get_component_mut::<LocalTransform>(entity) else {
                return false;
            };
            transform.scale = Vec3::new(x, y, z);
            true
        }),
    },
    Property {
        name: "mesh_path",
        display_name: "Mesh Path",
        category: "Renderable",
        property_type: PropertyType::String,
        read: |scene, entity| {
            let renderable = scene
                .world
                .get_component_ref::<RenderableComponent>(entity)?;
            Some(PropertyValue::String(renderable.mesh_path.clone()))
        },
        write: None,
    },
    Property {
        name: "visible",
        display_name: "Visible",
        category: "Renderable",
        property_type: PropertyType::Bool,
        read: |scene, entity| {
            let renderable = scene
                .world
                .get_component_ref::<RenderableComponent>(entity)?;
            Some(PropertyValue::Bool(renderable.visible))
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::Bool(visible) = *value else {
                return false;
            };
            scene.set_renderable_visible(entity, visible)
        }),
    },
    Property {
        name: "light_direction",
        display_name: "Light Direction",
        category: "Light",
        property_type: PropertyType::Float3,
        read: |scene, entity| {
            let light = scene
                .world
                .get_component_ref::<DirectionalLightComponent>(entity)?;
            Some(light.direction.into())
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::Float3 { x, y, z } = *value else {
                return false;
            };
            scene.set_light_direction(entity, Vec3::new(x, y, z))
        }),
    },
    Property {
        name: "light_color",
        display_name: "Light Color",
        category: "Light",
        property_type: PropertyType::Float3,
        read: |scene, entity| {
            let light = scene
                .world
                .get_component_ref::<DirectionalLightComponent>(entity)?;
            Some(light.color.into())
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::Float3 { x, y, z } = *value else {
                return false;
            };
            scene.set_light_color(entity, Vec3::new(x, y, z))
        }),
    },
    Property {
        name: "light_intensity",
        display_name: "Light Intensity",
        category: "Light",
        property_type: PropertyType::Float,
        read: |scene, entity| {
            let light = scene
                .world
                .get_component_ref::<DirectionalLightComponent>(entity)?;
            Some(PropertyValue::Float(light.intensity))
        },
        write: Some(|scene, entity, value| {
            let PropertyValue::Float(intensity) = *value else {
                return false;
            };
            scene.set_light_intensity(entity, intensity)
        }),
    },
    Property {
        name: "id",
        display_name: "Entity ID",
        category: "Identity",
        property_type: PropertyType::Int,
        read: |_, entity| Some(PropertyValue::Int(entity.id as i32)),
        write: None,
    },
];

pub(crate) fn find_property(name: &str) -> Option<&'static Property> {
    PROPERTIES.iter().find(|property| property.name == name)
}

pub fn get_entity_property_descriptors() -> Vec<PropertyDescriptor> {
    PROPERTIES.iter().map(Property::descriptor).collect()
}

/// 仅枚举当前实体具有的组件属性，缺少组件时跳过对应字段。
pub fn entity_properties(
    scene: &Scene,
    entity: Entity,
) -> impl Iterator<Item = (PropertyDescriptor, PropertyValue)> + '_ {
    let fields = if scene.world.entity_exists(entity) {
        PROPERTIES
    } else {
        &[]
    };
    fields.iter().filter_map(move |property| {
        let value = (property.read)(scene, entity)?;
        Some((property.descriptor(), value))
    })
}

pub fn get_entity_property_value(
    scene: &Scene,
    entity: Entity,
    property_name: &str,
) -> Option<PropertyValue> {
    if !scene.world.entity_exists(entity) {
        return None;
    }
    (find_property(property_name)?.read)(scene, entity)
}

pub fn set_entity_property_value(
    scene: &mut Scene,
    entity: Entity,
    property_name: &str,
    value: &PropertyValue,
) -> bool {
    if !scene.world.entity_exists(entity) {
        return false;
    }
    find_property(property_name)
        .and_then(|property| property.write)
        .is_some_and(|write| write(scene, entity, value))
}
