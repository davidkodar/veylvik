//! Fracture breaks solids into pieces that together are the whole, and Rigid bodies lets them fall from Start on onto the floor, the same way every time it is asked.
use veylvik_document::{nodes::*, *};
use veylvik_scene::{Geometry, evaluate, math};

const W: u32 = 1920;
const H: u32 = 1080;
fn seconds(s: f64) -> Time {
    Time::new((s * 24.0).round() as i64, 24).unwrap()
}
fn op(kind: &registry::NodeType) -> Operation {
    serde_json::from_value(kind.default_operation()).unwrap()
}
fn add(doc: &mut Composition, label: &str, op: Operation, inputs: &[(&str, NodeId)]) -> NodeId {
    let node = Node::new(label, op, inputs);
    let id = node.id;
    doc.nodes.insert(id, node);
    id
}
/// A cube `side` pixels across in the frame's middle, broken into `pieces`.
fn broken_cube(doc: &mut Composition, side: f32, pieces: u32) -> (NodeId, NodeId) {
    let mut cube = op(&registry::SHAPE_3D);
    if let Operation::Shape3d(s) = &mut cube {
        s.kind = ShapeKind::Cube;
        s.size_x = side.into();
        s.size_y = side.into();
        s.size_z = side.into();
    }
    let cube = add(doc, "cube", cube, &[]);
    let mut fracture = op(&FRACTURE_3D);
    if let Operation::Fracture3d(f) = &mut fracture {
        f.pieces = pieces;
        f.seed = 4;
    }
    let broken = add(doc, "broken", fracture, &[("scene", cube)]);
    (cube, broken)
}
/// The box round every object of a scene, in the world.
fn reach(scene: &veylvik_scene::Scene) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for o in &scene.objects {
        let mesh = veylvik_scene::mesh(o).unwrap();
        for v in &mesh.vertices {
            let p = math::point(&o.world, v.position);
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    (lo, hi)
}

#[test]
fn a_broken_cube_is_its_pieces_and_they_fall_onto_the_floor_from_start_on() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let (cube, broken) = broken_cube(&mut doc, 200.0, 16);
    let whole = evaluate(&doc, cube, seconds(0.0)).unwrap();
    let pieces = evaluate(&doc, broken, seconds(0.0)).unwrap();
    assert!(pieces.objects.len() >= 12, "{}", pieces.objects.len());
    assert!(
        pieces
            .objects
            .iter()
            .all(|o| matches!(o.geometry, Geometry::Piece(_)))
    );
    // Together they fill the cube's box exactly.
    let (a, b) = (reach(&whole), reach(&pieces));
    for k in 0..3 {
        assert!(
            (a.0[k] - b.0[k]).abs() < 0.01 && (a.1[k] - b.1[k]).abs() < 0.01,
            "{a:?} {b:?}"
        );
    }
    let mut rigid = op(&RIGID_BODIES_3D);
    if let Operation::RigidBodies3d(r) = &mut rigid {
        r.start = 0.5.into();
    }
    let falling = add(&mut doc, "falling", rigid, &[("scene", broken)]);
    // Before Start, as they were.
    let early = evaluate(&doc, falling, seconds(0.25)).unwrap();
    let worlds = |s: &veylvik_scene::Scene| s.objects.iter().map(|o| o.world).collect::<Vec<_>>();
    assert_eq!(worlds(&early), worlds(&pieces));
    // Later, down on the floor at the frame's bottom edge and spread over it.
    let late = evaluate(&doc, falling, seconds(4.0)).unwrap();
    assert_eq!(late.objects.len(), pieces.objects.len());
    let (lo, hi) = reach(&late);
    assert!(
        hi[1] < H as f32 + 3.0 && hi[1] > H as f32 - 10.0,
        "{lo:?} {hi:?}"
    );
    assert!(
        lo[1] > a.0[1] + 50.0,
        "the pile is lower than the cube was: {lo:?}"
    );
    // Asked again, out of order, the same moments are the same.
    let middle = evaluate(&doc, falling, seconds(1.5)).unwrap();
    assert_eq!(
        worlds(&evaluate(&doc, falling, seconds(4.0)).unwrap()),
        worlds(&late)
    );
    assert_eq!(
        worlds(&evaluate(&doc, falling, seconds(1.5)).unwrap()),
        worlds(&middle)
    );
    // A burst throws them out sideways.
    if let Operation::RigidBodies3d(r) = &mut doc.nodes.get_mut(&falling).unwrap().operation {
        r.burst = 1500.0.into();
        r.burst_y = 120.0.into();
    }
    let thrown = evaluate(&doc, falling, seconds(4.0)).unwrap();
    let (tlo, thi) = reach(&thrown);
    assert!(
        thi[0] - tlo[0] > (hi[0] - lo[0]) * 1.5,
        "{tlo:?} {thi:?} vs {lo:?} {hi:?}"
    );
}

#[test]
fn a_3d_text_breaks_into_its_letters_with_their_holes() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let mut text = op(&registry::TEXT);
    if let Operation::Text(t) = &mut text {
        t.content = "Bi".into();
    }
    let text = add(&mut doc, "words", text, &[]);
    let solid = add(
        &mut doc,
        "solid",
        op(&registry::TEXT_3D),
        &[("outline", text)],
    );
    let mut split = op(&FRACTURE_3D);
    if let Operation::Fracture3d(f) = &mut split {
        f.split = FractureSplit::Letters;
    }
    let letters = add(&mut doc, "letters", split, &[("scene", solid)]);
    let whole = evaluate(&doc, solid, seconds(0.0)).unwrap();
    let apart = evaluate(&doc, letters, seconds(0.0)).unwrap();
    // B (with its two holes), the stem of the i and its dot.
    assert_eq!(apart.objects.len(), 3);
    let area = |s: &veylvik_scene::Scene| -> f32 {
        s.objects
            .iter()
            .map(|o| {
                let m = veylvik_scene::mesh(o).unwrap();
                m.indices[..m.cap_indices]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| {
                        let p = |i: u32| m.vertices[i as usize].position;
                        let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                        ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() * 0.5
                    })
                    .sum::<f32>()
            })
            .sum()
    };
    // The letters' faces cover what the word's did (the B's holes stay open).
    let (a, b) = (area(&whole), area(&apart));
    assert!((a - b).abs() < a * 0.01, "{a} vs {b}");
}

#[test]
fn pieces_land_on_a_collider_and_the_collider_is_drawn() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let (_, broken) = broken_cube(&mut doc, 120.0, 8);
    // A wide shelf 300 pixels below the frame's middle, well above the floor.
    let mut shelf = op(&registry::SHAPE_3D);
    if let Operation::Shape3d(s) = &mut shelf {
        s.kind = ShapeKind::Cube;
        s.size_x = 1000.0.into();
        s.size_y = 40.0.into();
        s.size_z = 1000.0.into();
        s.placement.position = [0.0, 300.0, 0.0].into();
    }
    let shelf = add(&mut doc, "shelf", shelf, &[]);
    let mut rigid = op(&RIGID_BODIES_3D);
    if let Operation::RigidBodies3d(r) = &mut rigid {
        r.start = 0.0.into();
    }
    let falling = add(
        &mut doc,
        "falling",
        rigid,
        &[("scene", broken), ("colliders", shelf)],
    );
    doc.validate().unwrap();
    let late = evaluate(&doc, falling, seconds(3.0)).unwrap();
    // The pieces and the shelf.
    let pieces = late
        .objects
        .iter()
        .filter(|o| matches!(o.geometry, Geometry::Piece(_)))
        .count();
    assert_eq!(late.objects.len(), pieces + 1);
    let lowest = late
        .objects
        .iter()
        .filter(|o| matches!(o.geometry, Geometry::Piece(_)))
        .map(|o| o.world[1][3])
        .fold(f32::NEG_INFINITY, f32::max);
    // Resting on the shelf's top (540 + 300 - 20), nowhere near the floor at 1080.
    assert!(lowest < 820.0 && lowest > 700.0, "{lowest}");
}

#[test]
fn a_bake_is_read_back_as_simulated_and_set_aside_when_the_pieces_change() {
    use std::sync::Arc;
    use veylvik_scene::BakeState;
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let (_, broken) = broken_cube(&mut doc, 160.0, 10);
    let mut rigid = op(&RIGID_BODIES_3D);
    if let Operation::RigidBodies3d(r) = &mut rigid {
        r.start = 0.25.into();
        r.burst = 600.0.into();
    }
    let falling = add(&mut doc, "falling", rigid, &[("scene", broken)]);
    let simulated = evaluate(&doc, falling, seconds(2.0)).unwrap();
    assert_eq!(
        veylvik_scene::rigid_bake_state(&doc, falling).unwrap(),
        BakeState::Simulated
    );
    // Baked over three seconds, written and read back as from a file.
    let bake = veylvik_scene::bake_rigid(&doc, falling, 3.0).unwrap();
    assert!((bake.seconds() - 2.75).abs() < 0.02, "{}", bake.seconds());
    let read = veylvik_rigid::Recording::from_bytes(&bake.to_bytes()).unwrap();
    let name = "a-bake-test.veyrigid";
    veylvik_scene::keep_bake(name, Arc::new(read));
    if let Operation::RigidBodies3d(r) = &mut doc.nodes.get_mut(&falling).unwrap().operation {
        r.bake = name.into();
    }
    assert!(matches!(
        veylvik_scene::rigid_bake_state(&doc, falling).unwrap(),
        BakeState::Baked(_)
    ));
    let worlds = |s: &veylvik_scene::Scene| s.objects.iter().map(|o| o.world).collect::<Vec<_>>();
    assert_eq!(
        worlds(&evaluate(&doc, falling, seconds(2.0)).unwrap()),
        worlds(&simulated)
    );
    // Noted with the settings it was made with: other gravity sets it aside.
    let with = veylvik_scene::bake_settings(&doc.nodes[&falling].operation);
    if let Operation::RigidBodies3d(r) = &mut doc.nodes.get_mut(&falling).unwrap().operation {
        r.baked_with = with;
        r.gravity = 900.0.into();
    }
    assert_eq!(
        veylvik_scene::rigid_bake_state(&doc, falling).unwrap(),
        BakeState::Changed
    );
    assert_ne!(
        worlds(&evaluate(&doc, falling, seconds(2.0)).unwrap()),
        worlds(&simulated)
    );
    if let Operation::RigidBodies3d(r) = &mut doc.nodes.get_mut(&falling).unwrap().operation {
        r.baked_with = None;
    }
    // Broken another way, the bake no longer fits: set aside and simulated.
    if let Operation::Fracture3d(f) = &mut doc.nodes.get_mut(&broken).unwrap().operation {
        f.seed = 99;
    }
    assert_eq!(
        veylvik_scene::rigid_bake_state(&doc, falling).unwrap(),
        BakeState::Stale
    );
    let again = evaluate(&doc, falling, seconds(2.0)).unwrap();
    assert_ne!(worlds(&again), worlds(&simulated));
}

#[test]
fn cut_faces_take_the_inside_look_and_each_piece_still_falls_as_one() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let (_, broken) = broken_cube(&mut doc, 160.0, 6);
    let plain = evaluate(&doc, broken, seconds(0.0)).unwrap().objects.len();
    if let Operation::Fracture3d(f) = &mut doc.nodes.get_mut(&broken).unwrap().operation {
        f.inside = true;
        f.inside_colour = [0.9, 0.2, 0.05].into();
        f.inside_glow = 2.0.into();
    }
    let looked = evaluate(&doc, broken, seconds(0.0)).unwrap();
    // Each piece drawn as its outside and its cut faces, the cut faces glowing red.
    assert_eq!(looked.objects.len(), plain * 2);
    let glowing: Vec<_> = looked
        .objects
        .iter()
        .filter(|o| o.surface.emission > 0.0)
        .collect();
    assert_eq!(glowing.len(), plain);
    assert!(glowing.iter().all(|o| o.surface.colour == [0.9, 0.2, 0.05]));
    // The two halves move together: the same place, every moment of a fall.
    let mut rigid = op(&RIGID_BODIES_3D);
    if let Operation::RigidBodies3d(r) = &mut rigid {
        r.start = 0.0.into();
    }
    let falling = add(&mut doc, "falling", rigid, &[("scene", broken)]);
    let late = evaluate(&doc, falling, seconds(2.0)).unwrap();
    assert_eq!(late.objects.len(), plain * 2);
    for pair in late.objects.as_chunks::<2>().0 {
        assert_eq!(pair[0].world, pair[1].world);
    }
}

#[test]
fn a_camera_aimed_at_a_broken_solid_looks_at_the_middle_of_all_its_pieces() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let (cube, broken) = broken_cube(&mut doc, 200.0, 16);
    if let Operation::Shape3d(s) = &mut doc.nodes.get_mut(&cube).unwrap().operation {
        s.placement.position = Track3::Constant([300.0, -100.0, 0.0]);
    }
    let mut camera = op(&registry::CAMERA_3D);
    if let Operation::Camera3d(c) = &mut camera {
        c.placement.position = Track3::Constant([-200.0, -300.0, 400.0]);
        c.aim_at = Some(cube);
        c.focus_on = Some(cube);
    }
    let camera = add(&mut doc, "camera", camera, &[]);
    let scene = add(
        &mut doc,
        "scene",
        op(&registry::MERGE_SCENES),
        &[("scene", broken), ("scene_2", camera)],
    );
    let s = evaluate(&doc, scene, seconds(0.0)).unwrap();
    assert!(s.objects.len() >= 12);
    // The pieces carry the cube's id; the camera looks at where the cube stood, not at
    // whichever piece came first.
    let (lo, hi) = reach(&s);
    let middle = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
    let cam = s.camera(1, W, H);
    let (at, depth) = cam.project(middle, W, H).unwrap();
    assert!(
        (at[0] - W as f32 / 2.0).abs() < 4.0 && (at[1] - H as f32 / 2.0).abs() < 4.0,
        "{at:?}"
    );
    assert!(
        (cam.focus(&s) - depth).abs() < 4.0,
        "{} {depth}",
        cam.focus(&s)
    );
}
