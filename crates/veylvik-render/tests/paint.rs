//! Paint strokes on the GPU: a colour laid up to its opacity and no further, a clone copying from beside it (or from the source input), reveal bringing the image back, strokes showing only for their frames, and strokes riding a Planar track.
use std::sync::Arc;
use veylvik_document::{
    Composition, Node, NodeId, Operation, Time,
    nodes::{Paint, Stroke, StrokeKind},
    planar::{Quad, Sample, Track},
};
use veylvik_render::{Image, ImageInputs, Plan, RenderRequest, Renderer};

const SIZE: u32 = 64;
fn at(ticks: i64, rate: u32) -> Time {
    Time::new(ticks, rate).unwrap()
}
fn stroke(kind: StrokeKind, points: Vec<[f32; 2]>, size: f32) -> Stroke {
    Stroke {
        kind,
        points,
        size,
        softness: 0.0,
        opacity: 1.0,
        colour: [1.0, 0.0, 0.0],
        offset: [0.0; 2],
        from: None,
        until: None,
    }
}
/// A ramp: each pixel's red is its column / 64, opaque.
fn ramp() -> Arc<Image> {
    let pixels = (0..SIZE * SIZE)
        .map(|i| [(i % SIZE) as f32 / 64.0, 0.0, 0.0, 1.0])
        .collect();
    Arc::new(Image::new(SIZE, SIZE, pixels).unwrap())
}
/// The ramp under a Paint node with `strokes`, and anything else wired to it.
fn painted(strokes: Vec<Stroke>, more: Vec<(&str, Node)>, tracked_at: Option<Time>) -> Composition {
    let image = Node::new(
        "Ramp",
        Operation::Image(veylvik_document::nodes::Image {
            asset: "ramp".into(),
        }),
        &[],
    );
    let mut wired: Vec<(&str, NodeId)> = vec![("image", image.id)];
    for (port, node) in &more {
        wired.push((port, node.id));
    }
    let paint = Node::new(
        "Paint",
        Operation::Paint(Paint {
            strokes,
            tracked_at,
        }),
        &wired,
    );
    let mut doc = veylvik_document::blank(SIZE, SIZE, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 72;
    doc.output = paint.id;
    doc.nodes = std::iter::once(image)
        .chain(more.into_iter().flat_map(|(_, node)| {
            // A track's own image input comes along with it.
            let mut nodes = vec![];
            if let Operation::PlanarTrack(_) = &node.operation {
                let plate = Node {
                    id: node.inputs["image"],
                    ..Node::new(
                        "Plate",
                        Operation::Solid(veylvik_document::nodes::Solid { color: [0.0; 4] }),
                        &[],
                    )
                };
                nodes.push(plate);
            }
            nodes.push(node);
            nodes
        }))
        .chain([paint])
        .map(|n| (n.id, n))
        .collect();
    doc.validate().unwrap();
    doc
}
fn render(renderer: &Renderer, doc: &Composition, time: Time) -> Vec<[f32; 4]> {
    let mut inputs = ImageInputs::default();
    inputs.insert("ramp", ramp());
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(doc).unwrap(),
            RenderRequest::full(time),
            &inputs,
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
fn pixel(pixels: &[[f32; 4]], x: u32, y: u32) -> [f32; 4] {
    pixels[(y * SIZE + x) as usize]
}
fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

#[test]
#[ignore = "requires Vulkan"]
fn strokes_paint_clone_and_reveal_in_order_up_to_their_opacity() {
    let renderer = Renderer::new().unwrap();
    let zero = at(0, 1);
    // Paint: red where the brush passes, the ramp untouched elsewhere.
    let doc = painted(
        vec![stroke(StrokeKind::Paint, vec![[32.0, 32.0]], 20.0)],
        vec![],
        None,
    );
    let out = render(&renderer, &doc, zero);
    assert!(
        near(pixel(&out, 32, 32), [1.0, 0.0, 0.0, 1.0]),
        "{:?}",
        pixel(&out, 32, 32)
    );
    assert!(near(pixel(&out, 5, 5), [5.0 / 64.0, 0.0, 0.0, 1.0]));
    // A long green stroke at half opacity: its dabs overlap many times over, and still it
    // covers half: half green, half the ramp's red.
    let mut half = stroke(StrokeKind::Paint, vec![[4.0, 32.0], [60.0, 32.0]], 12.0);
    half.colour = [0.0, 1.0, 0.0];
    half.opacity = 0.5;
    let doc = painted(vec![half], vec![], None);
    let out = render(&renderer, &doc, zero);
    let p = pixel(&out, 30, 32);
    assert!(
        (p[1] - 0.5).abs() < 0.01 && (p[0] - 30.0 / 128.0).abs() < 0.01,
        "{p:?}"
    );
    // Clone: the pixel takes the ramp from 20 px to the right.
    let mut clone = stroke(StrokeKind::Clone, vec![[16.0, 32.0]], 8.0);
    clone.offset = [20.0, 0.0];
    let doc = painted(vec![clone.clone()], vec![], None);
    let out = render(&renderer, &doc, zero);
    assert!(
        near(pixel(&out, 16, 32), [36.0 / 64.0, 0.0, 0.0, 1.0]),
        "{:?}",
        pixel(&out, 16, 32)
    );
    // Reveal: under a big paint stroke, a small reveal brings the ramp back.
    let cover = stroke(StrokeKind::Paint, vec![[32.0, 32.0]], 60.0);
    let reveal = stroke(StrokeKind::Reveal, vec![[40.0, 32.0]], 6.0);
    let doc = painted(vec![cover, reveal], vec![], None);
    let out = render(&renderer, &doc, zero);
    assert!(near(pixel(&out, 40, 32), [40.0 / 64.0, 0.0, 0.0, 1.0]));
    assert!(near(pixel(&out, 30, 32), [1.0, 0.0, 0.0, 1.0]));
    // With the source input wired, a clone copies from it instead.
    let green = Node::new(
        "Green",
        Operation::Solid(veylvik_document::nodes::Solid {
            color: [0.0, 1.0, 0.0, 1.0],
        }),
        &[],
    );
    let doc = painted(vec![clone], vec![("source", green)], None);
    let out = render(&renderer, &doc, zero);
    assert!(
        near(pixel(&out, 16, 32), [0.0, 1.0, 0.0, 1.0]),
        "{:?}",
        pixel(&out, 16, 32)
    );
}
#[test]
#[ignore = "requires Vulkan"]
fn a_stroke_shows_for_its_frames_and_rides_a_planar_track() {
    let renderer = Renderer::new().unwrap();
    // From 1 s until 2 s (not included).
    let mut timed = stroke(StrokeKind::Paint, vec![[32.0, 32.0]], 10.0);
    timed.from = Some(at(1, 1));
    timed.until = Some(at(2, 1));
    let doc = painted(vec![timed], vec![], None);
    let red = |time| {
        near(
            pixel(&render(&renderer, &doc, time), 32, 32),
            [1.0, 0.0, 0.0, 1.0],
        )
    };
    assert!(!red(at(23, 24)));
    assert!(red(at(1, 1)));
    assert!(red(at(47, 24)));
    assert!(!red(at(2, 1)));
    // On a surface sliding a quarter of the frame right each second: drawn at its
    // reference (0 s), the stroke is 16 px right a second later.
    let quad = |dx: f64| -> Quad {
        [[0.25, 0.25], [0.5, 0.25], [0.5, 0.5], [0.25, 0.5]].map(|[x, y]| [x + dx, y])
    };
    let sample = |s: i64| Sample {
        time: at(s, 1),
        corners: quad(0.25 * s as f64),
        features: Vec::new(),
        rms_pixels: 0.0,
        motion: None,
    };
    let track = Node::new(
        "Track",
        Operation::PlanarTrack(veylvik_document::nodes::PlanarTrack {
            data: Box::new(Track {
                reference_time: at(0, 1),
                reference: quad(0.0),
                region: None,
                samples: vec![sample(0), sample(1)],
            }),
        }),
        &[("image", NodeId::new_v4())],
    );
    let doc = painted(
        vec![stroke(StrokeKind::Paint, vec![[20.0, 32.0]], 8.0)],
        vec![("track", track)],
        None,
    );
    let red_at = |time, x| {
        near(
            pixel(&render(&renderer, &doc, time), x, 32),
            [1.0, 0.0, 0.0, 1.0],
        )
    };
    assert!(red_at(at(0, 1), 20) && !red_at(at(0, 1), 36));
    assert!(red_at(at(1, 1), 36) && !red_at(at(1, 1), 20));
}
