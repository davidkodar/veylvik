//! A Repeat node in the Steps layout places each copy one step on from the last (a ring
//! from a turn, a row from a move, each copy fainter by the fade), and in the Path layout
//! spreads its copies along a drawn path, turned with it on request.
use veylvik_document::nodes::{Repeat, RepeatMode};
use veylvik_document::vector::{FillRule, PathCommand::*, PathMask};
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 120;
const H: u32 = 120;

fn render(renderer: &Renderer, nodes: Vec<Node>, output: NodeId) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    doc.output = output;
    doc.nodes = nodes.into_iter().map(|n| (n.id, n)).collect();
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
fn alpha(p: &[[f32; 4]], x: u32, y: u32) -> f32 {
    p[(y * W + x) as usize][3]
}
/// A white dot of 8 px about (cx, cy), or a bar `w` wide and 4 tall.
fn plate(cx: f32, cy: f32, w: f32, h: f32) -> Node {
    Node::new(
        "dot",
        Operation::Rectangle(nodes::Rectangle {
            x: cx.into(),
            y: cy.into(),
            width: w.into(),
            height: h.into(),
            ..Default::default()
        }),
        &[],
    )
}
fn repeat(repeat: Repeat, image: NodeId, path: Option<NodeId>) -> Node {
    let mut inputs = vec![("image", image)];
    if let Some(path) = path {
        inputs.push(("path", path));
    }
    Node::new("copies", Operation::Repeat(repeat), &inputs)
}

#[test]
#[ignore = "requires Vulkan"]
fn copies_step_round_a_ring_and_along_a_path() {
    let renderer = Renderer::new().unwrap();
    // A dot 40 px right of the middle, six copies a sixth of a turn apart about the middle:
    // dots at every 60 degrees round a circle of 40 px, nothing at 30 degrees.
    let dot = plate(100.0, 60.0, 8.0, 8.0);
    let ring = repeat(
        Repeat {
            mode: RepeatMode::Steps,
            count: 6.0.into(),
            turn: 60.0.into(),
            step_x: 0.0.into(),
            step_y: 0.0.into(),
            anchor_x: 60.0.into(),
            anchor_y: 60.0.into(),
            ..Default::default()
        },
        dot.id,
        None,
    );
    let id = ring.id;
    let out = render(&renderer, vec![dot.clone(), ring], id);
    for k in 0..6 {
        let a = (k as f32 * 60.0).to_radians();
        let (x, y) = (60.0 + 40.0 * a.cos(), 60.0 + 40.0 * a.sin());
        assert!(alpha(&out, x as u32, y as u32) > 0.5, "copy {k} at {x} {y}");
    }
    let a = 30f32.to_radians();
    assert_eq!(
        alpha(
            &out,
            (60.0 + 40.0 * a.cos()) as u32,
            (60.0 + 40.0 * a.sin()) as u32
        ),
        0.0
    );
    // A row by moving, each copy half as strong as the one before.
    let dot = plate(20.0, 20.0, 8.0, 8.0);
    let row = repeat(
        Repeat {
            mode: RepeatMode::Steps,
            count: 3.0.into(),
            step_x: 30.0.into(),
            step_y: 0.0.into(),
            fade: 0.5.into(),
            ..Default::default()
        },
        dot.id,
        None,
    );
    let id = row.id;
    let out = render(&renderer, vec![dot, row], id);
    assert!((alpha(&out, 20, 20) - 1.0).abs() < 0.01);
    assert!((alpha(&out, 50, 20) - 0.5).abs() < 0.01);
    assert!((alpha(&out, 80, 20) - 0.25).abs() < 0.01);
    // Five bars spread along a vertical line, oriented: each turned to stand along it.
    let line = Node::new(
        "route",
        Operation::Path(nodes::Path::filled(PathMask {
            keys: Vec::new(),
            fill_rule: FillRule::NonZero,
            commands: vec![Move { to: [60.0, 20.0] }, Line { to: [60.0, 100.0] }],
        })),
        &[],
    );
    let bar = plate(20.0, 20.0, 16.0, 4.0);
    let along = |orient: bool| {
        repeat(
            Repeat {
                mode: RepeatMode::Path,
                count: 5.0.into(),
                anchor_x: 20.0.into(),
                anchor_y: 20.0.into(),
                orient,
                ..Default::default()
            },
            bar.id,
            Some(line.id),
        )
    };
    for orient in [false, true] {
        let copies = along(orient);
        let id = copies.id;
        let out = render(&renderer, vec![bar.clone(), line.clone(), copies], id);
        for y in [20, 40, 60, 80, 100] {
            assert!(alpha(&out, 60, y) > 0.5, "{orient} {y}");
            // Flat bars reach 6 px across; turned ones do not.
            assert_eq!(alpha(&out, 66, y) > 0.5, !orient, "{orient} {y}");
        }
    }
}
