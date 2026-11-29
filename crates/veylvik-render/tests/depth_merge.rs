//! Depth merge on the GPU: the nearer layer in front at each pixel, an empty depth infinitely
//! far, a soft rim keeping its object's depth, softness crossfading equal distances, and a
//! holdout cutting the image where the other layer stands in front.
use std::sync::Arc;
use veylvik_document::{
    Composition, Node, Operation, Scalar, Time,
    nodes::{DepthMerge, Image as ImageNode},
};
use veylvik_render::{Image, ImageInputs, Plan, RenderRequest, Renderer};

const W: u32 = 8;
const H: u32 = 4;
type Pixels = Vec<[f32; 4]>;

/// Every pixel the same.
fn flat(v: [f32; 4]) -> Pixels {
    vec![v; (W * H) as usize]
}
/// `left` on the left half, `right` on the right half.
fn halves(left: [f32; 4], right: [f32; 4]) -> Pixels {
    (0..W * H)
        .map(|i| if i % W < W / 2 { left } else { right })
        .collect()
}
fn depth(d: f32) -> [f32; 4] {
    [d, d, d, 1.0]
}
const NONE: [f32; 4] = [0.0; 4];

fn merged(
    renderer: &Renderer,
    pictures: [Pixels; 4],
    softness: f32,
    holdout: bool,
) -> Vec<[f32; 4]> {
    // An empty list of pixels leaves that input unwired.
    let (names, pictures): (Vec<&str>, Vec<Pixels>) = ["image", "depth", "other", "other_depth"]
        .into_iter()
        .zip(pictures)
        .filter(|(_, p)| !p.is_empty())
        .unzip();
    let sources: Vec<Node> = names
        .iter()
        .map(|name| {
            Node::new(
                name,
                Operation::Image(ImageNode {
                    asset: (*name).into(),
                }),
                &[],
            )
        })
        .collect();
    let wired: Vec<(&str, _)> = names
        .iter()
        .zip(&sources)
        .map(|(n, s)| (*n, s.id))
        .collect();
    let merge = Node::new(
        "Depth merge",
        Operation::DepthMerge(DepthMerge {
            softness: Scalar::Constant { value: softness },
            holdout,
        }),
        &wired,
    );
    let mut doc: Composition = veylvik_document::blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    doc.output = merge.id;
    doc.nodes = sources
        .into_iter()
        .chain([merge])
        .map(|n| (n.id, n))
        .collect();
    doc.validate().unwrap();
    let mut inputs = ImageInputs::default();
    for (name, pixels) in names.iter().zip(pictures) {
        inputs.insert(*name, Arc::new(Image::new(W, H, pixels).unwrap()));
    }
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
}
fn at(pixels: &[[f32; 4]], x: u32, y: u32) -> [f32; 4] {
    pixels[(y * W + x) as usize]
}
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

#[test]
#[ignore = "requires Vulkan"]
fn the_nearer_layer_goes_in_front_and_a_holdout_cuts_where_the_other_stands_before_it() {
    let renderer = Renderer::new().unwrap();
    // Green nearer (3 against 5): green; red nearer: red.
    let out = merged(
        &renderer,
        [flat(RED), flat(depth(5.0)), flat(GREEN), flat(depth(3.0))],
        0.0,
        false,
    );
    assert!(near(at(&out, 3, 1), GREEN), "{:?}", at(&out, 3, 1));
    let out = merged(
        &renderer,
        [flat(RED), flat(depth(2.0)), flat(GREEN), flat(depth(3.0))],
        0.0,
        false,
    );
    assert!(near(at(&out, 3, 1), RED));
    // Where the image has no depth it is infinitely far: green in front on the left half
    // (away from the rim, where the neighbours' depth is borrowed), red on the right.
    let out = merged(
        &renderer,
        [
            flat(RED),
            halves(NONE, depth(2.0)),
            flat(GREEN),
            flat(depth(3.0)),
        ],
        0.0,
        false,
    );
    assert!(near(at(&out, 1, 1), GREEN) && near(at(&out, 6, 1), RED));
    // The pixel just beside the depth's edge borrows its neighbour's distance (2, in front).
    assert!(near(at(&out, 3, 1), RED), "{:?}", at(&out, 3, 1));
    // A soft rim: half-covered red over opaque green, the red in front, is premultiplied over.
    let half = [0.5, 0.0, 0.0, 0.5];
    let out = merged(
        &renderer,
        [flat(half), flat(depth(2.0)), flat(GREEN), flat(depth(3.0))],
        0.0,
        false,
    );
    assert!(
        near(at(&out, 3, 1), [0.5, 0.5, 0.0, 1.0]),
        "{:?}",
        at(&out, 3, 1)
    );
    // Equal distances with softness: halfway between each over the other.
    let out = merged(
        &renderer,
        [flat(half), flat(depth(4.0)), flat(GREEN), flat(depth(4.0))],
        1.0,
        false,
    );
    assert!(
        near(at(&out, 3, 1), [0.25, 0.75, 0.0, 1.0]),
        "{:?}",
        at(&out, 3, 1)
    );
    // Without softness a tie keeps the image in front.
    let out = merged(
        &renderer,
        [flat(half), flat(depth(4.0)), flat(GREEN), flat(depth(4.0))],
        0.0,
        false,
    );
    assert!(near(at(&out, 3, 1), [0.5, 0.5, 0.0, 1.0]));
    // Holdout: the red image (at 5) is cut where the other depth (3, left half) covers it;
    // the other picture is never shown.
    let out = merged(
        &renderer,
        [
            flat(RED),
            flat(depth(5.0)),
            flat(GREEN),
            halves(depth(3.0), NONE),
        ],
        0.0,
        true,
    );
    assert!(near(at(&out, 1, 1), NONE), "{:?}", at(&out, 1, 1));
    assert!(near(at(&out, 6, 1), RED), "{:?}", at(&out, 6, 1));
    // An other layer behind the image cuts nothing.
    let out = merged(
        &renderer,
        [flat(RED), flat(depth(2.0)), flat(GREEN), flat(depth(3.0))],
        0.0,
        true,
    );
    assert!(near(at(&out, 1, 1), RED));
    // A depth left unwired is infinitely far: the other layer goes in front of it.
    let out = merged(
        &renderer,
        [flat(RED), Vec::new(), flat(GREEN), flat(depth(3.0))],
        0.0,
        false,
    );
    assert!(near(at(&out, 3, 1), GREEN), "{:?}", at(&out, 3, 1));
}
