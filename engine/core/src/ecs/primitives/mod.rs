//! 内置图元只生成一次，光栅化、光线追踪和场景拾取共用同一组三角形。
//! 颜色单独存储，保留光栅管线每顶点 32 字节的布局。
use super::BoundsComponent;
use crate::asset_library::MeshType;
use std::{collections::HashMap, ops::Range, sync::OnceLock};

mod generate;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// 外部模型经三角化后的 CPU 数据。索引以三个为一组。
#[derive(Debug)]
pub struct IndexedMesh {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MeshRange {
    pub vertex_offset: u32,
    pub vertex_count: u32,
}

impl MeshRange {
    fn range(self) -> Range<usize> {
        let start = self.vertex_offset as usize;
        start..start + self.vertex_count as usize
    }
}

#[derive(Default)]
pub struct PrimitiveMeshes {
    vertices: Vec<MeshVertex>,
    colors: Vec<[f32; 4]>,
    ranges: HashMap<MeshType, MeshRange>,
    bounds: HashMap<MeshType, BoundsComponent>,
}

pub static PRIMITIVE_MESHES: OnceLock<PrimitiveMeshes> = OnceLock::new();

pub fn get_primitive_meshes() -> &'static PrimitiveMeshes {
    PRIMITIVE_MESHES.get_or_init(PrimitiveMeshes::new)
}

impl PrimitiveMeshes {
    pub fn new() -> Self {
        let mut meshes = Self::default();
        let white = [1.; 4];
        let gray = [0.73, 0.73, 0.73, 1.];
        for (kind, generate, color) in [
            (
                MeshType::Cube,
                Self::generate_cube as fn(&mut Vec<MeshVertex>),
                white,
            ),
            (MeshType::Sphere, Self::generate_sphere, gray),
            (MeshType::Plane, Self::generate_plane, gray),
            (MeshType::Cylinder, Self::generate_cylinder, gray),
            (MeshType::Cone, Self::generate_cone, gray),
            (MeshType::Bunny, Self::generate_bunny, white),
        ] {
            let start = meshes.vertices.len();
            generate(&mut meshes.vertices);
            meshes.colors.resize(meshes.vertices.len(), color);
            meshes.finish(kind, start);
        }
        let start = meshes.vertices.len();
        meshes.cornell_box();
        meshes.finish(MeshType::CornellBox, start);
        meshes
    }

    fn finish(&mut self, kind: MeshType, start: usize) {
        debug_assert_eq!(self.vertices.len(), self.colors.len());
        let vertices = &self.vertices[start..];
        let bounds =
            mesh_bounds(vertices.iter().map(|v| v.position)).expect("内置图元必须有有效顶点");
        self.bounds.insert(kind, bounds);
        self.ranges.insert(
            kind,
            MeshRange {
                vertex_offset: start as u32,
                vertex_count: vertices.len() as u32,
            },
        );
    }

    pub fn vertices(&self) -> &[MeshVertex] {
        &self.vertices
    }

    pub fn ranges(&self) -> &HashMap<MeshType, MeshRange> {
        &self.ranges
    }

    pub fn get_range(&self, kind: &MeshType) -> Option<&MeshRange> {
        self.ranges.get(kind)
    }

    pub fn vertices_for(&self, kind: MeshType) -> Option<&[MeshVertex]> {
        Some(&self.vertices[self.get_range(&kind)?.range()])
    }

    pub fn colors_for(&self, kind: MeshType) -> Option<&[[f32; 4]]> {
        Some(&self.colors[self.get_range(&kind)?.range()])
    }

    pub fn bounds_for(&self, kind: MeshType) -> Option<BoundsComponent> {
        self.bounds.get(&kind).copied()
    }
}

pub(super) fn mesh_bounds(mut points: impl Iterator<Item = [f32; 3]>) -> Option<BoundsComponent> {
    let first = points.next()?;
    let mut min = first;
    let mut max = first;
    for point in std::iter::once(first).chain(points) {
        for axis in 0..3 {
            if !point[axis].is_finite() {
                return None;
            }
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    Some(BoundsComponent::from_min_max(min.into(), max.into()))
}

pub fn mesh_type_from_path(path: &str) -> MeshType {
    match path {
        "builtin://cube" => MeshType::Cube,
        "builtin://sphere" => MeshType::Sphere,
        "builtin://plane" => MeshType::Plane,
        "builtin://cylinder" => MeshType::Cylinder,
        "builtin://cone" => MeshType::Cone,
        "builtin://bunny" => MeshType::Bunny,
        "builtin://cornell_box" => MeshType::CornellBox,
        _ => MeshType::Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    #[test]
    fn vertex_ranges_colors_and_bounds_agree() {
        assert_eq!(std::mem::size_of::<MeshVertex>(), 32);
        let bank = get_primitive_meshes();
        assert_eq!(bank.ranges().len(), 7);
        for (&kind, range) in bank.ranges() {
            assert_eq!(mesh_type_from_path(&kind.to_mesh_path()), kind);
            let vertices = bank.vertices_for(kind).unwrap();
            assert_eq!(vertices.len(), range.vertex_count as usize);
            assert_eq!(vertices.len() % 3, 0);
            assert_eq!(bank.colors_for(kind).unwrap().len(), vertices.len());
            let bounds = bank.bounds_for(kind).unwrap();
            for v in vertices {
                let [x, y, z] = v.position;
                assert!(bounds.contains_point(Vec3::new(x, y, z)));
            }
        }
        let colors = bank.colors_for(MeshType::CornellBox).unwrap();
        assert_eq!(colors.iter().filter(|c| c[3] > 1.5).count(), 6);
        assert!(colors.contains(&[0.65, 0.05, 0.05, 1.]));
        assert!(colors.contains(&[0.12, 0.45, 0.15, 1.]));
    }
}
