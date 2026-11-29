//! Paths stroked on the GPU: a line along the outline at its width, trimmed to part of each
//! contour (by length, round past the start of a closed one), broken into dashes, ended by
//! caps on an open line, and each change drawn anew rather than found in the cache.
use veylvik_document::vector::{FillRule, PathCommand, PathCommand::*, PathMask};
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 96;
const H: u32 = 96;

fn render(renderer: &Renderer, path: nodes::Path) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let node = Node::new("Line", Operation::Path(path), &[]);
    doc.output = node.id;
    doc.nodes = [(node.id, node)].into_iter().collect();
    doc.validate().unwrap();
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
fn alpha(pixels: &[[f32; 4]], x: u32, y: u32) -> f32 {
    pixels[(y * W + x) as usize][3]
}
/// The square from (20, 20) to (76, 76), 224 px round, starting at its top left corner.
fn square() -> PathMask {
    PathMask {
        keys: Vec::new(),
        fill_rule: FillRule::NonZero,
        commands: vec![
            Move { to: [20.0, 20.0] },
            Line { to: [76.0, 20.0] },
            Line { to: [76.0, 76.0] },
            Line { to: [20.0, 76.0] },
            Close {},
        ],
    }
}
fn stroked(geometry: PathMask, width: f32) -> nodes::Path {
    nodes::Path {
        fill: false,
        stroke_width: width.into(),
        ..nodes::Path::filled(geometry)
    }
}

#[test]
#[ignore = "requires Vulkan"]
fn a_stroke_follows_the_outline_and_trim_dashes_and_caps_shape_it() {
    let renderer = Renderer::new().unwrap();
    // Stroked, not filled: the line is opaque, the inside and outside clear.
    let out = render(&renderer, stroked(square(), 6.0));
    assert!(alpha(&out, 48, 20) > 0.99, "{}", alpha(&out, 48, 20));
    assert!(alpha(&out, 48, 22) > 0.99 && alpha(&out, 48, 18) > 0.99);
    assert_eq!(alpha(&out, 48, 48), 0.0);
    assert_eq!(alpha(&out, 48, 12), 0.0);
    // Filled and stroked: the inside too.
    let both = nodes::Path {
        fill: true,
        ..stroked(square(), 6.0)
    };
    let out = render(&renderer, both);
    assert!(alpha(&out, 48, 48) > 0.99 && alpha(&out, 48, 18) > 0.99);
    // Trim to the first quarter: the top edge only.
    let mut top = stroked(square(), 6.0);
    top.trim_end = 0.25.into();
    let out = render(&renderer, top.clone());
    assert!(alpha(&out, 48, 20) > 0.99);
    assert_eq!(alpha(&out, 76, 48), 0.0);
    assert_eq!(alpha(&out, 20, 48), 0.0);
    // Slid by three quarters: the left edge, then on round past the start along the top.
    top.trim_offset = 0.75.into();
    top.trim_end = 0.5.into();
    let out = render(&renderer, top);
    assert!(alpha(&out, 20, 48) > 0.99, "{}", alpha(&out, 20, 48));
    assert!(alpha(&out, 48, 20) > 0.99);
    assert_eq!(alpha(&out, 76, 48), 0.0);
    assert_eq!(alpha(&out, 48, 76), 0.0);
    // Dashes of 8 px with gaps of 8 px along the top edge from x = 20.
    let mut dashed = stroked(square(), 4.0);
    dashed.dash = 8.0.into();
    dashed.gap = 8.0.into();
    let out = render(&renderer, dashed);
    assert!(alpha(&out, 24, 20) > 0.99, "{}", alpha(&out, 24, 20));
    assert_eq!(alpha(&out, 32, 20), 0.0, "{}", alpha(&out, 32, 20));
    assert!(alpha(&out, 40, 20) > 0.99);
    // An open line: flat caps stop at its ends, square caps reach half the width beyond.
    let line = PathMask {
        keys: Vec::new(),
        fill_rule: FillRule::NonZero,
        commands: vec![
            PathCommand::Move { to: [30.0, 48.0] },
            PathCommand::Line { to: [66.0, 48.0] },
        ],
    };
    assert!(!line.is_closed());
    let flat = render(&renderer, stroked(line.clone(), 10.0));
    assert!(alpha(&flat, 48, 48) > 0.99);
    assert_eq!(alpha(&flat, 27, 48), 0.0);
    let mut square_caps = stroked(line, 10.0);
    square_caps.line.caps = vector::LineCap::Square;
    let out = render(&renderer, square_caps);
    assert!(alpha(&out, 27, 48) > 0.99, "{}", alpha(&out, 27, 48));
}
#[test]
#[ignore = "requires Vulkan"]
fn a_trim_keyed_over_time_draws_the_line_on_and_each_frame_is_drawn_anew() {
    let renderer = Renderer::new().unwrap();
    let mut path = stroked(square(), 6.0);
    // Trim end from 0 at 0 s to 1 at 1 s: half way at half a second.
    path.trim_end = serde_json::from_value(serde_json::json!({
        "kind": "linear",
        "keys": [
            {"time": {"ticks": 0, "rate": 1}, "value": 0.0},
            {"time": {"ticks": 1, "rate": 1}, "value": 1.0}
        ]
    }))
    .unwrap();
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let node = Node::new("Line", Operation::Path(path), &[]);
    doc.output = node.id;
    doc.nodes = [(node.id, node)].into_iter().collect();
    doc.validate().unwrap();
    let plan = Plan::compile(&doc).unwrap();
    let at = |ticks: i64| {
        let frame = renderer
            .render_gpu_cached(
                &plan,
                RenderRequest::full(Time::new(ticks, 24).unwrap()),
                &ImageInputs::default(),
            )
            .unwrap();
        renderer.read_frame(&frame).unwrap().pixels
    };
    // At 0 s nothing; at half a second the top and right edges; at 1 s all four.
    let start = at(0);
    assert!(start.iter().all(|p| p[3] == 0.0));
    let half = at(12);
    assert!(alpha(&half, 48, 20) > 0.99 && alpha(&half, 76, 48) > 0.99);
    assert_eq!(alpha(&half, 48, 76), 0.0);
    let whole = at(24);
    assert!(alpha(&whole, 48, 76) > 0.99 && alpha(&whole, 20, 48) > 0.99);
}
