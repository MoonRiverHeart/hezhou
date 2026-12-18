//! 将 Hezhou 和 Luma 控件共用的 Canvas 命令编译成设备无关的绘制计划。
//! 先在树的遍历顺序中解析裁剪，再按图层稳定排序批次。顶点只写一次。

use crate::{DrawCommand, FontAtlas, Rect, RenderData, RenderLayer, WidgetTree};

mod geometry;
#[cfg(test)]
mod tests;

/// 与 UI 着色器约定的坐标、RGBA 与 UV。纯色图元的 UV 为零。
pub type UiVertex = [f32; 8];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiTexture {
    Atlas,
    Preview,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum UiPhase {
    Background,
    Content,
    Preview,
    Popup,
    Overlay,
}

impl From<RenderLayer> for UiPhase {
    fn from(layer: RenderLayer) -> Self {
        match layer {
            RenderLayer::Background => Self::Background,
            RenderLayer::Content => Self::Content,
            RenderLayer::Popup => Self::Popup,
            RenderLayer::Overlay => Self::Overlay,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scissor {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Scissor {
    fn from_rect(rect: Rect, [width, height]: [u32; 2]) -> Self {
        let x = (rect.x.round() as u32).min(width);
        let y = (rect.y.round() as u32).min(height);
        let right = ((rect.x + rect.width).round() as u32).min(width);
        let bottom = ((rect.y + rect.height).round() as u32).min(height);
        Self {
            x,
            y,
            width: right.saturating_sub(x),
            height: bottom.saturating_sub(y),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct UiBatch {
    pub phase: UiPhase,
    pub texture: UiTexture,
    pub clip: Scissor,
    pub first_vertex: u32,
    pub vertex_count: u32,
}

/// 场景纹理由编辑器中的预览控件定位，或在独立窗口中作为 HUD 的底图。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScenePlacement {
    #[default]
    Widget,
    Window,
}

#[derive(Default)]
pub struct UiRenderPlan {
    scene: ScenePlacement,
    vertices: Vec<UiVertex>,
    batches: Vec<UiBatch>,
}

impl UiRenderPlan {
    pub fn new(scene: ScenePlacement) -> Self {
        Self {
            scene,
            ..Default::default()
        }
    }

    pub fn vertices(&self) -> &[UiVertex] {
        &self.vertices
    }

    pub fn batches(&self) -> &[UiBatch] {
        &self.batches
    }

    /// 只做一次字形缓存、布局和控件绘制。预览大小取自本次布局。
    pub fn prepare(
        &mut self,
        tree: &mut WidgetTree,
        atlas: &mut FontAtlas,
        extent: [u32; 2],
    ) -> Option<[u32; 2]> {
        tree.perform_layout(atlas);
        let preview = match self.scene {
            ScenePlacement::Widget => tree
                .find_preview_window_extent()
                .map(|(w, h)| [w as u32, h as u32]),
            ScenePlacement::Window => Some(extent),
        }
        .filter(|[w, h]| *w > 0 && *h > 0);
        let data = tree.generate_render_data(atlas);
        // 只预热本帧实际提交的文字和字号。标签、占位符、格式化参数及图标没有额外扫描。
        for item in &data {
            for command in &item.draw_commands {
                if let DrawCommand::Text { text, font_size, .. } = command {
                    if let Ok(label) = std::str::from_utf8(text) {
                        for ch in label.chars() {
                            atlas.rasterize_char_with_fallback(0, ch, *font_size);
                        }
                    }
                }
            }
        }
        self.compile(&data, atlas, extent);
        preview
    }

    pub fn compile(&mut self, data: &[RenderData], atlas: &FontAtlas, extent: [u32; 2]) {
        self.vertices.clear();
        self.batches.clear();
        let full = Scissor {
            x: 0,
            y: 0,
            width: extent[0],
            height: extent[1],
        };
        // 背景先于任意 HUD 批次，使用与 PreviewWindow 相同的纹理、UV 和像素坐标。
        if self.scene == ScenePlacement::Window && !extent.contains(&0) {
            geometry::quad(
                &mut self.vertices,
                Rect::new(0., 0., full.width as f32, full.height as f32),
                crate::Color::white(),
                Rect::new(0., 0., 1., 1.),
            );
            self.batches.push(UiBatch {
                phase: UiPhase::Background,
                texture: UiTexture::Preview,
                clip: full,
                first_vertex: 0,
                vertex_count: self.vertices.len() as u32,
            });
        }
        let mut clip = full;
        for widget in data {
            let mut phase = UiPhase::from(widget.layer);
            for command in &widget.draw_commands {
                let texture = match command {
                    DrawCommand::ClipRect { rect } => {
                        clip = Scissor::from_rect(*rect, extent);
                        continue;
                    }
                    DrawCommand::ClearClip => {
                        clip = full;
                        continue;
                    }
                    // 预览后的选中边框跟随本控件，不能影响后续兄弟控件。
                    DrawCommand::Image { texture_id: 1, .. } => {
                        phase = phase.max(UiPhase::Preview);
                        UiTexture::Preview
                    }
                    _ => UiTexture::Atlas,
                };
                if clip.width == 0 || clip.height == 0 {
                    continue;
                }
                let start = self.vertices.len();
                geometry::emit(&mut self.vertices, command, atlas);
                let count = (self.vertices.len() - start) as u32;
                if count == 0 {
                    continue;
                }
                if let Some(last) = self.batches.last_mut() {
                    if last.texture == texture && last.phase == phase && last.clip == clip {
                        last.vertex_count += count;
                        continue;
                    }
                }
                self.batches.push(UiBatch {
                    phase,
                    texture,
                    clip,
                    first_vertex: start as u32,
                    vertex_count: count,
                });
            }
        }
        self.batches.sort_by_key(|batch| batch.phase);
    }
}
