//! Convert the shared window event snapshot into one simulation command.
use super::replay::{Action, Command};
use hezhou_platform::KeyCode;
use hezhou_rhi_vulkan::ui_vulkan_renderer::PlayerInputFrame;
use hezhou_voxel::{Input, BRICK, PLANKS};

#[derive(Default)]
pub(super) struct Controls {
    pub captured: bool,
    pub help: bool,
    last: Option<(f64, f64)>,
    wheel: f32,
}

impl Controls {
    pub fn sample(
        &mut self,
        frame: &PlayerInputFrame,
        down: impl Fn(KeyCode) -> bool,
        selected: u8,
        dt: f32,
    ) -> Command {
        use KeyCode::*;
        let mut command = Command::default();
        if !frame.focused || frame.focus_lost {
            self.captured = false;
            self.last = None;
            self.wheel = 0.;
            return command;
        }
        let pressed = |key| frame.pressed.contains(&key);
        self.help ^= pressed(F1);
        command.action = if pressed(F9) {
            Some(Action::Load)
        } else if pressed(F5) {
            Some(Action::Save)
        } else {
            None
        };
        if pressed(Escape) || (!self.captured && frame.left_pressed) {
            self.captured = !self.captured;
            self.last = None;
            return command;
        }
        if !self.captured {
            return command;
        }
        let (x, y) = frame.cursor;
        let (x0, y0) = self.last.replace((x, y)).unwrap_or((x, y));
        self.wheel += frame.scroll;
        let advance = self.wheel.trunc() as i32;
        self.wheel = self.wheel.fract();
        let select = frame
            .pressed
            .iter()
            .rev()
            .find_map(|key| {
                let key = *key as u32;
                (Num1 as u32..=Num8 as u32)
                    .contains(&key)
                    .then(|| (key - Num0 as u32) as u8)
            })
            .or_else(|| {
                (advance != 0)
                    .then(|| (1 + (selected as i32 - 1 - advance % 8).rem_euclid(8)) as u8)
            });
        let axis = |positive, negative| {
            i32::from(down(positive)) as f32 - i32::from(down(negative)) as f32
        };
        command.input = Input {
            forward: axis(W, S),
            right: axis(D, A),
            yaw_delta: (x - x0) as f32 * 0.0025 + axis(Right, Left) * dt * 1.8,
            pitch_delta: (y0 - y) as f32 * 0.0025 + axis(Up, Down) * dt * 1.6,
            sprint: down(Shift),
            jump: pressed(Space),
            mine: frame.left_pressed || pressed(Q),
            place: frame.right_pressed || pressed(E),
            select,
            craft: if pressed(C) {
                Some(PLANKS)
            } else if pressed(B) {
                Some(BRICK)
            } else {
                None
            },
            respawn: pressed(R),
        };
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recapture_consumes_click_and_does_not_turn_to_stale_position() {
        let mut controls = Controls::default();
        let mut frame = PlayerInputFrame {
            focused: true,
            left_pressed: true,
            cursor: (100., 80.),
            ..Default::default()
        };
        let click = controls.sample(&frame, |_| false, 1, 0.1);
        assert!(!click.input.mine && controls.captured);
        frame.cursor = (400., 700.);
        frame.left_pressed = false;
        frame.pressed = vec![KeyCode::Space, KeyCode::Q];
        frame.scroll = 1.;
        let command = controls.sample(&frame, |key| key == KeyCode::W, 1, 0.1);
        assert_eq!(command.input.yaw_delta, 0.);
        assert_eq!(command.input.forward, 1.);
        assert_eq!(command.input.select, Some(8));
        assert!(command.input.mine && command.input.jump);
        frame.focus_lost = true;
        assert_eq!(
            controls.sample(&frame, |_| true, 1, 0.1).input,
            Input::default()
        );
        assert!(!controls.captured);
    }
}
