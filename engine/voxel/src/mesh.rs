use crate::{Chunk, World, AIR, CHUNK_SIZE, HEIGHT};

// A one-cell border includes adjacent chunks and air above/below the world.
// Copy contiguous columns once, then use linear offsets for all six sides.
const WIDTH: usize = CHUNK_SIZE as usize + 2;
const DEPTH: usize = HEIGHT as usize + 2;
const STEP: [usize; 3] = [DEPTH, 1, WIDTH * DEPTH];
const FIRST: usize = STEP[0] + STEP[1] + STEP[2];

/// One exposed rectangle. Corners are in world coordinates, counterclockwise
/// as viewed from the outside. Triangulate with [0, 1, 2, 0, 2, 3].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub block: u8,
    pub normal: [f32; 3],
    pub corners: [[f32; 3]; 4],
}

impl World {
    /// Greedily merge exposed, coplanar faces of one material. Read neighboring
    /// chunks for visibility, but emit faces owned only by the requested chunk.
    pub fn mesh(&self, chunk: Chunk) -> Vec<Quad> {
        if self.chunk_revision(chunk) == 0 {
            return Vec::new();
        }
        let start = [chunk[0] * CHUNK_SIZE, 0, chunk[1] * CHUNK_SIZE];
        let size = [CHUNK_SIZE, HEIGHT, CHUNK_SIZE];
        let mut tile = [AIR; WIDTH * WIDTH * DEPTH];
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                if let Some(column) = self.column(start[0] + x as i32 - 1, start[2] + z as i32 - 1)
                {
                    let bottom = x * STEP[0] + z * STEP[2] + 1;
                    tile[bottom..bottom + HEIGHT as usize].copy_from_slice(column);
                }
            }
        }
        let mut quads = Vec::new();
        let mut mask = [0i8; (CHUNK_SIZE * HEIGHT) as usize];
        for d in 0..3 {
            // The cyclic order makes u cross v the positive d axis.
            let u = (d + 1) % 3;
            let v = (d + 2) % 3;
            let stride = size[u] as usize;
            let rows = size[v] as usize;
            for slice in 0..=size[d] {
                let mut plane = start;
                plane[d] += slice;
                let first = FIRST - STEP[d] + slice as usize * STEP[d];
                for j in 0..rows {
                    let row = first + j * STEP[v];
                    for i in 0..stride {
                        let index = row + i * STEP[u];
                        let before = tile[index];
                        let after = tile[index + STEP[d]];
                        mask[j * stride + i] = if after == AIR && slice > 0 {
                            before as i8
                        } else if before == AIR && slice < size[d] {
                            -(after as i8)
                        } else {
                            0
                        };
                    }
                }
                // Signed IDs distinguish opposite faces on the same plane.
                for j in 0..rows {
                    let mut i = 0;
                    while i < stride {
                        let index = j * stride + i;
                        let id = mask[index];
                        if id == 0 {
                            i += 1;
                            continue;
                        }
                        let mut w = 1;
                        while i + w < stride && mask[index + w] == id {
                            w += 1;
                        }
                        let mut h = 1;
                        while j + h < rows {
                            let next = index + h * stride;
                            if !mask[next..next + w].iter().all(|&x| x == id) {
                                break;
                            }
                            mask[next..next + w].fill(0);
                            h += 1;
                        }
                        let mut normal = [0.0; 3];
                        normal[d] = id.signum() as f32;
                        let corner = |x: usize, y: usize| {
                            let mut p = plane.map(|c| c as f32);
                            p[u] += (i + x) as f32;
                            p[v] += (j + y) as f32;
                            p
                        };
                        let mut corners = [corner(0, 0), corner(w, 0), corner(w, h), corner(0, h)];
                        if id < 0 {
                            corners.swap(1, 3);
                        }
                        quads.push(Quad {
                            block: id.unsigned_abs(),
                            normal,
                            corners,
                        });
                        i += w;
                    }
                }
            }
        }
        quads
    }
}
