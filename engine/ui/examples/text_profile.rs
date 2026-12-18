//! 固定字号和字符串的 CPU 文本测量与顶点生成基准。用同一构建配置做前后对照。
use hezhou_ui::{render_plan::UiRenderPlan, *};
use std::{hint::black_box, time::Instant};

fn main() {
    let font = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../fonts/HarmonyOS_Sans_SC.ttf"
    ))
    .unwrap();
    let labels = [
        "场景",
        "图层 Project",
        "方向光 DirectionalLight",
        "金属度 0.32",
        "粗糙度 0.51",
        "预览 16:9",
        "位置 X 1.23",
        "属性检查器",
        "Scripts/RotationScript.cs",
        "搜索资产...",
    ];
    let start = Instant::now();
    let mut atlas = FontAtlas::new();
    let id = atlas.add_font(&font);
    for label in labels {
        for ch in label.chars() {
            atlas.rasterize_char_with_fallback(id, ch, 16.);
        }
    }
    let cold = start.elapsed().as_secs_f64() * 1000.;
    let upload = atlas.changes_since(None).unwrap().with_filter_border();
    let first_upload_bytes = upload.width * upload.height * 4;
    let revision = atlas.revision();
    let data = [RenderData {
        draw_commands: (0..100)
            .map(|i| DrawCommand::Text {
                bounds: Point::new((i % 4) as f32 * 300., (i / 4) as f32 * 28.),
                width: 290.,
                height: 26.,
                text: labels[i % 10].as_bytes().to_vec(),
                font_size: 16.,
                font_color: Color::red(),
                alignment: TextAlignment::default(),
            })
            .collect(),
        layer: RenderLayer::Content,
        widget_id: 0,
        z_index: 0,
        bounds: Rect::zero(),
    }];
    let mut plan = UiRenderPlan::default();
    let mut times = Vec::new();
    for i in 0..220 {
        let start = Instant::now();
        for label in labels.iter().cycle().take(100) {
            black_box(atlas.measure_text(id, label, 16.));
        }
        plan.compile(black_box(&data), &atlas, [1280, 720]);
        black_box(plan.vertices());
        if i >= 20 {
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    times.sort_by(f64::total_cmp);
    assert!(!plan.vertices().is_empty());
    assert_eq!(plan.batches().len(), 1);
    assert!(atlas.changes_since(Some(revision)).is_none());
    println!(
        "cold_ms={cold:.2} median_us={:.2} p95_us={:.2} vertices={} batches={} first_upload_bytes={first_upload_bytes}",
        times[100],
        times[189],
        plan.vertices().len(),
        plan.batches().len()
    );
}
