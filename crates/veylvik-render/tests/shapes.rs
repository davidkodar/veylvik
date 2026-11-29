//! A Shapes node lays its shapes over one another first to last in scene-linear light: HDR
//! colours kept, each shape's stroke in its own colour, opacity and trim per shape, and one
//! filled shape is the same picture as a Path masking a Solid.
use veylvik_document::nodes::{Shape, Shapes};
use veylvik_document::vector::PathMask;
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 120;
const H: u32 = 80;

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
fn shapes(list: Vec<Shape>) -> (Vec<Node>, NodeId) {
    let node = Node::new("Shapes", Operation::Shapes(Shapes { shapes: list }), &[]);
    let id = node.id;
    (vec![node], id)
}
fn at(p: &[[f32; 4]], x: u32, y: u32) -> [f32; 4] {
    p[(y * W + x) as usize]
}
fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
#[ignore = "requires Vulkan"]
fn shapes_lie_over_one_another_in_linear_light_each_in_its_own_colours() {
    let renderer = Renderer::new().unwrap();
    let left = PathMask::rectangle([40.0, 40.0], [30.0, 30.0], 0.0);
    let right = PathMask::rectangle([80.0, 40.0], [30.0, 30.0], 0.0);
    // A bright red square under a half-opaque blue one: red alone, both, blue alone.
    let (nodes, id) = shapes(vec![
        Shape::filled("red", left.clone(), [4.0, 0.0, 0.0, 1.0]),
        Shape::filled("blue", right.clone(), [0.0, 0.0, 1.0, 0.5]),
    ]);
    let out = render(&renderer, nodes, id);
    assert!(
        near(at(&out, 20, 40), [4.0, 0.0, 0.0, 1.0]),
        "{:?}",
        at(&out, 20, 40)
    );
    assert!(
        near(at(&out, 60, 40), [2.0, 0.0, 0.5, 1.0]),
        "{:?}",
        at(&out, 60, 40)
    );
    assert!(near(at(&out, 100, 40), [0.0, 0.0, 0.5, 0.5]));
    assert_eq!(at(&out, 60, 2)[3], 0.0);
    // The other order: blue under red.
    let (nodes, id) = shapes(vec![
        Shape::filled("blue", right.clone(), [0.0, 0.0, 1.0, 0.5]),
        Shape::filled("red", left.clone(), [4.0, 0.0, 0.0, 1.0]),
    ]);
    assert!(near(
        at(&render(&renderer, nodes, id), 60, 40),
        [4.0, 0.0, 0.0, 1.0]
    ));
    // A green stroke on a white fill; then at half opacity; then trimmed to the top edge.
    let stroked = Shape {
        stroke_width: 6.0.into(),
        stroke_color: [0.0, 1.0, 0.0, 1.0],
        ..Shape::filled("plate", left.clone(), [1.0; 4])
    };
    let (nodes, id) = shapes(vec![stroked.clone()]);
    let out = render(&renderer, nodes, id);
    assert!(
        near(at(&out, 40, 10), [0.0, 1.0, 0.0, 1.0]),
        "{:?}",
        at(&out, 40, 10)
    );
    assert!(near(at(&out, 40, 40), [1.0; 4]));
    let (nodes, id) = shapes(vec![Shape {
        opacity: 0.5.into(),
        ..stroked.clone()
    }]);
    let out = render(&renderer, nodes, id);
    assert!(near(at(&out, 40, 40), [0.5; 4]));
    assert!(near(at(&out, 40, 10), [0.0, 0.5, 0.0, 0.5]));
    let (nodes, id) = shapes(vec![Shape {
        fill: false,
        trim_end: 0.25.into(),
        ..stroked
    }]);
    let out = render(&renderer, nodes, id);
    assert!(near(at(&out, 40, 10), [0.0, 1.0, 0.0, 1.0]));
    assert_eq!(at(&out, 10, 40)[3], 0.0);
    assert_eq!(at(&out, 40, 40)[3], 0.0);
}

#[test]
#[ignore = "requires Vulkan"]
fn one_filled_shape_is_the_picture_a_path_masking_a_solid_makes() {
    let renderer = Renderer::new().unwrap();
    // A curved outline, so its edges are antialiased.
    let outline = PathMask::ellipse([58.5, 39.25], [33.3, 21.7]);
    let colour = [0.8, 0.3, 0.1, 0.9];
    let (nodes, id) = shapes(vec![Shape::filled("disc", outline.clone(), colour)]);
    let ours = render(&renderer, nodes, id);
    let path = Node::new(
        "outline",
        Operation::Path(nodes::Path::filled(outline)),
        &[],
    );
    let solid = Node::new(
        "colour",
        Operation::Solid(nodes::Solid { color: colour }),
        &[],
    );
    let layer = Node::new(
        "layer",
        Operation::Mask(nodes::Mask {}),
        &[("image", solid.id), ("mask", path.id)],
    );
    let id = layer.id;
    let theirs = render(&renderer, vec![path, solid, layer], id);
    let worst = ours
        .iter()
        .zip(&theirs)
        .flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a - b).abs()))
        .fold(0.0, f32::max);
    assert!(worst < 1e-5, "{worst}");
    assert!(ours.iter().any(|p| p[3] > 0.0 && p[3] < 0.85));
}

#[test]
#[ignore = "requires Vulkan"]
fn a_shape_moved_is_drawn_anew_not_found_in_the_cache() {
    let renderer = Renderer::new().unwrap();
    let mut node = Node::new(
        "Shapes",
        Operation::Shapes(Shapes {
            shapes: vec![Shape::filled(
                "square",
                PathMask::rectangle([30.0, 30.0], [10.0, 10.0], 0.0),
                [1.0; 4],
            )],
        }),
        &[],
    );
    let id = node.id;
    let before = render(&renderer, vec![node.clone()], id);
    assert!(at(&before, 30, 30)[3] > 0.99);
    // The same node, its shape moved: the picture follows.
    if let Operation::Shapes(shapes) = &mut node.operation {
        shapes.shapes[0].geometry = PathMask::rectangle([90.0, 50.0], [10.0, 10.0], 0.0);
    }
    let after = render(&renderer, vec![node], id);
    assert_eq!(at(&after, 30, 30)[3], 0.0, "the old picture was shown");
    assert!(at(&after, 90, 50)[3] > 0.99);
}
