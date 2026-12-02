use std::sync::Arc;
use veylvik_document::*;
use veylvik_render::*;

const W: u32 = 128;
const H: u32 = 128;
/// A bright 2 x 2 star at the middle of a black frame (and a dim one at the corner),
/// with diffraction spikes set by `set`.
fn spiked(set: impl FnOnce(&mut nodes::DiffractionSpikes)) -> Vec<[f32; 4]> {
    let mut sky = vec![[0.0, 0.0, 0.0, 1.0]; (W * H) as usize];
    for (x, y) in [(63, 63), (64, 63), (63, 64), (64, 64)] {
        sky[(y * W + x) as usize] = [20.0, 20.0, 20.0, 1.0];
    }
    spiked_sky(sky, set)
}
fn spiked_sky(
    mut sky: Vec<[f32; 4]>,
    set: impl FnOnce(&mut nodes::DiffractionSpikes),
) -> Vec<[f32; 4]> {
    let renderer = Renderer::on_shared_device().unwrap();
    sky[(10 * W + 10) as usize] = [0.8, 0.8, 0.8, 1.0];
    let mut inputs = ImageInputs::default();
    inputs.insert("sky", Arc::new(Image::new(W, H, sky).unwrap()));
    let image = Node::new(
        "sky",
        Operation::Image(nodes::Image {
            asset: "sky".into(),
        }),
        &[],
    );
    let mut spikes = nodes::DiffractionSpikes {
        points: 4,
        angle: 0.0.into(),
        length: 48.0.into(),
        intensity: 1.0.into(),
        threshold: 1.0.into(),
        fringe: 0.0.into(),
        secondary: 0.0.into(),
    };
    set(&mut spikes);
    let node = Node::new(
        "spikes",
        Operation::DiffractionSpikes(spikes),
        &[("image", image.id)],
    );
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    doc.frame_count = 1;
    doc.output = node.id;
    doc.nodes = [image, node].into_iter().map(|n| (n.id, n)).collect();
    let plan = Plan::compile(&doc).unwrap();
    let frame = renderer
        .render_gpu_cached(
            &plan,
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &inputs,
        )
        .unwrap();
    renderer.read_frame(&frame).unwrap().pixels
}
fn at(pixels: &[[f32; 4]], x: u32, y: u32) -> [f32; 4] {
    pixels[(y * W + x) as usize]
}
#[test]
#[ignore = "requires Vulkan"]
fn a_bright_star_casts_rays_along_its_points_and_nothing_else_changes() {
    let four = spiked(|_| {});
    // Rays right, down, left and up, fading out; nothing on the diagonals.
    for (x, y) in [(84, 64), (64, 84), (43, 64), (64, 43)] {
        assert!(
            at(&four, x, y)[1] > 0.05,
            "no ray at {x},{y}: {:?}",
            at(&four, x, y)
        );
    }
    assert!(at(&four, 74, 64)[1] > at(&four, 100, 64)[1]);
    assert!(at(&four, 79, 79)[1] < 1e-4, "{:?}", at(&four, 79, 79));
    // Beyond the length, dark; the dim star below the threshold casts nothing; alpha kept.
    assert!(at(&four, 64 + 60, 64)[1] < 1e-4);
    assert!(at(&four, 20, 10)[1] < 1e-4 && at(&four, 10, 20)[1] < 1e-4);
    assert_eq!(at(&four, 10, 10), [0.8, 0.8, 0.8, 1.0]);
    assert!(four.iter().all(|p| p[3] == 1.0));
    // Turned 45 degrees, the rays are on the diagonals instead.
    let turned = spiked(|s| s.angle = 45.0.into());
    assert!(at(&turned, 79, 79)[1] > 0.05);
    assert!(at(&turned, 84, 64)[1] < 1e-4);
    // Six points: one at 60 degrees; the secondary pair goes across the first ray.
    let six = spiked(|s| {
        s.points = 6;
        s.secondary = 0.5.into();
    });
    let (c, d) = (
        60f32.to_radians().cos() * 16.0,
        60f32.to_radians().sin() * 16.0,
    );
    assert!(at(&six, (64.0 + c) as u32, (64.0 + d) as u32)[1] > 0.05);
    assert!(at(&six, 64, 80)[1] > 0.02, "secondary");
    assert!(at(&six, 64, 80)[1] < at(&six, 80, 64)[1]);
    // A fringe makes the far part of a ray redder than its near part.
    let fringed = spiked(|s| s.fringe = 1.0.into());
    let (near, far) = (at(&fringed, 70, 64), at(&fringed, 100, 64));
    assert!(far[0] / far[2] > near[0] / near[2], "{near:?} {far:?}");
}

/// A star of light 80 at (64 + shift, 64), spread over the pixels it falls between as a
/// star sliding across the frame is: its rays' light far out along the ray to the right.
fn ray_of_star_at(shift: f32) -> f32 {
    let mut sky = vec![[0.0, 0.0, 0.0, 1.0]; (W * H) as usize];
    let x = 64.0 + shift;
    let (left, part) = (x.floor() as u32, x - x.floor());
    for (px, share) in [(left, 1.0 - part), (left + 1, part)] {
        for (py, down) in [(63u32, 0.5f32), (64, 0.5)] {
            let v = 80.0 * share * down;
            sky[(py * W + px) as usize] = [v, v, v, 1.0];
        }
    }
    let p = spiked_sky(sky, |_| {});
    // The ray to the right, past the star (which moves with it by under a pixel).
    (78..100).map(|x| at(&p, x, 63)[1] + at(&p, x, 64)[1]).sum()
}
#[test]
#[ignore = "requires Vulkan"]
fn a_star_sliding_across_the_pixels_keeps_its_rays() {
    // Its light falls on one column, then shares two, as it moves a fraction of a pixel:
    // the rays it casts stay the same (no flicker as a pixel crosses the threshold).
    let rays: Vec<f32> = [0.0, 0.25, 0.5, 0.75]
        .into_iter()
        .map(ray_of_star_at)
        .collect();
    eprintln!("rays as the star slides: {rays:?}");
    let (low, high) = rays
        .iter()
        .fold((f32::MAX, 0.0f32), |(l, h), &r| (l.min(r), h.max(r)));
    assert!(low > 0.0 && high < 1.15 * low, "{rays:?}");
}
