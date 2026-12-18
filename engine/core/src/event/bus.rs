use crate::event::*;
use parking_lot::Mutex;
use std::cmp::Reverse;
use std::collections::HashMap;

pub struct EventBus {
    listeners: HashMap<EventType, Vec<(i32, EventCallback)>>,
    pending: Mutex<Vec<Event>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            listeners: HashMap::new(),
            pending: Mutex::new(Vec::new()),
        }
    }

    pub fn subscribe(&mut self, event_type: EventType, callback: EventCallback, priority: i32) {
        let listeners = self.listeners.entry(event_type).or_default();
        listeners.push((priority, callback));
        // 逆序比较保留同优先级注册顺序，也允许最小 i32 优先级。
        listeners.sort_by_key(|(priority, _)| Reverse(*priority));
    }

    pub fn unsubscribe(&mut self, event_type: EventType) {
        self.listeners.remove(&event_type);
    }

    pub fn publish(&self, event: Event) {
        self.pending.lock().push(event);
    }

    pub fn dispatch(&mut self) {
        let events = std::mem::take(self.pending.get_mut());

        for event in events {
            self.dispatch_event(&event);
        }
    }

    pub fn dispatch_event(&self, event: &Event) {
        if let Some(listeners) = self.listeners.get(&event.event_type) {
            for (_, callback) in listeners {
                callback(event);
            }
        }
    }

    pub fn dispatch_pre_update(&mut self) {
        self.dispatch_event(&Event::new(EventType::PreUpdate, 0));
        self.dispatch();
    }

    pub fn dispatch_post_update(&mut self) {
        self.dispatch_event(&Event::new(EventType::PostUpdate, 0));
        self.dispatch();
    }

    pub fn dispatch_entity_created(&mut self, entity_id: usize) {
        self.publish(Event::new(EventType::EntityCreated, entity_id));
    }

    pub fn dispatch_entity_destroyed(&mut self, entity_id: usize) {
        self.publish(Event::new(EventType::EntityDestroyed, entity_id));
    }

    pub fn clear(&mut self) {
        self.listeners.clear();
        self.pending.lock().clear();
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}
