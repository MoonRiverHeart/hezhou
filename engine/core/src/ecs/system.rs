use super::World;

pub trait System {
    fn name(&self) -> &'static str;
    fn update(&mut self, world: &mut World, delta_time: f32);
    fn priority(&self) -> i32 {
        0
    }
    fn is_active(&self) -> bool {
        true
    }
}

enum SystemChange {
    Add(Box<dyn System>),
    Remove(String),
}

/// 同一帧按优先级和注册顺序执行。帧内增删按请求顺序在下一帧生效。
#[derive(Default)]
pub struct SystemScheduler {
    systems: Vec<Box<dyn System>>,
    pending: Option<Vec<SystemChange>>,
}

impl SystemScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn deferred() -> Self {
        Self {
            systems: Vec::new(),
            pending: Some(Vec::new()),
        }
    }

    pub(super) fn is_updating(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn apply_changes(&mut self, deferred: &mut Self) {
        for change in deferred.pending.take().into_iter().flatten() {
            match change {
                SystemChange::Add(system) => self.add_system(system),
                SystemChange::Remove(name) => self.remove_system(&name),
            }
        }
    }

    pub fn add_system(&mut self, system: Box<dyn System>) {
        if let Some(pending) = &mut self.pending {
            pending.push(SystemChange::Add(system));
        } else {
            self.systems.push(system);
            self.systems.sort_by_key(|s| s.priority());
        }
    }

    pub fn update(&mut self, world: &mut World, delta_time: f32) {
        for system in &mut self.systems {
            if system.is_active() {
                system.update(world, delta_time);
            }
        }
    }

    pub fn remove_system(&mut self, name: &str) {
        if let Some(pending) = &mut self.pending {
            pending.push(SystemChange::Remove(name.to_owned()));
        } else {
            self.systems.retain(|s| s.name() != name);
        }
    }
}
