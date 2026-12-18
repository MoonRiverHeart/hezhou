//! 共享图元和索引网格的材质绑定、主绘制与编辑器轮廓绘制。

use super::{
    build_push_constant, is_custom_mesh, mesh_type_from_path, Mat4, MeshType, RasterPipeline,
    RenderContext, RenderMode,
};
use crate::scene_draw::{outline_model, visible_meshes};
use ash::vk;

#[derive(Clone, Copy)]
enum MeshRange {
    Vertices { first: u32, count: u32 },
    Indexed { first: u32, count: u32, base: i32 },
}

struct Draw {
    mesh: MeshRange,
    model: Mat4,
    selected: bool,
    texture: Option<vk::DescriptorSet>,
    material: [f32; 3],
}

const DEFAULT_MATERIAL: [f32; 3] = [0.3, 0.15, 32.];

impl RasterPipeline {
    fn primitive(&self, kind: MeshType) -> Option<MeshRange> {
        self.primitive_ranges
            .get(&kind)
            .map(|range| MeshRange::Vertices {
                first: range.vertex_offset,
                count: range.vertex_count,
            })
    }

    pub(super) unsafe fn draw_scene(&self, cmd: vk::CommandBuffer, ctx: &RenderContext) {
        let Some(scene) = ctx.scene.as_ref() else {
            if let (Some(model), Some(mesh)) = (ctx.fallback_model, self.primitive(MeshType::Cube))
            {
                self.draw_mesh(
                    cmd,
                    ctx,
                    Draw {
                        mesh,
                        model,
                        selected: false,
                        texture: None,
                        material: DEFAULT_MATERIAL,
                    },
                );
            }
            return;
        };

        for item in visible_meshes(scene) {
            let renderable = item.renderable;
            let path = &renderable.mesh_path;
            let (mesh, texture, material) = if is_custom_mesh(path) {
                let Some(custom) = self.custom_meshes.get(path) else {
                    continue;
                };
                (
                    MeshRange::Indexed {
                        first: custom.index_offset,
                        count: custom.index_count,
                        base: custom.vertex_offset as i32,
                    },
                    self.get_entity_texture_ds(renderable, Some(custom)),
                    [
                        custom.specular_strength,
                        custom.ambient_strength,
                        custom.shininess,
                    ],
                )
            } else {
                let Some(mesh) = self.primitive(mesh_type_from_path(path)) else {
                    continue;
                };
                (
                    mesh,
                    self.get_entity_texture_ds(renderable, None),
                    DEFAULT_MATERIAL,
                )
            };
            self.draw_mesh(
                cmd,
                ctx,
                Draw {
                    mesh,
                    texture,
                    material,
                    model: item.model,
                    selected: ctx.selected_entity_ids.contains(&item.entity.id),
                },
            );
        }
    }

    unsafe fn draw_mesh(&self, cmd: vk::CommandBuffer, ctx: &RenderContext, draw: Draw) {
        let graphics = vk::PipelineBindPoint::GRAPHICS;
        let texture = draw.texture.unwrap_or(self.default_texture_descriptor_set);
        self.device.cmd_bind_descriptor_sets(
            cmd,
            graphics,
            self.game_pipeline_layout,
            0,
            &[self.light_descriptor_set, texture],
            &[],
        );
        if matches!(draw.mesh, MeshRange::Indexed { .. }) {
            self.device.cmd_bind_index_buffer(
                cmd,
                self.game_index_buffer,
                0,
                vk::IndexType::UINT32,
            );
        }

        let constants = build_push_constant(
            draw.model.data,
            if draw.selected {
                [1., 0.5, 0.]
            } else {
                [0.; 3]
            },
            false, // rotation.frag 使用该位绘制纯色轮廓，主体仍需要光照和材质。
            ctx.viewport_extent.width as f32,
            ctx.viewport_extent.height as f32,
            ctx.camera.position,
            ctx.camera.yaw,
            ctx.camera.pitch,
            draw.texture.is_some(),
            draw.material[0],
            draw.material[1],
            draw.material[2],
        );
        let record = |pipeline, data: &super::PushConstantData| {
            self.device.cmd_bind_pipeline(cmd, graphics, pipeline);
            self.device.cmd_push_constants(
                cmd,
                self.game_pipeline_layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                bytemuck::bytes_of(data),
            );
            match draw.mesh {
                MeshRange::Vertices { first, count } => {
                    self.device.cmd_draw(cmd, count, 1, first, 0)
                }
                MeshRange::Indexed { first, count, base } => {
                    self.device.cmd_draw_indexed(cmd, count, 1, first, base, 0)
                }
            }
        };
        record(self.game_pipeline, &constants);
        if draw.selected && ctx.mode == RenderMode::Editing {
            let mut outline = constants;
            outline.model = outline_model(draw.model).data;
            outline.has_texture = 0.;
            outline.is_selected = 1.;
            record(self.outline_pipeline, &outline);
        }
    }
}
