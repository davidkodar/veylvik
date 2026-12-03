//! Volumes: haze lit by the scene's lights and shaded where objects block them, in the preview and when path traced.
use std::sync::Arc;
use veylvik_document::{nodes::*, *};
use veylvik_render::{ImageInputs, Plan, RenderRequest, Renderer};

const W: u32 = 192;
const H: u32 = 108;
fn op(kind: &registry::NodeType) -> Operation {
    serde_json::from_value(kind.default_operation()).unwrap()
}
fn add(doc: &mut Composition, op: Operation, inputs: &[(&str, NodeId)]) -> NodeId {
    let node = Node::new("n", op, inputs);
    let id = node.id;
    doc.nodes.insert(id, node);
    id
}
fn renderer() -> Renderer {
    let renderer = Renderer::new().unwrap();
    renderer.set_scene_renderer(Arc::new(veylvik_render3d::Engine::new(renderer.device())));
    renderer
}
/// Even haze filling the frame, a sun shining down through it from above, and maybe a
/// cube in it shading what is below.
fn hazy(renderer: &Renderer, quality: SceneQuality, cube: bool) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut haze = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut haze {
        v.size_x = 400.0.into();
        v.size_y = 300.0.into();
        v.size_z = 200.0.into();
        v.noise = 0.0.into();
        v.softness = 0.0.into();
        v.density = 0.5.into();
        v.forward = 0.0.into();
    }
    let haze = add(&mut doc, haze, &[]);
    let mut sun = op(&LIGHT_3D);
    if let Operation::Light3d(l) = &mut sun {
        l.kind = LightKind::Sun;
        // Pointing down (+y is down): turned about x.
        l.placement.rotation = [90.0, 0.0, 0.0].into();
        l.intensity = 10.0.into();
    }
    let sun = add(&mut doc, sun, &[]);
    let mut parts = vec![("scene", haze), ("scene_2", sun)];
    if cube {
        let mut c = op(&SHAPE_3D);
        if let Operation::Shape3d(s) = &mut c {
            for side in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
                *side = 40.0.into();
            }
            s.placement.position = [0.0, -60.0, 0.0].into();
        }
        parts.push(("scene_3", add(&mut doc, c, &[])));
    }
    let scene = add(&mut doc, op(&MERGE_SCENES), &parts);
    let mut render = op(&RENDER_SCENE);
    if let Operation::RenderScene(r) = &mut render {
        r.quality = quality;
        r.samples = 256;
    }
    doc.output = add(&mut doc, render, &[("scene", scene)]);
    let pixels = renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels;
    if let Ok(dir) = std::env::var("VOLUME_SHOTS") {
        let mut ppm = format!("P6 {W} {H} 255\n").into_bytes();
        for p in &pixels {
            for c in &p[..3] {
                ppm.push(((c * 0.5).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
        }
        std::fs::write(format!("{dir}/{quality:?}-{cube}.ppm"), ppm).unwrap();
    }
    pixels
}
fn mean(p: &[[f32; 4]], x0: u32, x1: u32, y0: u32, y1: u32) -> [f32; 4] {
    let mut sum = [0.0f32; 4];
    for y in y0..y1 {
        for x in x0..x1 {
            for c in 0..4 {
                sum[c] += p[(y * W + x) as usize][c];
            }
        }
    }
    sum.map(|v| v / ((x1 - x0) * (y1 - y0)) as f32)
}
#[test]
#[ignore = "requires Vulkan"]
fn haze_glows_where_lit_and_is_dark_in_an_objects_shadow() {
    let renderer = renderer();
    let mut glow = Vec::new();
    for quality in [SceneQuality::Preview, SceneQuality::PathTraced] {
        let open = hazy(&renderer, quality, false);
        let shaded = hazy(&renderer, quality, true);
        // Below the cube (it shades the haze beneath it) and off to the side.
        let below = mean(&shaded, W / 2 - 6, W / 2 + 6, H - 20, H - 8);
        let aside = mean(&shaded, 20, 40, H - 20, H - 8);
        let clear = mean(&open, W / 2 - 6, W / 2 + 6, H - 20, H - 8);
        eprintln!(
            "{quality:?}: below the cube {below:?}, aside {aside:?}, without the cube {clear:?}"
        );
        assert!(
            clear[3] > 0.3,
            "{quality:?}: the haze covers the frame: {clear:?}"
        );
        assert!(clear[1] > 0.02, "{quality:?}: lit haze glows: {clear:?}");
        assert!(
            below[1] < 0.93 * aside[1],
            "{quality:?}: a light shaft's shadow: {below:?} {aside:?}"
        );
        glow.push(clear[1]);
    }
    // The preview's haze is as bright as the path traced one (light scattered many times
    // approximated): within a tenth.
    assert!(
        (glow[0] / glow[1] - 1.0).abs() < 0.1,
        "preview {} against path traced {}",
        glow[0],
        glow[1]
    );
}

/// A volume that only swallows light (no scene lights reach it), glowing `glow`; with
/// `wisps`, broken by noise drawn out into filaments.
fn glowing_with(
    renderer: &Renderer,
    quality: SceneQuality,
    glow: f32,
    wisps: Option<f32>,
    quick: bool,
) -> Vec<[f32; 4]> {
    glowing_set(renderer, quality, glow, wisps, quick, |_| {})
}
fn glowing_set(
    renderer: &Renderer,
    quality: SceneQuality,
    glow: f32,
    wisps: Option<f32>,
    quick: bool,
    set: impl FnOnce(&mut Volume3d),
) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut gas = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut gas {
        v.size_x = 400.0.into();
        v.size_y = 300.0.into();
        v.size_z = 200.0.into();
        v.noise = 0.0.into();
        v.softness = 0.0.into();
        v.density = 0.5.into();
        v.absorption = 1.0.into();
        v.glow = glow.into();
        if let Some(wisps) = wisps {
            v.noise = 1.0.into();
            v.noise_size = 60.0.into();
            v.wisps = wisps.into();
        }
        set(v);
    }
    let gas = add(&mut doc, gas, &[]);
    let scene = add(&mut doc, op(&MERGE_SCENES), &[("scene", gas)]);
    let mut render = op(&RENDER_SCENE);
    if let Operation::RenderScene(r) = &mut render {
        r.quality = quality;
        r.samples = 256;
    }
    doc.output = add(&mut doc, render, &[("scene", scene)]);
    renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            RenderRequest {
                scene_quick: quick,
                ..RenderRequest::full(Time::new(0, 1).unwrap())
            },
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels
}
#[test]
#[ignore = "requires Vulkan"]
fn a_glowing_volume_shines_by_itself_alike_in_the_preview_and_traced() {
    let renderer = renderer();
    let mut seen = Vec::new();
    for quality in [SceneQuality::Preview, SceneQuality::PathTraced] {
        // Glow as light given off per 100 pixels (files made before Glow by thickness).
        let old = |glow| {
            glowing_set(&renderer, quality, glow, None, false, |v| {
                v.glow_by_thickness = false
            })
        };
        let dark = mean(&old(0.0), W / 2 - 10, W / 2 + 10, H / 2 - 10, H / 2 + 10);
        let glow = old(1.0);
        let lit = mean(&glow, W / 2 - 10, W / 2 + 10, H / 2 - 10, H / 2 + 10);
        let outer = mean(&glow, 0, 12, H / 2 - 10, H / 2 + 10);
        eprintln!("{quality:?}: without glow {dark:?}, with {lit:?}, towards the edge {outer:?}");
        // Through 200 pixels at density 0.5 the glow adds up to about 2 x (1 - 1/e).
        let light = |c: [f32; 4]| c[0] + c[1] + c[2];
        assert!(light(lit) > 1.6 && light(lit) < 4.0, "{quality:?}: {lit:?}");
        assert!(lit[0] > dark[0] + 0.5, "{quality:?}: {dark:?} {lit:?}");
        // Its colour changes from the outskirts in (the heart is tested on its own).
        assert!(
            (lit[1] / lit[0] - outer[1] / outer[0]).abs() > 0.03,
            "{quality:?}: middle {lit:?}, edge {outer:?}"
        );
        seen.push(lit[0]);
    }
    assert!(
        (seen[0] - seen[1]).abs() < 0.15 * seen[1],
        "preview and traced glow alike: {seen:?}"
    );
}

#[test]
#[ignore = "requires Vulkan"]
fn wispy_gas_is_drawn_out_alike_in_the_preview_and_traced() {
    let renderer = renderer();
    let whole = |p: &[[f32; 4]]| mean(p, 20, W - 20, 10, H - 10);
    let puffs = glowing_with(&renderer, SceneQuality::Preview, 1.0, Some(0.0), false);
    let wisps = glowing_with(&renderer, SceneQuality::Preview, 1.0, Some(1.0), false);
    let traced = glowing_with(&renderer, SceneQuality::PathTraced, 1.0, Some(1.0), false);
    let (a, b, c) = (whole(&puffs), whole(&wisps), whole(&traced));
    eprintln!("puffs {a:?}, wisps {b:?}, traced wisps {c:?}");
    // Drawn out, the gas is another shape: the picture changes a good deal.
    let moved = puffs
        .iter()
        .zip(&wisps)
        .filter(|(p, q)| (p[0] - q[0]).abs() > 0.05)
        .count();
    assert!(moved > (W * H / 4) as usize, "{moved}");
    assert!(b[0] > 0.02, "it still glows: {b:?}");
    assert!(
        (b[0] - c[0]).abs() < 0.15 * c[0],
        "preview {b:?} vs traced {c:?}"
    );
}

#[test]
#[ignore = "requires Vulkan"]
fn the_viewers_quick_volumes_look_as_the_full_ones_and_output_renders_see_the_full_gas() {
    let baking = renderer();
    // A second engine that never bakes.
    let never = renderer();
    let engine = Arc::new(veylvik_render3d::Engine::new(never.device()));
    engine
        .bake_volumes
        .store(false, std::sync::atomic::Ordering::Relaxed);
    never.set_scene_renderer(engine);
    let exact = glowing_with(&never, SceneQuality::Preview, 1.0, Some(1.0), false);
    // An output render (not quick) sees the gas worked out in full: with no light
    // shining through it, the very same picture.
    let output = glowing_with(&baking, SceneQuality::Preview, 1.0, Some(1.0), false);
    assert!(
        output == exact,
        "an output render's camera read the baked grid"
    );
    // A light's way through the gas reads the grid in every render: its soft shading
    // is the full gas's, near enough.
    let (lit, lit_exact) = (
        lit_ball_with(&baking, SceneQuality::Preview, 0.0, 0.8),
        lit_ball_with(&never, SceneQuality::Preview, 0.0, 0.8),
    );
    assert!(lit != lit_exact, "the light's way did not read the grid");
    let (a, b) = (
        mean(&lit, 20, W - 20, 10, H - 10),
        mean(&lit_exact, 20, W - 20, 10, H - 10),
    );
    let close = lit
        .iter()
        .zip(&lit_exact)
        .filter(|(p, q)| (p[0] - q[0]).abs() < 0.05 * q[0].max(0.05))
        .count();
    eprintln!("lit through the grid {a:?}, in full {b:?}, {close} pixels within 5%");
    assert!((a[0] - b[0]).abs() < 0.02 * b[0], "{a:?} vs {b:?}");
    assert!(close > lit.len() * 95 / 100, "{close}");
    // The viewer's quick look, from the grid: the same gas, a little softer.
    let quick = glowing_with(&baking, SceneQuality::Preview, 1.0, Some(1.0), true);
    assert!(quick != exact, "the viewer did not use the grid");
    let whole = |p: &[[f32; 4]]| mean(p, 20, W - 20, 10, H - 10);
    let (a, b) = (whole(&quick), whole(&exact));
    let near = quick
        .iter()
        .zip(&exact)
        .filter(|(p, q)| (p[0] - q[0]).abs() < 0.1 * q[0].max(0.05))
        .count();
    eprintln!(
        "quick {a:?}, exact {b:?}, {near} of {} pixels within a tenth",
        quick.len()
    );
    assert!((a[0] - b[0]).abs() < 0.03 * b[0], "{a:?} vs {b:?}");
    assert!(near > quick.len() * 9 / 10, "{near}");
    // Path traced is always worked out in full, quick or not.
    let traced_quick = glowing_with(&baking, SceneQuality::PathTraced, 1.0, Some(1.0), true);
    let traced_exact = glowing_with(&never, SceneQuality::PathTraced, 1.0, Some(1.0), true);
    assert!(
        traced_quick == traced_exact,
        "a traced picture used the baked grid"
    );
}

#[test]
#[ignore = "requires Vulkan"]
fn swirl_turns_the_gas_round_and_steps_and_the_heart_show() {
    let renderer = renderer();
    let p = SceneQuality::Preview;
    let still = glowing_set(&renderer, p, 1.0, Some(0.0), false, |_| {});
    let turned = glowing_set(&renderer, p, 1.0, Some(0.0), false, |v| {
        v.swirl = 540.0.into();
        v.swirl_falloff = 1.5.into();
    });
    let moved = still
        .iter()
        .zip(&turned)
        .filter(|(a, b)| (a[0] - b[0]).abs() > 0.05)
        .count();
    assert!(moved > still.len() / 4, "swirl changes the gas: {moved}");
    // The viewer's baked grid holds the swirl too.
    let quick = glowing_set(&renderer, p, 1.0, Some(0.0), true, |v| {
        v.swirl = 540.0.into();
        v.swirl_falloff = 1.5.into();
    });
    let whole = |q: &[[f32; 4]]| mean(q, 20, W - 20, 10, H - 10);
    let (a, b) = (whole(&quick), whole(&turned));
    assert!((a[0] - b[0]).abs() < 0.03 * b[0], "{a:?} vs {b:?}");
    // Fewer steps through the gas: another picture.
    let few = glowing_set(&renderer, p, 1.0, Some(0.0), false, |v| v.final_steps = 8);
    assert!(few != still, "final steps are used by output renders");
    // A white-hot heart: the middle turns from teal towards white.
    let hot = glowing_set(&renderer, p, 1.0, None, false, |v| {
        v.size_x = 120.0.into();
        v.size_y = 120.0.into();
        v.heart_colour = [3.0, 3.0, 3.0].into();
    });
    let red = glowing_set(&renderer, p, 1.0, None, false, |v| {
        v.size_x = 120.0.into();
        v.size_y = 120.0.into();
        v.heart_colour = [3.0, 0.3, 0.3].into();
    });
    let at = |q: &[[f32; 4]]| mean(q, W / 2 - 2, W / 2 + 2, H / 2 - 2, H / 2 + 2);
    let (white, reddish) = (at(&hot), at(&red));
    assert!(
        white[2] / white[0] > reddish[2] / reddish[0] + 0.2,
        "the heart's colour shows: {white:?} vs {reddish:?}"
    );
}

/// Particles filling the frame `z` towards the camera from the middle of a slab of gas
/// 200 deep (or none), the particles alone rendered: their mean light.
fn particles_by_gas(renderer: &Renderer, z: f32, density: f32, quick: bool) -> f32 {
    particles_lit_by_gas(renderer, z, density, quick, 0.0)
}
fn particles_lit_by_gas(renderer: &Renderer, z: f32, density: f32, quick: bool, lit: f32) -> f32 {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut gas = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut gas {
        v.size_x = 4000.0.into();
        v.size_y = 4000.0.into();
        v.size_z = 200.0.into();
        v.noise = 0.0.into();
        v.softness = 0.0.into();
        v.density = density.into();
    }
    let gas = add(&mut doc, gas, &[]);
    let scene = add(&mut doc, op(&MERGE_SCENES), &[("scene", gas)]);
    let c = |v: f32| serde_json::json!({"kind": "constant", "value": v});
    let mut settings = registry::PARTICLES.default_operation();
    for (name, value) in [
        ("x", W as f32 / 2.0),
        ("y", H as f32 / 2.0),
        ("width", W as f32 * 3.0),
        ("height", H as f32 * 3.0),
        ("rate", 4000.0),
        ("life", 10.0),
        ("start", -10.0),
        ("speed", 0.0),
        ("gravity", 0.0),
        ("wind", 0.0),
        ("turbulence", 0.0),
        ("z", z),
        ("lit", lit),
    ] {
        settings[name] = c(value);
    }
    let particles: Operation = serde_json::from_value(settings).unwrap();
    doc.output = add(&mut doc, particles, &[("scene", scene)]);
    let mut request = RenderRequest::full(Time::new(0, 1).unwrap());
    request.scene_quick = quick;
    let pixels = renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            request,
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels;
    // Away from the top rows, where the particles' own tables lie.
    mean(&pixels, 10, W - 10, 20, H - 10)[0]
}
#[test]
#[ignore = "requires Vulkan"]
fn particles_behind_gas_are_dimmed_by_it_and_those_in_front_are_not() {
    let renderer = renderer();
    // Optical depth 0.5 per 100 px through 200 px: about a third comes through.
    for quick in [false, true] {
        let behind_clear = particles_by_gas(&renderer, -300.0, 0.0, quick);
        let behind = particles_by_gas(&renderer, -300.0, 0.5, quick);
        let front_clear = particles_by_gas(&renderer, 150.0, 0.0, quick);
        let front = particles_by_gas(&renderer, 150.0, 0.5, quick);
        let inside = particles_by_gas(&renderer, 0.0, 0.5, quick);
        let inside_clear = particles_by_gas(&renderer, 0.0, 0.0, quick);
        println!(
            "quick {quick}: behind {behind} of {behind_clear}, inside {inside} of {inside_clear}, front {front} of {front_clear}"
        );
        assert!(behind_clear > 0.05, "particles are drawn: {behind_clear}");
        let through = behind / behind_clear;
        assert!(
            (through - (-1.0_f32).exp()).abs() < 0.06,
            "behind: {through}"
        );
        let half = inside / inside_clear;
        assert!((half - (-0.5_f32).exp()).abs() < 0.08, "inside: {half}");
        assert!(
            (front / front_clear - 1.0).abs() < 0.01,
            "in front: {front} vs {front_clear}"
        );
    }
    // Lit by the scene, the gas is measured by the pass that makes its shadow maps.
    let clear = particles_lit_by_gas(&renderer, -300.0, 0.0, false, 1.0);
    let behind = particles_lit_by_gas(&renderer, -300.0, 0.5, false, 1.0);
    println!("lit: behind {behind} of {clear}");
    assert!(
        clear > 0.01 && (behind / clear - (-1.0_f32).exp()).abs() < 0.06,
        "lit: {behind} of {clear}"
    );
}

/// Glowing gas with a cube inside it, as the viewer asks for it (quick), maybe rough.
fn cube_in_gas(renderer: &Renderer, rough: bool) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut gas = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut gas {
        v.size_x = 400.0.into();
        v.size_y = 300.0.into();
        v.size_z = 200.0.into();
        v.density = 0.5.into();
        v.glow = 1.0.into();
        v.noise = 1.0.into();
        v.noise_size = 60.0.into();
    }
    let gas = add(&mut doc, gas, &[]);
    let mut cube = op(&SHAPE_3D);
    if let Operation::Shape3d(s) = &mut cube {
        for side in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
            *side = 40.0.into();
        }
    }
    let cube = add(&mut doc, cube, &[]);
    let scene = add(
        &mut doc,
        op(&MERGE_SCENES),
        &[("scene", gas), ("scene_2", cube)],
    );
    doc.output = add(&mut doc, op(&RENDER_SCENE), &[("scene", scene)]);
    renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            RenderRequest {
                scene_quick: true,
                scene_rough: rough,
                ..RenderRequest::full(Time::new(0, 1).unwrap())
            },
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels
}
#[test]
#[ignore = "requires Vulkan"]
fn rough_volumes_look_as_the_viewers_own_and_keep_to_the_solids_edges() {
    let renderer = renderer();
    let quick = cube_in_gas(&renderer, false);
    let rough = cube_in_gas(&renderer, true);
    assert!(rough != quick, "rough frames are stepped at half size");
    let whole = |p: &[[f32; 4]]| mean(p, 4, W - 4, 4, H - 4);
    let (a, b) = (whole(&rough), whole(&quick));
    assert!((a[0] - b[0]).abs() < 0.03 * b[0], "{a:?} vs {b:?}");
    let near = rough
        .iter()
        .zip(&quick)
        .filter(|(p, q)| (p[0] - q[0]).abs() < 0.1 * q[0].max(0.05))
        .count();
    eprintln!(
        "rough {a:?}, quick {b:?}, {near} of {} within a tenth",
        rough.len()
    );
    assert!(near > rough.len() * 9 / 10, "{near}");
    // On the cube's face, gas in front of it only: as the viewer's own.
    let (c, x, y) = (12, W / 2, H / 2);
    let face = |p: &[[f32; 4]]| mean(p, x - c, x + c, y - c, y + c);
    let (f, g) = (face(&rough), face(&quick));
    assert!(
        (f[0] - g[0]).abs() < 0.05 * g[0].max(0.02),
        "{f:?} vs {g:?}"
    );
}

/// A volume filled from a grid kept as if read from a file: dense at the top, a fifth as
/// dense at the bottom, glowing.
fn from_a_file(renderer: &Renderer, quality: SceneQuality, quick: bool) -> Vec<[f32; 4]> {
    let cells = [20u32, 16, 10];
    let mut values = Vec::new();
    for _z in 0..cells[2] {
        for y in 0..cells[1] {
            for _x in 0..cells[0] {
                values.push(1.0 - 0.8 * y as f32 / 15.0);
            }
        }
    }
    veylvik_scene::keep_volume_grid(
        "ramp.nvdb",
        Arc::new(veylvik_scene::VolumeGrid {
            cells,
            voxels: cells,
            values,
            id: 77,
        }),
    );
    glowing_set(renderer, quality, 1.0, None, quick, |v| {
        v.file = "ramp.nvdb".into();
        // A file's grid fills the box whatever the shape.
        v.shape = VolumeShape::Sphere;
        // Thin, so how much it covers follows its density; inside the frame.
        v.density = 0.05.into();
        v.size_x = 160.0.into();
        v.size_y = 96.0.into();
    })
}
#[test]
#[ignore = "requires Vulkan"]
fn a_volume_read_from_a_file_is_drawn_from_its_grid_alike_in_every_render() {
    let renderer = renderer();
    let preview = from_a_file(&renderer, SceneQuality::Preview, false);
    let quick = from_a_file(&renderer, SceneQuality::Preview, true);
    let traced = from_a_file(&renderer, SceneQuality::PathTraced, false);
    let (x0, x1) = (W / 2 - 30, W / 2 + 30);
    for (name, p) in [
        ("preview", &preview),
        ("quick", &quick),
        ("traced", &traced),
    ] {
        let top = mean(p, x0, x1, 12, 20);
        let bottom = mean(p, x0, x1, H - 20, H - 12);
        let corner = mean(p, 18, 24, 9, 14);
        eprintln!("{name}: top {top:?}, bottom {bottom:?}, corner {corner:?}");
        assert!(top[3] > 2.0 * bottom[3], "{name}: denser at the top");
        // A sphere's shape would leave this corner of the box empty.
        assert!(
            corner[3] > 0.5 * top[3],
            "{name}: the whole box, not a sphere"
        );
    }
    // The viewer reads the same grid (with its own, fewer steps).
    let whole = |p: &[[f32; 4]]| mean(p, 20, W - 20, 10, H - 10);
    let (q, f) = (whole(&quick), whole(&preview));
    assert!((q[3] - f[3]).abs() < 0.01 * f[3], "{q:?} vs {f:?}");
    let (a, b) = (whole(&preview), whole(&traced));
    assert!((a[3] - b[3]).abs() < 0.06 * b[3], "{a:?} vs {b:?}");
}

#[test]
#[ignore = "requires Vulkan"]
fn glow_by_thickness_is_the_brightness_of_opaque_gas_at_any_density() {
    let renderer = renderer();
    for quality in [SceneQuality::Preview, SceneQuality::PathTraced] {
        let at = |density: f32, by_thickness: bool| {
            let p = glowing_set(&renderer, quality, 0.5, None, false, |v| {
                v.density = density.into();
                v.glow_by_thickness = by_thickness;
                v.fine_detail = 0.0.into();
            });
            mean(&p, W / 2 - 10, W / 2 + 10, H / 2 - 10, H / 2 + 10)[0]
        };
        // Opaque either way (200 pixels at density 3 or 12): Glow 0.5 x its colour.
        let (thick, thicker) = (at(3.0, true), at(12.0, true));
        eprintln!(
            "{quality:?}: by thickness {thick} / {thicker}, per 100 px {} / {}",
            at(3.0, false),
            at(12.0, false)
        );
        assert!(
            (thick - thicker).abs() < 0.1 * thicker,
            "{quality:?}: {thick} vs {thicker}"
        );
        assert!(thick > 0.2 && thick < 1.0, "{quality:?}: {thick}");
        // The old way it dims as the gas grows denser.
        assert!(at(3.0, false) > 2.5 * at(12.0, false), "{quality:?}");
    }
}

/// How much a picture's red varies from pixel to pixel (its finest structure).
fn fine_structure(p: &[[f32; 4]]) -> f32 {
    let mut sum = 0.0;
    for y in 14..H - 14 {
        for x in 24..W - 24 {
            let at = |dx: i32, dy: i32| {
                p[((y as i32 + dy) as u32 * W + (x as i32 + dx) as u32) as usize][0]
            };
            let mut around = 0.0;
            for dy in -4..=4 {
                for dx in -4..=4 {
                    around += at(dx, dy);
                }
            }
            sum += (at(0, 0) - around / 81.0).abs();
        }
    }
    sum / ((W - 40) * (H - 20)) as f32
}
#[test]
#[ignore = "requires Vulkan"]
fn finer_noise_appears_where_the_camera_can_see_it_and_nowhere_else() {
    let renderer = renderer();
    let p = SceneQuality::Preview;
    let with = |fine: f32, size: f32, detail: f32| {
        glowing_set(&renderer, p, 1.0, Some(0.0), false, |v| {
            v.fine_detail = fine.into();
            v.noise_size = size.into();
            v.detail = detail.into();
            // Thick enough that what is seen is the gas's near side, not layers a few pixels
            // across averaged along a long way in (which they are, rightly, in thin gas).
            v.size_z = 100.0.into();
            v.density = 4.0.into();
        })
    };
    // Coarse noise of two layers: finer ones are many pixels across, and show.
    let (plain, finer) = (with(0.0, 300.0, 2.0), with(1.0, 300.0, 2.0));
    let (a, b) = (fine_structure(&plain), fine_structure(&finer));
    eprintln!("fine structure without {a}, with {b}");
    assert!(b > 1.5 * a, "finer layers add detail up close: {a} vs {b}");
    // Its brightness is kept roughly (over this small patch the coarsest new layer spans
    // only a few cells, so its own average moves it).
    let whole = |q: &[[f32; 4]]| mean(q, 20, W - 20, 10, H - 10)[0];
    assert!((whole(&plain) - whole(&finer)).abs() < 0.3 * whole(&plain));
    // Noise already as fine as a pixel: nothing finer can be seen, nothing changes.
    assert!(
        with(0.0, 60.0, 6.0) == with(1.0, 60.0, 6.0),
        "unseen layers change nothing"
    );
}

/// A clumpy glowing volume and particles born in it: (the gas alone, the particles alone).
fn born_in_gas(renderer: &Renderer) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut gas = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut gas {
        v.shape = VolumeShape::Box;
        v.size_x = 300.0.into();
        v.size_y = 180.0.into();
        v.size_z = 40.0.into();
        v.density = 4.0.into();
        v.glow = 1.0.into();
        v.noise = 1.0.into();
        v.noise_size = 70.0.into();
        v.coverage = 0.55.into();
        v.fine_detail = 0.0.into();
    }
    let gas = add(&mut doc, gas, &[]);
    let scene = add(&mut doc, op(&MERGE_SCENES), &[("scene", gas)]);
    let picture = add(&mut doc, op(&RENDER_SCENE), &[("scene", scene)]);
    let c = |v: f32| serde_json::json!({"kind": "constant", "value": v});
    let mut settings = registry::PARTICLES.default_operation();
    for (name, value) in [
        ("rate", 3000.0),
        ("life", 10.0),
        ("start", -10.0),
        ("speed", 0.0),
        ("gravity", 0.0),
        ("wind", 0.0),
        ("turbulence", 0.0),
        ("lit", 0.0),
        ("size", 1.0),
    ] {
        settings[name] = c(value);
    }
    settings["emit_from"] = serde_json::json!(gas);
    let stars: Operation = serde_json::from_value(settings).unwrap();
    let stars = add(&mut doc, stars, &[("scene", scene)]);
    let render = |output| {
        let mut doc = doc.clone();
        doc.output = output;
        renderer
            .render_frame(
                &Plan::compile(&doc).unwrap(),
                RenderRequest::full(Time::new(0, 1).unwrap()),
                &ImageInputs::default(),
            )
            .unwrap()
            .pixels
    };
    (render(picture), render(stars))
}
#[test]
#[ignore = "requires Vulkan"]
fn particles_born_in_a_volume_lie_where_its_gas_is() {
    let renderer = renderer();
    let (gas, stars) = born_in_gas(&renderer);
    // Where the gas is thick and where it is clear, inside the box's outline.
    let (mut in_gas, mut gas_px, mut in_clear, mut clear_px) = (0.0, 0, 0.0, 0);
    for y in H / 2 - 40..H / 2 + 40 {
        for x in W / 2 - 70..W / 2 + 70 {
            let i = (y * W + x) as usize;
            if gas[i][3] > 0.25 {
                in_gas += stars[i][0];
                gas_px += 1;
            } else if gas[i][3] < 0.03 {
                in_clear += stars[i][0];
                clear_px += 1;
            }
        }
    }
    let (thick, clear) = (
        in_gas / gas_px.max(1) as f32,
        in_clear / clear_px.max(1) as f32,
    );
    eprintln!(
        "stars a pixel: in the gas {thick} ({gas_px} px), in the clear {clear} ({clear_px} px)"
    );
    assert!(
        gas_px > 200 && clear_px > 200,
        "the gas is clumpy: {gas_px} {clear_px}"
    );
    assert!(
        thick > 4.0 * clear,
        "born where the gas is: {thick} vs {clear}"
    );
}

/// A thick ball of gas that only glows where light reaches it, a sun straight above.
fn lit_ball(renderer: &Renderer, quality: SceneQuality, hue: f32) -> Vec<[f32; 4]> {
    lit_ball_with(renderer, quality, hue, 0.0)
}
/// The lit ball broken up by `noise`.
fn lit_ball_with(
    renderer: &Renderer,
    quality: SceneQuality,
    hue: f32,
    noise: f32,
) -> Vec<[f32; 4]> {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut ball = op(&VOLUME_3D);
    if let Operation::Volume3d(v) = &mut ball {
        v.shape = VolumeShape::Sphere;
        for side in [&mut v.size_x, &mut v.size_y, &mut v.size_z] {
            *side = 90.0.into();
        }
        v.density = 6.0.into();
        v.absorption = 1.0.into();
        v.noise = noise.into();
        v.noise_size = 40.0.into();
        v.softness = 0.2.into();
        v.lit_glow = 1.0.into();
        v.hue_spread = hue.into();
        v.glow_colour = [1.0, 0.3, 0.2].into();
        v.core_colour = [1.0, 0.3, 0.2].into();
        v.heart_colour = [1.0, 0.3, 0.2].into();
    }
    let ball = add(&mut doc, ball, &[]);
    let mut sun = op(&LIGHT_3D);
    if let Operation::Light3d(l) = &mut sun {
        l.kind = LightKind::Sun;
        l.placement.rotation = [90.0, 0.0, 0.0].into();
        l.intensity = 2.0.into();
    }
    let sun = add(&mut doc, sun, &[]);
    let dark = add(
        &mut doc,
        {
            let mut e = op(&ENVIRONMENT_3D);
            if let Operation::Environment3d(e) = &mut e {
                e.intensity = 0.0.into();
            }
            e
        },
        &[],
    );
    let scene = add(
        &mut doc,
        op(&MERGE_SCENES),
        &[("scene", ball), ("scene_2", sun), ("scene_3", dark)],
    );
    let mut render = op(&RENDER_SCENE);
    if let Operation::RenderScene(r) = &mut render {
        r.quality = quality;
        r.samples = 256;
    }
    doc.output = add(&mut doc, render, &[("scene", scene)]);
    renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels
}
#[test]
#[ignore = "requires Vulkan"]
fn gas_glows_where_its_lights_reach_it_and_stays_dark_behind() {
    let renderer = renderer();
    let mut seen = Vec::new();
    for quality in [SceneQuality::Preview, SceneQuality::PathTraced] {
        let p = lit_ball(&renderer, quality, 0.0);
        let top = mean(&p, W / 2 - 10, W / 2 + 10, H / 2 - 36, H / 2 - 26)[0];
        let bottom = mean(&p, W / 2 - 10, W / 2 + 10, H / 2 + 26, H / 2 + 36)[0];
        eprintln!("{quality:?}: facing the sun {top}, away from it {bottom}");
        assert!(top > 0.05, "{quality:?}: it glows where lit: {top}");
        assert!(
            top > 4.0 * bottom,
            "{quality:?}: dark behind: {top} vs {bottom}"
        );
        seen.push(mean(&p, W / 2 - 45, W / 2 + 45, H / 2 - 45, H / 2 + 45)[0]);
    }
    assert!(
        (seen[0] - seen[1]).abs() < 0.3 * seen[1],
        "preview and traced alike: {seen:?}"
    );
    // Hue spread turns its colours from place to place.
    let hue_of = |p: &[[f32; 4]]| {
        let c = mean(p, W / 2 - 20, W / 2 + 20, H / 2 - 36, H / 2 - 26);
        c[1] / c[0].max(1e-6)
    };
    let plain = lit_ball(&renderer, SceneQuality::Preview, 0.0);
    let turned = lit_ball(&renderer, SceneQuality::Preview, 1.0);
    eprintln!(
        "green to red without {}, with {}",
        hue_of(&plain),
        hue_of(&turned)
    );
    assert!(
        (hue_of(&turned) - hue_of(&plain)).abs() > 0.1,
        "hue spread turns the colour"
    );
}

/// A disk of glowing gas seen face on (its y axis towards the camera): the light round a
/// ring at half its radius, angle by angle.
fn round_the_ring(pixels: &[[f32; 4]]) -> Vec<f32> {
    (0..48)
        .map(|k| {
            let a = k as f32 / 48.0 * std::f32::consts::TAU;
            let (x, y) = (
                W as f32 / 2.0 + 45.0 * a.cos(),
                H as f32 / 2.0 + 45.0 * a.sin(),
            );
            let p = pixels[y as usize * W as usize + x as usize];
            p[0] + p[1] + p[2]
        })
        .collect()
}
#[test]
#[ignore = "requires Vulkan"]
fn spiral_arms_gather_the_gas_alike_in_every_render() {
    let renderer = renderer();
    let disk = |quality, quick, arms: u32| {
        glowing_set(&renderer, quality, 1.0, None, quick, |v| {
            v.shape = VolumeShape::Sphere;
            v.size_x = 190.0.into();
            v.size_y = 30.0.into();
            v.size_z = 190.0.into();
            v.placement.rotation = [90.0, 0.0, 0.0].into();
            v.density = 0.1.into();
            v.arms = arms;
            v.arm_pitch = 20.0.into();
        })
    };
    let spread = |ring: &[f32]| {
        let most = ring.iter().cloned().fold(0.0, f32::max);
        let least = ring.iter().cloned().fold(f32::MAX, f32::min);
        (most, least)
    };
    let plain = round_the_ring(&disk(SceneQuality::Preview, false, 0));
    eprintln!("ring without arms {plain:?}");
    let (most, least) = spread(&plain);
    assert!(
        least > 0.9 * most,
        "without arms the ring is even: {least} of {most}"
    );
    let ring = round_the_ring(&disk(SceneQuality::Preview, false, 2));
    let (most, least) = spread(&ring);
    assert!(
        least < 0.4 * most,
        "arms leave little between them: {least} of {most}"
    );
    // Two arms: the light rises and falls twice round the ring.
    let peaks = (0..48)
        .filter(|&k| {
            ring[k] > ring[(k + 47) % 48] && ring[k] >= ring[(k + 1) % 48] && ring[k] > 0.7 * most
        })
        .count();
    assert_eq!(peaks, 2, "{ring:?}");
    // The viewer's baked grid and the path tracer draw the same arms.
    let quick = round_the_ring(&disk(SceneQuality::Preview, true, 2));
    let traced = round_the_ring(&disk(SceneQuality::PathTraced, false, 2));
    let alike = |other: &[f32], share: f32| {
        let differ: f32 = ring.iter().zip(other).map(|(a, b)| (a - b).abs()).sum();
        differ < share * ring.iter().sum::<f32>()
    };
    assert!(alike(&quick, 0.1), "{quick:?} vs {ring:?}");
    assert!(alike(&traced, 0.25), "{traced:?} vs {ring:?}");
}

#[test]
#[ignore = "requires Vulkan"]
fn ragged_edges_tear_a_volumes_outline_alike_in_every_render() {
    let renderer = renderer();
    let ball = |quality, quick, ragged: f32| {
        glowing_set(&renderer, quality, 1.0, None, quick, |v| {
            v.shape = VolumeShape::Sphere;
            v.size_x = 150.0.into();
            v.size_y = 90.0.into();
            v.size_z = 150.0.into();
            v.noise = 0.3.into();
            v.noise_size = 40.0.into();
            v.softness = 0.1.into();
            v.density = 2.0.into();
            v.ragged = ragged.into();
        })
    };
    let solid = |p: &[[f32; 4]]| p.iter().map(|q| q[3] > 0.3).collect::<Vec<_>>();
    let (smooth, torn) = (
        solid(&ball(SceneQuality::Preview, false, 0.0)),
        solid(&ball(SceneQuality::Preview, false, 1.0)),
    );
    let changed = smooth.iter().zip(&torn).filter(|(a, b)| a != b).count();
    let inside = smooth.iter().filter(|a| **a).count();
    eprintln!("{changed} of {inside} pixels of the outline moved");
    assert!(
        changed > inside / 10,
        "ragged moves the outline: {changed} of {inside}"
    );
    // The viewer's baked grid and the path tracer tear it the same way.
    let alike = |other: Vec<bool>| {
        let differ = other.iter().zip(&torn).filter(|(a, b)| a != b).count();
        differ < changed / 4
    };
    assert!(
        alike(solid(&ball(SceneQuality::Preview, true, 1.0))),
        "quick look"
    );
    assert!(
        alike(solid(&ball(SceneQuality::PathTraced, false, 1.0))),
        "traced"
    );
}

#[test]
#[ignore = "requires Vulkan"]
fn a_hollow_volume_is_a_shell_alike_in_every_render() {
    let renderer = renderer();
    let ball = |quality, quick, hollow: f32| {
        glowing_set(&renderer, quality, 1.0, None, quick, |v| {
            v.shape = VolumeShape::Sphere;
            for side in [&mut v.size_x, &mut v.size_y, &mut v.size_z] {
                *side = 100.0.into();
            }
            v.softness = 0.05.into();
            v.density = 0.2.into();
            v.hollow = hollow.into();
        })
    };
    // The middle against a point most of the way out (where a ray runs along the wall).
    let middle_to_rim = |p: &[[f32; 4]]| {
        let at = |x: u32, y: u32| p[(y * W + x) as usize][0];
        at(W / 2, H / 2) / at(W / 2 + 40, H / 2).max(1e-6)
    };
    let full = middle_to_rim(&ball(SceneQuality::Preview, false, 0.0));
    let shell = middle_to_rim(&ball(SceneQuality::Preview, false, 0.8));
    eprintln!("middle to rim: full {full}, hollow {shell}");
    assert!(
        full > 1.2,
        "a full ball is brightest through its middle: {full}"
    );
    assert!(shell < 0.8, "a hollow one is brighter at its rim: {shell}");
    for (name, other) in [
        ("quick", ball(SceneQuality::Preview, true, 0.8)),
        ("traced", ball(SceneQuality::PathTraced, false, 0.8)),
    ] {
        let r = middle_to_rim(&other);
        assert!((r - shell).abs() < 0.15, "{name}: {r} vs {shell}");
    }
}

/// A point light at the frame's middle shown as a star of `star` pixels, with maybe a
/// slab of dark gas or a cube between it and the camera: the light at the middle pixel.
fn light_as_star(renderer: &Renderer, star: f32, gas: bool, cube: bool) -> f32 {
    light_as_star_all(renderer, star, 1.0, gas, cube)
}
fn light_as_star_with(renderer: &Renderer, star: f32, brightness: f32) -> f32 {
    light_as_star_all(renderer, star, brightness, false, false)
}
fn light_as_star_all(
    renderer: &Renderer,
    star: f32,
    brightness: f32,
    gas: bool,
    cube: bool,
) -> f32 {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut lamp = op(&LIGHT_3D);
    if let Operation::Light3d(l) = &mut lamp {
        l.kind = LightKind::Point;
        l.colour = [1.0, 0.8, 0.6].into();
        l.star = star.into();
        l.star_brightness = brightness.into();
    }
    let mut parts = vec![("scene", add(&mut doc, lamp, &[]))];
    if gas {
        let mut slab = op(&VOLUME_3D);
        if let Operation::Volume3d(v) = &mut slab {
            v.size_x = 200.0.into();
            v.size_y = 200.0.into();
            v.size_z = 40.0.into();
            v.noise = 0.0.into();
            v.softness = 0.0.into();
            v.density = 2.0.into();
            v.absorption = 1.0.into();
            v.placement.position = [0.0, 0.0, 100.0].into();
        }
        parts.push(("scene_2", add(&mut doc, slab, &[])));
    }
    if cube {
        let mut c = op(&SHAPE_3D);
        if let Operation::Shape3d(s) = &mut c {
            for side in [&mut s.size_x, &mut s.size_y, &mut s.size_z] {
                *side = 30.0.into();
            }
            s.placement.position = [0.0, 0.0, 100.0].into();
        }
        parts.push(("scene_3", add(&mut doc, c, &[])));
    }
    let dark = add(
        &mut doc,
        {
            let mut e = op(&ENVIRONMENT_3D);
            if let Operation::Environment3d(e) = &mut e {
                e.intensity = 0.0.into();
            }
            e
        },
        &[],
    );
    parts.push(("scene_4", dark));
    let scene = add(&mut doc, op(&MERGE_SCENES), &parts);
    doc.output = add(&mut doc, op(&RENDER_SCENE), &[("scene", scene)]);
    let pixels = renderer
        .render_frame(
            &Plan::compile(&doc).unwrap(),
            RenderRequest::full(Time::new(0, 1).unwrap()),
            &ImageInputs::default(),
        )
        .unwrap()
        .pixels;
    let mut most = 0.0f32;
    for y in H / 2 - 2..H / 2 + 2 {
        for x in W / 2 - 2..W / 2 + 2 {
            most = most.max(pixels[(y * W + x) as usize][0]);
        }
    }
    most
}
#[test]
#[ignore = "requires Vulkan"]
fn a_light_can_be_seen_as_a_star_dimmed_by_gas_and_hidden_by_solids() {
    let renderer = renderer();
    let (none, seen, through_gas, behind_cube) = (
        light_as_star(&renderer, 0.0, false, false),
        light_as_star(&renderer, 8.0, false, false),
        light_as_star(&renderer, 8.0, true, false),
        light_as_star(&renderer, 8.0, false, true),
    );
    eprintln!(
        "star: off {none}, seen {seen}, through gas {through_gas}, behind a cube {behind_cube}"
    );
    assert!(none < 0.05, "no star unless asked: {none}");
    assert!(seen > 2.0, "the light is seen where it is: {seen}");
    assert!(
        through_gas < 0.5 * seen && through_gas > 0.0,
        "gas in front dims it: {through_gas}"
    );
    assert!(
        behind_cube < 0.5,
        "a solid in front hides it: {behind_cube}"
    );
    let brighter = light_as_star_with(&renderer, 8.0, 3.0);
    assert!(
        (brighter / seen - 3.0).abs() < 0.3,
        "Star brightness scales it: {seen} vs {brighter}"
    );
}
