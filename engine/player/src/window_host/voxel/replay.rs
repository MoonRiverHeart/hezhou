//! Replays use the same Avatar::step and scene as real input. No direct world mutations.
use super::save::read_json;
use hezhou_voxel::{Input, Sandbox};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::Path};

#[derive(Deserialize, Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Action {
    Save,
    Load,
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Expect {
    changed: Option<bool>,
    selected: Option<u8>,
    grounded: Option<bool>,
    /// Check one block ID at [x, y, z].
    block: Option<([i32; 3], u8)>,
    /// Check one inventory slot [block ID, amount].
    inventory: Option<(u8, u16)>,
}

impl Expect {
    pub fn check(&self, sandbox: &Sandbox, changed: bool) -> Result<(), String> {
        if self.changed.is_some_and(|value| value != changed) {
            return Err(format!("库存变化与预期不符，实际 {changed}"));
        }
        if self
            .selected
            .is_some_and(|id| id != sandbox.avatar.selected)
        {
            return Err(format!(
                "选择栏与预期不符，实际 {}",
                sandbox.avatar.selected
            ));
        }
        if self
            .grounded
            .is_some_and(|value| value != sandbox.avatar.grounded)
        {
            return Err(format!(
                "着地状态与预期不符，实际 {}",
                sandbox.avatar.grounded
            ));
        }
        if let Some((pos, expected)) = self.block {
            let actual = sandbox.world.get(pos);
            if !sandbox.world.contains(pos) || actual != expected {
                return Err(format!("方块 {pos:?} 预期 {expected}，实际 {actual}"));
            }
        }
        if let Some((id, expected)) = self.inventory {
            if sandbox.avatar.inventory.get(id as usize).copied() != Some(expected) {
                return Err(format!(
                    "库存 {id} 预期 {expected}，实际 {:?}",
                    sandbox.avatar.inventory
                ));
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Command {
    pub input: Input,
    pub action: Option<Action>,
    pub capture: bool,
    pub expect: Expect,
    frames: u32,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            input: Input::default(),
            action: None,
            capture: false,
            expect: Expect::default(),
            frames: 1,
        }
    }
}

pub(super) struct Replay {
    steps: VecDeque<Command>,
    pub duration: u32,
}

impl Replay {
    pub fn read(path: &Path) -> Result<Self, String> {
        let steps: VecDeque<Command> = read_json(path, 1024 * 1024)?;
        let mut duration = 0;
        for step in &steps {
            if step.frames == 0 || step.frames > super::super::MAX_FRAME_LIMIT - duration {
                return Err("回放帧数超出范围".into());
            }
            if step.input.select.is_some_and(|id| !(1..=8).contains(&id))
                || step.input.craft.is_some_and(|id| !matches!(id, 7 | 8))
                || step.input.forward.abs() > 1.
                || step.input.right.abs() > 1.
                || !step.input.yaw_delta.is_finite()
                || !step.input.pitch_delta.is_finite()
            {
                return Err(format!("第 {} 帧输入无效", duration + 1));
            }
            duration += step.frames;
        }
        if duration == 0 {
            return Err("回放文件为空".into());
        }
        Ok(Self { steps, duration })
    }

    pub fn next(&mut self) -> Command {
        let Some(head) = self.steps.front_mut() else {
            return Command::default();
        };
        head.frames -= 1;
        if head.frames == 0 {
            self.steps.pop_front().unwrap()
        } else {
            // Each repeated frame applies the input. Assertions, captures and
            // file actions run just once, at the end of the step.
            Command {
                input: head.input,
                ..Command::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_has_bounded_time_and_rejects_unknown_controls() {
        let path = tempfile::NamedTempFile::new().unwrap();
        for text in [
            "[]",
            r#"[{"frames":0}]"#,
            r#"[{"frames":100000},{"frames":1}]"#,
            r#"[{"input":{"fly":true}}]"#,
            r#"[{"input":{"select":9}}]"#,
            r#"[{"input":{"forward":1.1}}]"#,
        ] {
            std::fs::write(path.path(), text).unwrap();
            assert!(Replay::read(path.path()).is_err(), "{text}");
        }
        std::fs::write(
            path.path(),
            r#"[{"frames":2,"input":{"forward":1.0},"capture":true,"action":"save"}]"#,
        )
        .unwrap();
        let mut replay = Replay::read(path.path()).unwrap();
        assert_eq!(replay.duration, 2);
        let first = replay.next();
        assert!(!first.capture && first.action.is_none());
        let second = replay.next();
        assert!(second.capture && matches!(second.action, Some(Action::Save)));
        assert_eq!(second.input.forward, 1.);
        assert_eq!(replay.next().input, Input::default());
    }
}
