//! 以格为单位的固定步长模拟。角色位置取脚底中点，纵轴向下。
use super::{Campaign, ROWS};
use std::collections::BTreeSet;
const STEP: f32 = 1. / 60.;
const HALF: f32 = 0.32;
const HEIGHT: f32 = 0.88;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub axis: f32,
    pub jump: bool,
    pub held: bool,
    pub restart: bool,
}

#[derive(Clone)]
pub struct Game {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: i32,
    pub grounded: bool,
    pub won: bool,
    pub ticks: u64,
    pub deaths: u32,
    pub gems: BTreeSet<(i32, i32)>,
    pub checkpoint: (i32, i32),
    pub flash: u8,
    pub locked: u8,
    pub enemies: Vec<(f32, f32, f32)>,
    grace: u8,
    buffer: u8,
    elapsed: f32,
}
impl Game {
    pub fn new(data: &Campaign, index: usize) -> Self {
        let l = &data.levels[index];
        let checkpoint = l.locate(b'P');
        let enemies = l
            .cells()
            .filter(|&(_, _, t)| t == b'M')
            .map(|(x, y, _)| (x as f32 + 0.5, y as f32 + 1., -1.))
            .collect();
        Self {
            index,
            x: checkpoint.0 as f32 + 0.5,
            y: checkpoint.1 as f32 + 1.,
            vx: 0.,
            vy: 0.,
            facing: 1,
            grounded: false,
            won: false,
            ticks: 0,
            deaths: 0,
            gems: Default::default(),
            checkpoint,
            flash: 0,
            locked: 0,
            enemies,
            grace: 0,
            buffer: 0,
            elapsed: 0.,
        }
    }
    fn die(&mut self) {
        self.deaths += 1;
        self.x = self.checkpoint.0 as f32 + 0.5;
        self.y = self.checkpoint.1 as f32 + 1.;
        self.vx = 0.;
        self.vy = 0.;
        self.buffer = 0;
        self.grace = 0;
        self.flash = 35;
        self.grounded = false;
    }
    pub fn advance(&mut self, data: &Campaign, dt: f32, input: Input) {
        if input.restart {
            *self = Self::new(data, if self.won { 0 } else { self.index });
            return;
        }
        if input.jump {
            self.buffer = 8
        }
        self.elapsed += dt.clamp(0., 0.15);
        while self.elapsed >= STEP && !self.won {
            self.elapsed -= STEP;
            self.tick(data, input);
        }
    }
    fn tick(&mut self, data: &Campaign, input: Input) {
        let l = &data.levels[self.index];
        self.ticks += 1;
        self.flash = self.flash.saturating_sub(1);
        self.locked = self.locked.saturating_sub(1);
        let target = input.axis.clamp(-1., 1.) * data.speed as f32;
        let acc = if self.grounded { 0.94 } else { 0.62 };
        self.vx += (target - self.vx).clamp(-acc, acc);
        if target != 0. {
            self.facing = target.signum() as i32;
        }
        if self.grounded {
            self.grace = 6
        }
        if self.buffer != 0 && self.grace != 0 {
            self.vy = -(data.jump as f32);
            self.buffer = 0;
            self.grace = 0;
        }
        self.grace = self.grace.saturating_sub(1);
        self.buffer = self.buffer.saturating_sub(1);
        self.vy = (self.vy
            + if !input.held && self.vy < 0. {
                0.88
            } else {
                0.45
            })
        .min(16.);
        // 每次位移不足半格，分轴碰撞不会穿越单格墙。
        let x = (self.x + self.vx * STEP).clamp(HALF, l.width() as f32 - HALF);
        let side = (x + self.vx.signum() * HALF).floor() as i32;
        if ((self.y - HEIGHT + 0.001).floor() as i32..=(self.y - 0.001).floor() as i32)
            .any(|y| l.cell(side, y) == b'#')
        {
            self.x = if self.vx > 0. {
                side as f32 - HALF
            } else {
                side as f32 + 1. + HALF
            };
            self.vx = 0.;
        } else {
            self.x = x;
        }
        let prev = self.y;
        self.y = (self.y + self.vy * STEP).max(HEIGHT);
        self.grounded = false;
        let left = (self.x - HALF + 0.001).floor() as i32;
        let right = (self.x + HALF - 0.001).floor() as i32;
        if self.vy >= 0. {
            let row = self.y.floor() as i32;
            for col in left..=right {
                let t = l.cell(col, row);
                if t == b'#' || (matches!(t, b'=' | b'S') && prev <= row as f32 + 0.001) {
                    self.y = row as f32;
                    if t == b'S' {
                        self.vy = -17.;
                        self.grace = 0;
                    } else {
                        self.vy = 0.;
                        self.grounded = true;
                    }
                    break;
                }
            }
        } else {
            let row = (self.y - HEIGHT).floor() as i32;
            if self.y == HEIGHT || (left..=right).any(|x| l.cell(x, row) == b'#') {
                self.y = if self.y == HEIGHT {
                    HEIGHT
                } else {
                    row as f32 + 1. + HEIGHT
                };
                self.vy = 0.;
            }
        }
        if self.y > ROWS as f32 + 1. {
            self.die();
            return;
        }
        let mut exit = false;
        for y in (self.y - HEIGHT).floor() as i32..=(self.y - 0.001).floor() as i32 {
            for x in left..=right {
                match l.cell(x, y) {
                    b'*' => {
                        self.gems.insert((x, y));
                    }
                    b'C' => self.checkpoint = (x, y),
                    b'F' => exit = true,
                    b'^' if self.y > y as f32 + 0.44 && (x as f32 + 0.5 - self.x).abs() < 0.58 => {
                        self.die();
                        return;
                    }
                    _ => {}
                }
            }
        }
        let mut stomp = None;
        for (i, (x, y, d)) in self.enemies.iter_mut().enumerate() {
            let col = (*x + *d * 0.4).floor() as i32;
            if l.cell(col, *y as i32 - 1) == b'#' || !matches!(l.cell(col, *y as i32), b'#' | b'=')
            {
                *d = -*d;
            }
            *x += *d * STEP * 1.6;
            if (*x - self.x).abs() < 0.65 && self.y > *y - 0.64 && self.y - HEIGHT < *y {
                if self.vy > 0. && prev <= *y - 0.5 {
                    stomp = Some(i);
                    self.vy = -8.;
                } else if self.flash == 0 {
                    self.die();
                    return;
                }
            }
        }
        if let Some(i) = stomp {
            self.enemies.remove(i);
        }
        if exit {
            if self.gems.len() < l.gems() {
                self.locked = 60;
            } else if self.index + 1 == data.levels.len() {
                self.won = true;
            } else {
                let (deaths, elapsed) = (self.deaths, self.elapsed);
                *self = Self::new(data, self.index + 1);
                self.deaths = deaths;
                self.elapsed = elapsed;
            }
        }
    }
}

/// AI 回放、Player 回归与核心测试共同使用的固定步长输入。
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub ticks: u32,
    pub axis: i32,
    #[serde(default)]
    pub jump: bool,
    #[serde(default)]
    pub held: bool,
}
pub fn replay_inputs(segments: &[Segment]) -> Result<Vec<Input>, String> {
    if !(1..=256).contains(&segments.len()) {
        return Err("需要 1 到 256 段输入".into());
    }
    let mut inputs = Vec::new();
    for m in segments {
        if !(-1..=1).contains(&m.axis) || !(1..=3600 - inputs.len() as u32).contains(&m.ticks) {
            return Err("移动方向无效或回放超过 3600 帧".into());
        }
        inputs.extend((0..m.ticks).map(|k| Input {
            axis: m.axis as f32,
            jump: k == 0 && m.jump,
            held: m.held,
            restart: false,
        }));
    }
    Ok(inputs)
}
