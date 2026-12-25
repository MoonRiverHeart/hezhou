use super::*;
use crate::{get_font_atlas, luma, Canvas, Color, Layout, Point, PreviewWindow, Style, Widget};

fn item(layer: RenderLayer, commands: &[DrawCommand]) -> RenderData {
    RenderData {
        draw_commands: commands.to_vec(),
        layer,
        widget_id: 0,
        z_index: 0,
        bounds: Rect::zero(),
    }
}

fn panel(layer: RenderLayer) -> RenderData {
    let mut canvas = Canvas::new();
    canvas.draw_rect(
        Rect::new(1., 1., 8., 9.),
        &Style::new().with_background(Color::black()),
    );
    item(layer, canvas.get_commands())
}

fn compile(data: &[RenderData]) -> UiRenderPlan {
    let mut plan = UiRenderPlan::default();
    plan.compile(data, &get_font_atlas().lock(), [100, 60]);
    plan
}

#[test]
fn window_scene_tracks_framebuffer_without_widgets_and_precedes_hud() {
    let mut tree = WidgetTree::new();
    let mut atlas = get_font_atlas().lock();
    let mut plan = UiRenderPlan::new(ScenePlacement::Window);
    for extent in [[960, 540], [377, 509]] {
        assert_eq!(plan.prepare(&mut tree, &mut atlas, extent), Some(extent));
        assert_eq!(plan.batches().len(), 1);
        let scene = &plan.batches()[0];
        assert_eq!(scene.texture, UiTexture::Preview);
        assert_eq!([scene.clip.width, scene.clip.height], extent);
        assert_eq!(scene.vertex_count, 6);
        let corner = plan.vertices()[4];
        assert_eq!(corner[..2], extent.map(|dim| dim as f32));
        assert_eq!(corner[6..], [1., 1.]);
    }
    plan.compile(
        &[panel(RenderLayer::Overlay), panel(RenderLayer::Background)],
        &atlas,
        [377, 509],
    );
    assert_eq!(plan.batches()[0].texture, UiTexture::Preview);
    assert_eq!(plan.batches()[1].phase, UiPhase::Background);
    assert_eq!(plan.batches()[2].phase, UiPhase::Overlay);
    assert_eq!(plan.prepare(&mut tree, &mut atlas, [0, 0]), None);
    assert!(plan.batches().is_empty());
    let mut editor = UiRenderPlan::default();
    assert_eq!(editor.prepare(&mut tree, &mut atlas, [960, 540]), None);
    assert!(editor.batches().is_empty());
}

#[test]
fn luma_and_hezhou_share_one_triangle_batch() {
    let mut canvas = Canvas::new();
    luma::controls::checkbox(
        &mut luma::ScaledCanvas::new(&mut canvas, 2.),
        luma_ui::Rect::new(0., 0., 40., 24.),
        luma::theme(),
        true,
        false,
        1.,
    );
    let plan = compile(&[
        item(RenderLayer::Content, canvas.get_commands()),
        panel(RenderLayer::Content),
    ]);
    assert_eq!(std::mem::size_of::<UiVertex>(), 32);
    assert_eq!(plan.batches().len(), 1);
    assert_eq!(plan.vertices().len(), 4 * 7 * 3 + 2 * 6 + 6);
    assert_eq!(
        plan.batches()[0].vertex_count as usize,
        plan.vertices().len()
    );
    assert!(plan.vertices().iter().all(|v| v[6..] == [0., 0.]));
    assert_eq!(plan.vertices()[0][..2], [19., 24.]);
}

#[test]
fn preview_border_is_local_and_popups_stay_above_preview() {
    let mut preview = PreviewWindow::new(1);
    preview.set_layout(Layout::new(0., 0., 90., 50.));
    preview.set_selected(true);
    let mut canvas = Canvas::new();
    preview.draw(&mut canvas);
    let plan = compile(&[
        panel(RenderLayer::Overlay),
        panel(RenderLayer::Popup),
        item(RenderLayer::Content, canvas.get_commands()),
        panel(RenderLayer::Content),
        panel(RenderLayer::Background),
    ]);
    let schedule: Vec<_> = plan
        .batches()
        .iter()
        .map(|b| (b.phase, b.texture, b.vertex_count))
        .collect();
    assert_eq!(
        schedule,
        [
            (UiPhase::Background, UiTexture::Atlas, 6),
            (UiPhase::Content, UiTexture::Atlas, 6),
            (UiPhase::Preview, UiTexture::Preview, 6),
            (UiPhase::Preview, UiTexture::Atlas, 24),
            (UiPhase::Popup, UiTexture::Atlas, 6),
            (UiPhase::Overlay, UiTexture::Atlas, 6),
        ]
    );
    let first = plan.batches()[2].first_vertex as usize;
    assert_eq!(plan.vertices()[first + 4][6..], [1., 1.]);
}

#[test]
fn clips_survive_phase_sort_and_empty_clips_discard_geometry() {
    let clip = |rect| item(RenderLayer::Content, &[DrawCommand::ClipRect { rect }]);
    let mut plan = compile(&[
        clip(Rect::new(-8., 13., 19., 99.)),
        panel(RenderLayer::Content),
        clip(Rect::new(150., 40., 20., 20.)),
        panel(RenderLayer::Content),
        item(RenderLayer::Popup, &[DrawCommand::ClearClip]),
        panel(RenderLayer::Popup),
        panel(RenderLayer::Content),
    ]);
    assert_eq!(plan.vertices().len(), 18);
    let batches = plan.batches();
    assert_eq!(
        batches[0].clip,
        Scissor {
            x: 0,
            y: 13,
            width: 11,
            height: 47
        }
    );
    assert_eq!(
        batches[1].clip,
        Scissor {
            x: 0,
            y: 0,
            width: 100,
            height: 60
        }
    );
    assert_eq!(batches[1].first_vertex, 12);
    assert_eq!(batches[2].first_vertex, 6);
    plan.compile(&[], &get_font_atlas().lock(), [100, 60]);
    assert!(plan.vertices().is_empty() && plan.batches().is_empty());
}

#[test]
fn triangle_lists_handle_outlines_degenerate_lines_and_atlas_images() {
    let mut canvas = Canvas::new();
    let p = Point::new(1., 1.);
    let rect = Rect::new(0., 0., 10., 10.);
    canvas.draw_rect_outline(rect, Color::white(), 1.);
    canvas.draw_line(p, p, Color::white(), 1.);
    canvas.draw_triangle(p, Point::new(1., 3.), Point::new(3., 3.), Color::red());
    canvas.draw_image(rect, 2, Rect::new(0.25, 0.5, 0.25, 0.25));
    let plan = compile(&[item(RenderLayer::Content, canvas.get_commands())]);
    assert_eq!(plan.batches()[0].texture, UiTexture::Atlas);
    assert_eq!(plan.vertices().len(), 24 + 3 + 6);
    assert_eq!(plan.vertices()[27][6..], [0.25, 0.5]);
    assert_eq!(plan.vertices()[31][6..], [0.5, 0.75]);
}

#[test]
fn glyphs_use_atlas_uvs_and_missing_font_slots_are_safe() {
    let mut atlas = get_font_atlas().lock();
    let before = atlas.revision();
    atlas.rasterize_char_with_fallback(usize::MAX, '文', 16.);
    assert_eq!(atlas.revision(), before);
    atlas.rasterize_char_with_fallback(0, '文', 16.);
    let glyph = atlas
        .get_char_info(0, '文', 16.)
        .expect("项目字体应包含中文字形");
    let mut plan = UiRenderPlan::default();
    let text = DrawCommand::Text {
        bounds: Point::new(8., 2.),
        width: 72.,
        height: 24.,
        text: "文".as_bytes().to_vec(),
        font_size: 16.,
        font_color: Color::red(),
        alignment: crate::TextAlignment::default(),
    };
    plan.compile(
        &[item(RenderLayer::Content, &[text.clone(), text])],
        &atlas,
        [100, 60],
    );
    assert_eq!(plan.batches().len(), 1);
    assert_eq!(plan.vertices().len(), 12);
    assert_eq!(plan.vertices()[0][2..6], [1., 0., 0., 1.]);
    assert_eq!(plan.vertices()[0][6..], [glyph.uv_x, glyph.uv_y]);
    assert_eq!(
        plan.vertices()[4][6..],
        [glyph.uv_x + glyph.uv_w, glyph.uv_y + glyph.uv_h]
    );
}

#[test]
fn rounded_stroke_respects_corners_in_the_same_batch() {
    let mut canvas = Canvas::new();
    canvas.draw_rect(
        Rect::new(5., 5., 40., 20.),
        &Style::new()
            .with_background(Color::white())
            .with_border(Color::black(), 1., 6.),
    );
    let plan = compile(&[item(RenderLayer::Content, canvas.get_commands())]);
    assert_eq!(plan.batches().len(), 1);
    let outline: Vec<_> = plan.vertices().iter().filter(|v| v[2] == 0.).collect();
    assert!(!outline.is_empty());
    for v in outline {
        assert!((5. ..=45.).contains(&v[0]) && (5. ..=25.).contains(&v[1]));
        assert!((v[0] - 11.).hypot(v[1] - 11.) >= 4.99);
    }
}
