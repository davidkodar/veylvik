//! Cloth turns a scene's planes into sheets from Start on: pinned edges hold, the wind blows them, they drape over solids without passing into them, and a bake is read back as simulated and set aside when the sheets change.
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
/// A plane `w` x `h` standing in the frame (facing the viewer), `y` below its middle,
/// laid flat when `level`.
fn plane(doc: &mut Composition, w: f32, h: f32, y: f32, level: bool) -> NodeId {
    let mut plane = op(&registry::SHAPE_3D);
    if let Operation::Shape3d(s) = &mut plane {
        s.kind = ShapeKind::Plane;
        s.size_x = w.into();
        s.size_y = h.into();
        s.placement.position = [0.0, y, 0.0].into();
        if level {
            s.placement.rotation = [90.0, 0.0, 0.0].into();
        }
    }
    add(doc, "sheet", plane, &[])
}
fn cloth(
    doc: &mut Composition,
    scene: NodeId,
    colliders: Option<NodeId>,
    set: impl Fn(&mut Cloth3d),
) -> NodeId {
    let mut c = op(&CLOTH_3D);
    if let Operation::Cloth3d(c) = &mut c {
        c.start = 0.0.into();
        c.detail = 24;
        set(c);
    }
    let mut inputs = vec![("scene", scene)];
    inputs.extend(colliders.map(|c| ("colliders", c)));
    add(doc, "cloth", c, &inputs)
}
/// Every point of the scene's cloth, in the world.
fn points(scene: &Scene) -> Vec<[f32; 3]> {
    scene
        .objects
        .iter()
        .filter_map(|o| o.shaped.as_ref())
        .flat_map(|c| c.mesh.vertices.iter().map(|v| v.position))
        .collect()
}

#[test]
fn a_curtain_hangs_from_its_top_edge_and_the_wind_blows_it_out() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let sheet = plane(&mut doc, 600.0, 400.0, 0.0, false);
    let calm = cloth(&mut doc, sheet, None, |c| c.pin = ClothPin::TopEdge);
    let windy = cloth(&mut doc, sheet, None, |c| {
        c.pin = ClothPin::TopEdge;
        c.wind_z = 1500.0.into();
    });
    // Before Start it is the plane itself; after, a sheet of cloth.
    let before = evaluate(&doc, calm, seconds(-0.5)).unwrap();
    assert!(before.objects[0].shaped.is_none());
    let hanging = points(&evaluate(&doc, calm, seconds(2.0)).unwrap());
    assert_eq!(hanging.len(), 24 * 16);
    // The top edge stays where it was, 200 above the frame's middle.
    for p in &hanging[..24] {
        assert!((p[1] - 340.0).abs() < 1e-3 && p[2].abs() < 1e-3, "{p:?}");
    }
    let lowest = hanging.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!((lowest - 740.0).abs() < 30.0, "hangs to {lowest}");
    let blown = points(&evaluate(&doc, windy, seconds(2.0)).unwrap());
    let out = |p: &[[f32; 3]]| p.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
    assert!(
        out(&blown) > out(&hanging) + 100.0,
        "{} vs {}",
        out(&blown),
        out(&hanging)
    );
}

#[test]
fn a_sheet_dropped_on_a_ball_drapes_over_it_without_going_in() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let sheet = plane(&mut doc, 700.0, 700.0, -150.0, true);
    let mut ball = op(&registry::SHAPE_3D);
    if let Operation::Shape3d(s) = &mut ball {
        s.kind = ShapeKind::Sphere;
        s.size_x = 300.0.into();
        s.size_y = 300.0.into();
        s.size_z = 300.0.into();
        s.placement.position = [0.0, 150.0, 0.0].into();
    }
    let ball = add(&mut doc, "ball", ball, &[]);
    let draped = cloth(&mut doc, sheet, Some(ball), |_| ());
    let scene = evaluate(&doc, draped, seconds(3.0)).unwrap();
    // The ball is drawn too.
    assert_eq!(scene.objects.len(), 2);
    let centre = [960.0, 690.0, 0.0];
    let p = points(&scene);
    let nearest = p
        .iter()
        .map(|p| ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) + p[2].powi(2)).sqrt())
        .fold(f32::INFINITY, f32::min);
    assert!(
        nearest > 150.0 && nearest < 160.0,
        "nearest point {nearest} from the middle"
    );
    // Its edges hang down round the ball, above the floor at 1080.
    let lowest = p.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(lowest > 800.0 && lowest < 1080.0, "{lowest}");
}

#[test]
fn a_cloth_bake_is_read_back_as_simulated_and_set_aside_when_the_sheet_changes() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let sheet = plane(&mut doc, 500.0, 300.0, 0.0, false);
    let flag = cloth(&mut doc, sheet, None, |c| {
        c.pin = ClothPin::LeftEdge;
        c.wind_x = 900.0.into();
        c.wind_z = 300.0.into();
        c.gusts = 0.8.into();
    });
    let simulated = points(&evaluate(&doc, flag, seconds(2.0)).unwrap());
    assert_eq!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Simulated
    );
    let bake = veylvik_scene::bake_cloth(&doc, flag, 3.0).unwrap();
    assert!((bake.seconds() - 3.0).abs() < 0.02, "{}", bake.seconds());
    let read = veylvik_cloth::Recording::from_bytes(&bake.to_bytes()).unwrap();
    let name = "a-cloth-bake-test.veycloth";
    veylvik_scene::keep_cloth_bake(name, Arc::new(read));
    if let Operation::Cloth3d(c) = &mut doc.nodes.get_mut(&flag).unwrap().operation {
        c.bake = name.into();
    }
    assert!(matches!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Baked(_)
    ));
    assert_eq!(
        points(&evaluate(&doc, flag, seconds(2.0)).unwrap()),
        simulated
    );
    // Baked with its settings noted: other settings set the bake aside (stronger wind,
    // another motion), the same settings put back read it again.
    let with = veylvik_scene::bake_settings(&doc.nodes[&flag].operation);
    let set_wind = |doc: &mut Composition, wind: f32| {
        if let Operation::Cloth3d(c) = &mut doc.nodes.get_mut(&flag).unwrap().operation {
            c.baked_with = with.clone();
            c.wind_x = wind.into();
        }
    };
    set_wind(&mut doc, 900.0);
    assert!(matches!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Baked(_)
    ));
    set_wind(&mut doc, 1500.0);
    assert_eq!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Changed
    );
    assert_ne!(
        points(&evaluate(&doc, flag, seconds(2.0)).unwrap()),
        simulated
    );
    set_wind(&mut doc, 900.0);
    assert_eq!(
        points(&evaluate(&doc, flag, seconds(2.0)).unwrap()),
        simulated
    );
    // A setting a later Veylvik adds is not compared: a bake noted without it still fits.
    if let Operation::Cloth3d(c) = &mut doc.nodes.get_mut(&flag).unwrap().operation {
        let mut older = with.clone().unwrap();
        older.as_object_mut().unwrap().remove("seed");
        c.baked_with = Some(older);
    }
    assert!(matches!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Baked(_)
    ));
    // A larger flag: the bake no longer fits, and it is simulated again.
    if let Operation::Shape3d(s) = &mut doc.nodes.get_mut(&sheet).unwrap().operation {
        s.size_x = 520.0.into();
    }
    assert_eq!(
        veylvik_scene::cloth_bake_state(&doc, flag).unwrap(),
        BakeState::Stale
    );
    assert_ne!(
        points(&evaluate(&doc, flag, seconds(2.0)).unwrap()),
        simulated
    );
}

#[test]
fn a_plane_on_the_colliders_input_is_a_shelf_the_cloth_lies_on_not_more_cloth() {
    let mut doc = blank(W, H, Time::new(24, 1).unwrap()).unwrap();
    let sheet = plane(&mut doc, 300.0, 300.0, -100.0, true);
    let shelf = plane(&mut doc, 800.0, 800.0, 100.0, true);
    let draped = cloth(&mut doc, sheet, Some(shelf), |c| c.floor = false);
    let scene = evaluate(&doc, draped, seconds(2.0)).unwrap();
    // The shelf is drawn as it is; only the sheet is cloth.
    assert_eq!(
        scene.objects.iter().filter(|o| o.shaped.is_some()).count(),
        1
    );
    // The sheet lies on the shelf at 640 (540 + 100), not fallen past it.
    let p = points(&scene);
    let lowest = p.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(lowest < 640.0 && lowest > 630.0, "{lowest}");
}
