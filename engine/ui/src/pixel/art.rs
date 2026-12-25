//! 16 像素图块画布。用整数采样保持锐利边缘，背景视差只移动整数像素。
use hezhou_core::pixel::{MapRect, Stage, BAR, ROWS};
use luma_ui::Pixmap;

const SKY: [[u32; 6]; 3] = [
    [0x63b9e8, 0xffefa8, 0x89c8c8, 0x479ea2, 0x217476, 0x173f57],
    [0x5852a3, 0xffb797, 0xaa8cb9, 0x726aa7, 0x414c85, 0x242b57],
    [0xc06390, 0xffdb88, 0xe98e79, 0xa85e78, 0x624473, 0x292b55],
];
const GRASS: [[u32; 3]; 3] = [
    [0xe3f977, 0x88d658, 0x468c52],
    [0xa3f9cd, 0x55cdc2, 0x407a98],
    [0xffe586, 0xf38d48, 0xb95055],
];
fn mix(a: u32, b: u32, f: i32) -> u32 {
    let ch =
        |n: u32| (((a >> n) & 255u32) * (64 - f) as u32 + ((b >> n) & 255u32) * f as u32) / 64u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}
#[derive(Default)]
pub(super) struct Art {
    w: i32,
    h: i32,
    buf: Vec<u32>,
    cols: Vec<usize>,
}
impl Art {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let l = x.max(0);
        let r = (x + w).min(self.w);
        if l >= r {
            return;
        }
        for j in y.max(0)..(y + h).min(self.h) {
            let base = j * self.w;
            self.buf[(base + l) as usize..(base + r) as usize].fill(c);
        }
    }
    fn disk(&mut self, x: i32, y: i32, r: i32, c: u32) {
        for j in -r..=r {
            let n = (((r * r - j * j) as f32).sqrt()) as i32;
            self.rect(x - n, y + j, 2 * n + 1, 1, c);
        }
    }
    fn clouds(&mut self, x: i32, y: i32) {
        for (u, v, r) in [(0, 0, 6), (11, -4, 10), (22, -1, 7), (31, 1, 4)] {
            self.disk(x + u, y + v, r, 0xfff5dd);
        }
        self.rect(x - 14, y + 3, 60, 3, 0xfff5dd);
        self.rect(x - 4, y + 6, 39, 3, 0xffdfc3);
        self.rect(x + 13, y + 10, 31, 1, 0xffedcd);
    }
    fn sky(&mut self, i: usize, cam: i32, origin: i32) {
        let colors = SKY[i];
        let horizon = origin + 141;
        for j in 0..self.h {
            let f = ((j - origin).clamp(0, 140) / 5) * 2;
            self.rect(0, j, self.w, 1, mix(colors[0], colors[1], f));
        }
        let sx = self.w * 3 / 4 - cam / 10;
        self.disk(sx, origin + 42, 24, mix(colors[1], 0xfffbb7, 30));
        self.disk(sx, origin + 42, 19, 0xfff6c7);
        for k in -1..=(self.w / 140 + 1) {
            self.clouds(
                18 + k * 140 - (cam / 6) % 140,
                origin + 30 + (k * 37).rem_euclid(48),
            );
        }
        for j in 0..3 {
            let offset = cam / (5 - j);
            for x in (0..self.w).step_by(2) {
                let t = (x + offset + j * 37) as f32;
                let wave = ((t * 0.039).sin() * 19.
                    + (t * 0.094).sin() * 7.
                    + (t * 0.014).sin() * 12.) as i32;
                let y = horizon - 42 + j * 31 + wave;
                self.rect(x, y, 2, self.h, colors[2 + j as usize]);
                if j == 2 && (x + offset).rem_euclid(12) < 2 {
                    for s in 0..5 {
                        self.rect(x + 1 - s * 2, y - 24 + s * 5, s * 4 + 2, 7, colors[4]);
                    }
                }
            }
        }
        self.rect(0, horizon + 39, self.w, self.h, colors[5]);
        for n in 0..self.w / 6 {
            self.rect(
                (n * 57 - cam).rem_euclid(self.w),
                horizon + 40 + (n * 29) % 24,
                4 + n % 11,
                1,
                colors[3],
            );
        }
    }
    fn hero(&mut self, x: i32, y: i32, face: i32, frame: i32, air: bool) {
        let x = x - 8;
        let y = y - 16;
        let mut block = |u: i32, v, w, h, c| {
            self.rect(x + if face < 0 { 16 - u - w } else { u }, y + v, w, h, c)
        };
        let edge = 0x20203d;
        let run = if air { 2 } else { frame };
        block(3, 2, 10, 8, edge);
        block(5, 1, 6, 1, edge);
        block(4, 3, 8, 5, 0xff8d37);
        block(5, 2, 6, 2, 0xffcb54);
        block(7, 5, 6, 4, edge);
        block(8, 5, 1, 2, 0xbcf8f3);
        block(11, 5, 1, 2, 0xbcf8f3);
        block(4, 9, 8, 6, edge);
        block(5, 11, 5, 3, 0x4979ad);
        block(3, 9, 10, 2, 0xfa494a);
        block(0, 8 - run, 4, 2, 0xea3244);
        block(3, 11, 2, 2, 0xffb337);
        block(5 - run, 14, 3, 2, edge);
        block(9 + run, 14, 3, 2, edge);
    }
    fn foe(&mut self, x: i32, y: i32, t: i32) {
        let y = y + (t / 14) % 2;
        self.rect(x + 1, y + 8, 14, 7, 0x341c45);
        self.rect(x + 3, y + 6, 10, 8, 0x341c45);
        self.rect(x + 2, y + 9, 12, 4, 0xdc396d);
        self.rect(x + 4, y + 7, 8, 4, 0xff6376);
        for k in [4, 10] {
            self.rect(x + k, y + 9, 2, 3, 0xfff0ac);
        }
    }
    pub(super) fn draw(
        &mut self,
        out: &mut Pixmap,
        stage: &Stage,
        grid: bool,
        collision: bool,
        hover: Option<[i32; 2]>,
        t: i32,
    ) {
        let w = out.width();
        let h = out.height();
        let l = stage.level();
        let game = stage.game.as_ref();
        let theme = stage.level_index() % 3;
        let grass = GRASS[theme];
        let layout = MapRect::fit(w, h, l.width());
        let cell = if game.is_some() {
            let available = (h.saturating_sub(BAR) as i32 / ROWS as i32).max(1);
            if available >= 32 {
                available / 16 * 16
            } else {
                available
            }
        } else {
            layout.cell
        };
        self.w = ((w as i32 * 16 + cell - 1) / cell).max(1);
        self.h = ((h as i32 * 16 + cell - 1) / cell).max(1);
        self.buf.resize((self.w * self.h) as usize, 0);
        let span = l.width() as i32 * 16 - self.w;
        let cam = if let Some(g) = game {
            if span <= 0 {
                span / 2
            } else {
                ((g.x * 16.).round() as i32 - self.w / 2).clamp(0, span)
            }
        } else {
            -layout.x * 16 / cell
        };
        let oy = if game.is_some() {
            (self.h + BAR as i32 * 16 / cell - ROWS as i32 * 16) / 2
        } else {
            layout.y * 16 / cell
        };
        self.sky(theme, cam, oy);
        for (col, row, tile) in l.cells() {
            let (x, y) = (col * 16 - cam, oy + row * 16);
            if x < -20 || x > self.w + 4 {
                continue;
            }
            let hash = (col * 113 + row * 53) % 17;
            match tile {
                b'#' => {
                    self.rect(x, y, 16, 16, 0x4e3651);
                    self.rect(x + 1, y + 1, 14, 13, 0x81505b);
                    self.rect(x + 2, y + 2, 12, 2, 0xad6a60);
                    self.rect(x + 3 + hash % 6, y + 6, 5, 3, 0x61384c);
                    self.rect(x + 9, y + 11, 3, 2, 0xab6555);
                    if l.cell(col, row - 1) != b'#' {
                        self.rect(x, y, 16, 6, grass[2]);
                        self.rect(x, y, 16, 4, grass[1]);
                        self.rect(x, y, 16, 2, grass[0]);
                        self.rect(x + hash % 10, y + 3, 4, 2 + hash % 5, grass[1]);
                        if hash % 3 == 1 && l.cell(col, row - 1) == b'.' {
                            self.rect(x + 4, y - 4, 2, 4, grass[2]);
                            self.rect(x + 3, y - 5, 4, 3, 0xffeb9d);
                            self.rect(x + 11, y - 2, 2, 3, grass[1]);
                        }
                    }
                }
                b'=' => {
                    self.rect(x, y, 16, 5, 0x693640);
                    self.rect(x, y, 15, 3, 0xffaf53);
                    self.rect(x, y, 16, 1, 0xffea93);
                    self.rect(x + 4, y + 1, 2, 2, 0x924038);
                }
                b'^' => {
                    for a in [0, 8] {
                        for j in 0..4 {
                            self.rect(x + a + 3 - j, y + 6 + j * 2, 2 + j * 2, 3, 0xa91f4f);
                            self.rect(x + a + 3 - j, y + 6 + j * 2, 1 + j, 2, 0xff8b8b);
                        }
                    }
                    self.rect(x, y + 14, 16, 2, 0x622944);
                }
                b'S' => {
                    self.rect(x, y, 16, 4, 0x273053);
                    self.rect(x + 1, y, 14, 3, 0x45ffd6);
                    for j in 0..3 {
                        self.rect(x + 3 + j % 2 * 2, y + 5 + j * 3, 9, 2, 0xf0faff);
                    }
                }
                b'*' if !game.is_some_and(|g| g.gems.contains(&(col, row))) => {
                    let bob = ((t as f32 * 0.09 + col as f32).sin() * 2.) as i32;
                    for j in -6i32..=6 {
                        let n = (6 - j.abs()).min(4);
                        self.rect(x + 8 - n, y + 8 + j + bob, n * 2 + 1, 1, 0x933f52);
                        if n > 0 {
                            self.rect(x + 9 - n, y + 8 + j + bob, n * 2 - 1, 1, 0xffbf22);
                        }
                    }
                    self.rect(x + 6, y + 6 + bob, 3, 4, 0xfffee0);
                }
                b'C' => {
                    self.rect(x + 4, y + 1, 2, 15, 0x352949);
                    self.rect(
                        x + 6,
                        y + 2,
                        10,
                        6,
                        if game.is_some_and(|g| g.checkpoint == (col, row)) {
                            0x43ffc4
                        } else {
                            0xff5067
                        },
                    );
                    self.rect(x + 10, y + 7, 5, 2, 0xe63c56);
                    self.rect(x + 3, y, 4, 3, 0xfffc92);
                }
                b'F' => {
                    let open = game.is_some_and(|g| g.gems.len() == l.gems());
                    self.rect(x, y - 6, 16, 22, 0x402d5d);
                    self.rect(x + 2, y - 8, 12, 4, 0x402d5d);
                    self.rect(x + 2, y - 4, 12, 20, if open { 0x47ffcc } else { 0x997ad7 });
                    self.rect(x + 4, y - 2, 8, 18, if open { 0xeaffef } else { 0x443268 });
                    self.rect(x + 6, y - 7, 4, 4, 0xffcf59);
                    for u in [0, 13] {
                        self.rect(x + u, y, 3, 16, 0x614083);
                        self.rect(x + u, y + 11, 3, 3, 0xf99b65);
                    }
                }
                b'P' if game.is_none() => self.hero(x + 8, y + 16, 1, 0, false),
                b'M' if game.is_none() => self.foe(x, y, t),
                _ => {}
            }
            if game.is_none() {
                if grid {
                    for i in 0..16 {
                        for (a, b) in [(x + i, y), (x, y + i)] {
                            if (0..self.w).contains(&a) && (0..self.h).contains(&b) {
                                let c = &mut self.buf[(b * self.w + a) as usize];
                                *c = mix(*c, 0x283b62, 13);
                            }
                        }
                    }
                }
                if collision && matches!(tile, b'#' | b'=' | b'^' | b'S') {
                    self.rect(
                        x,
                        y + if tile == b'^' { 7 } else { 0 },
                        16,
                        2,
                        if tile == b'^' { 0xff004b } else { 0x12ffe1 },
                    );
                }
            }
        }
        if let Some(g) = game {
            for &(x, y, _) in &g.enemies {
                self.foe((x * 16.) as i32 - cam - 8, (y * 16.) as i32 + oy - 16, t);
            }
            if g.flash / 4 % 2 == 0 {
                self.hero(
                    (g.x * 16.).round() as i32 - cam,
                    (g.y * 16.).round() as i32 + oy,
                    g.facing,
                    if g.vx.abs() > 0.1 { (t / 6) % 2 * 2 } else { 0 },
                    !g.grounded,
                );
            }
        } else if let Some([mx, my]) = hover {
            if let Some([col, row]) = layout.pick(mx, my, l.width()) {
                let (x, y) = (col as i32 * 16 - cam, row as i32 * 16 + oy);
                for n in [0, 15] {
                    self.rect(x + n, y, 1, 16, 0xffffff);
                    self.rect(x, y + n, 16, 1, 0xffffff);
                }
            }
        }
        self.cols.clear();
        self.cols
            .extend((0..w as usize).map(|x| x * 16 / cell as usize));
        let stride = w as usize * 4;
        let dst = out.data_mut();
        let mut prev = usize::MAX;
        for y in 0..h as usize {
            let row = y * 16 / cell as usize;
            let off = y * stride;
            if row == prev {
                dst.copy_within(off - stride..off, off);
                continue;
            }
            prev = row;
            for (pix, &x) in dst[off..off + stride].chunks_exact_mut(4).zip(&self.cols) {
                let c = self.buf[row * self.w as usize + x];
                pix.copy_from_slice(&((c << 8) | 255).to_be_bytes());
            }
        }
    }
}
