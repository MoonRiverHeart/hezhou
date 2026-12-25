//! Player 窗口宿主。初始化和关闭各执行一次，主循环与编辑器共用帧时钟。
//! `HEZHOU_PLAYER_WINDOW_FRAMES` 限制成功提交的帧数，0 表示等待用户关闭。

#[cfg(feature = "mono-host")]
mod mono;
mod pixel;
mod runtime;
mod startup;
mod voxel;

use crate::host::{HostError, HostOutcome, PlayerHost, PlayerHostContext};
use crate::logging::LogLevel;
use hezhou_core::{
    frame::{Control, Frame, FrameLoop, Stage},
    GameState,
};
use hezhou_rhi_vulkan::UIVulkanRenderer;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

/// `--host window` 使用的 host 名称。
pub const WINDOW_HOST_NAME: &str = "window";
/// 默认持续渲染，直到窗口关闭。
pub const DEFAULT_FRAME_LIMIT: u32 = 0;
/// 覆盖帧数的环境变量（例如 `HEZHOU_PLAYER_WINDOW_FRAMES=30`，便于手工/CI 冒烟；0=无限）。
pub const FRAME_LIMIT_ENV: &str = "HEZHOU_PLAYER_WINDOW_FRAMES";
/// 帧数上限（防止误传超大值导致长时间占用）。
pub const MAX_FRAME_LIMIT: u32 = 100_000;

const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// 真实窗口 + Vulkan 渲染 host。
#[derive(Clone, Copy, Debug)]
pub struct WindowPlayerHost {
    frame_limit: u32,
}

impl WindowPlayerHost {
    /// 使用环境变量/默认帧数创建 host。
    pub fn new() -> Self {
        Self {
            frame_limit: frame_limit_from_env(),
        }
    }

    /// 指定渲染帧数（0=无限；clamp 到 `0..=MAX_FRAME_LIMIT`）。
    pub fn with_frame_limit(frame_limit: u32) -> Self {
        Self {
            frame_limit: frame_limit.min(MAX_FRAME_LIMIT),
        }
    }

    /// 当前渲染帧数上限。
    pub fn frame_limit(&self) -> u32 {
        self.frame_limit
    }
}

impl Default for WindowPlayerHost {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerHost for WindowPlayerHost {
    fn name(&self) -> &'static str {
        WINDOW_HOST_NAME
    }

    fn run(&mut self, context: &mut PlayerHostContext<'_>) -> Result<HostOutcome, HostError> {
        let mut renderer = catch_unwind(AssertUnwindSafe(|| {
            startup::window(context, self.frame_limit)
        }))
        .map_err(|_| {
            HostError::new("创建窗口/Vulkan 渲染器时发生 panic，请检查显示环境和驱动")
        })??;
        // 帧错误返回到这里再销毁 GPU 资源。Windows 的独立 Player 在显式
        // cleanup 时曾发生堆损坏，保留该平台原有的进程退出回收策略，等待真机复测。
        context.start_scene.set_state(GameState::Running);
        renderer.set_game_state(GameState::Running as i32);
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.run_session(context, &mut renderer)
        }))
        .unwrap_or_else(|_| Err(HostError::new("窗口运行时初始化或关闭时发生 panic")));
        context.start_scene.set_state(GameState::Editing);
        renderer.set_game_state(GameState::Editing as i32);
        #[cfg(not(target_os = "windows"))]
        if catch_unwind(AssertUnwindSafe(|| renderer.cleanup())).is_err() {
            if result.is_ok() {
                return Err(HostError::new("释放 Vulkan 资源时发生 panic"));
            }
            context
                .log
                .host_log(LogLevel::Warn, "释放 Vulkan 资源时发生 panic");
        }
        result
    }
}

impl WindowPlayerHost {
    fn run_session(
        &self,
        context: &mut PlayerHostContext<'_>,
        renderer: &mut UIVulkanRenderer,
    ) -> Result<HostOutcome, HostError> {
        // runtime 在脚本之前创建并保持在原位，脚本退出后才释放其引用的运行时数据。
        let mut replay = if let Some(stage) = &mut context.start_scene.pixel {
            stage.start(true);
            pixel::Replay::load(self.frame_limit)?
        } else {
            None
        };
        let mut pixel_input = hezhou_core::pixel::Input::default();
        let mut sandbox = voxel::Session::start(context, renderer, self.frame_limit)?;
        let limit = sandbox.as_ref().map_or(self.frame_limit, |s| s.frame_limit);
        let mut runtime = runtime::Runtime::new(context, renderer);
        #[cfg(feature = "mono-host")]
        let mut scripts = mono::Scripts::load(context, &mut runtime);

        let started = Instant::now();
        let result = drive(limit, FRAME_INTERVAL, |stage, frame| {
            let dt = frame.delta.as_secs_f32();
            match stage {
                Stage::Input => {
                    let events = renderer.process_player_input();
                    if renderer.should_close() {
                        return Ok(Control::Exit);
                    }
                    if let Some(session) = &mut sandbox {
                        let player = context
                            .start_scene
                            .voxel()
                            .ok_or_else(|| HostError::new("体素场景已卸载"))?;
                        session.sample(&events, renderer, player.avatar.selected, dt);
                    }
                    if context.start_scene.pixel.is_some() {
                        pixel_input = renderer.pixel_input(&events);
                    }
                    runtime.sample_input(renderer);
                }
                Stage::Update => {
                    #[cfg(feature = "mono-host")]
                    scripts.update(context, frame.index, dt);
                    if let Some(session) = &mut sandbox {
                        let world = context
                            .start_scene
                            .voxel_mut()
                            .ok_or_else(|| HostError::new("体素场景已卸载"))?;
                        session.update(world, context.log, frame.index, dt)?;
                    }
                    if let Some(stage) = &mut context.start_scene.pixel {
                        if let Some(replay) = replay.as_mut() {
                            replay.step(stage);
                        } else {
                            stage.advance(dt, pixel_input);
                        }
                    }
                    runtime.update(context.start_scene, dt);
                }
                Stage::Prepare => {
                    runtime.prepare(context, renderer, frame.index);
                    if let Some(session) = &mut sandbox {
                        let world = context
                            .start_scene
                            .voxel()
                            .ok_or_else(|| HostError::new("体素场景已卸载"))?;
                        session.prepare(renderer, world);
                    }
                    renderer.sync_scene_materials(context.start_scene);
                }
                Stage::Draw => {
                    let running = renderer
                        .draw_scene_frame(dt * 1000.0, context.start_scene.pixel.as_ref())
                        .map_err(|error| {
                            HostError::new(format!("渲染第 {} 帧失败：{error}", frame.index))
                        })?;
                    if !running {
                        return Ok(Control::Exit);
                    }
                }
                Stage::AfterDraw => {
                    if let Some(session) = &sandbox {
                        session.after_draw(renderer, frame.index)?;
                    }
                    if let Some(stage) = &context.start_scene.pixel {
                        if frame.index == 1 {
                            context.log.host_log(LogLevel::Info, "像素 2D 视口已启用");
                        }
                        if let Some(replay) = replay.as_ref() {
                            replay.record(stage, renderer, context.log)?;
                        }
                    } else if frame.index == 1 {
                        context.log.host_log(
                            LogLevel::Info,
                            &format!(
                                "PBR draw path 激活：{}；质量摘要：{}；已上传蒙皮网格：{}",
                                renderer.pbr_forward_active(),
                                renderer.render_quality_summary(),
                                renderer.skinned_mesh_count()
                            ),
                        );
                    }
                    if frame.index % 30 == 0 {
                        context.log.host_log(
                            LogLevel::Info,
                            &format!(
                                "窗口渲染进度：{}/{} 帧，{:.1} ms",
                                frame.index,
                                limit,
                                frame.elapsed.as_secs_f64() * 1000.0
                            ),
                        );
                    }
                }
            }
            Ok(Control::Continue)
        });

        // 必须先让 C# 结束，再停止角色和音频。渲染失败也执行相同的释放流程。
        #[cfg(feature = "mono-host")]
        scripts.shutdown(context);
        runtime.finish(context.log);
        let frames = result?;
        if let Some(session) = &sandbox {
            session.finish(frames)?;
        }
        let reason = if limit != 0 && frames == u64::from(limit) {
            "达到固定帧数"
        } else {
            "窗口被用户关闭"
        };
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        context.log.host_log(
            LogLevel::Info,
            &format!("窗口 host 结束：{frames} 帧，{elapsed_ms:.1} ms（{reason}）"),
        );
        Ok(HostOutcome::Running { frames })
    }
}

// 保留实际提交帧数。输入阶段退出、跳帧或窗口已关闭都不计为成功绘制。
fn drive(
    limit: u32,
    interval: Duration,
    mut process: impl FnMut(Stage, Frame) -> Result<Control, HostError>,
) -> Result<u64, HostError> {
    let mut clock = FrameLoop::new(Instant::now());
    let mut drawn = 0;
    while limit == 0 || drawn < u64::from(limit) {
        let start = Instant::now();
        let outcome = clock.step(start, |stage, frame| {
            let control =
                catch_unwind(AssertUnwindSafe(|| process(stage, frame))).map_err(|_| {
                    HostError::new(format!("第 {} 帧 {stage:?} 阶段发生 panic", frame.index))
                })??;
            if stage == Stage::Draw && control == Control::Continue {
                drawn += 1;
            }
            Ok::<_, HostError>(control)
        })?;
        if outcome == Control::Exit {
            break;
        }
        if limit == 0 || drawn < u64::from(limit) {
            std::thread::sleep(interval.saturating_sub(start.elapsed()));
        }
    }
    Ok(drawn)
}

/// 从环境变量解析帧数；非法/缺省时用 [`DEFAULT_FRAME_LIMIT`]（0=无限）。
pub fn frame_limit_from_env() -> u32 {
    match std::env::var(FRAME_LIMIT_ENV) {
        Ok(value) => parse_frame_limit(&value).unwrap_or(DEFAULT_FRAME_LIMIT),
        Err(_) => DEFAULT_FRAME_LIMIT,
    }
}

/// 解析帧数字符串（供环境变量与测试使用）。
pub fn parse_frame_limit(value: &str) -> Option<u32> {
    let parsed = value.trim().parse::<u32>().ok()?;
    Some(parsed.min(MAX_FRAME_LIMIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_limit_parsing_is_strict_and_clamped() {
        assert_eq!(parse_frame_limit("30"), Some(30));
        assert_eq!(parse_frame_limit("  1 "), Some(1));
        assert_eq!(parse_frame_limit("0"), Some(0));
        assert_eq!(parse_frame_limit("-1"), None);
        assert_eq!(parse_frame_limit("abc"), None);
        assert_eq!(parse_frame_limit(""), None);
        assert_eq!(parse_frame_limit("999999999"), Some(MAX_FRAME_LIMIT));
    }

    #[test]
    fn with_frame_limit_clamps() {
        assert_eq!(WindowPlayerHost::with_frame_limit(5).frame_limit(), 5);
        assert_eq!(WindowPlayerHost::with_frame_limit(0).frame_limit(), 0);
        assert_eq!(
            WindowPlayerHost::with_frame_limit(u32::MAX).frame_limit(),
            MAX_FRAME_LIMIT
        );
        assert_eq!(
            WindowPlayerHost::default().frame_limit(),
            DEFAULT_FRAME_LIMIT
        );
        assert_eq!(WindowPlayerHost::new().name(), WINDOW_HOST_NAME);
    }

    #[test]
    fn frame_limit_counts_only_drawn_frames_and_close_stops_immediately() {
        let mut updates = vec![];
        let mut prepared = 0;
        let drawn = drive(2, Duration::ZERO, |stage, frame| {
            match stage {
                Stage::Input if frame.index == 1 => return Ok(Control::Skip),
                Stage::Update => updates.push(frame.index),
                Stage::Prepare => prepared = *updates.last().unwrap(),
                Stage::Draw => assert_eq!(prepared, frame.index),
                _ => {}
            }
            Ok(Control::Continue)
        })
        .unwrap();
        assert_eq!(drawn, 2);
        assert_eq!(updates, [2, 3]);
        let drawn = drive(0, Duration::ZERO, |stage, frame| {
            if frame.index == 2 {
                assert_eq!(stage, Stage::Input);
                return Ok(Control::Exit);
            }
            Ok(Control::Continue)
        })
        .unwrap();
        assert_eq!(drawn, 1);
    }

    #[test]
    fn draw_error_and_panic_abort_before_statistics() {
        for panic in [false, true] {
            let mut after_draw = false;
            let error = drive(1, Duration::ZERO, |stage, _| {
                if stage == Stage::Draw {
                    if panic {
                        panic!("device lost")
                    }
                    return Err(HostError::new("device lost"));
                }
                after_draw |= stage == Stage::AfterDraw;
                Ok(Control::Continue)
            })
            .unwrap_err();
            assert!(!after_draw);
            assert!(error.message.contains(if panic {
                "第 1 帧 Draw"
            } else {
                "device lost"
            }));
        }
    }
}
