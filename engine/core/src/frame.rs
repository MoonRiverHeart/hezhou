//! 编辑器和 Player 共用的单帧执行顺序。宿主负责设备与资源，调度器只处理时间和阶段。
use std::time::{Duration, Instant};

pub(crate) const MAX_FRAME_DELTA: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Input,
    Update,
    Prepare,
    Draw,
    AfterDraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Continue,
    /// 本帧已失效（例如热重载替换了控件），下帧重新采样。
    Skip,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub index: u64,
    /// 仿真步长有上限，避免窗口挂起后瞬间推进过长时间。
    pub delta: Duration,
    /// 未限幅的帧间隔，用于测试、卡顿检测和性能统计。
    pub wall_delta: Duration,
    /// 真实经过时间，供自动测试和截图等使用。
    pub elapsed: Duration,
}

pub struct FrameLoop {
    start: Instant,
    previous: Instant,
    index: u64,
}

impl FrameLoop {
    pub fn new(start: Instant) -> Self {
        Self {
            start,
            previous: start,
            index: 0,
        }
    }

    /// 每个阶段共享同一次时钟采样。错误、跳帧或退出立即中止后续阶段。
    pub fn step<E>(
        &mut self,
        now: Instant,
        mut run: impl FnMut(Stage, Frame) -> Result<Control, E>,
    ) -> Result<Control, E> {
        let now = now.max(self.previous);
        self.index += 1;
        let frame = Frame {
            index: self.index,
            wall_delta: now - self.previous,
            delta: (now - self.previous).min(MAX_FRAME_DELTA),
            elapsed: now - self.start,
        };
        self.previous = now;
        for stage in [
            Stage::Input,
            Stage::Update,
            Stage::Prepare,
            Stage::Draw,
            Stage::AfterDraw,
        ] {
            match run(stage, frame)? {
                Control::Continue => {}
                other => return Ok(other),
            }
        }
        Ok(Control::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_stages_observe_one_sample_and_update_before_drawing() {
        let start = Instant::now();
        let mut clock = FrameLoop::new(start);
        let mut stages = vec![];
        clock
            .step(start + Duration::from_secs(3), |stage, f| {
                stages.push(stage);
                assert_eq!(
                    f,
                    Frame {
                        index: 1,
                        delta: Duration::from_millis(250),
                        wall_delta: Duration::from_secs(3),
                        elapsed: Duration::from_secs(3)
                    }
                );
                Ok::<_, ()>(Control::Continue)
            })
            .unwrap();
        assert_eq!(
            stages,
            [
                Stage::Input,
                Stage::Update,
                Stage::Prepare,
                Stage::Draw,
                Stage::AfterDraw
            ]
        );
    }

    #[test]
    fn reload_exit_and_draw_errors_never_run_post_frame_work() {
        let start = Instant::now();
        let mut clock = FrameLoop::new(start);
        for (stage, result) in [
            (Stage::Update, Ok(Control::Skip)),
            (Stage::Draw, Err("surface lost")),
            (Stage::Draw, Ok(Control::Exit)),
        ] {
            let mut last = None;
            assert_eq!(
                clock.step(start, |s, _| {
                    last = Some(s);
                    if s == stage {
                        result
                    } else {
                        Ok(Control::Continue)
                    }
                }),
                result
            );
            assert_eq!(last, Some(stage));
        }
        clock
            .step(start + Duration::from_millis(16), |_, frame| {
                assert_eq!(frame.index, 4);
                assert_eq!(frame.delta, Duration::from_millis(16));
                Ok::<_, ()>(Control::Continue)
            })
            .unwrap();
    }
}
