//! Cloth in a scene: its planes and image cards become sheets from a moment on, draped over the scene's other solids and the colliders by a simulation worked out once per setup and kept (or read from a bake), so every frame reads the same motion; each sheet is drawn with its points where the cloth is at that moment.
use super::*;
use rigid::{fnv, seconds_to_time, setup_key};
use std::sync::{Arc, Mutex};
use veylvik_document::nodes::{Cloth3d, ClothPin};

/// Seconds of cloth one setup may run to.
pub const MOST_SECONDS: f32 = 300.0;

/// What becomes cloth: flat planes and image cards.
fn is_cloth(o: &Object) -> bool {
    o.instanced.is_none()
        && !o.surface.catcher
        && o.shaped.is_none()
        && matches!(
            o.geometry,
            Geometry::Shape {
                kind: ShapeKind::Plane,
                ..
            } | Geometry::Card { .. }
        )
}
/// What cloth is kept off: everything else that has a surface.
fn collides(o: &Object) -> bool {
    o.instanced.is_none() && !is_cloth(o) && !matches!(o.geometry, Geometry::Splats { .. })
}
/// What the cloth or liquid is kept off on the Colliders input: everything with a
/// surface (a plane or a solid there is an obstacle, never cloth or liquid itself).
fn hit(o: &Object) -> bool {
    o.instanced.is_none() && !matches!(o.geometry, Geometry::Splats { .. })
}
/// A flat sheet's width and height.
fn flat_size(o: &Object) -> [f32; 2] {
    match &o.geometry {
        Geometry::Shape { size, .. } => [size[0], size[1]],
        Geometry::Card { size, .. } => *size,
        _ => [0.0; 2],
    }
}
/// Points across and down a sheet of `size` with `detail` across its longer side.
fn grid(size: [f32; 2], detail: usize) -> (usize, usize) {
    let long = size[0].max(size[1]).max(1e-3);
    let side = |s: f32| ((detail as f32 * s / long).round() as usize).max(2);
    (side(size[0]), side(size[1]))
}
fn pinned(pin: ClothPin, i: usize, j: usize, columns: usize, rows: usize) -> bool {
    let (left, right, top, bottom) = (i == 0, i + 1 == columns, j == 0, j + 1 == rows);
    match pin {
        ClothPin::None => false,
        ClothPin::TopEdge => top,
        ClothPin::TopCorners => top && (left || right),
        ClothPin::LeftEdge => left,
        ClothPin::Corners => (top || bottom) && (left || right),
        ClothPin::AllEdges => left || right || top || bottom,
    }
}
/// The grid's points in the sheet's own frame, as a bendable plane lays them out.
fn local_points(size: [f32; 2], columns: usize, rows: usize) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(columns * rows);
    for j in 0..rows {
        for i in 0..columns {
            let (u, v) = (
                i as f32 / (columns - 1) as f32,
                j as f32 / (rows - 1) as f32,
            );
            out.push([(u - 0.5) * size[0], (v - 0.5) * size[1], 0.0]);
        }
    }
    out
}
/// A sheet's mesh with its points at `points` (in the world): smooth normals, the
/// plane's texture coordinates and winding.
fn sheet_mesh(points: &[[f32; 3]], columns: usize, rows: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let mut normals = vec![[0.0f32; 3]; points.len()];
    for j in 0..rows - 1 {
        for i in 0..columns - 1 {
            let a = (j * columns + i) as u32;
            let (b, c, d) = (a + 1, a + columns as u32 + 1, a + columns as u32);
            for t in [[a, b, c], [a, c, d]] {
                let [p, q, r] = t.map(|k| points[k as usize]);
                let e1 = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                let e2 = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
                let n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                for k in t {
                    for c in 0..3 {
                        normals[k as usize][c] += n[c];
                    }
                }
                mesh.indices.extend(t);
            }
        }
    }
    for (k, p) in points.iter().enumerate() {
        let n = normals[k];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        mesh.vertices.push(veylvik_mesh::Vertex {
            position: *p,
            normal: if l > 1e-12 {
                n.map(|v| v / l)
            } else {
                [0.0, 0.0, 1.0]
            },
            uv: [
                (k % columns) as f32 / (columns - 1) as f32,
                (k / columns) as f32 / (rows - 1) as f32,
            ],
        });
    }
    mesh
}

/// A simulation and the sheets it moves, as they were when it began.
struct Sim {
    world: veylvik_cloth::World,
    sheets: Vec<Object>,
}
type Shared = Arc<Mutex<Sim>>;
static SIMS: Mutex<Vec<(u64, Shared)>> = Mutex::new(Vec::new());
/// Simulations kept at once.
const KEPT_SIMS: usize = 8;

/// The scene below a Cloth node at `time`: before Start as it is, from Start on its
/// planes and cards as cloth where the simulation has moved them.
pub(crate) fn simulate(
    doc: &Graph<'_>,
    id: NodeId,
    c: &Cloth3d,
    child: NodeId,
    colliders: Option<NodeId>,
    time: Time,
    depth: usize,
) -> Result<Scene> {
    let start = f64::from(c.start.at(Time::new(0, 1)?)?);
    let now = time.seconds()?;
    let mut scene = node(doc, child, time, depth + 1)?;
    let colliders_at = |at: Time| -> Result<Scene> {
        match colliders {
            Some(c) => node(doc, c, at, depth + 1),
            None => Ok(Scene::default()),
        }
    };
    if now <= start {
        rigid::merge(&mut scene, colliders_at(time)?);
        return Ok(scene);
    }
    let since = ((now - start) as f32).min(MOST_SECONDS);
    scene.objects.retain(|o| !is_cloth(o));
    let key = setup_key(doc, id);
    let mut place =
        |sheets: &[Object], pose: &dyn Fn(usize) -> Vec<[f32; 3]>, grids: &[(usize, usize)]| {
            for (i, (sheet, &(columns, rows))) in sheets.iter().zip(grids).enumerate() {
                let mesh = sheet_mesh(&pose(i), columns, rows);
                let bounds = mesh_bounds(&mesh);
                let mut o = sheet.clone();
                o.world = math::IDENTITY;
                o.flutter = None;
                o.aim = None;
                o.shaped = Some(Arc::new(Shaped {
                    key: fnv(&format!("{key}:{i}:{}", since.to_bits())),
                    mesh,
                    bounds,
                }));
                scene.objects.push(o);
            }
        };
    let bake = (!c.bake.is_empty()).then(|| baked(&c.bake)).flatten();
    match bake {
        Some(bake)
            if rigid::same_settings(c.baked_with.as_ref(), &Operation::Cloth3d(c.clone()))
                && fits(&bake, &sheets_at(doc, child, start, depth)?, c) =>
        {
            let sheets = sheets_at(doc, child, start, depth)?;
            place(&sheets, &|i| bake.pose(i, since), bake.grids());
        }
        _ => {
            let sim = shared(doc, id, c, child, colliders, start, depth)?;
            let mut sim = sim
                .lock()
                .map_err(|_| Error("a cloth simulation failed earlier".into()))?;
            if !veylvik_cloth::fits_in_memory(sim.world.vertices(), since) {
                return fail(format!(
                    "Cloth: {} points for {since:.0} seconds is more than can be kept; lower Detail",
                    sim.world.vertices()
                ));
            }
            let mut frames = |s: f32| frames_at(doc, child, colliders, start + f64::from(s), depth);
            sim.world.advance(since, &mut frames);
            let sim = &*sim;
            place(
                &sim.sheets,
                &|i| sim.world.pose(i, since),
                &sim.world.grids(),
            );
        }
    }
    rigid::merge(&mut scene, colliders_at(time)?);
    Ok(scene)
}
pub(crate) fn mesh_bounds(mesh: &Mesh) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in &mesh.vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v.position[k]);
            hi[k] = hi[k].max(v.position[k]);
        }
    }
    if mesh.vertices.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    (lo, hi)
}
/// The sheets as they are when the simulation starts.
fn sheets_at(doc: &Graph<'_>, child: NodeId, start: f64, depth: usize) -> Result<Vec<Object>> {
    Ok(node(doc, child, seconds_to_time(start)?, depth + 1)?
        .objects
        .into_iter()
        .filter(is_cloth)
        .collect())
}
/// What the cloth is kept off at a moment: the scene's other solids, then the colliders.
fn colliders_at(
    doc: &Graph<'_>,
    child: NodeId,
    colliders: Option<NodeId>,
    at: Time,
    depth: usize,
) -> Result<(Vec<Object>, Vec<Object>)> {
    let scene = node(doc, child, at, depth + 1)?;
    let mut solids: Vec<Object> = scene
        .objects
        .iter()
        .filter(|o| collides(o))
        .cloned()
        .collect();
    if let Some(c) = colliders {
        solids.extend(node(doc, c, at, depth + 1)?.objects.into_iter().filter(hit));
    }
    let sheets = scene.objects.into_iter().filter(is_cloth).collect();
    Ok((solids, sheets))
}
/// The colliders' and the sheets' frames `seconds` into the composition.
fn frames_at(
    doc: &Graph<'_>,
    child: NodeId,
    colliders: Option<NodeId>,
    seconds: f64,
    depth: usize,
) -> (Vec<math::Mat4>, Vec<math::Mat4>) {
    seconds_to_time(seconds)
        .and_then(|at| colliders_at(doc, child, colliders, at, depth))
        .map(|(solids, sheets)| {
            (
                solids.iter().map(|o| o.world).collect(),
                sheets.iter().map(|o| o.world).collect(),
            )
        })
        .unwrap_or_default()
}
/// A collider's shape in its own frame: a round ball exactly, anything else by its mesh.
pub(crate) fn collider_shape(o: &Object) -> Option<veylvik_cloth::ColliderShape> {
    use veylvik_cloth::ColliderShape;
    let mesh = match &o.geometry {
        Geometry::Shape {
            kind: ShapeKind::Sphere,
            size,
            ..
        } if (size[0] - size[1]).abs() < 1e-3 && (size[0] - size[2]).abs() < 1e-3 => {
            return Some(ColliderShape::Ball {
                radius: size[0] * 0.5,
            });
        }
        // Models' meshes live with the renderer: their box stands in.
        Geometry::Model { size, extent, .. } => {
            veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, extent.map(|e| e * size), 1)
                .ok()?
        }
        _ => mesh(o).ok()?,
    };
    Some(ColliderShape::Mesh {
        vertices: mesh.vertices.iter().map(|v| v.position).collect(),
        triangles: mesh.indices.as_chunks::<3>().0.to_vec(),
    })
}
/// The simulation for this setup: the one kept, or a new one.
fn shared(
    doc: &Graph<'_>,
    id: NodeId,
    c: &Cloth3d,
    child: NodeId,
    colliders: Option<NodeId>,
    start: f64,
    depth: usize,
) -> Result<Shared> {
    let key = setup_key(doc, id);
    let found = SIMS
        .lock()
        .ok()
        .and_then(|sims| sims.iter().find(|s| s.0 == key).map(|s| s.1.clone()));
    if let Some(sim) = found {
        return Ok(sim);
    }
    let made = Arc::new(Mutex::new(begin(doc, c, child, colliders, start, depth)?));
    if let Ok(mut kept) = SIMS.lock() {
        kept.retain(|s| s.0 != key);
        kept.push((key, made.clone()));
        let over = kept.len().saturating_sub(KEPT_SIMS);
        kept.drain(..over);
    }
    Ok(made)
}
/// A simulation set up from the scene as it is at `start`.
fn begin(
    doc: &Graph<'_>,
    c: &Cloth3d,
    child: NodeId,
    colliders: Option<NodeId>,
    start: f64,
    depth: usize,
) -> Result<Sim> {
    let at = seconds_to_time(start)?;
    let (solids, sheets) = colliders_at(doc, child, colliders, at, depth)?;
    let (_, earlier) = colliders_at(
        doc,
        child,
        colliders,
        seconds_to_time(start - 1.0 / 120.0)?,
        depth,
    )?;
    let detail = c.detail.clamp(8, 160) as usize;
    let mut starts = Vec::with_capacity(sheets.len());
    let mut points = 0usize;
    for (s, sheet) in sheets.iter().enumerate() {
        let size = flat_size(sheet);
        let (columns, rows) = grid(size, detail);
        points += columns * rows;
        if points > veylvik_cloth::MOST_VERTICES {
            return fail(format!(
                "Cloth: its sheets hold more than {} points; lower Detail",
                veylvik_cloth::MOST_VERTICES
            ));
        }
        let local = local_points(size, columns, rows);
        // Each point sets off as it was moving just before.
        let velocity = match earlier.get(s).filter(|_| earlier.len() == sheets.len()) {
            Some(was) => local
                .iter()
                .map(|p| {
                    let (a, b) = (math::point(&was.world, *p), math::point(&sheet.world, *p));
                    std::array::from_fn(|k| (b[k] - a[k]) * 120.0)
                })
                .collect(),
            None => Vec::new(),
        };
        starts.push(veylvik_cloth::Sheet {
            columns,
            rows,
            pinned: (0..columns * rows)
                .map(|k| pinned(c.pin, k % columns, k / columns, columns, rows))
                .collect(),
            local,
            world: sheet.world,
            velocity,
        });
    }
    let fixed = solids
        .iter()
        .map(|o| {
            collider_shape(o).map(|shape| veylvik_cloth::Collider {
                shape,
                world: o.world,
            })
        })
        .map(|c| {
            // A solid with no surface still holds its place in the list.
            c.unwrap_or(veylvik_cloth::Collider {
                shape: veylvik_cloth::ColliderShape::Mesh {
                    vertices: Vec::new(),
                    triangles: Vec::new(),
                },
                world: math::IDENTITY,
            })
        })
        .collect();
    let settings = veylvik_cloth::Settings {
        gravity: [0.0, c.gravity.at(at)?, 0.0],
        drag: c.drag.at(at)?.max(0.0),
        air: c.air.at(at)?.max(0.0),
        wind: [c.wind_x.at(at)?, c.wind_y.at(at)?, c.wind_z.at(at)?],
        gusts: c.gusts.at(at)?.clamp(0.0, 1.0),
        stretch: c.stretch.at(at)?.clamp(0.0, 1.0),
        bend: c.bend.at(at)?.clamp(0.0, 1.0),
        friction: c.friction.at(at)?.max(0.0),
        thickness: c.thickness.at(at)?.max(0.1),
        floor: c
            .floor
            .then(|| c.floor_offset.at(at).map(|o| doc.height as f32 + o))
            .transpose()?,
        self_collision: c.self_collision,
        scale: doc.width as f32 / 1920.0,
        seed: c.seed,
    };
    Ok(Sim {
        world: veylvik_cloth::World::new(settings, starts, fixed),
        sheets,
    })
}
/// Where each sheet's corners were as it let go: what a bake recognises its sheets by.
fn marks(sheets: &[Object]) -> Vec<[f32; 3]> {
    sheets
        .iter()
        .flat_map(|o| {
            let [w, h] = flat_size(o).map(|v| v * 0.5);
            [[-w, -h, 0.0], [w, -h, 0.0], [w, h, 0.0], [-w, h, 0.0]]
                .map(|p| math::point(&o.world, p))
        })
        .collect()
}
/// Whether a bake was made for these sheets: as many, each where it was, as finely cut.
fn fits(bake: &veylvik_cloth::Recording, sheets: &[Object], c: &Cloth3d) -> bool {
    let detail = c.detail.clamp(8, 160) as usize;
    bake.grids().len() == sheets.len()
        && sheets
            .iter()
            .zip(bake.grids())
            .all(|(s, g)| grid(flat_size(s), detail) == *g)
        && bake.marks.len() == sheets.len() * 4
        && bake
            .marks
            .iter()
            .zip(marks(sheets))
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 0.5))
}
/// Bakes read from their files, by the name the node gives them.
type Bakes = Vec<(String, Arc<veylvik_cloth::Recording>)>;
static BAKES: Mutex<Bakes> = Mutex::new(Vec::new());
const KEPT_BAKES: usize = 16;
/// Keeps a bake read from the file `name` (as a Cloth node names it), for the node to
/// read instead of simulating.
pub fn keep_cloth_bake(name: &str, bake: Arc<veylvik_cloth::Recording>) {
    if let Ok(mut kept) = BAKES.lock() {
        kept.retain(|b| b.0 != name);
        kept.push((name.to_owned(), bake));
        let over = kept.len().saturating_sub(KEPT_BAKES);
        kept.drain(..over);
    }
}
/// Whether the cloth bake `name` has been read.
pub fn has_cloth_bake(name: &str) -> bool {
    baked(name).is_some()
}
fn baked(name: &str) -> Option<Arc<veylvik_cloth::Recording>> {
    BAKES
        .lock()
        .ok()?
        .iter()
        .find(|b| b.0 == name)
        .map(|b| b.1.clone())
}
/// The Cloth node `id` of `doc`, its scene and colliders.
fn cloth_node(doc: &Composition, id: NodeId) -> Result<(Cloth3d, NodeId, Option<NodeId>)> {
    let n = doc
        .nodes
        .get(&id)
        .ok_or_else(|| Error("the Cloth node is missing".into()))?;
    let Operation::Cloth3d(c) = &n.operation else {
        return fail(format!("{} is not a Cloth node", n.label));
    };
    let child = n
        .inputs
        .get("scene")
        .copied()
        .ok_or_else(|| Error(format!("{}: Cloth needs a scene", n.label)))?;
    Ok((c.clone(), child, n.inputs.get("colliders").copied()))
}
/// The motion of Cloth node `id` worked out to `seconds` into the composition, to keep
/// in a file.
pub fn bake_cloth(doc: &Composition, id: NodeId, seconds: f64) -> Result<veylvik_cloth::Recording> {
    let (c, child, colliders) = cloth_node(doc, id)?;
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    let start = f64::from(c.start.at(Time::new(0, 1)?)?);
    let sim = shared(&graph, id, &c, child, colliders, start, 0)?;
    let mut sim = sim
        .lock()
        .map_err(|_| Error("a cloth simulation failed earlier".into()))?;
    let until = ((seconds - start).max(0.0) as f32).min(MOST_SECONDS);
    if !veylvik_cloth::fits_in_memory(sim.world.vertices(), until) {
        return fail("Cloth: too many points for that long to bake; lower Detail".to_string());
    }
    let mut frames = |s: f32| frames_at(&graph, child, colliders, start + f64::from(s), 0);
    sim.world.advance(until, &mut frames);
    let mut recording = sim.world.recording();
    recording.marks = marks(&sim.sheets);
    Ok(recording)
}
/// The state of Cloth node `id`'s bake in `doc`.
pub fn cloth_bake_state(doc: &Composition, id: NodeId) -> Result<rigid::BakeState> {
    let (c, child, _) = cloth_node(doc, id)?;
    if c.bake.is_empty() {
        return Ok(rigid::BakeState::Simulated);
    }
    let Some(bake) = baked(&c.bake) else {
        return Ok(rigid::BakeState::Unread);
    };
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    if !rigid::same_settings(c.baked_with.as_ref(), &Operation::Cloth3d(c.clone())) {
        return Ok(rigid::BakeState::Changed);
    }
    let start = f64::from(c.start.at(Time::new(0, 1)?)?);
    Ok(if fits(&bake, &sheets_at(&graph, child, start, 0)?, &c) {
        rigid::BakeState::Baked(bake.seconds())
    } else {
        rigid::BakeState::Stale
    })
}
