use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub type Cell = [i32; 3];
pub type Chunk = [i32; 2];

pub const CHUNK_SIZE: i32 = 16;
pub const HEIGHT: i32 = 32;
pub const MIN_XZ: i32 = -32;
/// Exclusive upper bound on both horizontal axes.
pub const MAX_XZ: i32 = 32;
const MIN_CHUNK: i32 = MIN_XZ / CHUNK_SIZE;
const MAX_CHUNK: i32 = MAX_XZ / CHUNK_SIZE;
const ROW: i32 = MAX_CHUNK - MIN_CHUNK;
const CHUNK_COUNT: usize = (ROW * ROW) as usize;
const CHUNK_VOLUME: usize = (CHUNK_SIZE * CHUNK_SIZE * HEIGHT) as usize;

pub const AIR: u8 = 0;
pub const TURF: u8 = 1;
pub const SOIL: u8 = 2;
pub const STONE: u8 = 3;
pub const WOOD: u8 = 4;
pub const LEAF: u8 = 5;
pub const SAND: u8 = 6;
pub const PLANKS: u8 = 7;
pub const BRICK: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    pub cell: Cell,
    pub block: u8,
}

/// The terrain function and block IDs form part of the save format.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldData {
    pub seed: u32,
    #[serde(default)]
    pub edits: Vec<Edit>,
}

// Tokens are shared across worlds and retained on clone until a chunk changes.
// No renderer state or consumer-specific dirty bit is needed inside the world.
fn new_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug)]
pub struct World {
    seed: u32,
    // Dense, chunk-major storage. Columns run contiguously within a chunk.
    blocks: Vec<u8>,
    // Keep the original block only at changed cells so restoring it erases the edit.
    originals: BTreeMap<Cell, u8>,
    revisions: [u64; CHUNK_COUNT],
}

fn chunk_index([x, z]: Chunk) -> Option<usize> {
    if !(MIN_CHUNK..MAX_CHUNK).contains(&x) || !(MIN_CHUNK..MAX_CHUNK).contains(&z) {
        return None;
    }
    Some(((z - MIN_CHUNK) * ROW + x - MIN_CHUNK) as usize)
}

fn cell_index([x, y, z]: Cell) -> Option<usize> {
    if !(0..HEIGHT).contains(&y) {
        return None;
    }
    let chunk = chunk_index([x.div_euclid(CHUNK_SIZE), z.div_euclid(CHUNK_SIZE)])?;
    let column = z.rem_euclid(CHUNK_SIZE) * CHUNK_SIZE + x.rem_euclid(CHUNK_SIZE);
    Some(chunk * CHUNK_VOLUME + (column * HEIGHT + y) as usize)
}

impl World {
    pub fn new(seed: u32) -> Self {
        let mut world = Self {
            seed,
            blocks: vec![AIR; CHUNK_COUNT * CHUNK_VOLUME],
            originals: BTreeMap::new(),
            revisions: std::array::from_fn(|_| new_revision()),
        };
        world.generate();
        world
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn contains(&self, cell: Cell) -> bool {
        cell_index(cell).is_some()
    }

    /// Outside the world is empty for visibility. Use [Self::contains] for edits.
    pub fn get(&self, cell: Cell) -> u8 {
        cell_index(cell).map_or(AIR, |i| self.blocks[i])
    }

    pub(crate) fn column(&self, x: i32, z: i32) -> Option<&[u8]> {
        let start = cell_index([x, 0, z])?;
        Some(&self.blocks[start..start + HEIGHT as usize])
    }

    /// Highest occupied cell, or -1 for an empty or out-of-range column.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        self.column(x, z)
            .and_then(|column| column.iter().rposition(|&block| block != AIR))
            .map_or(-1, |y| y as i32)
    }

    pub fn chunks(&self) -> impl ExactSizeIterator<Item = Chunk> {
        (0..CHUNK_COUNT).map(|i| [i as i32 % ROW + MIN_CHUNK, i as i32 / ROW + MIN_CHUNK])
    }

    /// A renderer may reuse a cached mesh while this token matches. Zero means
    /// the requested chunk is outside the world.
    pub fn chunk_revision(&self, chunk: Chunk) -> u64 {
        chunk_index(chunk).map_or(0, |i| self.revisions[i])
    }

    /// Returns true only when a valid block actually changes.
    pub fn set(&mut self, cell: Cell, block: u8) -> bool {
        let Some(index) = cell_index(cell) else {
            return false;
        };
        let old = self.blocks[index];
        if block > BRICK || old == block {
            return false;
        }
        self.blocks[index] = block;
        if self.originals.get(&cell) == Some(&block) {
            self.originals.remove(&cell);
        } else {
            self.originals.entry(cell).or_insert(old);
        }
        let [x, _, z] = cell;
        let cx = x.div_euclid(CHUNK_SIZE);
        let cz = z.div_euclid(CHUNK_SIZE);
        self.revisions[index / CHUNK_VOLUME] = new_revision();
        // Across a seam only a change to occupancy can reveal or hide a face.
        if old == AIR || block == AIR {
            for [nx, nz] in [[x - 1, z], [x + 1, z], [x, z - 1], [x, z + 1]] {
                let chunk = [nx.div_euclid(CHUNK_SIZE), nz.div_euclid(CHUNK_SIZE)];
                if chunk != [cx, cz] {
                    if let Some(i) = chunk_index(chunk) {
                        self.revisions[i] = new_revision();
                    }
                }
            }
        }
        true
    }

    pub fn data(&self) -> WorldData {
        WorldData {
            seed: self.seed,
            edits: self
                .originals
                .keys()
                .map(|&cell| Edit {
                    cell,
                    block: self.get(cell),
                })
                .collect(),
        }
    }

    pub fn from_data(data: &WorldData) -> Result<Self, String> {
        if data.edits.len() > CHUNK_VOLUME * CHUNK_COUNT {
            return Err("too many voxel edits".into());
        }
        let mut world = Self::new(data.seed);
        for edit in &data.edits {
            let Some(index) = cell_index(edit.cell).filter(|_| edit.block <= BRICK) else {
                return Err(format!("invalid voxel edit {edit:?}"));
            };
            // No meshes exist yet. Apply the entire save without per-edit
            // invalidation and reject duplicate entries even for a no-op.
            if world
                .originals
                .insert(edit.cell, world.blocks[index])
                .is_some()
            {
                return Err(format!("duplicate voxel edit at {:?}", edit.cell));
            }
            world.blocks[index] = edit.block;
        }
        world
            .originals
            .retain(|&cell, original| world.blocks[cell_index(cell).unwrap()] != *original);
        Ok(world)
    }

    fn generate(&mut self) {
        for z in MIN_XZ..MAX_XZ {
            for x in MIN_XZ..MAX_XZ {
                let y = terrain_height(self.seed, x, z);
                let start = cell_index([x, 0, z]).unwrap();
                let column = &mut self.blocks[start..=start + y as usize];
                column.fill(STONE);
                if y <= 4 {
                    column[y as usize - 1..].fill(SAND);
                } else if y < 13 {
                    column[y as usize - 2..].fill(SOIL);
                    column[y as usize] = TURF;
                }
            }
        }
        // Pick one candidate per grove. Inset the crowns at the map edge and
        // keep the player's clearing free of branches across all seeds.
        for gz in -4..4 {
            for gx in -4..4 {
                let bits = hash(self.seed ^ 0x91b5_21cd, gx, gz);
                if bits & 3 == 0 {
                    continue;
                }
                let x = 8 * gx + 2 + (bits >> 2 & 3) as i32;
                let z = 8 * gz + 2 + (bits >> 4 & 3) as i32;
                if x.abs() <= 5 && (-8..=5).contains(&z) {
                    continue;
                }
                let y = self.surface(x, z);
                if self.get([x, y, z]) != TURF {
                    continue;
                }
                let crown = y + 4 + (bits >> 6 & 1) as i32;
                for h in y + 1..=crown {
                    self.blocks[cell_index([x, h, z]).unwrap()] = WOOD;
                }
                for (level, radius) in [(crown - 1, 2), (crown, 2), (crown + 1, 1)] {
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            if dx * dx + dz * dz > radius * radius + 1 {
                                continue;
                            }
                            let i = cell_index([x + dx, level, z + dz]).unwrap();
                            if self.blocks[i] == AIR {
                                self.blocks[i] = LEAF;
                            }
                        }
                    }
                }
            }
        }
    }
}

// Integer hash and fixed point interpolation keep seeded worlds identical on
// supported targets, including the exact border between two terrain levels.
fn hash(seed: u32, x: i32, z: i32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9e37_79b9) ^ (z as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

fn noise(seed: u32, x: i32, z: i32, step: i32) -> i32 {
    let sample =
        |dx, dz| (hash(seed, x.div_euclid(step) + dx, z.div_euclid(step) + dz) >> 24) as i32;
    let blend = |a, b, offset: i32| {
        let t = offset.rem_euclid(step) * 256 / step;
        let smooth = t * t * (768 - 2 * t) / 65536;
        a + (b - a) * smooth / 256
    };
    let row = |dz| blend(sample(0, dz), sample(1, dz), x);
    blend(row(0), row(1), z)
}

fn terrain_height(seed: u32, x: i32, z: i32) -> i32 {
    let large = noise(seed, x, z, 16);
    let detail = noise(seed ^ 0xb889_ca47, x, z, 6);
    let height = 2 + (11 * large + 3 * detail) / 256;
    let distance = (x.abs() - 3).max(z - 3).max(-6 - z).clamp(0, 8);
    6 + (height - 6) * distance / 8
}
