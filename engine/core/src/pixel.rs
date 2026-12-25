//! 横版关卡文档与编辑命令。编辑器和独立 Player 共用关卡格式、碰撞和输入步进。
mod play;
pub use play::{replay_inputs, Game, Input, Segment};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// 重新打开、撤销或重做会重建场景，旧的 AI 操作不能命中新场景。
fn next_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
pub const ROWS: usize = 12;
pub const TILES: &str = ".#=^*CFPSM";
pub const BAR: u32 = 42;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Level {
    pub name: String,
    pub tiles: Vec<String>,
}
impl Level {
    pub fn width(&self) -> usize {
        self.tiles[0].len()
    }
    pub fn cell(&self, x: i32, y: i32) -> u8 {
        self.tiles
            .get(y as usize)
            .and_then(|r| r.as_bytes().get(x as usize))
            .copied()
            .unwrap_or(b'.')
    }
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32, u8)> + '_ {
        self.tiles.iter().enumerate().flat_map(|(y, row)| {
            row.bytes()
                .enumerate()
                .map(move |(x, t)| (x as i32, y as i32, t))
        })
    }
    pub fn locate(&self, tile: u8) -> (i32, i32) {
        self.cells()
            .find(|&(_, _, t)| t == tile)
            .map(|(x, y, _)| (x, y))
            .expect("已验证起点和出口")
    }
    pub fn gems(&self) -> usize {
        self.cells().filter(|&(_, _, t)| t == b'*').count()
    }
    fn paint(&mut self, x: usize, y: usize, t: u8) -> Result<bool, String> {
        if y >= ROWS || x >= self.width() || !TILES.as_bytes().contains(&t) {
            return Err("笔刷或坐标无效".into());
        }
        let old = self.tiles[y].as_bytes()[x];
        if old == t {
            return Ok(false);
        }
        if matches!(old, b'P' | b'F') {
            return Err("请用出生点或出口笔刷移动标记".into());
        }
        if matches!(t, b'P' | b'F') {
            let (i, j) = self.locate(t);
            self.tiles[j as usize].replace_range(i as usize..=i as usize, ".");
        }
        self.tiles[y].replace_range(x..=x, &(t as char).to_string());
        Ok(true)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Campaign {
    pub levels: Vec<Level>,
    #[serde(default)]
    pub selected: usize,
    pub speed: u8,
    pub jump: u8,
}
impl Campaign {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=24).contains(&self.levels.len())
            || self.selected >= self.levels.len()
            || !(3..=9).contains(&self.speed)
            || !(8..=16).contains(&self.jump)
        {
            return Err("关卡数量、当前关卡或移动参数无效".into());
        }
        for l in &self.levels {
            if l.tiles.len() != ROWS
                || !(16..=64).contains(&l.width())
                || !(1..=24).contains(&l.name.chars().count())
                || l.name.chars().any(char::is_control)
                || l.tiles.iter().any(|row| {
                    row.len() != l.width() || !row.bytes().all(|t| TILES.as_bytes().contains(&t))
                })
                || [b'P', b'F']
                    .iter()
                    .any(|id| l.cells().filter(|&(_, _, t)| t == *id).count() != 1)
            {
                return Err("关卡应有 12 行等宽图块，宽 16–64 列，且各有一个出生点和出口".into());
            }
        }
        Ok(())
    }
}

/// 与绘制共用视口变换，排除动效工具栏和留白。
#[derive(Clone, Copy, Debug)]
pub struct MapRect {
    pub x: i32,
    pub y: i32,
    pub cell: i32,
}
impl MapRect {
    pub fn fit(w: u32, h: u32, cols: usize) -> Self {
        let bottom = h.saturating_sub(BAR);
        let cell = (w / cols as u32).min(bottom / ROWS as u32).max(1);
        Self {
            x: (w as i32 - cell as i32 * cols as i32) / 2,
            y: BAR as i32 + (bottom as i32 - cell as i32 * ROWS as i32) / 2,
            cell: cell as i32,
        }
    }
    pub fn pick(self, x: i32, y: i32, cols: usize) -> Option<[usize; 2]> {
        let i = (x - self.x).div_euclid(self.cell) as usize;
        let j = (y - self.y).div_euclid(self.cell) as usize;
        (i < cols && j < ROWS && y >= BAR as i32).then_some([i, j])
    }
}

#[derive(Clone)]
pub struct Stage {
    pub data: std::sync::Arc<Campaign>,
    pub game: Option<Game>,
    pub paused: bool,
    revision: u64,
}
impl Stage {
    pub fn new(data: Campaign) -> Self {
        Self {
            data: std::sync::Arc::new(data),
            game: None,
            paused: false,
            revision: next_revision(),
        }
    }
    pub fn level_index(&self) -> usize {
        self.game.as_ref().map_or(self.data.selected, |g| g.index)
    }
    pub fn level(&self) -> &Level {
        &self.data.levels[self.level_index()]
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn start(&mut self, player: bool) {
        self.game = Some(Game::new(
            &self.data,
            if player { 0 } else { self.data.selected },
        ));
        self.paused = false;
    }
    pub fn advance(&mut self, dt: f32, input: Input) {
        if let Some(game) = self.game.as_mut().filter(|_| !self.paused) {
            game.advance(&self.data, dt, input)
        }
    }
    /// 在单关副本上整批验证。提交只变更一次版本号，试写不影响关卡、历史或版本。
    pub fn paint_batch<'a>(
        &mut self,
        n: usize,
        edits: impl Iterator<Item = (usize, usize, &'a str)>,
        dry_run: bool,
    ) -> Result<bool, String> {
        if self.game.is_some() {
            return Err("请先停止试玩".into());
        }
        let mut level = self.data.levels.get(n).ok_or("关卡序号无效")?.clone();
        for (x, y, tile) in edits {
            if tile.len() != 1 {
                return Err("笔刷无效".into());
            }
            level.paint(x, y, tile.as_bytes()[0])?;
        }
        let changed = level != self.data.levels[n];
        if changed && !dry_run {
            let data = std::sync::Arc::make_mut(&mut self.data);
            data.levels[n] = level;
            data.selected = n;
            self.revision = next_revision();
        }
        Ok(changed)
    }

    pub fn command(&mut self, v: &Value) -> Result<Value, String> {
        let op = v["op"].as_str().ok_or("缺少操作")?;
        if self.game.is_some() && op != "inspect" {
            return Err("请先停止试玩".into());
        }
        let mut changed = false;
        let data = std::sync::Arc::make_mut(&mut self.data);
        let n = data.selected;
        match op {
            "inspect" => {}
            "select" => {
                data.selected = v["index"]
                    .as_u64()
                    .filter(|i| *i < data.levels.len() as u64)
                    .ok_or("关卡序号无效")? as usize;
            }
            "prev" | "next" => {
                data.selected = if op == "prev" {
                    n.saturating_sub(1)
                } else {
                    (n + 1).min(data.levels.len() - 1)
                };
            }
            "rename" => {
                let name = v["name"].as_str().ok_or("缺少关卡名称")?.trim();
                if !(1..=24).contains(&name.chars().count()) || name.chars().any(char::is_control) {
                    return Err("名称应为 1 至 24 个可见字符".into());
                }
                changed = name != data.levels[n].name;
                data.levels[n].name = name.into();
            }
            "width" => {
                let level = &mut data.levels[n];
                let old = level.width();
                let delta = v["delta"].as_i64().ok_or("缺少增量")?.signum();
                let width = (old as i64 + delta * 2).clamp(16, 64) as usize;
                if width < old
                    && level.cells().any(|(x, y, t)| {
                        x >= width as i32 && t != b'.' && !(y == ROWS as i32 - 1 && t == b'#')
                    })
                {
                    return Err("请先移开最右侧的图块和标记".into());
                }
                for (y, row) in level.tiles.iter_mut().enumerate() {
                    row.truncate(width);
                    let tile = if y == ROWS - 1 { '#' } else { '.' };
                    row.extend(std::iter::repeat_n(tile, width.saturating_sub(old)));
                }
                changed = width != old;
            }
            "new" | "copy" => {
                if data.levels.len() >= 24 {
                    return Err("最多 24 关".into());
                }
                let mut level = data.levels[n].clone();
                level.name = (1..=24)
                    .map(|i| format!("新关卡 {i}"))
                    .find(|name| data.levels.iter().all(|l| l.name != *name))
                    .ok_or("没有可用名称")?;
                if op == "new" {
                    let w = level.width();
                    level.tiles = vec![".".repeat(w); ROWS];
                    level.tiles[ROWS - 1] = "#".repeat(w);
                    level.tiles[ROWS - 2] = format!(".P{}F.", ".".repeat(w - 4));
                }
                data.selected += 1;
                data.levels.insert(data.selected, level);
                changed = true;
            }
            "remove" => {
                if data.levels.len() == 1 {
                    return Err("至少保留一关".into());
                }
                data.levels.remove(n);
                data.selected = n.min(data.levels.len() - 1);
                changed = true;
            }
            "move_left" | "move_right" => {
                let to = if op == "move_left" {
                    n.saturating_sub(1)
                } else {
                    (n + 1).min(data.levels.len() - 1)
                };
                data.levels.swap(n, to);
                data.selected = to;
                changed = n != to;
            }
            "speed" | "jump" => {
                let (field, min, max) = if op == "speed" {
                    (&mut data.speed, 3, 9)
                } else {
                    (&mut data.jump, 8, 16)
                };
                let d = v["delta"].as_i64().ok_or("缺少增量")?.signum();
                let val = (*field as i64 + d).clamp(min, max) as u8;
                changed = val != *field;
                *field = val;
            }
            "paint" => {
                let brush = v["tile"]
                    .as_str()
                    .filter(|s| s.len() == 1)
                    .ok_or("缺少笔刷")?
                    .as_bytes()[0];
                let i = |k: &str| {
                    v[k].as_u64()
                        .filter(|x| *x <= 32768)
                        .ok_or("坐标无效")
                        .map(|x| x as usize)
                };
                let level = &mut data.levels[n];
                let cell = if v.get("width").is_some() {
                    MapRect::fit(i("width")? as u32, i("height")? as u32, level.width()).pick(
                        i("x")? as i32,
                        i("y")? as i32,
                        level.width(),
                    )
                } else {
                    Some([i("x")?, i("y")?])
                };
                if let Some([x, y]) = cell {
                    // 一次移动可横跨多格，沿上一次落笔点补齐中间的格子。
                    if v.get("from_x").is_some() && !matches!(brush, b'F' | b'P') {
                        if let Some([a, b]) =
                            MapRect::fit(i("width")? as u32, i("height")? as u32, level.width())
                                .pick(i("from_x")? as i32, i("from_y")? as i32, level.width())
                        {
                            let steps = x.abs_diff(a).max(y.abs_diff(b));
                            for k in 1..steps {
                                let col = (a * (steps - k) + x * k + steps / 2) / steps;
                                let row = (b * (steps - k) + y * k + steps / 2) / steps;
                                if !matches!(level.cell(col as i32, row as i32), b'F' | b'P') {
                                    changed |= level.paint(col, row, brush)?;
                                }
                            }
                        }
                    }
                    if !changed || !matches!(level.cell(x as i32, y as i32), b'P' | b'F') {
                        changed |= level.paint(x, y, brush)?;
                    }
                }
            }
            _ => return Err("未知的 2D 操作".into()),
        }
        if changed || n != data.selected {
            self.revision = next_revision();
        }
        let l = &data.levels[data.selected];
        Ok(json!({
            "level": data.selected+1, "count": data.levels.len(), "name": l.name,
            "gems": l.gems(), "columns": l.width(), "speed": data.speed, "jump": data.jump,
            "changed": changed, "revision": self.revision,
            "levels": data.levels.iter().map(|level| json!({
                "name": level.name, "gems": level.gems()
            })).collect::<Vec<_>>()
        }))
    }
}
