use hezhou_voxel::{
    Cell, Edit, World, WorldData, AIR, BRICK, HEIGHT, LEAF, MAX_XZ, MIN_XZ, PLANKS, SOIL, STONE,
    TURF, WOOD,
};
use std::collections::HashSet;

#[test]
fn seeded_hills_keep_a_clear_spawn_including_the_first_interaction() {
    let a = World::new(1);
    let b = World::new(1);
    let c = World::new(2);
    let mut differs = false;
    let mut total = 0;
    for chunk in a.chunks() {
        let faces = a.mesh(chunk);
        total += faces.len();
        assert_eq!(faces, b.mesh(chunk));
        differs |= faces != c.mesh(chunk);
    }
    assert!(differs);
    println!("seed 1: {total} quads across {} chunks", a.chunks().len());
    for seed in [0, 7, 42, u32::MAX] {
        let world = World::new(seed);
        for x in -3..=3 {
            for z in -6..=3 {
                assert_eq!(world.surface(x, z), 6);
                assert_eq!(world.get([x, 6, z]), TURF);
            }
        }
        assert_eq!(world.get([0, 5, -4]), SOIL);
        assert_eq!(world.get([0, 3, -4]), STONE);
        let hit = world
            .raycast([0.5, 8.62, 0.5], [0., -0.4_f32.sin(), -0.4_f32.cos()], 5.)
            .unwrap();
        assert_eq!(hit.cell, [0, 6, -4]);
        assert_eq!(hit.adjacent, [0, 7, -4]);
    }
}

#[test]
fn sparse_edits_round_trip_canonically_across_negative_chunk_coordinates() {
    let mut world = World::new(42);
    let mut reversed = world.clone();
    let edits = [
        ([15, 31, -1], PLANKS),
        ([-16, 0, -17], AIR),
        ([-32, 31, 31], BRICK),
        ([31, 31, -32], LEAF),
        ([0, 6, -4], AIR),
    ];
    for (cell, block) in edits {
        assert!(world.set(cell, block));
        assert_eq!(world.get(cell), block);
        assert!(!world.set(cell, block));
    }
    for (cell, block) in edits.into_iter().rev() {
        assert!(reversed.set(cell, block));
    }
    let bytes = serde_json::to_vec(&world.data()).unwrap();
    assert_eq!(bytes, serde_json::to_vec(&reversed.data()).unwrap());
    let loaded = World::from_data(&serde_json::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(world.data(), loaded.data());
    assert_eq!(loaded.surface(-32, 31), 31);
    for (cell, block) in edits {
        assert_eq!(loaded.get(cell), block);
    }
    assert_eq!(world.data().edits.len(), edits.len());
    assert!(world.set([0, 6, -4], STONE));
    assert!(world.set([0, 6, -4], TURF));
    assert_eq!(world.data().edits.len(), edits.len() - 1);
}

#[test]
fn bad_inputs_are_rejected_without_aliasing_valid_cells() {
    let mut world = World::new(0);
    let invalid = [
        [MIN_XZ - 1, 0, 0],
        [0, -1, 0],
        [0, HEIGHT, 0],
        [0, 0, MAX_XZ],
        [i32::MIN, 0, i32::MAX],
    ];
    for cell in invalid {
        assert!(!world.contains(cell));
        assert!(!world.set(cell, WOOD));
        assert_eq!(world.get(cell), AIR);
        assert!(World::from_data(&WorldData {
            seed: 0,
            edits: vec![Edit { cell, block: STONE }]
        })
        .is_err());
    }
    assert!(!world.set([0, 0, 0], 255));
    assert!(world.data().edits.is_empty());
    let cell = [0, 6, 0];
    let mut data = world.data();
    data.edits.push(Edit { cell, block: TURF });
    assert!(World::from_data(&data).unwrap().data().edits.is_empty());
    data.edits.push(Edit { cell, block: AIR });
    assert!(World::from_data(&data).is_err());
    data.edits = vec![Edit { cell, block: 9 }];
    assert!(World::from_data(&data).is_err());
    assert_eq!(world.chunk_revision([i32::MIN, i32::MAX]), 0);
    assert!(world.mesh([i32::MAX, i32::MIN]).is_empty());
}

#[test]
fn edit_invalidates_exactly_the_visible_chunk_seams_and_clones_can_diverge() {
    let original = World::new(5);
    let mut edited = original.clone();
    let mut other = original.clone();
    let cell = [-1, 31, -16];
    assert!(edited.set(cell, PLANKS));
    assert!(other.set(cell, WOOD));
    let changed: HashSet<_> = edited
        .chunks()
        .filter(|&c| edited.chunk_revision(c) != original.chunk_revision(c))
        .collect();
    assert_eq!(changed, HashSet::from([[-1, -1], [0, -1], [-1, -2]]));
    for chunk in changed {
        assert_ne!(edited.chunk_revision(chunk), other.chunk_revision(chunk));
    }
    let c = [0, -1];
    let seam = edited.chunk_revision(c);
    let own = edited.chunk_revision([-1, -1]);
    assert!(!edited.set(cell, PLANKS));
    assert_eq!(edited.chunk_revision([-1, -1]), own);
    assert!(edited.set(cell, BRICK));
    assert_ne!(edited.chunk_revision([-1, -1]), own);
    assert_eq!(edited.chunk_revision(c), seam);
    assert!(edited.set(cell, AIR));
    assert_ne!(edited.chunk_revision(c), seam);
    assert_eq!(original.data(), edited.data());
}

#[test]
fn dda_clips_to_bounds_and_treats_endpoint_and_plane_hits_consistently() {
    let mut world = World::new(0);
    let cell = [-1, 30, -1];
    assert!(world.set(cell, STONE));
    let hit = world.raycast([-0.5, 40., -0.5], [0., -3., 0.], 9.).unwrap();
    assert_eq!(
        (hit.cell, hit.adjacent, hit.distance),
        (cell, [-1, 31, -1], 9.)
    );
    assert!(world
        .raycast([-0.5, 40., -0.5], [0., -3., 0.], 8.999)
        .is_none());
    let hit = world.raycast([0., 30.5, -0.5], [-1., 0., 0.], 1.).unwrap();
    assert_eq!(
        (hit.cell, hit.adjacent, hit.distance),
        (cell, [0, 30, -1], 0.)
    );
    let hit = world
        .raycast([-0.5, 30.5, -0.5], [0., 0., 1.], 10.)
        .unwrap();
    assert_eq!(hit.adjacent, cell);
    assert!(world.raycast([0., 30.5, -0.5], [1., 0., 0.], 1.).is_none());
    // A line touching only the corner of the two side blocks hits neither.
    assert!(world.set([0, 30, -1], BRICK));
    assert!(world.set([-1, 30, 0], BRICK));
    let hit = world.raycast([1.5, 30.5, 1.5], [-1., 0., -1.], 4.).unwrap();
    assert_eq!(hit.cell, cell);
    let origin = [0., 10., 0.];
    for dir in [[0.; 3], [f32::NAN, -1., 0.], [0., f32::INFINITY, 0.]] {
        assert!(world.raycast(origin, dir, 10.).is_none());
    }
    for reach in [-1., f32::NAN, f32::INFINITY] {
        assert!(world.raycast(origin, [0., -1., 0.], reach).is_none());
    }
    assert!(world.raycast([f32::NAN; 3], [0., -1., 0.], 10.).is_none());
}

#[test]
fn greedy_faces_match_naive_surface_without_seams_or_flipped_winding() {
    let mut world = World::new(12);
    for x in -3..=5 {
        for z in 14..=17 {
            world.set([x, 26, z], if x <= 0 { PLANKS } else { BRICK });
        }
    }
    let mut actual = HashSet::new();
    let mut count = 0;
    for q in world.chunks().flat_map(|c| world.mesh(c)) {
        count += 1;
        let [a, b, c, d] = q.corners.map(|corner| corner.map(|n| n as i32));
        let n = q.normal.map(|n| n as i32);
        let sub = |x: Cell, y: Cell| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
        let u = sub(b, a);
        let v = sub(d, a);
        assert_eq!(u, sub(c, d));
        let w = u.iter().sum::<i32>();
        let h = v.iter().sum::<i32>();
        assert!(w > 0 && h > 0);
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        assert_eq!(cross, n.map(|c| c * w * h));
        for j in 0..h {
            for i in 0..w {
                let cell: Cell =
                    std::array::from_fn(|k| a[k] + i * u[k] / w + j * v[k] / h - n[k].max(0));
                assert_eq!(world.get(cell), q.block);
                let adjacent = std::array::from_fn(|k| cell[k] + n[k]);
                assert_eq!(world.get(adjacent), AIR);
                assert!(actual.insert((cell, n)));
            }
        }
    }
    let total = actual.len();
    for x in MIN_XZ..MAX_XZ {
        for z in MIN_XZ..MAX_XZ {
            for y in 0..HEIGHT {
                let cell = [x, y, z];
                if world.get(cell) == AIR {
                    continue;
                }
                for axis in 0..3 {
                    for delta in [-1, 1] {
                        let mut p = cell;
                        p[axis] += delta;
                        if world.get(p) == AIR {
                            let mut n = [0; 3];
                            n[axis] = delta;
                            assert!(actual.remove(&(cell, n)), "missing {cell:?}, {n:?}");
                        }
                    }
                }
            }
        }
    }
    assert!(actual.is_empty());
    println!("{total} visible unit faces merged to {count} quads");
    assert!(count < total / 2);
}

#[test]
fn seed_117_remains_compatible_with_saved_template_edits() {
    // A generator change alters the base beneath every saved sparse edit.
    // Preserve this version for existing saves before introducing a new one.
    let world = World::new(117);
    let mut digest = 0xcbf29ce484222325u64;
    for x in MIN_XZ..MAX_XZ {
        for z in MIN_XZ..MAX_XZ {
            for y in 0..HEIGHT {
                digest = (digest ^ u64::from(world.get([x, y, z]))).wrapping_mul(0x100000001b3);
            }
        }
    }
    assert_eq!(digest, 0xe9a94bb0c3d81031);
}

#[test]
fn extreme_finite_rays_have_bounded_traversal_and_finite_hits() {
    let world = World::new(117);
    for magnitude in [f32::from_bits(1), f32::MIN_POSITIVE, 1., f32::MAX] {
        let hit = world
            .raycast([0.5, 10., -3.5], [0., -magnitude, 0.], f32::MAX)
            .unwrap();
        assert_eq!(hit.cell, [0, 6, -4]);
        assert_eq!(hit.distance, 3.);
    }
    for n in [f32::MIN, f32::MAX, 1.0e12, -1.0e12] {
        for dir in [[n, 0., 0.], [-n, 0., 0.], [-n, f32::MIN_POSITIVE, 0.]] {
            if let Some(hit) = world.raycast([n, 3.5, 1.], dir, f32::MAX) {
                assert!(hit.distance.is_finite() && hit.distance >= 0.);
                assert!(world.contains(hit.cell));
            }
        }
    }
}
