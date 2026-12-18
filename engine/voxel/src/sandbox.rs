//! Shared authoring and fixed-step simulation commands. Transport frontends
//! use the same checks, history and revision tokens as the editor.
use crate::{Avatar, Cell, Input, World, WorldData, AIR, BRICK, HEIGHT, MAX_XZ, MIN_XZ};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_BATCH: usize = 4096;
pub const MAX_TICKS: u32 = 600;
const HISTORY: usize = 64;
pub const BLOCK_NAMES: [&str; 9] = [
    "空气", "草地", "泥土", "岩石", "原木", "树叶", "沙子", "木板", "砖块",
];

/// A snapshot stores only differences from the generator. No transient
/// play session, undo stack, graphics buffers or selection state is persisted.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SandboxData {
    pub world: WorldData,
    #[serde(default)]
    pub avatar: Option<Avatar>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    cell: Cell,
    block: u8,
    expected: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Inspect {
        #[serde(default)]
        cells: Vec<Cell>,
        origin: Option<Cell>,
        size: Option<[u32; 3]>,
    },
    Raycast {
        origin: [f32; 3],
        direction: [f32; 3],
    },
    Edit {
        expected_revision: u64,
        edits: Vec<Patch>,
        #[serde(default)]
        dry_run: bool,
    },
    Undo {
        expected_revision: u64,
    },
    Redo {
        expected_revision: u64,
    },
    Begin {
        expected_revision: u64,
    },
    Step {
        expected_revision: u64,
        #[serde(default)]
        input: Input,
        ticks: Option<u32>,
    },
    Reset {
        expected_revision: u64,
    },
}

struct Change {
    cell: Cell,
    before: u8,
    after: u8,
}

pub struct Sandbox {
    pub world: World,
    pub avatar: Avatar,
    revision: u64,
    undo: VecDeque<Vec<Change>>,
    redo: Vec<Vec<Change>>,
    checkpoint: Option<(World, Avatar)>,
}

fn next_revision() -> u64 {
    // Never reuse a stale token when a scene is reopened in this process.
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Sandbox {
    pub fn new(seed: u32) -> Self {
        let world = World::new(seed);
        let avatar = Avatar::spawn(&world);
        Self::from_parts(world, avatar)
    }
    fn from_parts(world: World, avatar: Avatar) -> Self {
        Self {
            world,
            avatar,
            revision: next_revision(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            checkpoint: None,
        }
    }
    pub fn from_data(data: &SandboxData) -> Result<Self, String> {
        let world = World::from_data(&data.world)?;
        let avatar = data.avatar.unwrap_or_else(|| Avatar::spawn(&world));
        if !avatar.is_valid(&world) {
            return Err("出生位置、朝向或背包无效，请检查体素存档".into());
        }
        Ok(Self::from_parts(world, avatar))
    }
    pub fn data(&self) -> SandboxData {
        SandboxData {
            world: self.world.data(),
            avatar: Some(self.avatar),
        }
    }
    pub fn authoring_data(&self) -> SandboxData {
        if let Some((world, avatar)) = &self.checkpoint {
            SandboxData {
                world: world.data(),
                avatar: Some(*avatar),
            }
        } else {
            self.data()
        }
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn is_playing(&self) -> bool {
        self.checkpoint.is_some()
    }
    fn check(&self, expected: u64, play: bool) -> Result<(), String> {
        if self.revision != expected {
            return Err(format!(
                "版本冲突，当前版本 {}，请重新读取世界后重试",
                self.revision
            ));
        }
        if self.is_playing() != play {
            return Err(if play {
                "请先开始试玩"
            } else {
                "请先退出试玩并恢复编辑场景"
            }
            .into());
        }
        Ok(())
    }
    fn validate_cell(&self, cell: Cell) -> Result<(), String> {
        if self.world.contains(cell) {
            Ok(())
        } else {
            Err(format!("坐标 {cell:?} 超出世界范围"))
        }
    }
    fn state(&self) -> Value {
        let a = &self.avatar;
        let [x, y, z] = a.eye();
        let hit = a.target(&self.world);
        let block = hit.map(|h| self.world.get(h.cell)).unwrap_or(AIR);
        json!({"revision":self.revision,"mode":if self.is_playing(){"play"}else{"edit"},
            "seed":self.world.seed(),"can_undo":!self.is_playing()&&!self.undo.is_empty(),
            "can_redo":!self.is_playing()&&!self.redo.is_empty(),
            "eye_x":x,"eye_y":y,"eye_z":z,"yaw":a.yaw,"pitch":a.pitch,
            "selected":a.selected,"count":a.inventory[a.selected as usize],
            "target_block":block,"target":hit.map(|h|json!({"cell":h.cell,"adjacent":h.adjacent,"block":block,"distance":h.distance})),
            "avatar":a})
    }
    fn inspect(
        &self,
        mut cells: Vec<Cell>,
        origin: Option<Cell>,
        size: Option<[u32; 3]>,
    ) -> Result<Value, String> {
        if cells.len() > MAX_BATCH {
            return Err("查询超过 4096 个方块".into());
        }
        match (origin, size) {
            (None, None) => (),
            (Some(p), Some(s)) => {
                self.validate_cell(p)?;
                let count = s
                    .into_iter()
                    .try_fold(1usize, |v, n| v.checked_mul(n as usize))
                    .unwrap_or(usize::MAX);
                if count == 0 || count > MAX_BATCH - cells.len() {
                    return Err("查询体积必须为 1 到 4096 个方块".into());
                }
                self.validate_cell(std::array::from_fn(|i| p[i] + s[i] as i32 - 1))?;
                for x in 0..s[0] {
                    for y in 0..s[1] {
                        for z in 0..s[2] {
                            cells.push([p[0] + x as i32, p[1] + y as i32, p[2] + z as i32]);
                        }
                    }
                }
            }
            _ => return Err("origin 与 size 需要一起指定".into()),
        }
        let mut response = self.state();
        for &cell in &cells {
            self.validate_cell(cell)?;
        }
        if let Some(&[x, y, z]) = cells.first() {
            response["block"] = json!(self.world.get([x, y, z]));
            response["surface_y"] = json!(self.world.surface(x, z));
        }
        response["cells"] = Value::Array(
            cells
                .into_iter()
                .map(|cell| json!({"cell":cell,"block":self.world.get(cell)}))
                .collect(),
        );
        response["bounds"] =
            json!({"min":[MIN_XZ,0,MIN_XZ],"max_exclusive":[MAX_XZ,HEIGHT,MAX_XZ]});
        response["recipes"] = json!(crate::RECIPES);
        response["palette"] = Value::Array(
            BLOCK_NAMES
                .iter()
                .enumerate()
                .map(|(id, name)| json!({"id":id,"name":name}))
                .collect(),
        );
        Ok(response)
    }

    fn edit(&mut self, edits: Vec<Patch>, dry_run: bool) -> Result<Value, String> {
        if edits.is_empty() || edits.len() > MAX_BATCH {
            return Err("一次提交需要 1 到 4096 个方块".into());
        }
        let mut seen = HashSet::with_capacity(edits.len());
        let mut changes = Vec::new();
        // Validate the entire patch before touching any live chunk or history.
        for Patch {
            cell,
            block,
            expected,
        } in edits
        {
            self.validate_cell(cell)?;
            if block > BRICK {
                return Err(format!("未知方块编号 {block}"));
            }
            if !seen.insert(cell) {
                return Err(format!("坐标 {cell:?} 重复"));
            }
            let before = self.world.get(cell);
            if expected.is_some_and(|b| b != before) {
                return Err(format!("坐标 {cell:?} 的方块已是 {before}，与预期不同"));
            }
            if before != block {
                if block != AIR && self.avatar.intersects_body(cell) {
                    return Err(format!("坐标 {cell:?} 与角色重叠"));
                }
                changes.push(Change {
                    cell,
                    before,
                    after: block,
                });
            }
        }
        let count = changes.len();
        if !dry_run && count > 0 {
            self.apply(&changes, true);
            if self.undo.len() == HISTORY {
                self.undo.pop_front();
            }
            self.undo.push_back(changes);
            self.redo.clear();
        }
        let mut result = self.state();
        result["changed"] = json!(count);
        result["dry_run"] = json!(dry_run);
        Ok(result)
    }

    fn apply(&mut self, changes: &[Change], forward: bool) {
        for c in changes {
            self.world
                .set(c.cell, if forward { c.after } else { c.before });
        }
        self.avatar.step(&mut self.world, Input::default(), 0.0);
        self.revision = next_revision();
    }

    /// A play checkpoint isolates simulated edits and inventory from authoring.
    /// Keep step times fixed even when rendering or the agent client stalls.
    pub fn command(&mut self, request: Value) -> Result<Value, String> {
        match serde_json::from_value(request).map_err(|e| e.to_string())? {
            Command::Inspect {
                cells,
                origin,
                size,
            } => return self.inspect(cells, origin, size),
            Command::Raycast { origin, direction } => {
                let hit = self
                    .world
                    .raycast(origin, direction, 512.)
                    .ok_or("射线未命中方块")?;
                let [x, y, z] = hit.cell;
                let [ax, ay, az] = hit.adjacent;
                return Ok(
                    json!({"revision":self.revision,"x":x,"y":y,"z":z,"adjacent_x":ax,"adjacent_y":ay,"adjacent_z":az,"block":self.world.get(hit.cell)}),
                );
            }
            Command::Edit {
                expected_revision,
                edits,
                dry_run,
            } => {
                self.check(expected_revision, false)?;
                return self.edit(edits, dry_run);
            }
            Command::Undo { expected_revision } => {
                self.check(expected_revision, false)?;
                let changes = self.undo.pop_back().ok_or("没有可以撤销的体素操作")?;
                self.apply(&changes, false);
                self.redo.push(changes);
                return Ok(self.state());
            }
            Command::Redo { expected_revision } => {
                self.check(expected_revision, false)?;
                let changes = self.redo.pop().ok_or("没有可以重做的体素操作")?;
                self.apply(&changes, true);
                self.undo.push_back(changes);
                return Ok(self.state());
            }
            Command::Begin { expected_revision } => {
                self.check(expected_revision, false)?;
                self.checkpoint = Some((self.world.clone(), self.avatar));
            }
            Command::Step {
                expected_revision,
                input,
                ticks,
            } => {
                self.check(expected_revision, true)?;
                let ticks = ticks.unwrap_or(1);
                if !(1..=MAX_TICKS).contains(&ticks)
                    || input.select.is_some_and(|b| !(1..=BRICK).contains(&b))
                    || input.craft.is_some_and(|b| b != 7 && b != 8)
                    || (input.mine && input.place)
                    || !(-1.0..=1.0).contains(&input.forward)
                    || !(-1.0..=1.0).contains(&input.right)
                    || !input.yaw_delta.is_finite()
                    || !input.pitch_delta.is_finite()
                {
                    return Err(
                        "请检查输入，移动轴应在 -1 到 1 之间，步数 1 到 600，采集和放置需分开执行"
                            .into(),
                    );
                }
                let held = Input {
                    forward: input.forward,
                    right: input.right,
                    sprint: input.sprint,
                    ..Input::default()
                };
                let actions = self.avatar.step_report(&mut self.world, input, 1.0 / 60.);
                for _ in 1..ticks {
                    self.avatar.step(&mut self.world, held, 1.0 / 60.);
                }
                self.revision = next_revision();
                let mut result = self.state();
                result["actions"] = json!(actions);
                result["ticks"] = json!(ticks);
                return Ok(result);
            }
            Command::Reset { expected_revision } => {
                self.check(expected_revision, true)?;
                let (world, avatar) = self.checkpoint.take().ok_or("没有试玩快照")?;
                self.world = world;
                self.avatar = avatar;
            }
        }
        self.revision = next_revision();
        Ok(self.state())
    }
}
