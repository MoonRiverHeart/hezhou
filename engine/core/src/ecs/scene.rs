use crate::ecs::*;
use crate::math::{Mat4, Vec3};
use std::collections::{HashMap, HashSet};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GameState {
    #[default]
    Editing = 0,
    Running = 1,
    Paused = 2,
}

#[repr(C)]
#[derive(Clone, Debug)]
pub struct ScriptBinding {
    pub script_path: String,
    pub class_name: String,
    pub enabled: bool,
    pub instance_id: u64,
}

impl Default for ScriptBinding {
    fn default() -> Self {
        Self {
            script_path: String::new(),
            class_name: String::new(),
            enabled: true,
            instance_id: 0,
        }
    }
}

pub struct Scene {
    pub world: World,
    pub state: GameState,
    pub selected_entities: Vec<Entity>,
    pub script_assets: HashMap<u64, ScriptAsset>,
    pub entity_scripts: HashMap<EntityId, Vec<ScriptComponent>>,
    pub entity_bindings: HashMap<EntityId, Vec<ScriptBinding>>,
    pub root_entities: Vec<Entity>,
    pub entity_names: HashMap<EntityId, String>,
}

impl Scene {
    pub fn new() -> Self {
        let mut world = World::for_scene();
        world.add_system(Box::new(LifetimeSystem));
        world.add_system(Box::new(crate::ecs::components::AnimationSystem));
        Self {
            world,
            state: GameState::Editing,
            selected_entities: Vec::new(),
            script_assets: HashMap::new(),
            entity_scripts: HashMap::new(),
            entity_bindings: HashMap::new(),
            root_entities: Vec::new(),
            entity_names: HashMap::new(),
        }
    }

    /// 将系统引起的结构变化投影到场景元数据。场景方法与 update 会自动调用。
    /// 外部直接操作 scene.world 且需要立即读取场景元数据时可手动同步。
    pub fn sync_world_changes(&mut self) {
        // 导入工程和多实体过期都可能产生一批变化；根列表只需筛选一次。
        let mut removed_roots = HashSet::new();
        for change in self.world.drain_changes() {
            match change {
                WorldChange::Created(entity) | WorldChange::RootAdded(entity) => {
                    if matches!(change, WorldChange::Created(_)) {
                        self.entity_names
                            .entry(entity.id)
                            .or_insert_with(|| format!("Entity_{}", entity.id));
                    }
                    if !removed_roots.remove(&entity) {
                        self.root_entities.push(entity);
                    }
                }
                WorldChange::RootRemoved(entity) => {
                    if self.root_entities.last() == Some(&entity) {
                        self.root_entities.pop();
                    } else {
                        removed_roots.insert(entity);
                    }
                }
                WorldChange::Destroyed(entity) => {
                    self.selected_entities.retain(|e| *e != entity);
                    self.entity_scripts.remove(&entity.id);
                    self.entity_bindings.remove(&entity.id);
                    self.entity_names.remove(&entity.id);
                }
                WorldChange::Cleared => {
                    self.selected_entities.clear();
                    self.entity_scripts.clear();
                    self.entity_bindings.clear();
                    self.entity_names.clear();
                    self.root_entities.clear();
                    removed_roots.clear();
                }
            }
        }
        if !removed_roots.is_empty() {
            self.root_entities
                .retain(|entity| !removed_roots.contains(entity));
        }
    }

    pub fn attach_script(&mut self, entity: Entity, script: ScriptComponent) {
        if self.world.entity_exists(entity) {
            self.entity_scripts
                .entry(entity.id)
                .or_default()
                .push(script);
            self.sync_script_component(entity);
        }
    }

    pub fn detach_script(&mut self, entity: Entity) {
        if self.world.entity_exists(entity) {
            self.world.remove_component::<ScriptComponent>(entity);
            self.entity_scripts.remove(&entity.id);
            self.entity_bindings.remove(&entity.id);
        }
    }

    pub fn attach_script_binding(
        &mut self,
        entity: Entity,
        script_path: String,
        class_name: String,
    ) {
        if self.world.entity_exists(entity) {
            self.install_binding(
                entity,
                ScriptBinding {
                    script_path,
                    class_name,
                    ..Default::default()
                },
            );
        }
    }

    pub(super) fn install_binding(&mut self, entity: Entity, binding: ScriptBinding) {
        let mut script = ScriptComponent::from_path(&binding.script_path, &binding.class_name);
        script.enabled = binding.enabled;
        let bindings = self.entity_bindings.entry(entity.id).or_default();
        // 绑定脚本与绑定表一一对应，原生附加的无绑定脚本排列在后。
        let scripts = self.entity_scripts.entry(entity.id).or_default();
        scripts.insert(bindings.len(), script);
        bindings.push(binding);
        self.sync_script_component(entity);
    }

    /// 保持旧的单脚本 ECS 读取接口与多脚本表一致。
    fn sync_script_component(&mut self, entity: Entity) {
        if let Some(last) = self
            .entity_scripts
            .get(&entity.id)
            .and_then(|scripts| scripts.last())
        {
            self.world.add_component(entity, last.clone());
        } else {
            self.entity_scripts.remove(&entity.id);
            self.world.remove_component::<ScriptComponent>(entity);
        }
    }

    pub fn remove_script_binding(&mut self, entity: Entity, index: usize) {
        if !self.world.entity_exists(entity) {
            return;
        }
        let Some(bindings) = self.entity_bindings.get_mut(&entity.id) else {
            return;
        };
        if index >= bindings.len() {
            return;
        }
        bindings.remove(index);
        if bindings.is_empty() {
            self.entity_bindings.remove(&entity.id);
        }
        if let Some(scripts) = self.entity_scripts.get_mut(&entity.id) {
            if index < scripts.len() {
                scripts.remove(index);
            }
        }
        self.sync_script_component(entity);
    }

    pub fn get_script_binding_count(&self, entity: Entity) -> usize {
        self.entity_bindings
            .get(&entity.id)
            .map(|v| v.len())
            .unwrap_or(0)
    }

    pub fn get_script_binding(&self, entity: Entity, index: usize) -> Option<&ScriptBinding> {
        self.entity_bindings
            .get(&entity.id)
            .and_then(|v| v.get(index))
    }

    pub fn set_script_binding_enabled(&mut self, entity: Entity, index: usize, enabled: bool) {
        if !self.world.entity_exists(entity) {
            return;
        }
        let Some(binding) = self
            .entity_bindings
            .get_mut(&entity.id)
            .and_then(|v| v.get_mut(index))
        else {
            return;
        };
        binding.enabled = enabled;
        if let Some(script) = self
            .entity_scripts
            .get_mut(&entity.id)
            .and_then(|v| v.get_mut(index))
        {
            script.enabled = enabled;
        }
        self.sync_script_component(entity);
    }

    pub fn set_script_binding_instance_id(
        &mut self,
        entity: Entity,
        index: usize,
        instance_id: u64,
    ) {
        if let Some(bindings) = self.entity_bindings.get_mut(&entity.id) {
            if let Some(binding) = bindings.get_mut(index) {
                binding.instance_id = instance_id;
            }
        }
    }

    pub fn register_script_asset(&mut self, asset: ScriptAsset) {
        self.script_assets.insert(asset.id, asset);
    }

    pub fn set_state(&mut self, state: GameState) {
        self.state = state;

        match state {
            GameState::Running => {
                self.load_scripts();
            }
            GameState::Paused => {}
            GameState::Editing => {
                self.unload_scripts();
            }
        }
    }

    pub fn load_scripts(&mut self) {
        for asset in self.script_assets.values_mut() {
            asset.is_loaded = true;
        }
    }

    pub fn unload_scripts(&mut self) {
        for asset in self.script_assets.values_mut() {
            asset.is_loaded = false;
        }
    }

    pub fn select_entity(&mut self, entity: Entity) {
        self.select(entity, SelectionComponent::entity_level(), false);
    }

    pub fn select_submesh(&mut self, entity: Entity, index: u32) {
        self.select(entity, SelectionComponent::submesh_level(index), false);
    }

    /// 追加选择，供 Ctrl+Click 多选使用。
    pub fn add_to_selection(&mut self, entity: Entity) {
        self.select(entity, SelectionComponent::entity_level(), true);
    }

    fn select(&mut self, entity: Entity, selection: SelectionComponent, append: bool) {
        if !self.world.entity_exists(entity) || (append && self.is_entity_selected(entity)) {
            return;
        }
        if !append {
            self.clear_selection();
        }
        self.world.add_component(entity, selection);
        self.selected_entities.push(entity);
    }

    pub fn remove_from_selection(&mut self, entity: Entity) {
        if let Some(selection) = self.world.get_component_mut::<SelectionComponent>(entity) {
            selection.clear();
        }
        self.selected_entities.retain(|e| *e != entity);
    }

    /// 切换单个实体的选中状态。
    pub fn toggle_selection(&mut self, entity: Entity) {
        if self.selected_entities.contains(&entity) {
            self.remove_from_selection(entity);
        } else {
            self.add_to_selection(entity);
        }
    }

    pub fn get_selected_entity_ids(&self) -> Vec<u64> {
        self.selected_entities.iter().map(|e| e.id).collect()
    }

    /// 热重载后旧 C# 实例已失效，把所有 binding 的 instance_id 清 0，
    /// 让 C# 侧 RecreateAllScriptInstances 重新创建。
    pub fn reset_script_instance_ids(&mut self) {
        for bindings in self.entity_bindings.values_mut() {
            for binding in bindings.iter_mut() {
                binding.instance_id = 0;
            }
        }
    }

    pub fn clear_selection(&mut self) {
        for entity in self.selected_entities.drain(..) {
            if let Some(selection) = self.world.get_component_mut::<SelectionComponent>(entity) {
                selection.clear();
            }
        }
    }

    pub fn get_selected_entities(&self) -> &Vec<Entity> {
        &self.selected_entities
    }

    pub fn is_entity_selected(&self, entity: Entity) -> bool {
        self.selected_entities.contains(&entity)
    }

    /// 从局部空间逐级变换到世界空间，渲染和拾取共用同一矩阵。
    pub fn world_matrix(&self, entity: Entity) -> Option<Mat4> {
        let mut model = self
            .world
            .get_component_ref::<LocalTransform>(entity)?
            .matrix();
        let mut parent = self.world.get_parent(entity);
        while let Some(ancestor) = parent {
            if let Some(transform) = self.world.get_component_ref::<LocalTransform>(ancestor) {
                model = model * transform.matrix();
            }
            parent = self.world.get_parent(ancestor);
        }
        Some(model)
    }

    pub fn pick_entity(&self, origin: Vec3, direction: Vec3) -> Option<Entity> {
        self.world
            .query::<BoundsComponent>()
            .filter_map(|(entity, bounds)| {
                if self
                    .world
                    .get_component_ref::<RenderableComponent>(entity)
                    .is_some_and(|r| !r.visible)
                {
                    return None;
                }
                let world_bounds = Self::transform_bounds(bounds, self.world_matrix(entity)?);
                let distance = world_bounds.intersects_ray(origin, direction)?;
                (distance > 0.0).then_some((entity, distance))
            })
            .min_by(|(a, da), (b, db)| da.total_cmp(db).then_with(|| a.cmp(b)))
            .map(|(entity, _)| entity)
    }

    fn transform_bounds(bounds: &BoundsComponent, model: Mat4) -> BoundsComponent {
        let corners = [
            Vec3::new(bounds.min.x, bounds.min.y, bounds.min.z),
            Vec3::new(bounds.min.x, bounds.min.y, bounds.max.z),
            Vec3::new(bounds.min.x, bounds.max.y, bounds.min.z),
            Vec3::new(bounds.min.x, bounds.max.y, bounds.max.z),
            Vec3::new(bounds.max.x, bounds.min.y, bounds.min.z),
            Vec3::new(bounds.max.x, bounds.min.y, bounds.max.z),
            Vec3::new(bounds.max.x, bounds.max.y, bounds.min.z),
            Vec3::new(bounds.max.x, bounds.max.y, bounds.max.z),
        ];

        let mut min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);

        for corner in corners {
            let tc = model.transform_point(corner);
            min.x = min.x.min(tc.x);
            min.y = min.y.min(tc.y);
            min.z = min.z.min(tc.z);
            max.x = max.x.max(tc.x);
            max.y = max.y.max(tc.y);
            max.z = max.z.max(tc.z);
        }

        BoundsComponent::from_min_max(min, max)
    }

    pub fn update(&mut self, delta_time: f32) {
        if self.state == GameState::Running {
            self.world.update(delta_time);
        }
        self.sync_world_changes();
    }

    pub fn entity_count(&self) -> usize {
        self.world.entity_count()
    }

    /// 清空场景中的实体与场景级元数据（名称、脚本绑定、选中状态）。
    /// 用于加载项目前重置场景，避免旧实体残留导致重复。
    pub fn clear(&mut self) {
        self.world.clear();
        self.sync_world_changes();
        self.set_state(GameState::Editing);
    }

    pub fn remove_entity(&mut self, entity: Entity) {
        self.world.destroy_entity(entity);
        self.sync_world_changes();
    }

    pub fn set_parent(&mut self, entity: Entity, parent: Option<Entity>) {
        self.world.set_parent(entity, parent);
        self.sync_world_changes();
    }

    pub fn get_parent(&self, entity: Entity) -> Option<Entity> {
        self.world.get_parent(entity)
    }

    pub fn get_children(&self, parent: Entity) -> Vec<Entity> {
        self.world.get_children(parent)
    }

    pub fn get_root_entities(&self) -> &Vec<Entity> {
        &self.root_entities
    }

    /// 所有实体（含子实体），用于工程保存/快照/UI 层级遍历。
    pub fn get_all_entities(&self) -> Vec<Entity> {
        self.world.all_entities()
    }

    pub fn get_entity_position(&self, entity: Entity) -> Option<Vec3> {
        self.world
            .get_component_ref::<LocalTransform>(entity)
            .map(|t| t.position)
    }

    pub fn get_entity_rotation(&self, entity: Entity) -> Option<crate::math::Quaternion> {
        self.world
            .get_component_ref::<LocalTransform>(entity)
            .map(|t| t.rotation)
    }

    pub fn get_entity_scale(&self, entity: Entity) -> Option<Vec3> {
        self.world
            .get_component_ref::<LocalTransform>(entity)
            .map(|t| t.scale)
    }

    pub fn set_entity_position(&mut self, entity: Entity, pos: Vec3) {
        if let Some(transform) = self.world.get_component_mut::<LocalTransform>(entity) {
            transform.position = pos;
        }
    }

    pub fn set_entity_rotation(&mut self, entity: Entity, rotation: crate::math::Quaternion) {
        if let Some(transform) = self.world.get_component_mut::<LocalTransform>(entity) {
            transform.rotation = rotation;
        }
    }

    pub fn set_entity_scale(&mut self, entity: Entity, scale: Vec3) {
        if let Some(transform) = self.world.get_component_mut::<LocalTransform>(entity) {
            transform.scale = scale;
        }
    }

    pub fn set_entity_name(&mut self, entity: Entity, name: String) {
        if self.world.entity_exists(entity) {
            self.entity_names.insert(entity.id, name);
        }
    }

    pub fn get_entity_name(&self, entity: Entity) -> Option<&String> {
        self.entity_names.get(&entity.id)
    }

    pub fn set_renderable_visible(&mut self, entity: Entity, visible: bool) -> bool {
        if let Some(renderable) = self.world.get_component_mut::<RenderableComponent>(entity) {
            renderable.visible = visible;
            true
        } else {
            false
        }
    }

    pub fn set_renderable_material(
        &mut self,
        entity: Entity,
        material_path: Option<String>,
    ) -> bool {
        if let Some(renderable) = self.world.get_component_mut::<RenderableComponent>(entity) {
            renderable.material_path = material_path;
            true
        } else {
            false
        }
    }

    pub fn get_renderable_material(&self, entity: Entity) -> Option<String> {
        self.world
            .get_component_ref::<RenderableComponent>(entity)
            .and_then(|r| r.material_path.clone())
    }

    /// 设置/清除实体 PBR 材质（仅对有 `RenderableComponent` 的实体生效）。
    ///
    /// 参数会先经 [`PbrMaterial::sanitized`] 收敛；`None` 表示回退渲染层默认材质。
    pub fn set_entity_pbr_material(
        &mut self,
        entity: Entity,
        material: Option<PbrMaterial>,
    ) -> bool {
        if let Some(renderable) = self.world.get_component_mut::<RenderableComponent>(entity) {
            renderable.pbr_material = material.map(PbrMaterial::sanitized);
            true
        } else {
            false
        }
    }

    /// 读取实体 PBR 材质（无渲染组件或未设置时返回 `None`）。
    pub fn get_entity_pbr_material(&self, entity: Entity) -> Option<PbrMaterial> {
        self.world
            .get_component_ref::<RenderableComponent>(entity)
            .and_then(|r| r.pbr_material.clone())
    }

    pub fn set_light_direction(&mut self, entity: Entity, direction: Vec3) -> bool {
        if let Some(light) = self
            .world
            .get_component_mut::<DirectionalLightComponent>(entity)
        {
            light.direction = direction;
            true
        } else {
            false
        }
    }

    pub fn set_light_color(&mut self, entity: Entity, color: Vec3) -> bool {
        if let Some(light) = self
            .world
            .get_component_mut::<DirectionalLightComponent>(entity)
        {
            light.color = color;
            true
        } else {
            false
        }
    }

    pub fn set_light_intensity(&mut self, entity: Entity, intensity: f32) -> bool {
        if let Some(light) = self
            .world
            .get_component_mut::<DirectionalLightComponent>(entity)
        {
            light.intensity = intensity;
            true
        } else {
            false
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

/// 内置 LifetimeSystem：递减 LifetimeComponent，归零销毁实体。
pub struct LifetimeSystem;

impl crate::ecs::System for LifetimeSystem {
    fn name(&self) -> &'static str {
        "LifetimeSystem"
    }
    fn update(&mut self, world: &mut crate::ecs::World, delta_time: f32) {
        let expired: Vec<_> = world
            .query_mut::<LifetimeComponent>()
            .filter_map(|(entity, lifetime)| {
                lifetime.remaining -= delta_time;
                (lifetime.destroy_on_expire && lifetime.remaining <= 0.0).then_some(entity)
            })
            .collect();
        for entity in expired {
            world.destroy_entity(entity);
        }
    }
    fn priority(&self) -> i32 {
        1000
    }
}
