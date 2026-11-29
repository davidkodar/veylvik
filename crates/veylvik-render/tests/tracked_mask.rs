//! A Path mask on a Planar track follows the tracked surface from the moment it is drawn against, reads the track as motion only, and is never served from the cache at another place.
use veylvik_document::{
    Composition, Node, NodeId, Operation, Time,
    planar::{Quad, Sample, Track},
    vector::{FillRule, PathCommand, PathMask},
};
use veylvik_render::{ImageInputs, Plan, RenderRequest, Renderer};

const SIZE: u32 = 64;
fn at(seconds: i64) -> Time {
    Time::new(seconds, 1).unwrap()
}
/// A surface that slides a quarter of the frame right each second.
fn sliding() -> Track {
    let quad = |dx: f64| -> Quad {
        [[0.25, 0.25], [0.5, 0.25], [0.5, 0.5], [0.25, 0.5]].map(|[x, y]| [x + dx, y])
    };
    let sample = |seconds: i64| Sample {
        time: at(seconds),
        corners: quad(0.25 * seconds as f64),
        features: Vec::new(),
        rms_pixels: 0.0,
        motion: None,
    };
    Track {
        reference_time: at(0),
        reference: quad(0.0),
        region: None,
        samples: vec![sample(0), sample(1), sample(2)],
    }
}
/// A square 16 px a side with its corner at (16, 16).
fn square() -> PathMask {
    let [a, b] = [16.0, 32.0];
    PathMask {
        keys: Vec::new(),
        fill_rule: FillRule::NonZero,
        commands: vec![
            PathCommand::Move { to: [a, a] },
            PathCommand::Line { to: [b, a] },
            PathCommand::Line { to: [b, b] },
            PathCommand::Line { to: [a, b] },
            PathCommand::Close {},
        ],
    }
}
/// Footage that does not exist under a Planar track, and a square on the track.
fn tracked(tracked_at: Option<Time>) -> (Composition, NodeId) {
    let footage = Node::new(
        "Plate",
        Operation::Footage(veylvik_document::nodes::Footage {
            asset: "absent.mov".into(),
            timing: Default::default(),
            placement: Default::default(),
            colour: Default::default(),
            layer: None,
            fallback: String::new(),
        }),
        &[],
    );
    let track = Node::new(
        "Track",
        Operation::PlanarTrack(veylvik_document::nodes::PlanarTrack {
            data: Box::new(sliding()),
        }),
        &[("image", footage.id)],
    );
    let mask = Node::new(
        "Roto",
        Operation::Path(veylvik_document::nodes::Path {
            geometry: square(),
            tracked_at,
            ..veylvik_document::nodes::Path::filled(Default::default())
        }),
        &[("track", track.id)],
    );
    let id = mask.id;
    let mut doc = veylvik_document::blank(SIZE, SIZE, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 72;
    doc.nodes = [footage, track, mask]
        .into_iter()
        .map(|n| (n.id, n))
        .collect();
    doc.output = id;
    doc.validate().unwrap();
    (doc, id)
}
/// Coverage along the row through the square's middle.
fn row(renderer: &Renderer, doc: &Composition, seconds: i64) -> Vec<f32> {
    let frame = renderer
        .render_gpu_cached(
            &Plan::compile(doc).unwrap(),
            RenderRequest::full(at(seconds)),
            &ImageInputs::default(),
        )
        .unwrap();
    let pixels = renderer.read_frame(&frame).unwrap().pixels;
    (0..SIZE as usize)
        .map(|x| pixels[24 * SIZE as usize + x][3])
        .collect()
}
/// The covered columns of a row.
fn covered(row: &[f32]) -> std::ops::Range<usize> {
    let first = row.iter().position(|a| *a > 0.5).unwrap();
    let last = row.iter().rposition(|a| *a > 0.5).unwrap();
    first..last + 1
}

#[test]
#[ignore = "requires Vulkan"]
fn a_mask_on_a_planar_track_follows_the_surface_from_where_it_was_drawn() {
    let renderer = Renderer::new().unwrap();
    // Drawn against the track's reference frame (0 s): there it is where it was drawn, and
    // it slides 16 px a second with the surface. Each moment is its own picture, though the
    // shape's own geometry never changes.
    let (doc, _) = tracked(None);
    assert!(
        Plan::compile(&doc).unwrap().required_assets().is_empty(),
        "the track is read as motion: the footage under it is never needed"
    );
    assert_eq!(covered(&row(&renderer, &doc, 0)), 16..32);
    assert_eq!(covered(&row(&renderer, &doc, 1)), 32..48);
    assert_eq!(covered(&row(&renderer, &doc, 2)), 48..64);
    assert_eq!(covered(&row(&renderer, &doc, 0)), 16..32);
    // Drawn against 1 s, where the surface had already slid 16 px: there it is where it was
    // drawn, and a second earlier it sits 16 px further left.
    let (doc, _) = tracked(Some(at(1)));
    assert_eq!(covered(&row(&renderer, &doc, 1)), 16..32);
    assert_eq!(covered(&row(&renderer, &doc, 0)), 0..16);
    // Without the track it stays put.
    let (mut doc, mask) = tracked(None);
    doc.nodes.get_mut(&mask).unwrap().inputs.clear();
    assert_eq!(covered(&row(&renderer, &doc, 2)), 16..32);
}
#[test]
fn a_masks_track_input_takes_only_a_planar_track() {
    let (mut doc, mask) = tracked(None);
    let solid = Node::new(
        "Not a track",
        Operation::Solid(veylvik_document::nodes::Solid { color: [1.0; 4] }),
        &[],
    );
    doc.nodes
        .get_mut(&mask)
        .unwrap()
        .inputs
        .insert("track".into(), solid.id);
    doc.nodes.insert(solid.id, solid);
    let refused = doc.validate().unwrap_err().0;
    assert!(
        refused.contains("takes an enabled Planar track"),
        "{refused}"
    );
}
#[test]
fn an_edit_seen_on_a_tracked_frame_goes_back_through_the_track() {
    let track = sliding();
    let mut path = veylvik_document::nodes::Path {
        geometry: square(),
        tracked_at: None,
        ..veylvik_document::nodes::Path::filled(Default::default())
    };
    let xs = |shape: &PathMask| -> Vec<f32> {
        shape
            .commands
            .iter()
            .filter_map(|c| match c {
                PathCommand::Move { to } | PathCommand::Line { to } => Some(to[0]),
                _ => None,
            })
            .collect()
    };
    // At 1 s the square is seen 16 px right of where it was drawn; nudged 4 px more there,
    // it is kept 4 px right of where it was drawn, and seen where it was put.
    let mut shown = path.shown_at(Some(&track), at(1), SIZE, SIZE).unwrap();
    assert_eq!(xs(&shown), [32.0, 48.0, 48.0, 32.0]);
    shown = shown.moved_by(|[x, y]| [x + 4.0, y]);
    path.edit_shown_at(Some(&track), at(1), SIZE, SIZE, shown)
        .unwrap();
    let close = |a: Vec<f32>, b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3);
    assert!(
        close(xs(&path.geometry), [20.0, 36.0, 36.0, 20.0]),
        "{:?}",
        xs(&path.geometry)
    );
    assert!(close(
        xs(&path.shown_at(Some(&track), at(1), SIZE, SIZE).unwrap()),
        [36.0, 52.0, 52.0, 36.0]
    ));
    assert!(close(
        xs(&path.shown_at(Some(&track), at(2), SIZE, SIZE).unwrap()),
        [52.0, 68.0, 68.0, 52.0]
    ));
    // A keyed mask takes the edit as a key at that moment, in the same drawn frame.
    let mut keyed = veylvik_document::nodes::Path {
        geometry: square(),
        tracked_at: None,
        ..veylvik_document::nodes::Path::filled(Default::default())
    };
    keyed.geometry.set_key(at(0), &square()).unwrap();
    let shown = keyed
        .shown_at(Some(&track), at(2), SIZE, SIZE)
        .unwrap()
        .moved_by(|[x, y]| [x - 8.0, y]);
    keyed
        .edit_shown_at(Some(&track), at(2), SIZE, SIZE, shown)
        .unwrap();
    assert_eq!(keyed.geometry.keys.len(), 2);
    assert!(close(
        xs(&keyed.geometry.at(at(2)).unwrap()),
        [8.0, 24.0, 24.0, 8.0]
    ));
}
