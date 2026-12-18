//! 按 Rust 类型分池。数字组件编号保留给外部接口，允许不同扩展使用相同编号。
//! 只在取池时做一次类型检查，遍历时直接借用池中的值。

use super::{Component, Entity};
use std::any::{Any, TypeId};
use std::collections::HashMap;

type Pool<T> = HashMap<Entity, T>;

trait ErasedPool: Any {
    fn remove_entity(&mut self, entity: Entity);
}

impl<T: Component> ErasedPool for Pool<T> {
    fn remove_entity(&mut self, entity: Entity) {
        self.remove(&entity);
    }
}

#[derive(Default)]
pub(super) struct ComponentPools {
    pools: HashMap<TypeId, Box<dyn ErasedPool>>,
}

impl ComponentPools {
    pub fn insert<T: Component>(&mut self, entity: Entity, value: T) {
        let pool = self
            .pools
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(Pool::<T>::new()));
        Self::typed_mut::<T>(pool.as_mut()).insert(entity, value);
    }

    pub fn get<T: Component>(&self) -> Option<&Pool<T>> {
        let pool = self.pools.get(&TypeId::of::<T>())?;
        (pool.as_ref() as &dyn Any).downcast_ref()
    }

    fn typed_mut<T: Component>(pool: &mut dyn ErasedPool) -> &mut Pool<T> {
        (pool as &mut dyn Any)
            .downcast_mut()
            .expect("组件池与注册类型必须一致")
    }

    pub fn get_mut<T: Component>(&mut self) -> Option<&mut Pool<T>> {
        let pool = self.pools.get_mut(&TypeId::of::<T>())?;
        Some(Self::typed_mut(pool.as_mut()))
    }

    pub fn pair_mut<A: Component, B: Component>(&mut self) -> Option<(&mut Pool<A>, &mut Pool<B>)> {
        let (a, b) = (TypeId::of::<A>(), TypeId::of::<B>());
        if a == b {
            return None;
        }
        let [left, right] = self.pools.get_disjoint_mut([&a, &b]);
        Some((
            Self::typed_mut(left?.as_mut()),
            Self::typed_mut(right?.as_mut()),
        ))
    }

    pub fn remove_entity(&mut self, entity: Entity) {
        for pool in self.pools.values_mut() {
            pool.remove_entity(entity);
        }
    }
}
