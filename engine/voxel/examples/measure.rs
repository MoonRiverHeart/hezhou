//! Reproduce with `cargo run --release -p hezhou-voxel --example measure`.
//! Reports CPU times only. No renderer or display is required.
use hezhou_voxel::{Cell, Chunk, Quad, World, AIR, HEIGHT, MAX_XZ, MIN_XZ, TURF};
use serde_json::{json, Value};
use std::hint::black_box;
use std::time::Instant;

const SEED: u32 = 117;
const WARMUP: usize = 16;
const SAMPLES: usize = 200;
const RAYS: usize = 256;

struct CachedMesh {
    chunk: Chunk,
    revision: u64,
    quads: Vec<Quad>,
}

fn build(world: &World) -> Vec<CachedMesh> {
    world
        .chunks()
        .map(|chunk| CachedMesh {
            chunk,
            revision: world.chunk_revision(chunk),
            quads: world.mesh(chunk),
        })
        .collect()
}

fn refresh(world: &World, cache: &mut [CachedMesh]) -> usize {
    let mut rebuilt = 0;
    for entry in cache {
        let revision = world.chunk_revision(entry.chunk);
        if revision != entry.revision {
            entry.quads = world.mesh(entry.chunk);
            entry.revision = revision;
            rebuilt += 1;
        }
    }
    rebuilt
}

/// Nearest-rank percentiles. Keep validation, deallocation of the return
/// value and any formatting outside of the measured interval.
fn measure<T>(operations: usize, mut f: impl FnMut() -> T, validate: impl Fn(&T)) -> Value {
    let mut samples = Vec::with_capacity(SAMPLES);
    for i in 0..WARMUP + SAMPLES {
        let start = Instant::now();
        let result = black_box(f());
        let elapsed = start.elapsed().as_nanos();
        validate(&result);
        if i >= WARMUP {
            samples.push((elapsed / operations as u128) as u64);
        }
    }
    samples.sort_unstable();
    let percentile = |p: usize| samples[(SAMPLES * p).div_ceil(100) - 1];
    json!({"p50_ns": percentile(50), "p95_ns": percentile(95)})
}

fn edits(world: &mut World, cache: &mut [CachedMesh], cell: Cell, expected: usize) -> Value {
    assert_eq!(world.get(cell), TURF);
    let mut block = AIR;
    let mut stats = measure(
        1,
        || {
            let changed = world.set(cell, block);
            block = if block == AIR { TURF } else { AIR };
            (changed, refresh(world, cache))
        },
        |result| assert_eq!(*result, (true, expected)),
    );
    // Every second edit restores the terrain. Check the entire cache, including
    // the chunks we deliberately did not regenerate on each frame.
    assert!(world.data().edits.is_empty());
    for entry in cache {
        assert_eq!(entry.quads, world.mesh(entry.chunk));
    }
    stats["rebuilt_chunks"] = json!(expected);
    stats["cell"] = json!(cell);
    stats
}

fn count_faces(world: &World) -> (usize, usize) {
    let mut solid_blocks = 0;
    let mut exposed_faces = 0;
    for x in MIN_XZ..MAX_XZ {
        for z in MIN_XZ..MAX_XZ {
            for y in 0..HEIGHT {
                let cell = [x, y, z];
                if world.get(cell) == AIR {
                    continue;
                }
                solid_blocks += 1;
                for axis in 0..3 {
                    for sign in [-1, 1] {
                        let mut p = cell;
                        p[axis] += sign;
                        exposed_faces += usize::from(world.get(p) == AIR);
                    }
                }
            }
        }
    }
    (solid_blocks, exposed_faces)
}

fn main() {
    let generation = measure(
        1,
        || World::new(black_box(SEED)),
        |w| assert_eq!(w.seed(), SEED),
    );
    let mut world = World::new(SEED);
    let mut cache = build(&world);
    let (blocks, exposed) = count_faces(&world);
    let quads: usize = cache.iter().map(|e| e.quads.len()).sum();
    let mesh_all = measure(
        1,
        || build(black_box(&world)),
        |meshes| {
            assert_eq!(meshes.iter().map(|e| e.quads.len()).sum::<usize>(), quads);
        },
    );
    let directions: [[f32; 3]; RAYS] = std::array::from_fn(|i| {
        let angle = (i as f32) * std::f32::consts::TAU / RAYS as f32;
        [angle.sin(), -0.35 - (i % 7) as f32 * 0.1, angle.cos()]
    });
    let picks = measure(
        RAYS,
        || {
            directions
                .iter()
                .filter(|&&dir| black_box(world.raycast([0.5, 8.62, 0.5], dir, 6.)).is_some())
                .count()
        },
        |count| assert_eq!(*count, RAYS),
    );
    let clean = measure(
        1,
        || refresh(&world, &mut cache),
        |rebuilt| assert_eq!(*rebuilt, 0),
    );
    let interior = edits(&mut world, &mut cache, [3, 6, 3], 1);
    let edge = edits(&mut world, &mut cache, [0, 6, 3], 2);
    let corner = edits(&mut world, &mut cache, [-1, 6, -1], 3);
    println!(
        "{}",
        json!({
            "seed":SEED, "warmup":WARMUP, "samples":SAMPLES,
            "debug_assertions":cfg!(debug_assertions), "cpu_only":true,
            "chunks":cache.len(), "solid_blocks":blocks,
            "unconditional_cube_faces":blocks * 6,
            "exposed_unit_faces":exposed, "greedy_quads":quads,
            "triangles":quads * 2,
            "generate":generation, "mesh_all":mesh_all,
            "rays_per_sample":RAYS, "per_ray":picks,
            "unchanged_frame":clean, "interior_edit_frame":interior,
            "edge_edit_frame":edge, "corner_edit_frame":corner
        })
    );
}
