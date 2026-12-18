//! 光栅化与 HDR 共用的全屏天空和编辑辅助网格。网格读取深度，不写入场景深度。
use crate::{RenderContext, RenderMode};

/// 与 shaders/sky.frag 的四个 vec4 按顺序对应。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkyPushConstant {
    pub top: [f32; 4],
    pub bottom: [f32; 4],
    /// 眼睛世界坐标、水平角。
    pub eye_yaw: [f32; 4],
    /// 俯仰、tan(fov/2)、宽高比、绘制模式（0 平面渐变，1 天空，2 网格）。
    pub lens: [f32; 4],
}

impl SkyPushConstant {
    pub fn new(top: [f32; 3], bottom: [f32; 3]) -> Self {
        Self {
            top: [top[0], top[1], top[2], 1.0],
            bottom: [bottom[0], bottom[1], bottom[2], 1.0],
            ..Default::default()
        }
    }

    pub fn sky(ctx: &RenderContext) -> Self {
        let c = ctx.camera;
        let [x, y, z] = c.position;
        Self {
            eye_yaw: [x, y, z, c.yaw],
            lens: [c.pitch, (c.fov * 0.5).tan(), ctx.aspect(), 1.0],
            ..Self::new(ctx.sky_top, ctx.sky_bottom)
        }
    }

    pub fn grid(ctx: &RenderContext) -> Option<Self> {
        let camera = ctx.camera;
        if !ctx.editor_grid_visible
            || ctx.mode != RenderMode::Editing
            || !(camera.near > 0.0 && camera.far > camera.near && camera.fov > 0.0)
        {
            return None;
        }
        let mut grid = Self::sky(ctx);
        grid.lens[3] = 2.0;
        grid.top[3] = camera.near;
        grid.bottom[3] = camera.far;
        Some(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CameraParams, ViewportExtent};

    #[test]
    fn editor_grid_uses_active_lens_and_never_leaks_into_play() {
        let mut ctx = RenderContext {
            camera: CameraParams {
                position: [1.0, 2.0, 3.0],
                yaw: 0.5,
                pitch: 0.3,
                near: 0.1,
                far: 100.0,
                fov: 90_f32.to_radians(),
            },
            viewport_extent: ViewportExtent::new(800, 600),
            ..Default::default()
        };
        assert!(SkyPushConstant::grid(&ctx).is_none());
        ctx.editor_grid_visible = true;
        let grid = SkyPushConstant::grid(&ctx).unwrap();
        assert_eq!(grid.eye_yaw, [1.0, 2.0, 3.0, 0.5]);
        assert_eq!(grid.lens, [0.3, 1.0, 4.0 / 3.0, 2.0]);
        assert_eq!([grid.top[3], grid.bottom[3]], [0.1, 100.0]);
        ctx.mode = RenderMode::Running;
        assert!(SkyPushConstant::grid(&ctx).is_none());
    }
}
