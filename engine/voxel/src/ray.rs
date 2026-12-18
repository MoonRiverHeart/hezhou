use crate::{Cell, World, AIR, HEIGHT, MAX_XZ, MIN_XZ};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub cell: Cell,
    /// Cell on the other side of the entry face. Equals cell when the ray
    /// started strictly inside a solid, where no entry face was crossed.
    pub adjacent: Cell,
    pub distance: f32,
}

impl World {
    /// Clip to the world bounds and visit cells in ray order using 3D DDA.
    /// Direction need not be normalized. Reach and distance are in world units.
    pub fn raycast(&self, origin: [f32; 3], dir: [f32; 3], reach: f32) -> Option<Hit> {
        if !reach.is_finite() || reach < 0.0 || !origin.iter().all(|x| x.is_finite()) {
            return None;
        }
        let o = origin.map(f64::from);
        let d = dir.map(f64::from);
        let length = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length == 0.0 || !length.is_finite() {
            return None;
        }
        let d = d.map(|v| v / length);
        let step = d.map(|v| if v == 0.0 { 0 } else { v.signum() as i32 });
        let lo = [MIN_XZ, 0, MIN_XZ];
        let hi = [MAX_XZ, HEIGHT, MAX_XZ];
        let mut t = 0.0f64;
        let mut exit = f64::INFINITY;
        let mut entered = None;
        for k in 0..3 {
            if step[k] == 0 {
                if !(lo[k] as f64..hi[k] as f64).contains(&o[k]) {
                    return None;
                }
                continue;
            }
            let a = (lo[k] as f64 - o[k]) / d[k];
            let b = (hi[k] as f64 - o[k]) / d[k];
            if a.min(b) > t {
                t = a.min(b);
                entered = Some(k);
            }
            exit = exit.min(a.max(b));
        }
        if t >= exit || t > reach as f64 {
            return None;
        }

        let mut cell = [0; 3];
        let mut next = [f64::INFINITY; 3];
        for k in 0..3 {
            let p = (o[k] + t * d[k]).clamp(lo[k] as f64, hi[k] as f64);
            // At a boundary the ray immediately occupies the cell ahead.
            cell[k] = if step[k] < 0 {
                p.ceil() as i32 - 1
            } else {
                p.floor() as i32
            }
            .clamp(lo[k], hi[k] - 1);
            if step[k] != 0 {
                if entered.is_none() && p.fract() == 0.0 {
                    entered = Some(k);
                }
                let far = cell[k] + i32::from(step[k] > 0);
                next[k] = (far as f64 - o[k]) / d[k];
            }
        }
        while self.contains(cell) && t <= reach as f64 {
            if self.get(cell) != AIR {
                let mut adjacent = cell;
                if let Some(k) = entered {
                    adjacent[k] -= step[k];
                }
                return Some(Hit {
                    cell,
                    adjacent,
                    distance: t as f32,
                });
            }
            t = next[0].min(next[1]).min(next[2]);
            // Cross tied axes together. Cells merely touched at a corner
            // have no extent along this ray and must not occlude the target.
            entered = None;
            for k in 0..3 {
                if next[k] == t {
                    entered.get_or_insert(k);
                    cell[k] += step[k];
                    let far = cell[k] + i32::from(step[k] > 0);
                    next[k] = (far as f64 - o[k]) / d[k];
                }
            }
        }
        None
    }
}
