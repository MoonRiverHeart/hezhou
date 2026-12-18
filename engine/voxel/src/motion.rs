//! First-person block interaction shared by play, authoring and command replay.
//! Positions refer to the centre of the feet. One cell is one metre.

use crate::{Hit, World, AIR, BRICK, HEIGHT, MAX_XZ, MIN_XZ, PLANKS, SAND, STONE, TURF, WOOD};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const REACH: f32 = 6.0;
const BODY_MIN: [f32; 3] = [-0.30, 0.0, -0.30];
const BODY_MAX: [f32; 3] = [0.30, 1.80, 0.30];
const EPSILON: f32 = 0.0001;
const JUMP: f32 = 7.6;
const FALL_LIMIT: f32 = 25.0;

/// Action buttons are edges. Look deltas are radians, independent of frame time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub forward: f32,
    pub right: f32,
    pub yaw_delta: f32,
    pub pitch_delta: f32,
    pub sprint: bool,
    pub jump: bool,
    pub mine: bool,
    pub place: bool,
    pub select: Option<u8>,
    pub craft: Option<u8>,
    pub respawn: bool,
}

/// Material ID, output count and (material ID, cost) pairs. Discovery tools
/// and live crafting both read the same recipe list.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Recipe {
    pub block: u8,
    pub count: u16,
    pub cost: &'static [(u8, u16)],
}

pub const RECIPES: &[Recipe] = &[
    Recipe {
        block: PLANKS,
        count: 4,
        cost: &[(WOOD, 1)],
    },
    Recipe {
        block: BRICK,
        count: 3,
        cost: &[(STONE, 2), (SAND, 1)],
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionError {
    NoTarget,
    OutOfBounds,
    Occupied,
    BodyOverlap,
    InventoryFull,
    EmptySlot,
    InvalidBlock,
    InvalidRecipe,
    InsufficientItems,
    NotGrounded,
    ConflictingActions,
    InvalidState,
}

/// Reports edges only. A rejected action never prevents the rest of the
/// movement tick from advancing. Successful block edits include the changed cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct StepOutcome {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine_error: Option<ActionError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_error: Option<ActionError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<[i32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jump: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jump_error: Option<ActionError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft_error: Option<ActionError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub respawn: Option<bool>,
}

/// Inventory indices and selection use block IDs. Slot zero (air) is reserved.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Avatar {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub grounded: bool,
    pub velocity_y: f32,
    pub inventory: [u16; 9],
    pub selected: u8,
}

impl Avatar {
    pub fn spawn(world: &World) -> Self {
        let [x, z] = if world.surface(0, 0) >= 0 {
            [0, 0]
        } else {
            // A saved game may have a shaft through the original spawn column.
            (MIN_XZ..MAX_XZ)
                .flat_map(|x| (MIN_XZ..MAX_XZ).map(move |z| [x, z]))
                .filter(|&[x, z]| world.surface(x, z) >= 0)
                .min_by_key(|&[x, z]| x * x + z * z)
                .unwrap_or([0, 0])
        };
        let y = world.surface(x, z) + 1;
        Self {
            position: [x as f32 + 0.5, y as f32, z as f32 + 0.5],
            yaw: 0.0,
            pitch: -0.4,
            grounded: y > 0,
            velocity_y: 0.0,
            inventory: [0, 12, 4, 4, 4, 2, 2, 0, 0],
            selected: TURF,
        }
    }

    /// Preserve carried items so falling or resetting cannot duplicate starter items.
    pub fn respawn(&mut self, world: &World) {
        let mut fresh = Self::spawn(world);
        fresh.inventory = self.inventory;
        fresh.inventory[0] = 0;
        if (TURF..=BRICK).contains(&self.selected) {
            fresh.selected = self.selected;
        }
        *self = fresh;
    }

    pub fn is_valid(&self, world: &World) -> bool {
        let [x, y, z] = self.position;
        let horizontal = MIN_XZ as f32..MAX_XZ as f32;
        horizontal.contains(&x)
            && horizontal.contains(&z)
            && (0.0..=HEIGHT as f32 + 2.0).contains(&y)
            && self.yaw.is_finite()
            && self.pitch.abs() <= FRAC_PI_2
            && (-FALL_LIMIT..=JUMP).contains(&self.velocity_y)
            && (TURF..=BRICK).contains(&self.selected)
            && self.inventory[0] == 0
            && !collides(world, self.position)
    }

    pub fn eye(&self) -> [f32; 3] {
        let [x, y, z] = self.position;
        [x, y + 1.62, z]
    }

    /// Same convention as the player camera. Positive pitch looks up.
    pub fn direction(&self) -> [f32; 3] {
        let (sin, cos) = self.yaw.sin_cos();
        let (up, flat) = self.pitch.sin_cos();
        [sin * flat, up, -cos * flat]
    }

    pub fn target(&self, world: &World) -> Option<Hit> {
        world.raycast(self.eye(), self.direction(), REACH)
    }

    pub fn intersects_body(&self, cell: [i32; 3]) -> bool {
        let (lo, hi) = occupied(self.position);
        (0..3).all(|axis| (lo[axis]..=hi[axis]).contains(&cell[axis]))
    }

    /// A full stack prevents mining instead of destroying the drop.
    pub fn mine(&mut self, world: &mut World) -> bool {
        self.try_mine(world).is_ok()
    }

    fn try_mine(&mut self, world: &mut World) -> Result<[i32; 3], ActionError> {
        let cell = self.target(world).ok_or(ActionError::NoTarget)?.cell;
        let slot = &mut self.inventory[world.get(cell) as usize];
        if *slot == u16::MAX {
            return Err(ActionError::InventoryFull);
        }
        if !world.set(cell, AIR) {
            return Err(ActionError::NoTarget);
        }
        *slot += 1;
        self.grounded = self.velocity_y <= 0.0 && self.supported(world);
        Ok(cell)
    }

    pub fn place(&mut self, world: &mut World) -> bool {
        self.try_place(world).is_ok()
    }

    fn try_place(&mut self, world: &mut World) -> Result<[i32; 3], ActionError> {
        let cell = self.target(world).ok_or(ActionError::NoTarget)?.adjacent;
        if !world.contains(cell) {
            return Err(ActionError::OutOfBounds);
        }
        if world.get(cell) != AIR {
            return Err(ActionError::Occupied);
        }
        if self.intersects_body(cell) {
            return Err(ActionError::BodyOverlap);
        }
        let slot = self
            .inventory
            .get_mut(self.selected as usize)
            .ok_or(ActionError::InvalidBlock)?;
        if *slot == 0 {
            return Err(ActionError::EmptySlot);
        }
        if !world.set(cell, self.selected) {
            return Err(ActionError::InvalidBlock);
        }
        *slot -= 1;
        Ok(cell)
    }

    /// Check all costs and output capacity before committing a recipe.
    pub fn craft(&mut self, block: u8) -> bool {
        self.try_craft(block).is_ok()
    }

    fn try_craft(&mut self, block: u8) -> Result<(), ActionError> {
        let recipe = RECIPES
            .iter()
            .find(|r| r.block == block)
            .ok_or(ActionError::InvalidRecipe)?;
        let total = self.inventory[block as usize]
            .checked_add(recipe.count)
            .ok_or(ActionError::InventoryFull)?;
        if recipe
            .cost
            .iter()
            .any(|&(id, count)| self.inventory[id as usize] < count)
        {
            return Err(ActionError::InsufficientItems);
        }
        for &(id, count) in recipe.cost {
            self.inventory[id as usize] -= count;
        }
        self.inventory[block as usize] = total;
        self.selected = block;
        Ok(())
    }

    /// Apply action edges once, then substep only the movement. A zero-time
    /// command can still rotate, select, mine or build in the editor.
    pub fn step(&mut self, world: &mut World, input: Input, dt: f32) {
        self.step_report(world, input, dt);
    }

    pub fn step_report(&mut self, world: &mut World, input: Input, dt: f32) -> StepOutcome {
        let mut result = StepOutcome::default();
        if input.respawn || !self.is_valid(world) {
            self.respawn(world);
            let reason = if input.respawn {
                ActionError::ConflictingActions
            } else {
                ActionError::InvalidState
            };
            return StepOutcome {
                respawn: Some(true),
                mine: input.mine.then_some(false),
                mine_error: input.mine.then_some(reason),
                place: input.place.then_some(false),
                place_error: input.place.then_some(reason),
                craft: input.craft.map(|_| false),
                craft_error: input.craft.map(|_| reason),
                jump: input.jump.then_some(false),
                jump_error: input.jump.then_some(reason),
                ..StepOutcome::default()
            };
        }
        if input.yaw_delta.is_finite() && input.yaw_delta != 0.0 {
            self.yaw = (self.yaw % TAU + input.yaw_delta % TAU + PI).rem_euclid(TAU) - PI;
        }
        if input.pitch_delta.is_finite() {
            self.pitch = (self.pitch + input.pitch_delta).clamp(-FRAC_PI_2, FRAC_PI_2);
        }
        if let Some(block) = input.craft {
            result.craft_error = self.try_craft(block).err();
            result.craft = Some(result.craft_error.is_none());
        }
        if let Some(id @ TURF..=BRICK) = input.select {
            self.selected = id;
        }
        if input.mine && input.place {
            result.mine = Some(false);
            result.place = Some(false);
            result.mine_error = Some(ActionError::ConflictingActions);
            result.place_error = Some(ActionError::ConflictingActions);
        } else if input.mine {
            let edit = self.try_mine(world);
            result.mine = Some(edit.is_ok());
            result.mine_error = edit.err();
            result.cell = edit.ok();
        } else if input.place {
            let edit = self.try_place(world);
            result.place = Some(edit.is_ok());
            result.place_error = edit.err();
            result.cell = edit.ok();
        }
        self.grounded = self.velocity_y <= 0.0 && self.supported(world);
        if input.jump {
            result.jump = Some(self.grounded);
            result.jump_error = (!self.grounded).then_some(ActionError::NotGrounded);
        }
        if self.grounded {
            self.velocity_y = if input.jump { JUMP } else { 0.0 };
            self.grounded = !input.jump;
        }
        if !dt.is_finite() || dt <= 0.0 {
            return result;
        }
        let dt = dt.min(0.25);
        let steps = (dt * 120.0).ceil() as u32;
        let h = dt / steps as f32;
        let axis = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let (f, r) = (axis(input.forward), axis(input.right));
        let speed = if input.sprint { 7.0 } else { 4.0 };
        let distance = speed * h / f.hypot(r).max(1.0);
        let (sin, cos) = self.yaw.sin_cos();
        let dx = distance * (f * sin + r * cos);
        let dz = distance * (r * sin - f * cos);
        for _ in 0..steps {
            self.move_axis(world, 0, dx);
            self.move_axis(world, 2, dz);
            if self.grounded && self.supported(world) {
                continue;
            }
            self.velocity_y = (self.velocity_y - 22.0 * h).max(-FALL_LIMIT);
            let hit = self.move_axis(world, 1, self.velocity_y * h);
            self.grounded = hit && self.velocity_y < 0.0;
            if hit {
                self.velocity_y = 0.0;
            }
            if self.position[1] < 0.0 {
                self.respawn(world);
                result.respawn = Some(true);
                break;
            }
        }
        result
    }

    fn supported(&self, world: &World) -> bool {
        let mut probe = self.position;
        probe[1] -= EPSILON * 2.0;
        collides(world, probe)
    }

    /// At 120 Hz the fastest step is 25/120 cells. Only the leading face
    /// can enter a new cell, so snap to that face and slide on other axes.
    fn move_axis(&mut self, world: &World, axis: usize, delta: f32) -> bool {
        if delta == 0.0 {
            return false;
        }
        self.position[axis] += delta;
        if !collides(world, self.position) {
            return false;
        }
        let (lo, hi) = occupied(self.position);
        self.position[axis] = if delta > 0.0 {
            hi[axis] as f32 - BODY_MAX[axis]
        } else {
            (lo[axis] + 1) as f32 - BODY_MIN[axis]
        };
        true
    }
}

// Use a half-open AABB. A face touching the ground or a wall is allowed.
fn occupied(position: [f32; 3]) -> ([i32; 3], [i32; 3]) {
    let lo = std::array::from_fn(|i| (position[i] + BODY_MIN[i] + EPSILON).floor() as i32);
    let hi = std::array::from_fn(|i| (position[i] + BODY_MAX[i] - EPSILON).floor() as i32);
    (lo, hi)
}

fn collides(world: &World, position: [f32; 3]) -> bool {
    let (lo, hi) = occupied(position);
    if lo[0] < MIN_XZ || hi[0] >= MAX_XZ || lo[2] < MIN_XZ || hi[2] >= MAX_XZ {
        return true;
    }
    for x in lo[0]..=hi[0] {
        for z in lo[2]..=hi[2] {
            for y in lo[1].max(0)..=hi[1].min(HEIGHT - 1) {
                if world.get([x, y, z]) != AIR {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> (World, Avatar) {
        let world = World::new(42);
        let avatar = Avatar::spawn(&world);
        assert!(avatar.is_valid(&world));
        (world, avatar)
    }

    #[test]
    fn mining_and_replacing_the_target_preserves_material_and_save_data() {
        let (mut world, mut avatar) = scene();
        let hit = avatar.target(&world).unwrap();
        assert_eq!(hit.cell, [0, 6, -4]);
        assert_eq!(hit.adjacent, [0, 7, -4]);
        let old = avatar.inventory;
        avatar.step(
            &mut world,
            Input {
                mine: true,
                ..Input::default()
            },
            0.25,
        );
        assert_eq!(world.data().edits.len(), 1);
        assert_eq!(world.get(hit.cell), AIR);
        assert_eq!(avatar.inventory[1], old[1] + 1);
        assert!(avatar.place(&mut world));
        assert_eq!(world.get(hit.cell), TURF);
        assert!(world.data().edits.is_empty());
        assert_eq!(avatar.inventory, old);
    }

    #[test]
    fn placement_rejects_head_feet_out_of_reach_and_empty_slot() {
        let (mut world, mut avatar) = scene();
        assert!(!avatar.intersects_body([0, 6, 0]));
        assert!(avatar.intersects_body([0, 7, 0]));
        assert!(avatar.intersects_body([0, 8, 0]));
        assert!(!avatar.intersects_body([0, 9, 0]));
        avatar.pitch = -FRAC_PI_2;
        assert!(!avatar.place(&mut world));
        avatar.pitch = 0.0;
        world.set([0, 8, -7], WOOD);
        assert!(avatar.target(&world).is_none());
        assert!(!avatar.mine(&mut world));
        assert!(!avatar.place(&mut world));
        world.set([0, 8, -1], WOOD);
        assert!(!avatar.place(&mut world));
        assert_eq!(avatar.inventory[1], 12);
        avatar.inventory[WOOD as usize] = u16::MAX;
        assert!(!avatar.mine(&mut world));
        assert_eq!(world.get([0, 8, -1]), WOOD);
        world.set([0, 8, -1], AIR);
        avatar.pitch = -0.4;
        avatar.selected = BRICK;
        assert!(!avatar.place(&mut world));
        assert_eq!(world.get([0, 7, -4]), AIR);
    }

    #[test]
    fn craft_checks_all_inputs_and_output_capacity_before_spending() {
        let (mut world, mut avatar) = scene();
        assert!(avatar.craft(PLANKS));
        assert_eq!(avatar.selected, PLANKS);
        assert!(avatar.place(&mut world));
        assert_eq!(world.get([0, 7, -4]), PLANKS);
        assert!(avatar.craft(BRICK));
        assert_eq!(avatar.inventory, [0, 12, 4, 2, 3, 2, 1, 3, 3]);
        avatar.inventory[SAND as usize] = 0;
        avatar.inventory[PLANKS as usize] = u16::MAX - 3;
        let before = avatar;
        assert!(!avatar.craft(0));
        assert!(!avatar.craft(255));
        assert!(!avatar.craft(BRICK));
        assert!(!avatar.craft(PLANKS));
        assert_eq!(avatar, before);
    }

    #[test]
    fn sprint_stops_at_a_wall_and_slides_without_tunnelling() {
        let (mut world, mut avatar) = scene();
        for x in -3..=3 {
            world.set([x, 7, -2], STONE);
        }
        let mut input = Input {
            forward: 1.0,
            sprint: true,
            ..Input::default()
        };
        avatar.step(&mut world, input, 1.0);
        assert!((avatar.position[2] + 0.7).abs() < EPSILON);
        input.right = 1.0;
        avatar.step(&mut world, input, 0.2);
        assert!((avatar.position[2] + 0.7).abs() < EPSILON);
        assert!(avatar.position[0] > 1.4 && avatar.position[0] < 1.5);
        assert!(avatar.is_valid(&world));
    }

    #[test]
    fn jump_clears_one_block_and_cannot_repeat_in_the_air() {
        let (mut world, mut avatar) = scene();
        world.set([0, 7, -2], STONE);
        let input = Input {
            forward: 1.0,
            jump: true,
            ..Input::default()
        };
        avatar.step(&mut world, input, 0.25);
        assert!(!avatar.grounded);
        assert!(avatar.position[1] > 8.0);
        avatar.step(&mut world, input, 0.25);
        assert!(avatar.velocity_y < 0.0);
        avatar.step(&mut world, Input::default(), 0.25);
        assert!(avatar.grounded);
        assert_eq!(avatar.position[1], 8.0);
        assert!(avatar.is_valid(&world));
    }

    #[test]
    fn ceiling_blocks_jump_and_removing_the_floor_starts_a_fall() {
        let (mut world, mut avatar) = scene();
        world.set([0, 9, 0], STONE);
        avatar.step(
            &mut world,
            Input {
                jump: true,
                ..Input::default()
            },
            0.04,
        );
        assert!(avatar.position[1] <= 7.2 + EPSILON && avatar.velocity_y <= 0.0);
        avatar.step(&mut world, Input::default(), 0.2);
        assert!(avatar.grounded);
        avatar.pitch = -FRAC_PI_2;
        assert!(avatar.mine(&mut world));
        assert!(!avatar.grounded);
        avatar.step(&mut world, Input::default(), 0.25);
        avatar.step(&mut world, Input::default(), 0.25);
        assert!(avatar.grounded);
        assert_eq!(avatar.position[1], 6.0);
    }

    #[test]
    fn hollow_spawn_recovers_without_restocking_the_inventory() {
        let (mut world, mut avatar) = scene();
        for y in 0..=6 {
            world.set([0, y, 0], AIR);
        }
        avatar.inventory[STONE as usize] = 0;
        for _ in 0..5 {
            avatar.step(&mut world, Input::default(), 0.25);
        }
        assert!(avatar.is_valid(&world));
        assert!(avatar.grounded);
        assert_ne!(avatar.position, [0.5, 7.0, 0.5]);
        assert_eq!(avatar.inventory[STONE as usize], 0);
    }

    #[test]
    fn commands_are_strict_and_replay_after_saving_in_midair() {
        let (mut world, mut avatar) = scene();
        assert!(serde_json::from_str::<Input>(r#"{"mnie":true}"#).is_err());
        let input: Input = serde_json::from_str(r#"{"jump":true,"forward":1}"#).unwrap();
        avatar.step(&mut world, input, 0.1);
        let mut copy: Avatar =
            serde_json::from_slice(&serde_json::to_vec(&avatar).unwrap()).unwrap();
        let mut restored = World::from_data(&world.data()).unwrap();
        for _ in 0..12 {
            avatar.step(&mut world, Input::default(), 0.06);
            copy.step(&mut restored, Input::default(), 0.06);
            assert_eq!(avatar, copy);
        }
        assert!(copy.grounded);
    }

    #[test]
    fn invalid_time_and_inputs_do_not_poison_camera_or_break_the_world_bounds() {
        let (mut world, mut avatar) = scene();
        let input = Input {
            forward: f32::NAN,
            right: 1.0,
            yaw_delta: f32::INFINITY,
            pitch_delta: f32::NAN,
            select: Some(250),
            ..Input::default()
        };
        let before = avatar;
        avatar.step(&mut world, input, f32::NAN);
        assert_eq!(avatar, before);
        avatar.step(&mut world, input, f32::MAX);
        assert!((avatar.position[0] - 1.5).abs() < EPSILON);
        avatar.position = [MAX_XZ as f32 - 0.5, HEIGHT as f32, 0.5];
        avatar.step(&mut world, input, 0.25);
        assert!((avatar.position[0] - (MAX_XZ as f32 - 0.3)).abs() < EPSILON);
        assert!(avatar.is_valid(&world));
    }

    #[test]
    fn action_reports_describe_changes_and_rejections_without_replaying() {
        use serde_json::{json, to_value};
        let (mut world, mut avatar) = scene();
        let mine = Input {
            mine: true,
            ..Input::default()
        };
        let report = avatar.step_report(&mut world, mine, 0.);
        assert_eq!(
            to_value(report).unwrap(),
            json!({"mine":true, "cell":[0,6,-4]})
        );
        let place = Input {
            place: true,
            ..Input::default()
        };
        let report = avatar.step_report(&mut world, place, 0.);
        assert_eq!(
            to_value(report).unwrap(),
            json!({"place":true, "cell":[0,6,-4]})
        );

        avatar.pitch = -FRAC_PI_2;
        avatar.inventory[WOOD as usize] = 0;
        let old = avatar;
        let report = avatar.step_report(
            &mut world,
            Input {
                craft: Some(PLANKS),
                ..place
            },
            0.,
        );
        assert_eq!(
            to_value(report).unwrap(),
            json!({
                "place":false,"place_error":"body_overlap",
                "craft":false,"craft_error":"insufficient_items"
            })
        );
        assert_eq!(avatar, old);
        assert!(world.data().edits.is_empty());

        let jump = Input {
            jump: true,
            ..Input::default()
        };
        let first = avatar.step_report(&mut world, jump, 0.01);
        let second = avatar.step_report(&mut world, jump, 0.01);
        assert_eq!(to_value(first).unwrap(), json!({"jump":true}));
        assert_eq!(
            to_value(second).unwrap(),
            json!({"jump":false,"jump_error":"not_grounded"})
        );
        assert_eq!(
            to_value(avatar.step_report(&mut world, Input::default(), 0.01)).unwrap(),
            json!({})
        );
    }

    #[test]
    fn mixed_actions_across_chunk_edges_never_embed_the_body() {
        let (mut world, mut avatar) = scene();
        let mut state = 42u32;
        for _ in 0..1200 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let input = Input {
                forward: 1.0,
                right: if state & 1 == 0 { 0.5 } else { -0.5 },
                jump: state & 7 == 0,
                sprint: true,
                yaw_delta: (state >> 24) as f32 * 0.002 - 0.25,
                mine: state & 4 == 0,
                place: state & 7 == 4,
                ..Input::default()
            };
            avatar.step(&mut world, input, 0.1);
            assert!(avatar.is_valid(&world), "{avatar:?}");
        }
    }
}
