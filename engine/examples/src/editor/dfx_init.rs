use hezhou_dfx::*;
use parking_lot::Mutex;
use std::sync::Arc;

pub fn setup_dfx() -> (Arc<Mutex<DfxSystem>>, String) {
    let dfx = init_dfx();
    dfx.lock().get_logger().lock().set_level(LogLevel::Info);
    dfx.lock().get_trace_analyzer().lock().enable();
    dfx.lock().get_perf_monitor().lock().enable();

    let log_path = format!(
        "logs/hezhou_{}.log",
        chrono::Local::now().format("%Y-%m-%d")
    );
    std::fs::create_dir_all("logs").ok();
    if let Err(e) = dfx.lock().get_logger().lock().enable_file_output(&log_path) {
        dfx_error!("Demo", "Failed to enable file output: {}", e);
    }

    (dfx, log_path)
}
pub(super) type Diagnostics = Arc<Mutex<DfxSystem>>;

pub(super) fn finish_frame(dfx: &Diagnostics, start: std::time::Instant) {
    let dfx = dfx.lock();
    let perf = dfx.get_perf_monitor();
    let snapshot = {
        let mut perf = perf.lock();
        perf.end_frame();
        perf.get_latest_snapshot()
    };
    if let Some(s) = snapshot {
        super::profiler_ffi::record_dfx(
            s.fps,
            s.cpu_usage_percent,
            s.memory_used_mb,
            s.memory_available_mb,
        );
        let trace = dfx.get_trace_analyzer();
        let mut trace = trace.lock();
        trace.set_counter("FPS", "perf", s.fps as i64);
        trace.set_counter("CPU%", "perf", s.cpu_usage_percent as i64);
        trace.set_counter("MemUsedMB", "memory", s.memory_used_mb as i64);
        trace.set_counter("MemAvailMB", "memory", s.memory_available_mb as i64);
        trace.set_counter("FrameMs", "perf", s.frame_time_ms as i64);
    }
    super::profiler_ffi::record_frame(start.elapsed().as_secs_f64() * 1000.);
}

pub(super) fn save_trace(dfx: &Diagnostics, periodic: bool) {
    let _ = std::fs::create_dir_all("traces");
    let name = if periodic {
        "latest".into()
    } else {
        chrono::Local::now().format("%Y%m%d_%H%M%S").to_string()
    };
    let analyzer = dfx.lock().get_trace_analyzer();
    let mut trace = analyzer.lock();
    let result = trace.save_to_file(&format!("traces/trace_{name}.json"));
    if periodic && result.is_ok() {
        trace.clear();
    }
    drop(trace);
    if let Err(error) = result {
        dfx_error!("Editor", "保存跟踪失败 {}", error);
    }
}
