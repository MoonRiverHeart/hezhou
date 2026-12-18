//! 覆盖真实系统、工程与脚本接口间的组合行为，避免只验证单个组件。

use hezhou_core::*;
use std::collections::BTreeSet;
use std::ffi::CStr;

#[test]
fn numeric_component_ids_do_not_alias_or_clone_animation_data() {
    let mut world = World::new();
    let clip = AnimationClip::new("move", 2.0).with_key(AnimationKeyframe::new(
        0.0,
        Vec3::new(7.0, 0.0, 0.0),
        Quaternion::identity(),
        Vec3::one(),
    ));
    let keys = clip.keys.as_ptr();
    let entity = world.spawn((
        LocalTransform::default(),
        AnimationPlayer::new(clip),
        HighlightSettings::orange_highlight(),
        LifetimeComponent::new(2.0),
        SelectionComponent::entity_level(),
    ));
    let standalone = world.spawn((LocalTransform::default(),));

    world.add_system(Box::new(AnimationSystem));
    world.add_system(Box::new(LifetimeSystem));
    world.update(0.5);

    let mut animated = world.query_pair::<AnimationPlayer, LocalTransform>();
    let (id, player, transform) = animated.next().unwrap();
    assert_eq!(id, entity);
    assert_eq!(player.clip.keys.as_ptr(), keys);
    assert_eq!(player.time, 0.5);
    assert_eq!(transform.position.x, 7.0);
    assert!(animated.next().is_none());
    drop(animated);
    assert!(world.has_component::<HighlightSettings>(entity));
    assert!(
        world
            .get_component_ref::<SelectionComponent>(entity)
            .unwrap()
            .selected
    );
    assert_eq!(
        world
            .get_component_ref::<LifetimeComponent>(entity)
            .unwrap()
            .remaining,
        1.5
    );
    assert_eq!(
        world
            .get_component_ref::<LocalTransform>(standalone)
            .unwrap()
            .position
            .x,
        0.0
    );

    world.remove_component::<HighlightSettings>(entity);
    assert!(world.has_component::<AnimationPlayer>(entity));
    world.destroy_entity(entity);
    world.add_component(entity, LifetimeComponent::new(9.0));
    assert_eq!(world.query::<LifetimeComponent>().count(), 0);
    assert_eq!(world.query::<AnimationPlayer>().count(), 0);
    assert_eq!(world.query::<LocalTransform>().count(), 1);
}

struct Tick(&'static str, i32);
impl System for Tick {
    fn name(&self) -> &'static str {
        self.0
    }
    fn priority(&self) -> i32 {
        self.1
    }
    fn is_active(&self) -> bool {
        self.0 != "disabled"
    }
    fn update(&mut self, world: &mut World, _: f32) {
        for (_, log) in world.query_mut::<NameComponent>() {
            log.name.push_str(self.name());
        }
        if self.name() == "start" {
            world.scheduler_mut().remove_system("start");
            world.add_system(Box::new(Tick("before", -1)));
            world.add_system(Box::new(Tick("discard", -2)));
            world.scheduler_mut().remove_system("discard");
            world.update(0.0);
        }
    }
}

#[test]
fn systems_can_replace_themselves_at_frame_boundaries() {
    let mut world = World::new();
    let log = world.spawn((NameComponent::default(),));
    for tick in [
        Tick("end", 2),
        Tick("start", 0),
        Tick("disabled", 1),
        Tick("next", 2),
    ] {
        world.add_system(Box::new(tick));
    }
    world.update(0.1);
    assert_eq!(
        world.get_component_ref::<NameComponent>(log).unwrap().name,
        "startendnext"
    );
    world
        .get_component_mut::<NameComponent>(log)
        .unwrap()
        .name
        .clear();
    world.update(0.1);
    assert_eq!(
        world.get_component_ref::<NameComponent>(log).unwrap().name,
        "beforeendnext"
    );
}

#[test]
fn lifetime_updates_scene_metadata_and_promotes_children_only_while_running() {
    let mut scene = Scene::new();
    let parent = scene.create_cube();
    let child = scene.create_cube();
    scene.set_parent(child, Some(parent));
    scene.attach_script_binding(parent, "Move.cs".into(), "Move".into());
    scene.select_entity(parent);
    scene.add_to_selection(child);
    scene
        .world
        .add_component(parent, LifetimeComponent::new(0.1));
    scene.set_state(GameState::Paused);
    scene.update(1.0);
    assert!(scene.world.entity_exists(parent));
    scene.set_state(GameState::Running);
    scene.update(0.2);
    assert_eq!(scene.root_entities, [child]);
    assert_eq!(scene.selected_entities, [child]);
    assert!(scene.get_parent(child).is_none());
    assert!(scene.entity_bindings.is_empty());
    assert!(scene.entity_scripts.is_empty());
    assert!(scene.get_entity_name(parent).is_none());
    assert_eq!(scene.world.query::<BoundsComponent>().count(), 1);
}

#[test]
fn direct_world_hierarchy_commands_preserve_scene_invariants() {
    let mut scene = Scene::new();
    let entities: Vec<_> = (0..40)
        .map(|_| scene.world.spawn((LocalTransform::default(),)))
        .collect();
    let mut seed = 19u32;
    let mut index = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 12) as usize) % entities.len()
    };
    for frame in 0..25 {
        for _ in 0..32 {
            let child = entities[index()];
            let parent = (index() % 4 != 0).then(|| entities[index()]);
            scene.world.set_parent(child, parent);
        }
        scene.world.destroy_entity(entities[frame]);
        scene.update(0.0);
        let mut visited = BTreeSet::new();
        let mut pending = scene.root_entities.clone();
        assert!(pending.iter().all(|e| scene.get_parent(*e).is_none()));
        while let Some(parent) = pending.pop() {
            assert!(visited.insert(parent));
            assert!(scene.world.entity_exists(parent));
            for &child in scene.world.children(parent) {
                assert_eq!(scene.get_parent(child), Some(parent));
                pending.push(child);
            }
        }
        assert_eq!(visited.len(), scene.entity_count());
        assert_eq!(scene.entity_names.len(), scene.entity_count());
    }
}

#[test]
fn render_and_picking_use_the_same_inherited_transform() {
    let mut scene = Scene::new();
    let parent = scene.create_entity();
    let child = scene.create_cube();
    scene.set_parent(child, Some(parent));
    scene.set_entity_position(parent, Vec3::new(10.0, 0.0, 0.0));
    scene.set_entity_scale(parent, Vec3::new(2.0, 1.0, 1.0));
    scene.set_entity_rotation(
        parent,
        Quaternion::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2),
    );
    scene.set_entity_position(child, Vec3::new(2.0, 0.0, 0.0));
    let center = scene
        .world_matrix(child)
        .unwrap()
        .transform_point(Vec3::zero());
    assert!((center.x - 10.0).abs() < 1e-5);
    assert!((center.y - 4.0).abs() < 1e-5);
    let origin = Vec3::new(10.0, 4.0, -5.0);
    let direction = Vec3::new(0.0, 0.0, 1.0);
    assert_eq!(scene.pick_entity(origin, direction), Some(child));
    scene.set_renderable_visible(child, false);
    assert_eq!(scene.pick_entity(origin, direction), None);
}

#[test]
fn failed_prefab_expansion_rolls_back_only_the_new_subtree() {
    let mut scene = Scene::new();
    let previous = scene.create_cube();
    scene.select_entity(previous);
    let prefab = Prefab::new(
        "broken",
        PrefabEntity::new("root")
            .with_scripts(vec![PrefabScriptBinding::new("Move.cs", "Move")])
            .with_children(vec![
                PrefabEntity::new("created"),
                PrefabEntity::new("missing").with_nested_prefab(PrefabReference::new("absent")),
            ]),
    );
    assert!(scene.instantiate_prefab(&prefab, Some(previous)).is_err());
    assert_eq!(scene.get_all_entities(), [previous]);
    assert_eq!(scene.get_selected_entities(), &[previous]);
    assert!(scene.world.children(previous).is_empty());
    assert!(scene.entity_bindings.is_empty());
    assert_eq!(scene.entity_names.len(), 1);
}

#[test]
fn snapshot_roundtrip_preserves_composed_light_mesh_and_script_state() {
    let mut scene = Scene::new();
    let entity = scene.spawn(EntityBundle {
        renderable: Some(RenderableComponent {
            mesh_path: "builtin://cube".into(),
            pbr_material: Some(PbrMaterial {
                metallic: 9.0,
                ..PbrMaterial::default()
            }),
            ..RenderableComponent::default()
        }),
        light: Some(DirectionalLightComponent::default()),
        scripts: vec![ScriptBinding {
            script_path: "Move.cs".into(),
            class_name: "Move".into(),
            enabled: false,
            instance_id: 88,
        }],
        ..EntityBundle::default()
    });
    let snapshot = Project::snapshot_to_json(&scene).unwrap();
    Project::restore_from_json(&snapshot, &mut scene).unwrap();
    assert!(scene.world.has_component::<BoundsComponent>(entity));
    assert_eq!(scene.get_entity_pbr_material(entity).unwrap().metallic, 1.0);
    assert!(scene
        .world
        .has_component::<DirectionalLightComponent>(entity));
    assert_eq!(scene.get_script_binding(entity, 0).unwrap().instance_id, 0);
    assert!(
        !scene
            .world
            .get_component_ref::<ScriptComponent>(entity)
            .unwrap()
            .enabled
    );
    scene.set_script_binding_enabled(entity, 0, true);
    assert!(
        scene
            .world
            .get_component_ref::<ScriptComponent>(entity)
            .unwrap()
            .enabled
    );
    scene.remove_script_binding(entity, 0);
    assert!(!scene.world.has_component::<ScriptComponent>(entity));
    assert!(scene.entity_scripts.is_empty());
}

#[test]
fn restored_ids_allow_forward_references_and_invalid_rows_do_not_steal_ids() {
    let mut project = Project::new("ids".into(), ".".into());
    for (id, name, parent_id) in [
        (0, "invalid", None),
        (1, "first", Some(u64::MAX)),
        (1, "duplicate", Some(1)),
        (u64::MAX, "parent", None),
    ] {
        project.add_entity(ProjectEntity {
            id,
            name: name.into(),
            parent_id,
            ..Default::default()
        });
    }
    let mut scene = Scene::new();
    project.sync_to_scene(&mut scene);
    assert_eq!(scene.entity_count(), 4);
    let original = Entity::new(1);
    assert_eq!(scene.get_entity_name(original).unwrap(), "first");
    assert_eq!(scene.get_parent(original), Some(Entity::new(u64::MAX)));
    assert_eq!(
        scene
            .get_entity_name(scene.world.children(original)[0])
            .unwrap(),
        "duplicate"
    );
    assert!(scene.create_entity().is_valid());
}

#[test]
fn reflection_and_ffi_share_types_and_bound_the_returned_byte_count() {
    let mut scene = Scene::new();
    let entity = scene.create_entity_with_id(u64::MAX).unwrap();
    let names: Vec<_> = entity_properties(&scene, entity)
        .map(|(field, _)| field.name)
        .collect();
    assert_eq!(names, ["name", "position", "rotation", "scale", "id"]);
    assert_eq!(
        ui_entity_get_property_name(0),
        ui_entity_get_property_name(0)
    );
    assert!(ui_entity_set_property_value_string(
        &mut scene,
        entity.id,
        c"name".as_ptr(),
        c"false".as_ptr()
    ));
    assert_eq!(scene.get_entity_name(entity).unwrap(), "false");
    let mut buffer = [0i8; 32];
    let count = ui_entity_get_property_value_string(
        &mut scene,
        entity.id,
        c"id".as_ptr(),
        buffer.as_mut_ptr(),
        32,
    );
    assert_eq!(count, 20);
    assert_eq!(
        unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_str().unwrap(),
        u64::MAX.to_string()
    );
    scene.set_entity_name(entity, "测试".into());
    let count = ui_entity_get_property_value_string(
        &mut scene,
        entity.id,
        c"name".as_ptr(),
        buffer.as_mut_ptr(),
        5,
    );
    assert_eq!(count, 3);
    assert_eq!(
        unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_str().unwrap(),
        "测"
    );
    scene.world.remove_component::<LocalTransform>(entity);
    assert!(!set_entity_property_value(
        &mut scene,
        entity,
        "position",
        &PropertyValue::from(Vec3::zero())
    ));
}

#[test]
fn world_ffi_returns_terminated_names_and_respects_child_buffer_capacity() {
    use hezhou_core::ffi::{ecs_get_entity_children, ecs_get_name_component};

    let mut world = World::new();
    let root = world.spawn((NameComponent {
        name: "场景节点".into(),
    },));
    let child = world.create_entity();
    let sibling = world.create_entity();
    world.set_parent(child, Some(root));
    world.set_parent(sibling, Some(root));
    let name = ecs_get_name_component(&world, root.id);
    world.remove_component::<NameComponent>(root);
    assert_eq!(
        unsafe { CStr::from_ptr(name) }.to_str().unwrap(),
        "场景节点"
    );
    let mut children = [0, u64::MAX];
    let count = ecs_get_entity_children(&world, root.id, children.as_mut_ptr(), 1);
    assert_eq!(count, 1);
    assert_eq!(children, [child.id, u64::MAX]);
}

#[test]
fn host_can_resume_after_an_extension_panics_without_committing_a_partial_schedule() {
    struct Fault;
    impl System for Fault {
        fn name(&self) -> &'static str {
            "fault"
        }
        fn update(&mut self, world: &mut World, _: f32) {
            world.add_system(Box::new(Tick("partial", 0)));
            panic!("模拟扩展中断");
        }
    }
    let mut world = World::new();
    let entity = world.spawn((NameComponent::default(),));
    world.add_system(Box::new(Fault));
    world.add_system(Box::new(Tick("normal", 1)));
    let aborted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| world.update(0.1)));
    assert!(aborted.is_err());
    world.scheduler_mut().remove_system("fault");
    world.update(0.1);
    assert_eq!(
        world
            .get_component_ref::<NameComponent>(entity)
            .unwrap()
            .name,
        "normal"
    );
}
