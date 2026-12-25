pub mod animation;
pub mod animation_engine;
pub mod canvas;
pub mod event;
pub mod event_dispatcher;
pub mod ffi;
pub mod font_atlas;
pub mod gesture;
pub mod gesture_recognizer;
pub mod icons;
pub mod layout;
pub mod luma;
pub mod pixel;
pub mod inspector;
pub mod workspace;
pub mod platform;
pub mod render_plan;
pub mod style;
pub mod text_layout;
pub mod theme;
pub mod thunk;
pub mod types;
pub mod widget;
pub mod widget_tree;
pub mod widgets;

#[cfg(feature = "msdf")]
pub mod msdf;

pub use animation::*;
pub use animation_engine::*;
pub use canvas::*;
pub use event::*;
pub use event_dispatcher::*;
pub use font_atlas::*;
pub use gesture::*;
pub use gesture_recognizer::*;
pub use icons::*;
pub use layout::*;
pub use platform::*;
pub use style::*;
pub use text_layout::*;
pub use theme::*;
pub use thunk::*;
pub use types::*;
pub use widget::*;
pub use widget_tree::*;
pub use widgets::*;

use hezhou_dfx::*;
use std::sync::Arc;

pub struct UISystem {
    widget_tree: Arc<parking_lot::Mutex<WidgetTree>>,
    event_dispatcher: Arc<parking_lot::Mutex<EventDispatcher>>,
    gesture_recognizer: Arc<parking_lot::Mutex<GestureRecognizer>>,
    animation_engine: Arc<parking_lot::Mutex<AnimationEngine>>,
    font_atlas: &'static parking_lot::Mutex<FontAtlas>,
    dfx: Arc<parking_lot::Mutex<DfxSystem>>,
    status_widget_id: Option<WidgetId>,
}

impl UISystem {
    pub fn new() -> Self {
        let dfx = Arc::new(parking_lot::Mutex::new(DfxSystem::new()));
        let font_atlas = get_font_atlas();
        
        Self {
            widget_tree: Arc::new(parking_lot::Mutex::new(WidgetTree::new())),
            event_dispatcher: Arc::new(parking_lot::Mutex::new(EventDispatcher::new(Arc::clone(&dfx)))),
            gesture_recognizer: Arc::new(parking_lot::Mutex::new(GestureRecognizer::new(Arc::clone(&dfx)))),
            animation_engine: Arc::new(parking_lot::Mutex::new(AnimationEngine::new(Arc::clone(&dfx)))),
            font_atlas,
            dfx,
            status_widget_id: None,
        }
    }
    
    pub fn update(&mut self, delta_time: f32) {
        let perf_monitor = self.dfx.lock().get_perf_monitor();
        perf_monitor.lock().begin_frame();
        
        self.animation_engine.lock().update(delta_time);
        self.widget_tree.lock().update_layout();
        
        flush_pending_callbacks();
        
        perf_monitor.lock().end_frame();
    }
    
    pub fn enable_perf_monitoring(&mut self) {
        self.dfx.lock().get_perf_monitor().lock().enable();
    }
    
    pub fn disable_perf_monitoring(&mut self) {
        self.dfx.lock().get_perf_monitor().lock().disable();
    }
    
    pub fn get_fps(&self) -> f32 {
        self.dfx.lock().get_perf_monitor().lock().get_fps()
    }
    
    pub fn get_frame_time(&self) -> f32 {
        self.dfx.lock().get_perf_monitor().lock().get_frame_time_ms()
    }
    
    pub fn get_perf_stats(&self) -> Option<hezhou_dfx::PerformanceSnapshot> {
        self.dfx.lock().get_perf_monitor().lock().get_latest_snapshot()
    }
    
    pub fn get_widget_tree(&self) -> Arc<parking_lot::Mutex<WidgetTree>> {
        Arc::clone(&self.widget_tree)
    }
    
pub fn get_font_atlas(&self) -> &'static parking_lot::Mutex<FontAtlas> {
        self.font_atlas
    }
    
    pub fn get_dfx(&self) -> Arc<parking_lot::Mutex<DfxSystem>> {
        Arc::clone(&self.dfx)
    }
    
    pub fn get_event_dispatcher(&self) -> Arc<parking_lot::Mutex<EventDispatcher>> {
        Arc::clone(&self.event_dispatcher)
    }
    
    pub fn get_animation_engine(&self) -> Arc<parking_lot::Mutex<AnimationEngine>> {
        Arc::clone(&self.animation_engine)
    }
    
    pub fn set_status_widget_id(&mut self, id: WidgetId) {
        self.status_widget_id = Some(id);
    }
    
    pub fn get_status_widget_id(&self) -> Option<WidgetId> {
        self.status_widget_id
    }
}

impl Default for UISystem {
    fn default() -> Self {
        Self::new()
    }
}
