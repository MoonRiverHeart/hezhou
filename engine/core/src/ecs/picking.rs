//! 屏幕拾取。包围盒仅用于排除不可能命中的网格，排序使用实际三角面的交点。
use super::{
    primitives::{get_primitive_meshes, mesh_bounds, mesh_type_from_path, IndexedMesh, MeshVertex},
    BoundsComponent, Entity, RenderableComponent, Scene,
};
use crate::{
    asset_library::MeshType,
    math::{Mat4, Vec3},
};
use std::{collections::HashMap, sync::Arc};

pub(super) struct RegisteredMesh {
    mesh: Arc<IndexedMesh>,
    bounds: BoundsComponent,
}

struct MeshView<'a> {
    vertices: &'a [MeshVertex],
    indices: Option<&'a [u32]>,
    bounds: BoundsComponent,
}

impl<'a> MeshView<'a> {
    fn lookup(path: &str, models: &'a HashMap<String, RegisteredMesh>) -> Option<Self> {
        let kind = mesh_type_from_path(path);
        if kind == MeshType::Custom {
            let model = models.get(path)?;
            return Some(Self {
                vertices: &model.mesh.vertices,
                indices: Some(&model.mesh.indices),
                bounds: model.bounds,
            });
        }
        let primitives = get_primitive_meshes();
        Some(Self {
            vertices: primitives.vertices_for(kind)?,
            indices: None,
            bounds: primitives.bounds_for(kind)?,
        })
    }
}

impl Scene {
    /// 将已成功导入的网格绑定到渲染组件的资源路径，供光追与拾取共享。
    /// 不完整的三角形或越界索引不能覆盖先前有效的网格。
    pub fn register_mesh(&self, path: &str, mesh: Arc<IndexedMesh>) -> bool {
        if path.is_empty()
            || mesh_type_from_path(path) != MeshType::Custom
            || mesh.indices.is_empty()
            || mesh.indices.len() % 3 != 0
            || mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
        {
            return false;
        }
        let Some(bounds) = mesh_bounds(
            mesh.indices
                .iter()
                .map(|&i| mesh.vertices[i as usize].position),
        ) else {
            return false;
        };
        self.meshes
            .write()
            .insert(path.to_owned(), RegisteredMesh { mesh, bounds });
        true
    }

    pub fn mesh(&self, path: &str) -> Option<Arc<IndexedMesh>> {
        Some(self.meshes.read().get(path)?.mesh.clone())
    }

    pub(super) fn local_mesh_bounds(&self, path: &str) -> Option<BoundsComponent> {
        Some(MeshView::lookup(path, &self.meshes.read())?.bounds)
    }

    /// 实体自身的世界轴对齐包围盒。可聚焦隐藏的实体，未加载模型和纯灯光没有几何范围。
    /// 使用实际被绘制的顶点计算，避免旋转外接盒或未引用的导入顶点扩大相机取景。
    pub fn world_bounds(&self, entity: Entity) -> Option<BoundsComponent> {
        let renderable = self
            .world
            .get_component_ref::<RenderableComponent>(entity)?;
        let model = self.world_matrix(entity)?;
        let models = self.meshes.read();
        let mesh = MeshView::lookup(&renderable.mesh_path, &models)?;
        let point = |v: &MeshVertex| model.transform_point(v.position.into()).into();
        match mesh.indices {
            Some(indices) => {
                mesh_bounds(indices.iter().map(|&i| point(&mesh.vertices[i as usize])))
            }
            None => mesh_bounds(mesh.vertices.iter().map(point)),
        }
    }

    /// 返回射线前方最近的可见网格实体。方向无需归一化，完全重合时按实体 ID 决定。
    pub fn pick_entity(&self, origin: Vec3, direction: Vec3) -> Option<Entity> {
        let ray = Ray::new(origin, direction)?;
        let models = self.meshes.read();
        self.world
            .query::<RenderableComponent>()
            .filter(|(_, renderable)| renderable.visible)
            .filter_map(|(entity, renderable)| {
                let mesh = MeshView::lookup(&renderable.mesh_path, &models)?;
                let projection = ray.project(self.world_matrix(entity)?)?;
                projection.intersect(mesh).map(|t| (entity, t))
            })
            .min_by(|(a, da), (b, db)| da.total_cmp(db).then_with(|| a.cmp(b)))
            .map(|(entity, _)| entity)
    }
}

struct Ray {
    origin: [f64; 3],
    direction: [f64; 3],
    axes: [usize; 3],
}

impl Ray {
    fn new(origin: Vec3, direction: Vec3) -> Option<Self> {
        let origin = [origin.x, origin.y, origin.z].map(f64::from);
        let direction = [direction.x, direction.y, direction.z].map(f64::from);
        if !origin.iter().chain(&direction).all(|x| x.is_finite()) {
            return None;
        }
        // 选最大分量作为深度轴，避免近乎平行时除以微小的分量。
        let k = (0..3).max_by(|&i, &j| direction[i].abs().total_cmp(&direction[j].abs()))?;
        (direction[k] != 0.).then_some(Self {
            origin,
            direction,
            axes: [(k + 1) % 3, (k + 2) % 3, k],
        })
    }

    /// 沿射线方向投影，世界坐标 origin + t * direction 映到 (0, 0, t)。
    /// 一次合成模型矩阵，保留每个物体的同一世界射线参数；无需逆矩阵，
    /// 因而父级引入的剪切、镜像和压扁为平面的网格也可直接处理。
    fn project(&self, model: Mat4) -> Option<Projection> {
        if !model.data.iter().flatten().all(|x| x.is_finite()) {
            return None;
        }
        let [i, j, k] = self.axes;
        Some(Projection(model.data.map(|row| {
            let row = row.map(f64::from);
            let relative = |axis: usize| row[axis] - row[3] * self.origin[axis];
            let t = relative(k) / self.direction[k];
            [
                relative(i) - t * self.direction[i],
                relative(j) - t * self.direction[j],
                t,
            ]
        })))
    }
}

struct Projection([[f64; 3]; 4]);

impl Projection {
    fn point(&self, v: &MeshVertex) -> [f64; 3] {
        let [x, y, z] = v.position.map(f64::from);
        std::array::from_fn(|i| {
            self.0[3][i] + x * self.0[0][i] + y * self.0[1][i] + z * self.0[2][i]
        })
    }

    // 线性映射下每一轴的最小/最大值分别取自局部包围盒的两个对角点。
    fn overlaps(&self, bounds: BoundsComponent) -> bool {
        let min = [bounds.min.x, bounds.min.y, bounds.min.z].map(f64::from);
        let max = [bounds.max.x, bounds.max.y, bounds.max.z].map(f64::from);
        let mut lo = self.0[3];
        let mut hi = lo;
        for axis in 0..3 {
            for i in 0..3 {
                let a = min[axis] * self.0[axis][i];
                let b = max[axis] * self.0[axis][i];
                lo[i] += a.min(b);
                hi[i] += a.max(b);
            }
        }
        lo[0] <= 0. && hi[0] >= 0. && lo[1] <= 0. && hi[1] >= 0. && hi[2] > 0.
    }

    fn intersect(&self, mesh: MeshView<'_>) -> Option<f64> {
        let MeshView {
            vertices,
            indices,
            bounds,
        } = mesh;
        if !self.overlaps(bounds) {
            return None;
        }
        let mut closest = f64::INFINITY;
        let mut test = |a: &MeshVertex, b: &MeshVertex, c: &MeshVertex| {
            let a = self.point(a);
            let b = self.point(b);
            let c = self.point(c);
            // 原点相对三条有向边的符号一致时位于三角形内。共享边允许等号，
            // 不剔除背面，确保镜像变换及摄像机位于物体内部时仍能选中。
            let u = b[0] * c[1] - b[1] * c[0];
            let v = c[0] * a[1] - c[1] * a[0];
            let w = a[0] * b[1] - a[1] * b[0];
            if (u < 0. || v < 0. || w < 0.) && (u > 0. || v > 0. || w > 0.) {
                return;
            }
            let area = u + v + w;
            if area == 0. {
                return;
            }
            let t = (u * a[2] + v * b[2] + w * c[2]) / area;
            if t > 0. && t < closest {
                closest = t;
            }
        };
        if let Some(indices) = indices {
            for ids in indices.chunks_exact(3) {
                test(
                    &vertices[ids[0] as usize],
                    &vertices[ids[1] as usize],
                    &vertices[ids[2] as usize],
                );
            }
        } else {
            for face in vertices.chunks_exact(3) {
                test(&face[0], &face[1], &face[2]);
            }
        }
        closest.is_finite().then_some(closest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DirectionalLightComponent, LocalTransform, Quaternion};
    use std::f32::consts::{FRAC_PI_4, PI};

    fn front(scene: &Scene, x: f32, y: f32) -> Option<Entity> {
        scene.pick_entity(Vec3::new(x, y, 3.), Vec3::new(0., 0., -1.))
    }

    #[test]
    fn only_visible_renderables_with_meshes_are_candidates() {
        let mut scene = Scene::new();
        let light = scene.create_directional_light();
        assert!(scene
            .world
            .has_component::<DirectionalLightComponent>(light));
        // 即便旧数据给灯光、空节点和不存在的资源留下了包围盒，也不能挡住后方物体。
        scene.world.add_component(light, BoundsComponent::cube(2.));
        let empty = scene.create_entity();
        scene.world.add_component(empty, BoundsComponent::cube(2.));
        scene.create_render_entity("asset://not_loaded.obj".into());
        let hidden = scene.create_cube();
        scene.set_renderable_visible(hidden, false);
        let back = scene.create_cube();
        scene.set_entity_position(back, Vec3::new(0., 0., -3.));
        scene.world.remove_component::<BoundsComponent>(back);
        assert_eq!(front(&scene, 0., 0.), Some(back));
        scene.world.remove_component::<LocalTransform>(back);
        assert_eq!(front(&scene, 0., 0.), None);
    }

    #[test]
    fn mirrored_and_sheared_child_uses_rendered_world_matrix() {
        let mut scene = Scene::new();
        let parent = scene.create_entity();
        let child = scene.create_cube();
        scene.set_parent(child, Some(parent));
        scene.set_entity_position(parent, Vec3::new(6., -3., 4.));
        scene.set_entity_scale(parent, Vec3::new(-2., 0.5, 3.));
        scene.set_entity_rotation(parent, Quaternion::from_axis_angle(Vec3::up(), 0.7));
        scene.set_entity_rotation(
            child,
            Quaternion::from_axis_angle(Vec3::new(0., 0., 1.), FRAC_PI_4),
        );
        scene.set_entity_position(child, Vec3::new(1., 2., -3.));
        let model = scene.world_matrix(child).unwrap();
        let cast = |x, y| {
            let origin = model.transform_point(Vec3::new(x, y, -2.));
            let target = model.transform_point(Vec3::new(x, y, 0.));
            scene.pick_entity(origin, target - origin)
        };
        assert_eq!(cast(0.48, 0.48), Some(child));
        // 落在旋转后外接盒内，但在立方体表面之外。
        assert_eq!(cast(0.55, 0.), None);
    }

    #[test]
    fn nearest_is_decided_by_surface_not_box_or_local_distance() {
        let mut scene = Scene::new();
        let sphere = scene.create_render_entity("builtin://sphere".into());
        scene.set_entity_position(sphere, Vec3::new(0., 0., 0.4));
        let slab = scene.create_cube();
        scene.set_entity_scale(slab, Vec3::new(1., 1., -0.1));
        scene.set_entity_position(slab, Vec3::new(0., 0., 0.66));
        assert_eq!(front(&scene, 0., 0.), Some(sphere));
        assert_eq!(front(&scene, 0.45, 0.), Some(slab));
        scene.set_entity_position(slab, Vec3::new(0., 0., 1.));
        assert_eq!(
            scene.pick_entity(Vec3::new(0., 0., 3.), Vec3::new(0., 0., -0.01)),
            Some(slab)
        );
        scene.set_renderable_visible(slab, false);
        assert_eq!(front(&scene, 0.45, 0.), Some(sphere));
    }

    #[test]
    fn silhouettes_follow_tessellated_faces_including_gaps_and_caps() {
        let mut scene = Scene::new();
        let sphere = scene.create_render_entity("builtin://sphere".into());
        assert_eq!(front(&scene, 0.42, 0.42), None);
        // 位于理想球面以内，但在两个纬圈之间的实际三角面之外。
        assert_eq!(front(&scene, 0.493, 0.065), None);
        assert_eq!(front(&scene, 0.49, 0.065), Some(sphere));
        scene.remove_entity(sphere);
        let cylinder = scene.create_render_entity("builtin://cylinder".into());
        let top = |r: f32| {
            scene.pick_entity(
                Vec3::new(r * (PI / 16.).cos(), 2., r * (PI / 16.).sin()),
                Vec3::down(),
            )
        };
        assert_eq!(top(0.49), Some(cylinder));
        assert_eq!(top(0.495), None);
        scene.remove_entity(cylinder);
        let cone = scene.create_render_entity("builtin://cone".into());
        assert_eq!(front(&scene, 0.25, 0.25), None);
        assert_eq!(front(&scene, 0.1, 0.25), Some(cone));
        scene.remove_entity(cone);
        let bunny = scene.create_bunny();
        assert_eq!(front(&scene, 0., 0.75), None);
        assert_eq!(front(&scene, 0.12, 0.75), Some(bunny));
        scene.remove_entity(bunny);
        let room = scene.create_cornell_box();
        assert_eq!(
            scene.pick_entity(Vec3::new(5., 4., -1.), Vec3::new(0., 0., 1.)),
            Some(room)
        );
    }

    #[test]
    fn flat_geometry_and_invalid_rays() {
        let mut scene = Scene::new();
        let plane = scene.create_plane();
        scene.set_entity_scale(plane, Vec3::new(-1., 0., 2.));
        assert_eq!(
            scene.pick_entity(Vec3::new(0.49, 1., 0.99), Vec3::down()),
            Some(plane)
        );
        assert_eq!(
            scene.pick_entity(Vec3::new(0.51, 1., 0.99), Vec3::down()),
            None
        );
        assert_eq!(front(&scene, 0., 0.), None);
        assert_eq!(scene.pick_entity(Vec3::up(), Vec3::up()), None);
        assert_eq!(scene.pick_entity(Vec3::up(), Vec3::zero()), None);
        let invalid = Vec3::new(f32::NAN, -1., 0.);
        assert_eq!(scene.pick_entity(Vec3::up(), invalid), None);
        assert_eq!(scene.pick_entity(invalid, Vec3::down()), None);
        scene.set_entity_scale(plane, Vec3::zero());
        assert_eq!(scene.pick_entity(Vec3::up(), Vec3::down()), None);
    }

    #[test]
    fn inside_ray_hits_exit_and_identical_surfaces_have_stable_ties() {
        let mut scene = Scene::new();
        let first = scene.create_cube();
        scene.create_cube();
        assert_eq!(scene.pick_entity(Vec3::zero(), Vec3::up()), Some(first));
        assert_eq!(front(&scene, 0., 0.), Some(first));
        assert_eq!(front(&scene, 0.51, 0.), None);
    }

    #[test]
    fn world_bounds_fit_geometry_and_ignore_unreferenced_points() {
        let mut scene = Scene::new();
        let path = "asset://offset.obj";
        let parent = scene.create_entity();
        let entity = scene.create_render_entity(path.into());
        assert!(scene.world_bounds(parent).is_none());
        assert!(scene.world_bounds(entity).is_none());
        let vertices =
            [[0., 0., 0.], [2., 0., 0.], [0., 1., 0.], [-900., 700., 0.]].map(|position| {
                MeshVertex {
                    position,
                    normal: [0., 0., 1.],
                    uv: [0.; 2],
                }
            });
        let mesh = IndexedMesh {
            vertices: vertices.into(),
            indices: vec![0, 1, 2],
        };
        assert!(scene.register_mesh(path, Arc::new(mesh)));
        scene.set_entity_rotation(
            entity,
            Quaternion::from_axis_angle(Vec3::new(0., 0., 1.), FRAC_PI_4),
        );
        scene.set_parent(entity, Some(parent));
        scene.set_entity_position(parent, Vec3::new(3., 4., 5.));
        scene.set_entity_scale(parent, Vec3::new(-2., 0.5, 1.));
        scene.set_renderable_visible(entity, false);
        let bounds = scene.world_bounds(entity).unwrap();
        let d = std::f32::consts::FRAC_1_SQRT_2;
        assert!(Vec3::distance(&bounds.min, &Vec3::new(3. - 4. * d, 4., 5.)) < 1e-5);
        assert!(Vec3::distance(&bounds.max, &Vec3::new(3. + 2. * d, 4. + d, 5.)) < 1e-5);
        scene.set_entity_scale(parent, Vec3::new(f32::INFINITY, 1., 1.));
        assert!(scene.world_bounds(entity).is_none());
    }

    #[test]
    fn asset_library_and_scene_spawn_use_the_same_local_mesh_bounds() {
        let mut scene = Scene::new();
        let library = crate::AssetLibrary::new();
        let cube = scene.create_cube();
        let plane = library.create_entity_with_mesh(MeshType::Plane, &mut scene);
        let cylinder = library.create_entity_with_mesh(MeshType::Cylinder, &mut scene);
        for (id, expected) in [
            (cube, [1., 1., 1.]),
            (plane, [1., 0., 1.]),
            (cylinder, [1., 1., 1.]),
        ] {
            let local = scene
                .world
                .get_component_ref::<BoundsComponent>(id)
                .unwrap();
            assert_eq!(<[f32; 3]>::from(local.local_extent), expected);
            assert_eq!(
                <[f32; 3]>::from(scene.world_bounds(id).unwrap().local_extent),
                expected
            );
        }
    }

    #[test]
    fn custom_mesh_indices_are_checked_and_shared_per_scene() {
        let mut scene = Scene::new();
        let path = "asset://custom.obj";
        let mut library = crate::AssetLibrary::new();
        let id = library.add_custom_mesh("Custom", "custom.obj", "");
        let entity = library.create_entity_from_template(id, &mut scene).unwrap();
        assert!(scene.world_bounds(entity).is_none());
        let vertices: Vec<_> = [[3., 0., 0.], [5., 0., 0.], [3., 2., 0.], [5., 2., 0.]]
            .map(|position| MeshVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
            })
            .into();
        let mesh = Arc::new(IndexedMesh {
            vertices: vertices.clone(),
            indices: vec![0, 1, 2],
        });
        assert!(scene.register_mesh(path, mesh.clone()));
        assert_eq!(front(&scene, 3.2, 0.1), Some(entity));
        assert_eq!(front(&scene, 4.8, 1.9), None);
        assert!(!scene.register_mesh(
            path,
            Arc::new(IndexedMesh {
                vertices: vertices.clone(),
                indices: vec![0, 2, 4]
            })
        ));
        assert!(Arc::ptr_eq(&scene.mesh(path).unwrap(), &mesh));
        assert!(Scene::new().mesh(path).is_none());
        assert!(scene.register_mesh(
            path,
            Arc::new(IndexedMesh {
                vertices,
                indices: vec![3, 2, 1]
            })
        ));
        assert_eq!(front(&scene, 3.2, 0.1), None);
        assert_eq!(front(&scene, 4.8, 1.9), Some(entity));
    }
}
