//! 所有图元共用三角形列表。后端不再分别处理文本、图标、缩略图或控件形状。

use super::UiVertex;
use crate::{Color, DrawCommand, FontAtlas, HorizontalAlignment, Point, Rect, VerticalAlignment};
use luma_ui::typography::{Align, LayoutOptions};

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
    let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
    let mut prev = Point::new(rect.x + radius, rect.y);
    perimeter(rect, radius, |point, _, _| {
        triangle(out, center, prev, point, color);
        prev = point;
    });
}

// Reuse the same 15-degree samples for the fill and stroke. This also
// keeps the per-frame cost independent of DPI and avoids trig per vertex.
fn perimeter(rect: Rect, radius: f32, mut emit: impl FnMut(Point, f32, f32)) {
    const ARC: [(f32, f32); 7] = [
        (1., 0.),
        (0.9659258, 0.25881904),
        (0.8660254, 0.5),
        (
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ),
        (0.5, 0.8660254),
        (0.25881904, 0.9659258),
        (0., 1.),
    ];
    let (x, y) = (rect.x, rect.y);
    let (r, b) = (x + rect.width, y + rect.height);
    for (cx, cy, dx, dy) in [
        (r - radius, y + radius, 0., -1.),
        (r - radius, b - radius, 1., 0.),
        (x + radius, b - radius, 0., 1.),
        (x + radius, y + radius, -1., 0.),
    ] {
        for (cos, sin) in ARC {
            let (nx, ny) = (dx * cos - dy * sin, dy * cos + dx * sin);
            emit(Point::new(cx + nx * radius, cy + ny * radius), nx, ny);
        }
    }
}

fn rounded_outline(out: &mut Vec<UiVertex>, rect: Rect, color: Color, width: f32, radius: f32) {
    let radius = radius.min(rect.width * 0.5).min(rect.height * 0.5);
    if width <= 0. || color.a <= 0. {
        return;
    }
    if radius <= 0.5 {
        return outline(out, rect, color, width);
    }
    let thickness = width.min(rect.width * 0.5).min(rect.height * 0.5);
    let mut outer = Point::new(rect.x + radius, rect.y);
    let mut inner = Point::new(rect.x + radius.max(thickness), rect.y + thickness);
    perimeter(rect, radius, |point, nx, ny| {
        let side = |v: f32, n: f32, origin: f32, span: f32| {
            (v - n * thickness.min(radius)).clamp(origin + thickness, origin + span - thickness)
        };
        let next = Point::new(
            side(point.x, nx, rect.x, rect.width),
            side(point.y, ny, rect.y, rect.height),
        );
        triangle(out, outer, point, inner, color);
        triangle(out, point, next, inner, color);
        outer = point;
        inner = next;
    });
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
                rounded_outline(out, rect, stroke, stroke_width, border_radius);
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
