use super::storage::ComponentPools;
use super::{Component, Entity, EntityId, System, SystemScheduler};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Default)]
struct HierarchyNode {
    parent: Option<Entity>,
    children: Vec<Entity>,
}

/// 只有带场景的 World 需要记录结构变化；系统可以直接创建、删除、移动实体。
pub(super) enum WorldChange {
    Created(Entity),
    Destroyed(Entity),
    RootAdded(Entity),
    RootRemoved(Entity),
    Cleared,
}

pub struct World {
    next_entity_id: EntityId,
    entities: BTreeMap<Entity, HierarchyNode>,
    entity_index: OnceLock<Vec<Entity>>,
    components: ComponentPools,
    scheduler: SystemScheduler,
    changes: Option<Vec<WorldChange>>,
}

impl World {
    pub fn new() -> Self {
        Self {
            next_entity_id: 1,
            entities: BTreeMap::new(),
            entity_index: OnceLock::new(),
            components: ComponentPools::default(),
            scheduler: SystemScheduler::new(),
            changes: None,
        }
    }

    pub(super) fn for_scene() -> Self {
        Self {
            changes: Some(Vec::new()),
            ..Self::new()
        }
    }

    fn record(&mut self, change: WorldChange) {
        if let Some(changes) = &mut self.changes {
            changes.push(change);
        }
    }

    pub(super) fn drain_changes(&mut self) -> impl Iterator<Item = WorldChange> + '_ {
        self.changes
            .iter_mut()
            .flat_map(|changes| changes.drain(..))
    }

    pub fn create_entity(&mut self) -> Entity {
        loop {
            let id = self.next_entity_id;
            self.next_entity_id = id.checked_add(1).unwrap_or(1);
            if let Some(entity) = self.create_entity_with_id(id) {
                return entity;
            }
        }
    }

    /// 以指定 ID 恢复工程/撤销快照。零和已占用的 ID 均不可用。
    pub fn create_entity_with_id(&mut self, id: EntityId) -> Option<Entity> {
        let entity = Entity::new(id);
        if !entity.is_valid() || self.entity_exists(entity) {
            return None;
        }
        if id >= self.next_entity_id {
            self.next_entity_id = id.checked_add(1).unwrap_or(self.next_entity_id);
        }
        self.entities.insert(entity, HierarchyNode::default());
        self.entity_index.take();
        self.record(WorldChange::Created(entity));
        Some(entity)
    }

    pub fn destroy_entity(&mut self, entity: Entity) {
        let Some(node) = self.entities.remove(&entity) else {
            return;
        };
        self.entity_index.take();
        if let Some(parent) = node.parent {
            self.detach_child(parent, entity);
        } else {
            self.record(WorldChange::RootRemoved(entity));
        }
        self.record(WorldChange::Destroyed(entity));
        for child in node.children {
            self.entities.get_mut(&child).unwrap().parent = None;
            self.record(WorldChange::RootAdded(child));
        }
        self.components.remove_entity(entity);
    }

    pub fn entity_exists(&self, entity: Entity) -> bool {
        self.entities.contains_key(&entity)
    }

    pub fn add_component<T: Component>(&mut self, entity: Entity, component: T) {
        if self.entity_exists(entity) {
            self.components.insert(entity, component);
        }
    }

    /// 兼容需要独立副本的调用；帧内读写优先使用借用接口。
    pub fn get_component<T: Component>(&self, entity: Entity) -> Option<T> {
        self.get_component_ref(entity).cloned()
    }

    pub fn get_component_ref<T: Component>(&self, entity: Entity) -> Option<&T> {
        self.components.get()?.get(&entity)
    }

    pub fn get_component_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        self.components.get_mut()?.get_mut(&entity)
    }

    pub fn has_component<T: Component>(&self, entity: Entity) -> bool {
        self.get_component_ref::<T>(entity).is_some()
    }

    pub fn remove_component<T: Component>(&mut self, entity: Entity) {
        if let Some(pool) = self.components.get_mut::<T>() {
            pool.remove(&entity);
        }
    }

    /// 只遍历拥有该组件的实体。若需按 ID 排序可使用 entities。
    pub fn query<T: Component>(&self) -> impl Iterator<Item = (Entity, &T)> {
        self.components
            .get::<T>()
            .into_iter()
            .flatten()
            .map(|(&entity, value)| (entity, value))
    }

    pub fn query_mut<T: Component>(&mut self) -> impl Iterator<Item = (Entity, &mut T)> {
        self.components
            .get_mut::<T>()
            .into_iter()
            .flatten()
            .map(|(&entity, value)| (entity, value))
    }

    /// 两个组件池的交集。将数量较少的组件置于第一位。
    pub fn query_pair<A: Component, B: Component>(&self) -> impl Iterator<Item = (Entity, &A, &B)> {
        let right = self.components.get::<B>();
        self.query::<A>()
            .filter_map(move |(entity, left)| Some((entity, left, right?.get(&entity)?)))
    }

    /// 在不同类型的两个池中联合修改组件。相同类型请使用 query_mut。
    pub fn for_each_pair_mut<A: Component, B: Component>(
        &mut self,
        mut visit: impl FnMut(Entity, &mut A, &mut B),
    ) {
        if let Some((left, right)) = self.components.pair_mut::<A, B>() {
            for (&entity, a) in left {
                if let Some(b) = right.get_mut(&entity) {
                    visit(entity, a, b);
                }
            }
        }
    }

    fn detach_child(&mut self, parent: Entity, child: Entity) {
        self.entities
            .get_mut(&parent)
            .unwrap()
            .children
            .retain(|e| *e != child);
    }

    /// 层级由 World 统一维护，场景、系统和直接调用均不能引入悬空引用或环。
    pub fn set_parent(&mut self, entity: Entity, parent: Option<Entity>) {
        let Some(node) = self.entities.get(&entity) else {
            return;
        };
        let previous = node.parent;
        if previous == parent {
            return;
        }
        let mut ancestor = parent;
        while let Some(current) = ancestor {
            if current == entity {
                return;
            }
            let Some(node) = self.entities.get(&current) else {
                return;
            };
            ancestor = node.parent;
        }

        if let Some(previous) = previous {
            self.detach_child(previous, entity);
        } else {
            self.record(WorldChange::RootRemoved(entity));
        }
        if let Some(parent) = parent {
            self.entities
                .get_mut(&parent)
                .unwrap()
                .children
                .push(entity);
        } else {
            self.record(WorldChange::RootAdded(entity));
        }
        self.entities.get_mut(&entity).unwrap().parent = parent;
    }

    pub fn get_parent(&self, entity: Entity) -> Option<Entity> {
        self.entities.get(&entity)?.parent
    }

    pub fn children(&self, parent: Entity) -> &[Entity] {
        self.entities
            .get(&parent)
            .map_or(&[], |node| &node.children)
    }

    pub fn get_children(&self, parent: Entity) -> Vec<Entity> {
        self.children(parent).to_vec()
    }

    pub fn add_system(&mut self, system: Box<dyn System>) {
        self.scheduler.add_system(system);
    }

    pub fn update(&mut self, delta_time: f32) {
        if self.scheduler.is_updating() || !delta_time.is_finite() || delta_time < 0.0 {
            return;
        }
        let mut scheduler = std::mem::replace(&mut self.scheduler, SystemScheduler::deferred());
        // 宿主可能捕获扩展系统的 panic。恢复调度器后再传递错误，避免之后每帧
        // 都被识别为递归调用。中断帧尚未提交的系统注册操作随此帧丢弃。
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scheduler.update(self, delta_time);
        }));
        let mut deferred = std::mem::replace(&mut self.scheduler, scheduler);
        if let Err(error) = result {
            std::panic::resume_unwind(error);
        }
        self.scheduler.apply_changes(&mut deferred);
    }

    pub fn scheduler_mut(&mut self) -> &mut SystemScheduler {
        &mut self.scheduler
    }

    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    pub fn entities(&self) -> impl ExactSizeIterator<Item = Entity> + '_ {
        self.entities.keys().copied()
    }

    /// 与 entities() 顺序一致。FFI 逐项读取时按需建立索引，重挂父级无需重建。
    pub fn entity_at(&self, index: usize) -> Option<Entity> {
        self.entity_index
            .get_or_init(|| self.all_entities())
            .get(index)
            .copied()
    }

    pub fn all_entities(&self) -> Vec<Entity> {
        self.entities().collect()
    }

    /// 清空实体、组件和层级，保留 ID 游标，避免自动分配时立即复用旧引用。
    pub fn clear(&mut self) {
        self.entities.clear();
        self.entity_index.take();
        self.components = ComponentPools::default();
        if let Some(changes) = &mut self.changes {
            changes.clear();
            changes.push(WorldChange::Cleared);
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_index_tracks_membership_independently_of_hierarchy() {
        let mut world = World::new();
        assert_eq!(world.entity_at(0), None);
        let parent = world.create_entity_with_id(12).unwrap();
        let child = world.create_entity_with_id(7).unwrap();
        assert_eq!(world.entity_at(0), Some(child));
        let leaf = world.create_entity();
        world.set_parent(child, Some(parent));
        world.set_parent(leaf, Some(child));
        for (index, id) in world.entities().enumerate() {
            assert_eq!(world.entity_at(index), Some(id));
        }
        assert_eq!(world.entity_at(world.entity_count()), None);
        world.destroy_entity(child);
        assert_eq!(world.entity_at(0), Some(parent));
        assert_eq!(world.entity_at(1), Some(leaf));
        world.clear();
        assert_eq!(world.entity_at(0), None);
        assert_eq!(world.create_entity_with_id(7), world.entity_at(0));
    }
}
