//! 使用场景绘制的同一套三角形生成内置模型预览。每种图元只写入图集一次。
//! 在模型加入网格时准备图集，绘制过程中无需再取得字体图集锁。

use hezhou_core::{ecs::primitives::get_primitive_meshes, MeshType};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::LazyLock};

const SIZE: usize = 96;
const N: usize = SIZE * 2;

pub(crate) fn prepare(value: String) -> String {
    let Some(model) = value.strip_prefix("mesh:") else {
        return value;
    };
    let kind = match model {
        "Cube" => MeshType::Cube,
        "Sphere" | "Material" => MeshType::Sphere,
        "Plane" => MeshType::Plane,
        "Cylinder" => MeshType::Cylinder,
        "Cone" => MeshType::Cone,
        "Bunny" => MeshType::Bunny,
        "CornellBox" => MeshType::CornellBox,
        _ => return "icon:5".into(),
    };
    static CACHE: LazyLock<Mutex<HashMap<(MeshType, bool), u64>>> = LazyLock::new(Mutex::default);
    let material = model == "Material";
    let key = (kind, material);
    let mut cache = CACHE.lock();
    if let Some(id) = cache.get(&key) {
        return format!("img:{id}");
    }
    let Some(image) = raster(kind, material) else {
        return "icon:5".into();
    };
    let Some(id) = crate::font_atlas::get_font_atlas()
        .lock()
        .register_image_rgba(SIZE as u32, SIZE as u32, &image)
    else {
        return "icon:5".into();
    };
    cache.insert(key, id);
    format!("img:{id}")
}

fn edge(a: [f32; 3], b: [f32; 3], x: f32, y: f32) -> f32 {
    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
}

fn raster(kind: MeshType, material: bool) -> Option<Vec<u8>> {
    let meshes = get_primitive_meshes();
    let vertices = meshes.vertices_for(kind)?;
    let colors = meshes.colors_for(kind)?;
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    let bounds = meshes.bounds_for(kind)?;
    let (yaw, pitch) = (0.58f32, 0.4f32);
    let (s, c) = yaw.sin_cos();
    let (up, fwd) = pitch.sin_cos();
    let orient = |[x, y, z]: [f32; 3]| {
        if kind == MeshType::CornellBox {
            return [x, -y, -z];
        }
        let d = x * s + z * c;
        [x * c - z * s, up * d - y * fwd, d * fwd + y * up]
    };
    // Cornell Box 朝 -Z 开口，透视投影才能同时看到两面内墙。
    let project = |p| {
        if kind != MeshType::CornellBox {
            return orient(p);
        }
        let [x, y, z] = p;
        let perspective = 1. / (bounds.local_extent.z * 0.9 + z - bounds.min.z);
        [
            (x - bounds.local_center.x) * perspective,
            (bounds.local_center.y - y) * perspective,
            perspective,
        ]
    };
    for v in vertices {
        let p = project(v.position);
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if !span.is_finite() || span <= 0. {
        return None;
    }
    let mut depth = vec![f32::NEG_INFINITY; N * N];
    let mut pixel = vec![[0u8; 4]; N * N];
    for (tri, color) in vertices.chunks_exact(3).zip(colors.chunks_exact(3)) {
        let points = [0, 1, 2].map(|i| {
            let mut p = project(tri[i].position);
            for k in 0..2 {
                p[k] = N as f32 * (0.5 + (p[k] - (lo[k] + hi[k]) * 0.5) * 0.91 / span);
            }
            p
        });
        let [a, b, c] = points;
        let area = edge(a, b, c[0], c[1]);
        if area.abs() < 1e-5 {
            continue;
        }
        let range = |i: usize| {
            let min = a[i].min(b[i]).min(c[i]);
            let max = a[i].max(b[i]).max(c[i]);
            min as usize..(max.ceil() as usize).min(N)
        };
        let normals = [0, 1, 2].map(|i| orient(tri[i].normal));
        for y in range(1) {
            for x in range(0) {
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let w = [
                    edge(b, c, u, v) / area,
                    edge(c, a, u, v) / area,
                    edge(a, b, u, v) / area,
                ];
                if w.iter().any(|&t| t < -1e-5) {
                    continue;
                }
                let dot = |values: [[f32; 3]; 3], i: usize| {
                    w[0] * values[0][i] + w[1] * values[1][i] + w[2] * values[2][i]
                };
                let idx = y * N + x;
                let z = dot(points, 2);
                if z <= depth[idx] {
                    continue;
                }
                depth[idx] = z;
                let [nx, ny, nz] = [0, 1, 2].map(|k| dot(normals, k));
                let light = (-0.47 * nx - 0.74 * ny + 0.48 * nz).max(0.);
                let gloss = (-0.27 * nx - 0.42 * ny + 0.86 * nz).max(0.).powi(16);
                let tint = if material {
                    [229., 176., 116.]
                } else if kind == MeshType::CornellBox {
                    [0, 1, 2].map(|i| color[0][i].sqrt() * 245.)
                } else {
                    [133., 191., 248.]
                };
                let mut rgba = [255; 4];
                for i in 0..3 {
                    rgba[i] = (tint[i] * (0.49 + 0.58 * light) + 63. * gloss) as u8;
                }
                pixel[idx] = rgba;
            }
        }
    }

    // 2x2 覆盖采样。颜色与 alpha 分开平均，保留图集的非预乘格式。
    let mut image = Vec::with_capacity(SIZE * SIZE * 4);
    for y in (0..N).step_by(2) {
        for x in (0..N).step_by(2) {
            let mut sum = [0u16; 4];
            for i in [0, 1, N, N + 1] {
                let rgba = pixel[y * N + x + i];
                for c in 0..4 {
                    sum[c] += u16::from(rgba[c]);
                }
            }
            let count = (sum[3] / 255).max(1);
            image.extend([0, 1, 2].map(|c| (sum[c] / count) as u8));
            image.push((sum[3] / 4) as u8);
        }
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_have_padding_depth_and_distinct_silhouettes() {
        let mut images = Vec::new();
        for kind in [
            MeshType::Cube,
            MeshType::Sphere,
            MeshType::Plane,
            MeshType::Cylinder,
            MeshType::Cone,
            MeshType::Bunny,
            MeshType::CornellBox,
        ] {
            let pixels = raster(kind, false).unwrap();
            assert!(pixels.chunks_exact(4).any(|p| p[3] == 255));
            assert!(pixels[..4 * SIZE].iter().all(|&v| v == 0));
            assert!(!images.contains(&pixels));
            if kind == MeshType::CornellBox {
                assert!(pixels
                    .chunks_exact(4)
                    .any(|p| u16::from(p[0]) > 2 * u16::from(p[1])));
                assert!(pixels
                    .chunks_exact(4)
                    .any(|p| u16::from(p[1]) * 2 > u16::from(p[0]) * 3));
            }
            images.push(pixels);
        }
    }
}
