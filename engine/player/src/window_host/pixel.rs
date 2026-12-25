//! 有界的窗口回放。直接喂给 Player 与编辑器共用的固定步长模拟，不注入游戏状态。
use crate::host::{HostError, HostLog};
use crate::logging::LogLevel;
use hezhou_core::pixel::{replay_inputs, Input, Segment, Stage};
use hezhou_rhi_vulkan::UIVulkanRenderer;
use std::path::PathBuf;

pub struct Replay {
    inputs: Vec<Input>,
    cursor: usize,
    capture: Option<PathBuf>,
}
impl Replay {
    pub fn load(limit: u32) -> Result<Option<Self>, HostError> {
        let Some(path) = std::env::var_os("HEZHOU_PIXEL_REPLAY") else {
            return Ok(None);
        };
        let file = std::fs::File::open(path).map_err(|e| HostError::new(e.to_string()))?;
        let segments: Vec<Segment> = serde_json::from_reader(std::io::Read::take(file, 65536))
            .map_err(|e| HostError::new(e.to_string()))?;
        let inputs = replay_inputs(&segments).map_err(HostError::new)?;
        if inputs.len() != limit as usize {
            return Err(HostError::new("2D 窗口回放的帧数必须等于输入总时长"));
        }
        Ok(Some(Self {
            inputs,
            cursor: 0,
            capture: std::env::var_os("HEZHOU_PIXEL_CAPTURE_DIR").map(PathBuf::from),
        }))
    }
    pub fn step(&mut self, stage: &mut Stage) {
        stage.advance(1. / 60., self.inputs[self.cursor]);
        self.cursor += 1;
    }
    pub fn record(
        &self,
        stage: &Stage,
        renderer: &mut UIVulkanRenderer,
        log: &mut dyn HostLog,
    ) -> Result<(), HostError> {
        let game = stage
            .game
            .as_ref()
            .ok_or_else(|| HostError::new("2D 回放中断"))?;
        let frame = self.cursor;
        if frame == 1 || frame == self.inputs.len() || frame % 100 == 0 {
            let state = serde_json::json!({"frame":frame,"level":game.index+1,"deaths":game.deaths,"won":game.won,"x":game.x,"y":game.y});
            log.host_log(LogLevel::Info, &format!("pixel {state}"));
            if let Some(dir) = &self.capture {
                std::fs::create_dir_all(dir).map_err(|e| HostError::new(e.to_string()))?;
                let file = dir.join(format!("pixel-{frame:04}.png"));
                renderer
                    .capture_screenshot(
                        file.to_str()
                            .ok_or_else(|| HostError::new("无效截图路径"))?,
                    )
                    .map_err(HostError::new)?;
            }
        }
        Ok(())
    }
}
