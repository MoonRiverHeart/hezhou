//! 一次编辑器会话拥有窗口、脚本及所有传给托管代码的句柄。
//! 在卸载 Mono 前停止服务并撤下回调，最后释放句柄和窗口。
use super::{automation::Mode, dfx_init::Diagnostics, *};
use hezhou_core::frame::{Control, Frame, FrameLoop, Stage};
use hezhou_ui::{EventDispatcher, WidgetTree};
use parking_lot::Mutex;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

struct Session {
    renderer: Box<UIVulkanRenderer>,
    pixel_input: hezhou_core::pixel::Input,
    executor: Rc<RefCell<MonoUIExecutor>>,
    ffi: Arc<FfiContext>,
    tree: Box<Arc<Mutex<WidgetTree>>>,
    _events: Box<Arc<Mutex<EventDispatcher>>>,
    _script_log: Box<DfxSystem>,
    #[cfg(feature = "mcp")]
    mcp: Option<tokio::runtime::Runtime>,
    #[cfg(feature = "mcp")]
    mcp_scene: Option<*mut hezhou_core::Scene>,
}

pub(super) fn initialize(executor: &MonoUIExecutor, ffi: &FfiContext) -> Result<(), String> {
    executor
        .call_static_with_ptr_namespace(
            "Hezhou",
            "EditorScript",
            "Initialize",
            std::ptr::from_ref(ffi) as usize,
        )
        .map_err(|e| format!("初始化编辑器脚本失败 {e:?}"))
}

fn run_startup_checks(executor: &MonoUIExecutor) -> Result<(), String> {
    // 模板自检会加载临时工程后删除它。隔离工程状态，调用 Mono 期间释放工程锁。
    let project = hezhou_core::project::get_project();
    let active = std::mem::take(&mut *project.lock().unwrap());
    let checks = audio_asset_ffi::with_startup_assets(|| {
        prefab_scene_player_ffi::documents::with_startup_documents(|| {
            executor.call_static_void_namespace("Hezhou", "EditorScript", "RunStartupChecks", &[])
        })
    });
    *project.lock().unwrap() = active;
    checks.map_err(|e| format!("执行启动自检失败 {e:?}"))
}

impl Session {
    fn start(log_path: &str) -> Result<Self, String> {
        // Installed hosts must use the assembly shipped with their FFI layout.
        // A user directory may still contain edited sources from an older build.
        let install = std::env::var_os("HEZHOU_INSTALL_DIR");
        if install.is_none() && !hot_reload::compile_editor_script() {
            return Err("编辑器脚本编译失败".into());
        }
        let dll = std::path::PathBuf::from(install.unwrap_or_default())
            .join("scripts/bin/Mono/EditorScript.dll");
        let mut renderer = Box::new(
            UIVulkanRenderer::new(1280, 720, "Hezhou Game Editor")
                .map_err(|e| format!("创建窗口失败 {e}"))?,
        );
        renderer.setup_ui_for_script();
        let (width, height) = renderer.get_extent();
        ui_ffi::ui_set_screen_size(width as f32, height as f32);
        ui_ffi::ui_set_content_scale(renderer.get_content_scale());
        renderer.enable_pipeline_system();

        let ui = renderer.get_ui_system();
        let mut tree = Box::new(ui.lock().get_widget_tree());
        let mut events = Box::new(ui.lock().get_event_dispatcher());
        let mut log = Box::new(DfxSystem::new());
        let path = std::ffi::CString::new(log_path).map_err(|e| e.to_string())?;
        dfx_set_log_level(&mut *log, 2);
        dfx_enable_file_output(&mut *log, path.as_ptr());
        let ffi = Arc::new(bindings::build(
            std::ptr::from_mut(&mut *tree).cast(),
            &mut *events,
            std::ptr::from_mut(&mut *log).cast(),
        ));
        let executor = MonoUIExecutor::new(&dll.to_string_lossy())
            .map_err(|e| format!("加载脚本失败 {} {e:?}", dll.display()))?;

        // FFI 注册只在主线程生效。Box 保证窗口和两个 Arc 句柄在会话移动时地址稳定。
        RENDERER.set(Some(std::ptr::from_mut(&mut *renderer)));
        let session = Self {
            pixel_input: Default::default(),
            renderer,
            executor: Rc::new(RefCell::new(executor)),
            ffi,
            tree,
            _events: events,
            _script_log: log,
            #[cfg(feature = "mcp")]
            mcp: None,
            #[cfg(feature = "mcp")]
            mcp_scene: None,
        };
        audio_asset_ffi::startup_init();
        prefab_scene_player_ffi::startup_init();
        initialize(&session.executor.borrow(), &session.ffi)?;
        #[cfg(feature = "mcp")]
        mcp_init::watch_editor(&session.executor);
        Ok(session)
    }

    fn stage(&mut self, mode: &Mode, stage: Stage, frame: Frame) -> Result<Control, String> {
        let delta_ms = frame.delta.as_secs_f32() * 1000.;
        match stage {
            Stage::Input => {
                let events = self.renderer.process_player_input();
                self.pixel_input = self.renderer.pixel_input(&events);
                if self.renderer.should_close() {
                    return match mode {
                        Mode::Interactive => Ok(Control::Exit),
                        _ => Err("自动化结束前窗口已关闭".into()),
                    };
                }
            }
            Stage::Update => {
                if HOT_RELOAD_REQUESTED.swap(false, Ordering::AcqRel) {
                    hot_reload::reload(&mut self.executor.borrow_mut(), &self.ffi)?;
                    return Ok(Control::Skip);
                }
                audio_asset_ffi::tick(frame.delta.as_secs_f32());
                ui_ffi::ui_trigger_update(frame.wall_delta.as_secs_f32() * 1000.);
                if let Some(ptr) = scene_ffi_impl::current() {
                    let scene = unsafe { &mut *ptr };
                    if let Some(stage) = &mut scene.pixel {
                        use hezhou_core::GameState;
                        if scene.state == GameState::Editing {
                            stage.game = None;
                        } else {
                            if stage.game.is_none() {
                                stage.start(false);
                            }
                            stage.paused = scene.state == GameState::Paused;
                            stage.advance(frame.delta.as_secs_f32(), self.pixel_input);
                        }
                    }
                }
            }
            Stage::Prepare => {
                #[cfg(feature = "mcp")]
                {
                    let scene = scene_ffi_impl::current();
                    if scene != self.mcp_scene {
                        if let Some(runtime) = self.mcp.take() {
                            runtime.shutdown_timeout(Duration::from_secs(1));
                        }
                        self.mcp_scene = scene;
                        self.mcp =
                            scene.and_then(|ptr| mcp_init::start_mcp_server(ptr, self.ffi.clone()));
                    }
                    if let Some(runtime) = &self.mcp {
                        runtime.block_on(tokio::task::yield_now());
                        mcp_init::dispatch(&self.executor.borrow());
                    }
                }
                if let Some(scene) = scene_ffi_impl::current() {
                    self.renderer.sync_scene_materials(unsafe { &*scene });
                }
            }
            Stage::Draw => {
                dfx_trace_begin!("DrawFrame", "render");
                // 窗口缩放可触发托管回调，绘制不跨回调借用原场景。
                let pixel = scene_ffi_impl::current().and_then(|p| unsafe { (*p).pixel.clone() });
                let draw = self.renderer.draw_scene_frame(delta_ms, pixel.as_ref());
                dfx_trace_end!("DrawFrame", "render");
                if !draw? {
                    return match mode {
                        Mode::Interactive => Ok(Control::Exit),
                        _ => Err("渲染提前终止".into()),
                    };
                }
            }
            Stage::AfterDraw => {
                if mode.ready(frame.elapsed)? {
                    if let Mode::Capture { output, .. } = mode {
                        self.renderer.capture_screenshot(output)?;
                    }
                    return Ok(Control::Exit);
                }
                if self.renderer.is_p_pressed() {
                    self.renderer.consume_p_press();
                    let _ = std::fs::create_dir_all("screenshots");
                    let path = format!(
                        "screenshots/preview_{}.png",
                        chrono::Local::now().format("%Y%m%d_%H%M%S")
                    );
                    if let Err(error) = self.renderer.capture_preview_screenshot(&path) {
                        dfx_error!("Screenshot", "{}", error);
                    }
                }
            }
        }
        Ok(Control::Continue)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        #[cfg(feature = "mcp")]
        if let Some(runtime) = self.mcp.take() {
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
        ui_ffi::ui_clear_widget_tree(&mut *self.tree);
        HOT_RELOAD_COMPLETE_CALLBACK.set(None);
        self.executor.borrow_mut().shutdown();
        scene_ffi_impl::close_all();
        RENDERER.set(None);
        audio_asset_ffi::shutdown_all();
        #[cfg(target_os = "linux")]
        self.renderer.cleanup();
    }
}

pub(super) fn run(dfx: Diagnostics, log_path: &str, start: Instant) -> Result<(), String> {
    let mode = Mode::from_args()?;
    // Only a process explicitly launched for automation watches a stop file.
    let stop = if std::env::args().any(|s| s == "--ai") {
        std::env::args()
            .skip_while(|s| s != "--ai-stop-file")
            .nth(1)
            .map(std::path::PathBuf::from)
    } else {
        None
    };
    dfx_trace_begin!("Startup", "editor");
    let session = Session::start(log_path);
    dfx_trace_end!("Startup", "editor");
    let mut session = session?;
    profiler_ffi::set_startup_ms(start.elapsed().as_secs_f64() * 1000.);
    if matches!(mode, Mode::Test(_)) {
        run_startup_checks(&session.executor.borrow())?;
    }
    let mut clock = FrameLoop::new(Instant::now());
    let mut last_trace = Instant::now();
    loop {
        let begin = Instant::now();
        dfx_trace_begin!("Frame", "render");
        dfx.lock().get_perf_monitor().lock().begin_frame();
        let outcome = clock.step(begin, |stage, frame| session.stage(&mode, stage, frame));
        dfx_trace_end!("Frame", "render");
        dfx_init::finish_frame(&dfx, begin);
        if outcome? == Control::Exit || stop.as_ref().is_some_and(|path| path.is_file()) {
            return Ok(());
        }
        if last_trace.elapsed() >= Duration::from_secs(10) {
            dfx_init::save_trace(&dfx, true);
            last_trace = Instant::now();
        }
    }
}
