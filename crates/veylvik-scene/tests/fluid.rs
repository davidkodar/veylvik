//! Fluid turns a scene's closed solids into liquid from Start on: a solid falls as liquid and pools on what it lands on without passing into it, a source pours from Start on, and a bake is read back as simulated and set aside when the sources change.
use std::sync::Arc;
use veylvik_document::{nodes::*, *};
use veylvik_scene::{BakeState, Scene, evaluate};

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
fn shape(doc: &mut Composition, kind: ShapeKind, size: [f32; 3], at: [f32; 3]) -> NodeId {
    let mut s = op(&registry::SHAPE_3D);
    if let Operation::Shape3d(s) = &mut s {
        s.kind = kind;
        s.size_x = size[0].into();
        s.size_y = size[1].into();
        s.size_z = size[2].into();
        s.placement.position = at.into();
    }
    add(doc, "shape", s, &[])
}
fn fluid(
    doc: &mut Composition,
    scene: NodeId,
    colliders: Option<NodeId>,
    set: impl Fn(&mut Fluid3d),
) -> NodeId {
    let mut f = op(&FLUID_3D);
    if let Operation::Fluid3d(f) = &mut f {
        f.start = 0.0.into();
        f.droplet = 12.0.into();
        set(f);
    }
    let mut inputs = vec![("scene", scene)];
    inputs.extend(colliders.map(|c| ("colliders", c)));
    add(doc, "liquid", f, &inputs)
}
/// Every vertex of the scene's liquid surfaces, in the world.
fn surface(scene: &Scene) -> Vec<[f32; 3]> {
    scene
        .objects
        .iter()
        .filter_map(|o| o.shaped.as_ref())
        .flat_map(|s| s.mesh.vertices.iter().map(|v| v.position))
        .collect()
}

#[test]
fn a_ball_of_liquid_lands_on_a_block_and_pools_on_it_without_going_in() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let ball = shape(&mut doc, ShapeKind::Sphere, [200.0; 3], [0.0, -250.0, 0.0]);
    let block = shape(
        &mut doc,
        ShapeKind::Cube,
        [500.0, 200.0, 400.0],
        [0.0, 200.0, 0.0],
    );
    let melt = fluid(&mut doc, ball, Some(block), |f| f.viscosity = 0.3.into());
    // Before Start the ball itself; after, its liquid and the block.
    assert!(
        evaluate(&doc, melt, seconds(-0.5)).unwrap().objects[0]
            .shaped
            .is_none()
    );
    let scene = evaluate(&doc, melt, seconds(1.5)).unwrap();
    assert_eq!(scene.objects.len(), 2);
    let s = surface(&scene);
    assert!(s.len() > 100, "{}", s.len());
    // Nothing inside the block (top at 640, within its sides), most of it on top.
    let inside = |p: &&[f32; 3]| {
        (p[0] - 960.0).abs() < 240.0 && p[2].abs() < 190.0 && p[1] > 650.0 && p[1] < 930.0
    };
    assert_eq!(s.iter().filter(inside).count(), 0);
    let on_top = s
        .iter()
        .filter(|p| (p[0] - 960.0).abs() < 250.0 && p[2].abs() < 200.0 && p[1] < 640.0)
        .count();
    assert!(on_top * 2 > s.len(), "{on_top} of {}", s.len());
}

#[test]
fn a_source_pours_from_start_on_and_the_stream_falls_to_the_floor() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let spout = shape(&mut doc, ShapeKind::Cylinder, [60.0; 3], [0.0, -300.0, 0.0]);
    let pour = fluid(&mut doc, spout, None, |f| {
        f.source = FluidSource::Pour;
        f.rate = 1500.0.into();
        f.pour_for = 1.0.into();
    });
    let early = surface(&evaluate(&doc, pour, seconds(0.25)).unwrap());
    let late = surface(&evaluate(&doc, pour, seconds(1.5)).unwrap());
    assert!(
        !early.is_empty() && late.len() > early.len(),
        "{} then {}",
        early.len(),
        late.len()
    );
    // By then it has reached the floor at the frame's bottom edge.
    let lowest = late.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(lowest > 1060.0 && lowest <= 1082.0, "{lowest}");
}

#[test]
fn a_liquid_bake_is_read_back_as_simulated_and_set_aside_when_the_source_changes() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let ball = shape(&mut doc, ShapeKind::Sphere, [160.0; 3], [0.0, 0.0, 0.0]);
    let melt = fluid(&mut doc, ball, None, |_| ());
    let simulated = surface(&evaluate(&doc, melt, seconds(1.0)).unwrap());
    assert_eq!(
        veylvik_scene::fluid_bake_state(&doc, melt).unwrap(),
        BakeState::Simulated
    );
    let bake = veylvik_scene::bake_fluid(&doc, melt, 2.0).unwrap();
    let read = veylvik_fluid::Recording::from_bytes(&bake.to_bytes()).unwrap();
    let name = "a-liquid-bake-test.veyfluid";
    veylvik_scene::keep_fluid_bake(name, Arc::new(read));
    if let Operation::Fluid3d(f) = &mut doc.nodes.get_mut(&melt).unwrap().operation {
        f.bake = name.into();
    }
    assert!(matches!(
        veylvik_scene::fluid_bake_state(&doc, melt).unwrap(),
        BakeState::Baked(_)
    ));
    // Read back from its 16-bit records: the same surface within a fraction of a pixel.
    let baked = surface(&evaluate(&doc, melt, seconds(1.0)).unwrap());
    assert_eq!(baked.len(), simulated.len());
    let off = baked
        .iter()
        .zip(&simulated)
        .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max))
        .fold(0.0, f32::max);
    assert!(off < 0.5, "{off}");
    // Noted with the settings it was made with: a thicker liquid sets it aside.
    let with = veylvik_scene::bake_settings(&doc.nodes[&melt].operation);
    if let Operation::Fluid3d(f) = &mut doc.nodes.get_mut(&melt).unwrap().operation {
        f.baked_with = with;
        f.viscosity = 0.9.into();
    }
    assert_eq!(
        veylvik_scene::fluid_bake_state(&doc, melt).unwrap(),
        BakeState::Changed
    );
    if let Operation::Fluid3d(f) = &mut doc.nodes.get_mut(&melt).unwrap().operation {
        f.baked_with = None;
    }
    if let Operation::Shape3d(s) = &mut doc.nodes.get_mut(&ball).unwrap().operation {
        s.placement.position = [40.0, 0.0, 0.0].into();
    }
    assert_eq!(
        veylvik_scene::fluid_bake_state(&doc, melt).unwrap(),
        BakeState::Stale
    );
}
