use hezhou_core::frame::{Control, Stage};
use hezhou_core::{Engine, Event, EventType, MainLoop, System, Time, World};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static ORDER: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

extern "C" fn on_early(_: &Event) {
    ORDER.lock().unwrap().push("early");
}
extern "C" fn on_late(_: &Event) {
    ORDER.lock().unwrap().push("late");
}
extern "C" fn on_post(_: &Event) {
    ORDER.lock().unwrap().push("post");
}

struct Trace;
impl System for Trace {
    fn name(&self) -> &'static str {
        "trace"
    }
    fn update(&mut self, _: &mut World, delta: f32) {
        assert_eq!(delta, 0.25);
        ORDER.lock().unwrap().push("update");
    }
}

#[test]
fn engine_orders_callbacks_around_one_bounded_simulation_step() {
    let mut engine = Engine::new();
    engine.world.add_system(Box::new(Trace));
    engine
        .event_bus
        .subscribe(EventType::PreUpdate, on_late, i32::MIN);
    engine
        .event_bus
        .subscribe(EventType::PreUpdate, on_early, i32::MAX);
    engine
        .event_bus
        .subscribe(EventType::PostUpdate, on_post, 0);
    engine.run_frame(0.01);
    engine.start();
    engine.run_frame(3.0);
    engine.stop();
    engine.run_frame(0.01);
    assert_eq!(engine.time.elapsed, 3.0);
    assert_eq!(engine.time.frame_count, 1);
    assert_eq!(*ORDER.lock().unwrap(), ["early", "late", "update", "post"]);
}

#[test]
fn fixed_time_rejects_invalid_input_and_never_borrows_from_the_next_frame() {
    let mut time = Time::default();
    for delta in [f32::NAN, f32::INFINITY, -1.0] {
        time.update(delta);
    }
    assert_eq!(time.elapsed, 0.0);
    assert_eq!(time.consume_fixed_delta(), 0.0);
    let mut steps = 0;
    for _ in 0..144 {
        time.update(1.0 / 144.0);
        while time.needs_fixed_update() {
            assert!(time.consume_fixed_delta() > 0.0);
            steps += 1;
        }
    }
    assert_eq!(steps, 60);
    assert!(time.fixed_accumulator >= 0.0);
    time.fixed_delta = 0.0;
    assert!(!time.needs_fixed_update());
}

#[test]
fn main_loop_skips_stale_stages_and_stops_on_exit() {
    let mut runtime = MainLoop::new(f32::INFINITY, false);
    assert!(!runtime.vsync_enabled());
    assert_eq!(runtime.ideal_delta_time(), 1.0 / 60.0);
    let start = Instant::now();
    runtime.start_at(start);
    let mut stages = vec![];
    runtime
        .step(start + Duration::from_secs(5), |stage, frame| {
            stages.push(stage);
            assert_eq!(frame.delta, Duration::from_millis(250));
            assert_eq!(frame.elapsed, Duration::from_secs(5));
            Ok::<_, ()>(if stage == Stage::Update {
                Control::Skip
            } else {
                Control::Continue
            })
        })
        .unwrap();
    assert_eq!(stages, [Stage::Input, Stage::Update]);
    runtime
        .step(start + Duration::from_millis(5010), |stage, frame| {
            assert_eq!(frame.delta, Duration::from_millis(10));
            assert_eq!(stage, Stage::Input);
            Ok::<_, ()>(Control::Exit)
        })
        .unwrap();
    assert!(!runtime.is_running());
    assert_eq!(
        runtime.step::<()>(start, |_, _| unreachable!()),
        Ok(Control::Exit)
    );
}
