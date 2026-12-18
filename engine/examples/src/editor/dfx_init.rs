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
    enable_log_file(&dfx, &log_path);

    (dfx, log_path)
}

// The logging macro acquires both locks again. Release them even on errors.
fn enable_log_file(dfx: &Diagnostics, path: &str) {
    let result = dfx.lock().get_logger().lock().enable_file_output(path);
    if let Err(error) = result {
        dfx_error!(
            "Editor",
            "无法写入日志 {}，继续使用控制台输出。{}",
            path,
            error
        );
    }
}

#[test]
fn invalid_log_path_falls_back_to_console_without_relocking() {
    let dir = tempfile::tempdir().unwrap();
    let (done, result) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let dfx = get_dfx().unwrap_or_else(init_dfx);
        enable_log_file(&dfx, dir.path().to_str().unwrap());
        let _ = done.send(());
    });
    result
        .recv_timeout(std::time::Duration::from_secs(3))
        .expect("日志文件不可写时不应阻塞编辑器启动");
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
