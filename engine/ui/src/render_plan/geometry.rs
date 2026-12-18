//! 所有图元共用三角形列表。后端不再分别处理文本、图标、缩略图或控件形状。

use super::UiVertex;
use crate::{Color, DrawCommand, FontAtlas, HorizontalAlignment, Point, Rect, VerticalAlignment};
use luma_ui::typography::{Align, LayoutOptions};
use std::f32::consts::FRAC_PI_2;

fn vertex(x: f32, y: f32, color: Color, u: f32, v: f32) -> UiVertex {
    [x, y, color.r, color.g, color.b, color.a, u, v]
}

fn triangle(out: &mut Vec<UiVertex>, a: Point, b: Point, c: Point, color: Color) {
    out.extend([a, b, c].map(|p| vertex(p.x, p.y, color, 0., 0.)));
}

pub(super) fn quad(out: &mut Vec<UiVertex>, rect: Rect, color: Color, uv: Rect) {
    if rect.width <= 0. || rect.height <= 0. || color.a <= 0. {
        return;
    }
    // 两端都对齐像素，避免相邻面板裂缝与字形采样发虚。
    let (x, y) = (rect.x.round(), rect.y.round());
    let (r, b) = (
        (rect.x + rect.width).round(),
        (rect.y + rect.height).round(),
    );
    let (u, v) = (uv.x, uv.y);
    let (ur, vb) = (u + uv.width, v + uv.height);
    let tl = vertex(x, y, color, u, v);
    let tr = vertex(r, y, color, ur, v);
    let bl = vertex(x, b, color, u, vb);
    let br = vertex(r, b, color, ur, vb);
    out.extend([tl, tr, bl, tr, br, bl]);
}

fn fill(out: &mut Vec<UiVertex>, rect: Rect, color: Color, radius: f32) {
    if color.a <= 0. || rect.width <= 0. || rect.height <= 0. {
        return;
    }
    let radius = radius.min(rect.width * 0.5).min(rect.height * 0.5);
    if radius <= 0.5 {
        quad(out, rect, color, Rect::zero());
        return;
    }
    // 每角六段弧线，以上一条边的终点为下一条边的起点，无需临时周长数组。
    let (x, y) = (rect.x, rect.y);
    let (r, b) = (x + rect.width, y + rect.height);
    let center = Point::new((x + r) * 0.5, (y + b) * 0.5);
    let mut prev = Point::new(x + radius, y);
    let corners = [
        (r - radius, y + radius, -1.),
        (r - radius, b - radius, 0.),
        (x + radius, b - radius, 1.),
        (x + radius, y + radius, 2.),
    ];
    for (cx, cy, start) in corners {
        for i in 0..=6 {
            let (sin, cos) = ((start + i as f32 / 6.) * FRAC_PI_2).sin_cos();
            let point = Point::new(cx + radius * cos, cy + radius * sin);
            triangle(out, center, prev, point, color);
            prev = point;
        }
    }
}

fn outline(out: &mut Vec<UiVertex>, rect: Rect, color: Color, width: f32) {
    if width <= 0. || rect.width <= 0. || rect.height <= 0. {
        return;
    }
    let Rect {
        x,
        y,
        width: w,
        height: h,
    } = rect;
    let s = width.round().max(1.).min(w * 0.5).min(h * 0.5);
    for side in [
        Rect::new(x, y, w, s),
        Rect::new(x, y + h - s, w, s),
        Rect::new(x, y + s, s, h - 2. * s),
        Rect::new(x + w - s, y + s, s, h - 2. * s),
    ] {
        quad(out, side, color, Rect::zero());
    }
}

pub(super) fn emit(out: &mut Vec<UiVertex>, command: &DrawCommand, atlas: &FontAtlas) {
    match *command {
        DrawCommand::Rect {
            bounds,
            width,
            height,
            fill_color,
            stroke_color,
            stroke_width,
            border_radius,
        } => {
            let rect = Rect::new(bounds.x, bounds.y, width, height);
            fill(out, rect, fill_color, border_radius);
            if let Some(stroke) = stroke_color {
                outline(out, rect, stroke, stroke_width);
            }
        }
        DrawCommand::RectOutline {
            bounds,
            width,
            height,
            color,
            stroke_width,
        } => outline(
            out,
            Rect::new(bounds.x, bounds.y, width, height),
            color,
            stroke_width,
        ),
        DrawCommand::Image {
            bounds,
            width,
            height,
            uv,
            ..
        } => quad(
            out,
            Rect::new(bounds.x, bounds.y, width, height),
            Color::white(),
            uv,
        ),
        DrawCommand::Triangle {
            p1,
            p2,
            p3,
            fill_color,
        } => triangle(out, p1, p2, p3, fill_color),
        DrawCommand::Line {
            start,
            end,
            color,
            width,
        } => {
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            let length = dx.hypot(dy);
            if length < 0.001 || width <= 0. {
                return;
            }
            let (nx, ny) = (-dy / length * width * 0.5, dx / length * width * 0.5);
            let a = Point::new(start.x + nx, start.y + ny);
            let b = Point::new(start.x - nx, start.y - ny);
            let c = Point::new(end.x + nx, end.y + ny);
            let d = Point::new(end.x - nx, end.y - ny);
            triangle(out, a, c, b, color);
            triangle(out, b, c, d, color);
        }
        DrawCommand::Text {
            bounds,
            width,
            height,
            ref text,
            font_size,
            font_color,
            alignment,
        } => {
            let Ok(text) = std::str::from_utf8(text) else {
                return;
            };
            let options = LayoutOptions {
                bounds: luma_ui::Rect::new(bounds.x, bounds.y, width, height),
                horizontal: match alignment.horizontal {
                    HorizontalAlignment::Left => Align::Start,
                    HorizontalAlignment::Center => Align::Center,
                    HorizontalAlignment::Right => Align::End,
                },
                vertical: match alignment.vertical {
                    VerticalAlignment::Top => Align::Start,
                    VerticalAlignment::Center => Align::Center,
                    VerticalAlignment::Bottom => Align::End,
                },
                ..Default::default()
            };
            let layout = atlas.layout_text(0, text, font_size, options);
            for glyph in &layout.glyphs {
                let color = if glyph.is_color {
                    Color::white().with_alpha(font_color.a)
                } else {
                    font_color
                };
                quad(
                    out,
                    Rect::new(glyph.x, glyph.y, glyph.width, glyph.height),
                    color,
                    Rect::new(glyph.uv_x, glyph.uv_y, glyph.uv_w, glyph.uv_h),
                );
            }
        }
        // Canvas 已应用坐标变换，裁剪由批次处理。保持原有阴影命令的占位语义。
        DrawCommand::ClipRect { .. }
        | DrawCommand::ClearClip
        | DrawCommand::SetTransform { .. }
        | DrawCommand::ResetTransform
        | DrawCommand::Shadow { .. } => {}
    }
}
