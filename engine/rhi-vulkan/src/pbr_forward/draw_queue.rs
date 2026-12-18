//! 按材质划分 HDR 主通道。顺序由视图矩阵决定，独立于 Vulkan 设备。

use super::{MeshDraw, PbrDrawItem};
use hezhou_render_pipeline::pbr::AlphaMode;

#[derive(Default)]
pub(crate) struct DrawQueue {
    pub(super) opaque: Vec<PbrDrawItem>,
    pub(super) blended: Vec<PbrDrawItem>,
}

impl DrawQueue {
    pub(crate) fn push(&mut self, item: PbrDrawItem) {
        match item.material.alpha_mode() {
            AlphaMode::Invisible => {}
            AlphaMode::Opaque => self.opaque.push(item),
            AlphaMode::Blend => self.blended.push(item),
        }
    }

    pub(super) fn sort(&mut self, view_z: [f32; 4]) {
        // 相机朝向 -Z。实体原点在视图空间的 z 越小越远，不使用到相机的欧氏距离。
        // 同一深度保持输入顺序。Scene 迭代器已按实体 ID 稳定排列。
        let depth = |item: &PbrDrawItem| {
            let [x, y, z, w] = item.mesh.model[3];
            x * view_z[0] + y * view_z[1] + z * view_z[2] + w * view_z[3]
        };
        self.blended.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
    }

    /// 阴影图只有深度，没有透射率通道。半透明表面接收阴影但不投射实心阴影。
    pub(crate) fn shadow_casters(&self) -> impl Iterator<Item = &MeshDraw> + Clone {
        self.opaque.iter().map(|item| &item.mesh)
    }

    pub(crate) fn items(&self) -> impl Iterator<Item = &PbrDrawItem> {
        self.opaque.iter().chain(&self.blended)
    }

    pub(crate) fn len(&self) -> usize {
        self.opaque.len() + self.blended.len()
    }

    pub(crate) fn blended_count(&self) -> usize {
        self.blended.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pbr_forward::camera_view_matrix;
    use hezhou_render_pipeline::PbrMaterial;

    fn item(id: u32, x: f32, z: f32, alpha: f32) -> PbrDrawItem {
        let mut model = hezhou_core::Mat4::identity().data;
        model[3] = [x, 0., z, 1.];
        let mesh = MeshDraw::primitive(id, 3, model);
        let material = PbrMaterial {
            base_color: [1., 0., 0., alpha],
            ..Default::default()
        };
        PbrDrawItem::new(mesh, material)
    }

    #[test]
    fn only_opaque_items_write_depth_and_cast_shadows() {
        let mut queue = DrawQueue::default();
        for (id, alpha) in [0., -1., 0.01, 0.99, 1., 3., f32::NAN]
            .into_iter()
            .enumerate()
        {
            queue.push(item(id as u32, 0., 0., alpha));
        }
        assert_eq!(queue.len(), 5);
        assert_eq!(queue.blended_count(), 2);
        assert_eq!(
            queue
                .shadow_casters()
                .map(|m| m.vertex_offset)
                .collect::<Vec<_>>(),
            [4, 5, 6]
        );
    }

    #[test]
    fn ordering_uses_view_depth_is_stable_and_changes_with_camera() {
        let mut queue = DrawQueue::default();
        queue.push(item(0, 0., -1., 0.5));
        queue.push(item(1, 50., -2., 0.5));
        queue.push(item(2, 1., -3., 0.5));
        queue.push(item(3, 1., -3., 0.5));
        let ids = |q: &DrawQueue| q.items().map(|i| i.mesh.vertex_offset).collect::<Vec<_>>();
        let view = camera_view_matrix([0., 0., 1.], 0., 0.);
        queue.sort(view.map(|column| column[2]));
        assert_eq!(ids(&queue), [2, 3, 1, 0]);
        let view = camera_view_matrix([-1., 0., 0.], std::f32::consts::FRAC_PI_2, 0.);
        queue.sort(view.map(|column| column[2]));
        assert_eq!(ids(&queue), [1, 2, 3, 0]);
    }
}
