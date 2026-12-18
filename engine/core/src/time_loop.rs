//! 仿真时间与宿主循环。墙钟只由 FrameLoop 采样，ECS 与 FFI 共用同一帧步长上限。

use crate::frame::{Control, Frame, FrameLoop, Stage, MAX_FRAME_DELTA};
use std::time::Instant;

pub struct Time {
    /// 经过的实际秒数，包含长帧被截掉的时间。
    pub elapsed: f64,
    /// 本帧仿真步长（秒）。
    pub delta: f32,
    pub frame_count: u64,
    pub fixed_delta: f32,
    pub fixed_accumulator: f32,
}

impl Time {
    pub fn new() -> Self {
        Self {
            elapsed: 0.0,
            delta: 0.0,
            frame_count: 0,
            fixed_delta: 1.0 / 60.0,
            fixed_accumulator: 0.0,
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        let elapsed = if delta_time.is_finite() {
            delta_time.max(0.0)
        } else {
            0.0
        };
        self.elapsed += f64::from(elapsed);
        self.delta = elapsed.min(MAX_FRAME_DELTA.as_secs_f32());
        self.frame_count = self.frame_count.saturating_add(1);
        self.fixed_accumulator += self.delta;
    }

    pub fn needs_fixed_update(&self) -> bool {
        // 容差与物理固定步一致，避免多个短帧相加后因舍入少执行一步。
        self.fixed_delta.is_finite()
            && self.fixed_delta > 0.0
            && self.fixed_accumulator.is_finite()
            && self.fixed_accumulator + self.fixed_delta * 1e-4 >= self.fixed_delta
            // 公开字段若被设为极端值，减法仍须能实际减少累加器。
            && self.fixed_accumulator - self.fixed_delta < self.fixed_accumulator
    }

    /// 未积累到完整一步时返回 0，不向下一帧借时间。
    pub fn consume_fixed_delta(&mut self) -> f32 {
        if !self.needs_fixed_update() {
            return 0.0;
        }
        self.fixed_accumulator = (self.fixed_accumulator - self.fixed_delta).max(0.0);
        self.fixed_delta
    }

    pub fn reset(&mut self) {
        *self = Self {
            fixed_delta: self.fixed_delta,
            ..Self::new()
        };
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}

pub struct MainLoop {
    target_fps: f32,
    vsync: bool,
    clock: Option<FrameLoop>,
}

impl MainLoop {
    pub fn new(target_fps: f32, vsync: bool) -> Self {
        Self {
            target_fps,
            vsync,
            clock: None,
        }
    }

    pub fn start(&mut self) {
        self.start_at(Instant::now());
    }

    pub fn start_at(&mut self, start: Instant) {
        self.clock.get_or_insert_with(|| FrameLoop::new(start));
    }

    pub fn stop(&mut self) {
        self.clock = None;
    }

    pub fn is_running(&self) -> bool {
        self.clock.is_some()
    }

    pub fn vsync_enabled(&self) -> bool {
        self.vsync
    }

    pub fn ideal_delta_time(&self) -> f32 {
        let seconds = self.target_fps.recip();
        if seconds.is_finite() && seconds > 0.0 {
            seconds
        } else {
            1.0 / 60.0
        }
    }

    /// 复用编辑器和 Player 的阶段与跳帧规则，退出后不再分发任何阶段。
    pub fn step<E>(
        &mut self,
        now: Instant,
        run: impl FnMut(Stage, Frame) -> Result<Control, E>,
    ) -> Result<Control, E> {
        let Some(clock) = &mut self.clock else {
            return Ok(Control::Exit);
        };
        let outcome = clock.step(now, run)?;
        if outcome == Control::Exit {
            self.stop();
        }
        Ok(outcome)
    }
}

impl Default for MainLoop {
    fn default() -> Self {
        Self::new(60.0, true)
    }
}
