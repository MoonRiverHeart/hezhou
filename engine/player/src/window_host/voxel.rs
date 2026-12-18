//! Optional first-person controller and HUD for scenes with a voxel world.
//! The same frame stages are used by ordinary, scripted and voxel scenes.

mod control;
mod hud;
mod replay;
mod save;

use crate::{
    host::{HostError, HostLog, PlayerHostContext},
    logging::LogLevel,
};
use control::Controls;
use hezhou_rhi_vulkan::{ui_vulkan_renderer::PlayerInputFrame, UIVulkanRenderer};
use hezhou_voxel::{ActionError, Sandbox, StepOutcome, BRICK, PLANKS};
use hud::Hud;
use replay::{Action, Command, Replay};
use save::Slot;
use std::path::PathBuf;

pub(super) struct Session {
    controls: Controls,
    replay: Option<Replay>,
    capture_dir: Option<PathBuf>,
    pub frame_limit: u32,
    slot: Slot,
    hud: Hud,
    current: Command,
    notice: &'static str,
    notice_seconds: f32,
}

impl Session {
    pub fn start(
        context: &mut PlayerHostContext<'_>,
        renderer: &mut UIVulkanRenderer,
        mut frame_limit: u32,
    ) -> Result<Option<Self>, HostError> {
        let replay = std::env::var_os("HEZHOU_VOXEL_REPLAY").map(PathBuf::from);
        let Some(sandbox) = context.start_scene.voxel() else {
            if replay.is_some() {
                return Err(HostError::new("体素回放需要包含体素世界的启动场景"));
            }
            return Ok(None);
        };
        let replay = replay
            .map(|path| Replay::read(&path))
            .transpose()
            .map_err(|e| HostError::new(format!("体素回放输入错误 {e}")))?;
        if let Some(replay) = &replay {
            if frame_limit == 0 {
                frame_limit = replay.duration;
            } else if frame_limit < replay.duration {
                return Err(HostError::new("窗口帧数小于体素回放时长"));
            }
        }
        let slot = Slot::new(context.manifest, sandbox, replay.is_some());
        context.log.host_log(
            LogLevel::Info,
            &format!(
                "体素世界 seed={} 存档 {}，F5 保存，F9 读取",
                sandbox.world.seed(),
                slot.path.display()
            ),
        );
        let mut controls = Controls::default();
        controls.captured = replay.is_none();
        if controls.captured {
            renderer.set_pointer_capture(true);
        }
        Ok(Some(Self {
            controls,
            replay,
            frame_limit,
            slot,
            capture_dir: std::env::var_os("HEZHOU_VOXEL_CAPTURE_DIR").map(PathBuf::from),
            current: Command::default(),
            hud: Hud::new(renderer),
            notice: "",
            notice_seconds: 0.,
        }))
    }

    pub fn sample(
        &mut self,
        events: &PlayerInputFrame,
        renderer: &mut UIVulkanRenderer,
        selected: u8,
        dt: f32,
    ) {
        if let Some(replay) = &mut self.replay {
            self.current = replay.next();
            return;
        }
        let captured = self.controls.captured;
        self.current =
            self.controls
                .sample(events, |key| renderer.is_key_down(key as u32), selected, dt);
        if captured != self.controls.captured {
            renderer.set_pointer_capture(self.controls.captured);
        }
    }

    fn notify(&mut self, text: &'static str) {
        self.notice = text;
        self.notice_seconds = 2.5;
    }

    pub fn update(
        &mut self,
        sandbox: &mut Sandbox,
        log: &mut dyn HostLog,
        index: u64,
        dt: f32,
    ) -> Result<(), HostError> {
        let command = self.current;
        let before = sandbox.avatar.inventory;
        let input = command.input;
        let dt = if self.replay.is_some() { 1. / 60. } else { dt };
        self.notice_seconds -= dt;
        let outcome = if self.controls.captured || self.replay.is_some() {
            sandbox.avatar.step_report(&mut sandbox.world, input, dt)
        } else {
            StepOutcome::default()
        };
        if let Some(action) = command.action {
            let result = match action {
                Action::Save => self.slot.write(sandbox),
                Action::Load => self.slot.restore(sandbox),
            };
            match result {
                Ok(()) => self.notify(match action {
                    Action::Save => "已保存  ·  F9 读取",
                    Action::Load => "已读取存档",
                }),
                Err(error) => {
                    let detail = format!("体素存档 {action:?} 失败 {error}");
                    if self.replay.is_some() {
                        return Err(HostError::new(detail));
                    }
                    log.host_log(LogLevel::Warn, &detail);
                    self.notify(match action {
                        Action::Save => "无法保存，请检查存档目录",
                        Action::Load => "没有可用存档，当前进度已保留",
                    });
                }
            }
        } else if outcome.respawn == Some(true) {
            self.notify("已回到出生点");
        } else if let Some(error) = outcome
            .place_error
            .or(outcome.mine_error)
            .or(outcome.craft_error)
        {
            self.notify(match error {
                ActionError::BodyOverlap => "无法放在脚下或身体内，请先移开",
                ActionError::EmptySlot => "所选方块已用完",
                ActionError::InventoryFull => "背包已满",
                ActionError::OutOfBounds => "已到达世界边界",
                ActionError::Occupied => "此处已有方块",
                ActionError::ConflictingActions => "请分别进行采集与放置",
                ActionError::InsufficientItems if input.craft == Some(PLANKS) => "需要 1 个原木",
                ActionError::InsufficientItems => "需要 2 个岩石和 1 个沙子",
                _ => "请瞄准 6 米内的方块",
            });
        } else if outcome.craft == Some(true) {
            self.notify(if input.craft == Some(BRICK) {
                "已合成 3 块砖"
            } else {
                "已合成 4 块木板"
            });
        }
        if self.replay.is_some() {
            let avatar = &sandbox.avatar;
            let changed = before != avatar.inventory;
            let state = serde_json::json!({
                "frame":index, "action":command.action, "input":input, "changed":changed, "outcome":outcome,
                "selected":avatar.selected, "inventory":avatar.inventory, "position":avatar.position,
                "yaw":avatar.yaw, "pitch":avatar.pitch, "grounded":avatar.grounded,
                "target":avatar.target(&sandbox.world).map(|hit| hit.cell)
            });
            log.host_log(LogLevel::Info, &format!("voxel {state}"));
            command
                .expect
                .check(sandbox, changed)
                .map_err(|e| HostError::new(format!("体素回放第 {index} 帧 {e}")))?;
        }
        Ok(())
    }

    pub fn prepare(&mut self, renderer: &mut UIVulkanRenderer, sandbox: &Sandbox) {
        let avatar = &sandbox.avatar;
        let [x, y, z] = avatar.eye();
        renderer.set_camera_params(avatar.yaw, -avatar.pitch, x, y, z);
        let message = if self.notice_seconds > 0. {
            self.notice
        } else if !self.controls.captured && self.replay.is_none() {
            "已暂停  ·  单击或按 Esc 继续"
        } else {
            ""
        };
        self.hud
            .update(renderer, sandbox, message, self.controls.help);
    }

    pub fn after_draw(&self, renderer: &mut UIVulkanRenderer, index: u64) -> Result<(), HostError> {
        if !self.current.capture {
            return Ok(());
        }
        let Some(dir) = &self.capture_dir else {
            return Ok(());
        };
        std::fs::create_dir_all(dir).map_err(|e| HostError::new(e.to_string()))?;
        let out = dir.join(format!("voxel-{index:04}.png"));
        renderer
            .capture_screenshot(out.to_str().ok_or_else(|| HostError::new("无效截图路径"))?)
            .map_err(HostError::new)
    }

    pub fn finish(&self, frames: u64) -> Result<(), HostError> {
        if self
            .replay
            .as_ref()
            .is_some_and(|r| frames < u64::from(r.duration))
        {
            return Err(HostError::new("体素回放没有执行完毕"));
        }
        Ok(())
    }
}
