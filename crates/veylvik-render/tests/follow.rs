//! An Affine transform carries its pivot along a drawn path (turning with it on request)
//! and moves with its parent's transform, through a chain of parents; the path and the
//! parents are read as motion, never made as pictures.
use veylvik_document::vector::{FillRule, PathCommand::*, PathMask};
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 120;
const H: u32 = 80;

fn render(renderer: &Renderer, nodes: Vec<Node>, output: NodeId, seconds: f32) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    doc.output = output;
    doc.nodes = nodes.into_iter().map(|n| (n.id, n)).collect();
    doc.validate().unwrap();
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new((seconds * 24.0) as i64, 24).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
/// The middle of what is drawn, and its width and height.
fn middle(p: &[[f32; 4]]) -> ([f32; 2], [u32; 2]) {
    let (mut sum, mut total) = ([0.0f32; 2], 0.0f32);
    let (mut low, mut high) = ([u32::MAX; 2], [0u32; 2]);
    for (i, px) in p.iter().enumerate() {
        let (x, y) = (i as u32 % W, i as u32 / W);
        if px[3] > 0.5 {
            low = [low[0].min(x), low[1].min(y)];
            high = [high[0].max(x), high[1].max(y)];
        }
        sum[0] += px[3] * (x as f32 + 0.5);
        sum[1] += px[3] * (y as f32 + 0.5);
        total += px[3];
    }
    (
        [sum[0] / total, sum[1] / total],
        [high[0] + 1 - low[0], high[1] + 1 - low[1]],
    )
}
fn rectangle(w: f32, h: f32) -> Node {
    Node::new(
        "plate",
        Operation::Rectangle(nodes::Rectangle {
            x: 20.0.into(),
            y: 20.0.into(),
            width: w.into(),
            height: h.into(),
            ..Default::default()
        }),
        &[],
    )
}
fn line(points: &[[f32; 2]], closed: bool) -> Node {
    let mut commands = vec![Move { to: points[0] }];
    commands.extend(points[1..].iter().map(|p| Line { to: *p }));
    if closed {
        commands.push(Close {});
    }
    Node::new(
        "route",
        Operation::Path(nodes::Path::filled(PathMask {
            keys: Vec::new(),
            fill_rule: FillRule::NonZero,
            commands,
        })),
        &[],
    )
}
fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.6 && (a[1] - b[1]).abs() < 0.6
}

#[test]
#[ignore = "requires Vulkan"]
fn a_layer_travels_along_a_path_and_turns_with_it() {
    let renderer = Renderer::new().unwrap();
    // A plate whose middle, (20, 20), is the pivot that rides the path.
    let along = |share: f32, path: Node, turn: bool, plate: Node| {
        let follow = Node::new(
            "follow",
            Operation::Affine(nodes::Affine {
                along: share.into(),
                turn,
                pivot_x: 20.0.into(),
                pivot_y: 20.0.into(),
                ..Default::default()
            }),
            &[("image", plate.id), ("path", path.id)],
        );
        let id = follow.id;
        render(&renderer, vec![plate, path, follow], id, 0.0)
    };
    let route = || line(&[[20.0, 40.0], [100.0, 40.0]], false);
    assert!(near(
        middle(&along(0.0, route(), false, rectangle(10.0, 10.0))).0,
        [20.0, 40.0]
    ));
    assert!(near(
        middle(&along(0.5, route(), false, rectangle(10.0, 10.0))).0,
        [60.0, 40.0]
    ));
    // An open line stops at its end.
    assert!(near(
        middle(&along(1.7, route(), false, rectangle(10.0, 10.0))).0,
        [100.0, 40.0]
    ));
    // Down a vertical line, a wide plate turned with it stands tall.
    let down = || line(&[[60.0, 10.0], [60.0, 70.0]], false);
    let (at, size) = middle(&along(0.5, down(), true, rectangle(30.0, 6.0)));
    // Turned, a pixel may go either way: the Affine kernel samples at pixel corners and
    // shapes are drawn about pixel centres.
    assert!(
        (at[0] - 60.0).abs() <= 1.1 && (at[1] - 40.0).abs() <= 1.1,
        "{at:?}"
    );
    assert!(size[1] > size[0] * 3, "{size:?}");
    let (_, flat) = middle(&along(0.5, down(), false, rectangle(30.0, 6.0)));
    assert!(flat[0] > flat[1] * 3, "{flat:?}");
    // Round a closed square 60 px a side: a quarter on is its second corner, and one and
    // a quarter laps lands there too.
    let square = || {
        line(
            &[[30.0, 10.0], [90.0, 10.0], [90.0, 70.0], [30.0, 70.0]],
            true,
        )
    };
    assert!(near(
        middle(&along(0.25, square(), false, rectangle(8.0, 8.0))).0,
        [90.0, 10.0]
    ));
    assert!(near(
        middle(&along(1.25, square(), false, rectangle(8.0, 8.0))).0,
        [90.0, 10.0]
    ));
}

#[test]
#[ignore = "requires Vulkan"]
fn a_layer_moves_with_its_parent_and_its_parents_parent() {
    let renderer = Renderer::new().unwrap();
    // The plate's middle starts at (20, 20).
    let moved = |x: f32, image: NodeId, parent: Option<NodeId>| {
        let mut inputs = vec![("image", image)];
        if let Some(parent) = parent {
            inputs.push(("parent", parent));
        }
        Node::new(
            "move",
            Operation::Affine(nodes::Affine {
                x: x.into(),
                y: 5.0.into(),
                ..Default::default()
            }),
            &inputs,
        )
    };
    let plate = rectangle(10.0, 10.0);
    // Grandparent 20 right, parent 30 right, the layer itself 10 right: 60 in all; each
    // 5 down: 15.
    let grandparent = moved(20.0, plate.id, None);
    let parent = moved(30.0, plate.id, Some(grandparent.id));
    let child = moved(10.0, plate.id, Some(parent.id));
    let id = child.id;
    let out = render(
        &renderer,
        vec![plate.clone(), grandparent, parent, child],
        id,
        0.0,
    );
    assert!(near(middle(&out).0, [80.0, 35.0]), "{:?}", middle(&out).0);
    // A parent that turns carries its child round its own pivot.
    let turn = Node::new(
        "turn",
        Operation::Affine(nodes::Affine {
            rotation: 90.0.into(),
            pivot_x: 60.0.into(),
            pivot_y: 40.0.into(),
            ..Default::default()
        }),
        &[("image", plate.id)],
    );
    let child = Node::new(
        "child",
        Operation::Affine(nodes::Affine {
            x: 70.0.into(),
            y: 20.0.into(),
            ..Default::default()
        }),
        &[("image", plate.id), ("parent", turn.id)],
    );
    let id = child.id;
    // (90, 40) turned a quarter clockwise about (60, 40) is (60, 70).
    let out = render(&renderer, vec![plate, turn, child], id, 0.0);
    let at = middle(&out).0;
    assert!(
        (at[0] - 60.0).abs() <= 1.1 && (at[1] - 70.0).abs() <= 1.1,
        "{at:?}"
    );
}
