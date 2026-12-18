//! 固定可视面积，仅增加面板的屏外数据。测量布局、字形准备和顶点生成，不包含构建树和 GPU。
use hezhou_ui::{
    get_font_atlas, render_plan::UiRenderPlan, GridView, Layout, TreeNode, TreeView, Widget,
    WidgetTree, ICONS,
};
use std::{hint::black_box, time::Instant};

fn project(count: usize) -> WidgetTree {
    let mut tree = WidgetTree::new();
    let view = TreeView::new().with_layout(0., 0., 345., 396.);
    let root = view.id();
    tree.set_root(Box::new(view));
    let icon = ICONS.iter().position(|i| i.name == "cube").unwrap() as u32;
    for i in 0..count {
        let mut node = TreeNode::new(&format!("实体 Entity_{i}"));
        node.set_icon(icon);
        tree.add_widget(Box::new(node), root);
    }
    tree
}

fn assets(count: usize) -> WidgetTree {
    let mut grid = GridView::new().with_cell_size(80.);
    grid.set_layout(Layout::new(0., 0., 900., 180.));
    for i in 0..count {
        grid.add_item(format!("模型 {i}"), i as u64);
    }
    let mut tree = WidgetTree::new();
    tree.set_root(Box::new(grid));
    tree
}

fn sample(name: &str, count: usize, mut tree: WidgetTree) -> (usize, usize) {
    let mut atlas = get_font_atlas().lock();
    let mut plan = UiRenderPlan::default();
    let mut times = Vec::with_capacity(200);
    for i in 0..220 {
        let start = Instant::now();
        plan.prepare(&mut tree, &mut atlas, [1280, 720]);
        black_box(plan.vertices());
        if i >= 20 {
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    times.sort_by(f64::total_cmp);
    let vertices = plan.vertices().len();
    let batches = plan.batches().len();
    assert!(vertices > 0 && batches > 0);
    println!("panel={name} count={count} median_us={:.2} p95_us={:.2} vertices={vertices} batches={batches}", times[100], times[189]);
    (vertices, batches)
}

fn main() {
    for (name, build) in [
        ("project", project as fn(usize) -> WidgetTree),
        ("assets", assets),
    ] {
        let small = sample(name, 50, build(50));
        let large = sample(name, 10_000, build(10_000));
        assert_eq!(small, large, "{name} 屏外项改变了绘制规模");
    }
}
