//! Fracture and Rigid bodies in a scene: solids broken into pieces (kept between frames by what they were cut from), and a simulation of them falling and colliding from a moment on, worked out once per setup and kept, so every frame reads the same motion.
use super::*;
use std::sync::{Arc, Mutex};
use veylvik_document::nodes::{Fracture3d, FractureSplit, RigidBodies3d};

/// A piece cut from a solid: its closed mesh about its own middle.
pub struct Piece {
    /// Names it: the same cut of the same solid always has the same key.
    pub key: u64,
    /// Its faces from the outside first, its cut faces from index `inside` on.
    pub mesh: Mesh,
    pub bounds: ([f32; 3], [f32; 3]),
    pub inside: usize,
    /// The outside and the cut faces as pieces of their own, when it has both.
    pub parts: Option<[Arc<Piece>; 2]>,
}
impl Piece {
    fn new(key: u64, mesh: Mesh, inside: usize) -> Self {
        let inside = inside.min(mesh.indices.len());
        let parts = (inside > 0 && inside < mesh.indices.len()).then(|| {
            let part = |range: std::ops::Range<usize>, salt: &str| {
                let mut half = Mesh::default();
                for &i in &mesh.indices[range] {
                    half.indices.push(half.vertices.len() as u32);
                    half.vertices.push(mesh.vertices[i as usize]);
                }
                let bounds = veylvik_mesh_bounds(&half);
                Arc::new(Piece {
                    key: fnv(&format!("{key}:{salt}")),
                    mesh: half,
                    bounds,
                    inside: usize::MAX,
                    parts: None,
                })
            };
            [
                part(0..inside, "outside"),
                part(inside..mesh.indices.len(), "inside"),
            ]
        });
        Piece {
            key,
            bounds: veylvik_mesh_bounds(&mesh),
            mesh,
            inside,
            parts,
        }
    }
}
/// Each piece with an inside look as two objects: its outside as it was, and its cut
/// faces in their own look (after the simulation, which moves each piece as one).
pub(crate) fn split_insides(scene: &mut Scene) {
    if scene.objects.iter().all(|o| o.inside.is_none()) {
        return;
    }
    let mut out = Vec::with_capacity(scene.objects.len() * 2);
    for mut o in std::mem::take(&mut scene.objects) {
        let inside = o.inside.take();
        match (inside, &o.geometry) {
            (Some(look), Geometry::Piece(piece)) if piece.parts.is_some() => {
                let [outer, inner] = piece.parts.clone().unwrap_or_else(|| unreachable!());
                out.push(Object {
                    geometry: Geometry::Piece(inner),
                    surface: *look,
                    ..o.clone()
                });
                o.geometry = Geometry::Piece(outer);
                out.push(o);
            }
            _ => out.push(o),
        }
    }
    scene.objects = out;
}
impl std::fmt::Debug for Piece {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Piece({:016x})", self.key)
    }
}
/// Seconds of simulation one setup may run to.
pub const MOST_SECONDS: f32 = 300.0;
/// Bodies one simulation may hold.
pub const MOST_BODIES: usize = 2048;
/// Collision balls across all of them.
const MOST_BALLS: usize = 120_000;

/// What a bake is compared by: a simulation node's settings as written, less the bake
/// itself (and, for a liquid, how smoothly its surface is drawn, which does not move it).
pub fn bake_settings(operation: &Operation) -> Option<serde_json::Value> {
    let mut value = serde_json::to_value(operation).ok()?;
    let fields = value.as_object_mut()?;
    for not_motion in ["bake", "baked_with", "smooth"] {
        fields.remove(not_motion);
    }
    Some(value)
}
/// Whether a bake made with `baked_with` still fits `operation`'s settings: every setting
/// it was made with is the same now (settings added since are not compared).
pub(crate) fn same_settings(baked_with: Option<&serde_json::Value>, operation: &Operation) -> bool {
    let (Some(then), Some(now)) = (
        baked_with.and_then(|v| v.as_object()),
        bake_settings(operation),
    ) else {
        return true;
    };
    then.iter()
        .all(|(name, value)| now.get(name) == Some(value))
}
pub(crate) fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
pub(crate) fn seconds_to_time(seconds: f64) -> Result<Time> {
    Time::new((seconds * 24000.0).round() as i64, 24000)
}
/// What can break and be thrown about: solid shapes, 3D text, figures and pieces.
fn solid(o: &Object) -> bool {
    o.instanced.is_none()
        && !o.surface.catcher
        && matches!(
            o.geometry,
            Geometry::Shape { .. }
                | Geometry::Text { .. }
                | Geometry::Figure { .. }
                | Geometry::Piece(_)
        )
}

/// The scene's solids broken as `f` says.
pub(crate) fn fracture(scene: &mut Scene, f: &Fracture3d, time: Time) -> Result<()> {
    let pieces = f.pieces.clamp(2, veylvik_rigid::MAX_PIECES as u32) as usize;
    let impact = [
        f.impact_x.at(time)?,
        f.impact_y.at(time)?,
        f.impact_z.at(time)?,
    ];
    let focus = f.focus.at(time)?.clamp(0.0, 1.0);
    let inside = if f.inside {
        Some(Box::new(Surface {
            colour: f.inside_colour.at(time)?.map(|c| c.max(0.0)),
            roughness: f.inside_roughness.at(time)?.clamp(0.0, 1.0),
            metallic: 0.0,
            finish: [0.0; 5],
            unlit: false,
            look: None,
            opacity: 1.0,
            catcher: false,
            shadow: 1.0,
            emission: f.inside_glow.at(time)?.max(0.0),
        }))
    } else {
        None
    };
    let mut out = Vec::with_capacity(scene.objects.len());
    for object in std::mem::take(&mut scene.objects) {
        if !solid(&object) {
            out.push(object);
            continue;
        }
        let parts = match (&object.geometry, f.split) {
            (Geometry::Text { .. }, FractureSplit::Letters | FractureSplit::LettersThenPieces) => {
                letters(&object)?
            }
            _ => vec![object],
        };
        for part in parts {
            if f.split == FractureSplit::Letters {
                out.push(part);
            } else {
                let mut shards = broken(part, pieces, f.seed, impact, focus)?;
                if inside.is_some() {
                    for shard in &mut shards {
                        shard.inside = inside.clone();
                    }
                }
                out.extend(shards);
            }
            if out.len() > MAX_OBJECTS {
                return fail(format!("a 3D scene may hold at most {MAX_OBJECTS} objects"));
            }
        }
    }
    scene.objects = out;
    Ok(())
}
/// A 3D text as one object per letter: every outline that stands alone, with the holes
/// inside it.
fn letters(object: &Object) -> Result<Vec<Object>> {
    let Geometry::Text {
        outline,
        depth,
        bevel,
        round,
    } = &object.geometry
    else {
        return Ok(vec![object.clone()]);
    };
    let contours = veylvik_mesh::contours(&outline.commands, OUTLINE_TOLERANCE)?;
    let inside = |p: [f32; 2], c: &[[f32; 2]]| {
        let mut odd = false;
        let mut j = c.len() - 1;
        for i in 0..c.len() {
            let (a, b) = (c[i], c[j]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                odd = !odd;
            }
            j = i;
        }
        odd
    };
    let area = |c: &[[f32; 2]]| {
        let mut sum = 0.0;
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            sum += a[0] * b[1] - b[0] * a[1];
        }
        (sum * 0.5).abs()
    };
    let contours: Vec<Vec<[f32; 2]>> = contours.into_iter().filter(|c| c.len() >= 3).collect();
    // How deep each outline lies inside the others: even ones are letters, odd ones holes.
    let within: Vec<Vec<usize>> = (0..contours.len())
        .map(|i| {
            (0..contours.len())
                .filter(|&j| j != i && inside(contours[i][0], &contours[j]))
                .collect()
        })
        .collect();
    let mut groups: Vec<(usize, Vec<usize>)> = (0..contours.len())
        .filter(|&i| within[i].len().is_multiple_of(2))
        .map(|i| (i, Vec::new()))
        .collect();
    for (i, outer) in within.iter().enumerate() {
        if outer.len() % 2 == 1 {
            // The hole belongs to the smallest letter round it.
            let owner = outer
                .iter()
                .filter(|&&j| within[j].len() == outer.len() - 1)
                .min_by(|&&a, &&b| area(&contours[a]).total_cmp(&area(&contours[b])));
            if let Some(&owner) = owner
                && let Some(group) = groups.iter_mut().find(|g| g.0 == owner)
            {
                group.1.push(i);
            }
        }
    }
    use veylvik_document::vector::PathCommand;
    Ok(groups
        .into_iter()
        .map(|(outer, holes)| {
            let mut commands = Vec::new();
            for c in std::iter::once(outer).chain(holes) {
                let contour = &contours[c];
                commands.push(PathCommand::Move { to: contour[0] });
                commands.extend(contour[1..].iter().map(|p| PathCommand::Line { to: *p }));
                commands.push(PathCommand::Close {});
            }
            Object {
                geometry: Geometry::Text {
                    outline: PathMask {
                        keys: Vec::new(),
                        fill_rule: outline.fill_rule,
                        commands,
                    },
                    depth: *depth,
                    bevel: *bevel,
                    round: *round,
                },
                ..object.clone()
            }
        })
        .collect())
}
/// Pieces already cut, by what they were cut from and how.
type Cuts = Arc<Vec<(Arc<Piece>, [f32; 3])>>;
static CUTS: Mutex<Vec<(u64, Cuts)>> = Mutex::new(Vec::new());
/// Cut sets kept at once.
const KEPT_CUTS: usize = 64;

/// One solid broken into about `pieces` pieces, each placed where it was in the solid.
fn broken(
    object: Object,
    pieces: usize,
    seed: u32,
    impact: [f32; 3],
    focus: f32,
) -> Result<Vec<Object>> {
    let key = fnv(&format!(
        "{:?}|{pieces}|{seed}|{impact:?}|{focus}",
        object.geometry
    ));
    let found = CUTS
        .lock()
        .ok()
        .and_then(|cuts| cuts.iter().find(|c| c.0 == key).map(|c| c.1.clone()));
    let cuts = match found {
        Some(cuts) => cuts,
        None => {
            let whole = built(&object)?;
            let (lo, hi) = veylvik_mesh_bounds(&whole);
            let middle: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
            let at: [f32; 3] = std::array::from_fn(|k| middle[k] + impact[k]);
            // A piece broken again keeps its cuts as cut faces.
            let inside = match &object.geometry {
                Geometry::Piece(piece) => piece.inside,
                _ => usize::MAX,
            };
            let cut = veylvik_rigid::fracture(
                &whole,
                inside,
                pieces,
                seed,
                (focus > 0.0).then_some((at, focus)),
            );
            let made: Cuts = Arc::new(
                cut.into_iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let piece = Piece::new(fnv(&format!("{key}:{i}")), c.mesh, c.inside);
                        (Arc::new(piece), c.centre)
                    })
                    .collect(),
            );
            if let Ok(mut kept) = CUTS.lock() {
                kept.push((key, made.clone()));
                let over = kept.len().saturating_sub(KEPT_CUTS);
                kept.drain(..over);
            }
            made
        }
    };
    Ok(cuts
        .iter()
        .map(|(piece, centre)| Object {
            geometry: Geometry::Piece(piece.clone()),
            world: mul(&object.world, &translate(*centre)),
            flutter: None,
            ..object.clone()
        })
        .collect())
}
fn veylvik_mesh_bounds(mesh: &Mesh) -> ([f32; 3], [f32; 3]) {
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

/// A simulation and the bodies it moves, as they were when it began.
struct Sim {
    world: veylvik_rigid::World,
    bodies: Vec<Object>,
}
type Shared = Arc<Mutex<Sim>>;
static SIMS: Mutex<Vec<(u64, Shared)>> = Mutex::new(Vec::new());
/// Simulations kept at once.
const KEPT_SIMS: usize = 8;

/// What the simulation depends on: the node's own settings, the frame, and every node
/// that feeds it, as they are written.
pub(crate) fn setup_key(doc: &Graph<'_>, id: NodeId) -> u64 {
    let mut seen: Vec<NodeId> = vec![id];
    let mut next = vec![id];
    while let Some(at) = next.pop() {
        if let Some(n) = (doc.node)(at) {
            for input in n.inputs.values() {
                if !seen.contains(input) && seen.len() < 100_000 {
                    seen.push(*input);
                    next.push(*input);
                }
            }
        }
    }
    seen.sort();
    let mut text = format!("{}x{}", doc.width, doc.height);
    for at in seen {
        if let Some(n) = (doc.node)(at) {
            // Baking the motion does not change it.
            let operation = match &n.operation {
                Operation::RigidBodies3d(r) if at == id => {
                    Operation::RigidBodies3d(RigidBodies3d {
                        bake: String::new(),
                        baked_with: None,
                        ..r.clone()
                    })
                }
                Operation::Cloth3d(c) if at == id => {
                    Operation::Cloth3d(veylvik_document::nodes::Cloth3d {
                        bake: String::new(),
                        baked_with: None,
                        ..c.clone()
                    })
                }
                // Nor how smoothly a liquid's surface is drawn.
                Operation::Fluid3d(f) if at == id => {
                    Operation::Fluid3d(veylvik_document::nodes::Fluid3d {
                        bake: String::new(),
                        baked_with: None,
                        smooth: 0,
                        ..f.clone()
                    })
                }
                other => other.clone(),
            };
            text.push_str(&format!("|{at:?}{operation:?}{:?}{}", n.inputs, n.bypass));
        }
    }
    fnv(&text)
}
/// The scene below a Rigid bodies node at `time`: before Start as it is, from Start on
/// its solids where the simulation has moved them.
pub(crate) fn simulate(
    doc: &Graph<'_>,
    id: NodeId,
    r: &RigidBodies3d,
    child: NodeId,
    colliders: Option<NodeId>,
    time: Time,
    depth: usize,
) -> Result<Scene> {
    let zero = Time::new(0, 1)?;
    let start = f64::from(r.start.at(zero)?);
    let now = time.seconds()?;
    let mut scene = node(doc, child, time, depth + 1)?;
    let shared_colliders = |at: Time| -> Result<Scene> {
        match colliders {
            Some(c) => node(doc, c, at, depth + 1),
            None => Ok(Scene::default()),
        }
    };
    if now <= start {
        merge(&mut scene, shared_colliders(time)?);
        return Ok(scene);
    }
    let since = ((now - start) as f32).min(MOST_SECONDS);
    // What the scene holds now, but its solids from the bake or the simulation.
    scene.objects.retain(|o| !solid(o));
    let mut place = |bodies: &[Object], pose: &dyn Fn(usize) -> math::Mat4| {
        for (i, body) in bodies.iter().enumerate() {
            let mut moved = body.clone();
            moved.world = mul(&pose(i), &body.world);
            moved.aim = None;
            scene.objects.push(moved);
        }
    };
    // A bake that still fits these pieces is read instead of simulated.
    let bake = (!r.bake.is_empty()).then(|| baked(&r.bake)).flatten();
    match bake {
        Some(bake)
            if same_settings(r.baked_with.as_ref(), &Operation::RigidBodies3d(r.clone()))
                && fits(&bake, &bodies_at(doc, child, start, depth)?) =>
        {
            let bodies = bodies_at(doc, child, start, depth)?;
            place(&bodies, &|i| bake.pose(i, since));
        }
        _ => {
            let sim = shared(doc, id, r, child, colliders, start, depth)?;
            let mut sim = sim
                .lock()
                .map_err(|_| Error("a rigid body simulation failed earlier".into()))?;
            let mut placed = |seconds: f32| -> Vec<math::Mat4> {
                seconds_to_time(start + f64::from(seconds))
                    .and_then(&shared_colliders)
                    .map(|s| colliders_of(&s).into_iter().map(|c| c.world).collect())
                    .unwrap_or_default()
            };
            sim.world.advance(since, &mut placed);
            let sim = &*sim;
            place(&sim.bodies, &|i| sim.world.pose(i, since));
        }
    }
    merge(&mut scene, shared_colliders(time)?);
    Ok(scene)
}
/// The simulation for this setup: the one kept, or a new one.
fn shared(
    doc: &Graph<'_>,
    id: NodeId,
    r: &RigidBodies3d,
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
    let made = Arc::new(Mutex::new(begin(doc, r, child, colliders, start, depth)?));
    if let Ok(mut kept) = SIMS.lock() {
        kept.retain(|s| s.0 != key);
        kept.push((key, made.clone()));
        let over = kept.len().saturating_sub(KEPT_SIMS);
        kept.drain(..over);
    }
    Ok(made)
}
/// The solids that are bodies, as they are when the simulation starts.
fn bodies_at(doc: &Graph<'_>, child: NodeId, start: f64, depth: usize) -> Result<Vec<Object>> {
    Ok(node(doc, child, seconds_to_time(start)?, depth + 1)?
        .objects
        .into_iter()
        .filter(solid)
        .collect())
}
/// Where each body sat as it set off: what a bake recognises its bodies by.
fn marks(bodies: &[Object]) -> Vec<[f32; 3]> {
    bodies
        .iter()
        .map(|b| [b.world[0][3], b.world[1][3], b.world[2][3]])
        .collect()
}
/// Whether a bake was made for these bodies: as many, each where it was.
fn fits(bake: &veylvik_rigid::Recording, bodies: &[Object]) -> bool {
    bake.marks.len() == bodies.len()
        && bake
            .marks
            .iter()
            .zip(marks(bodies))
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 0.5))
}
/// Bakes read from their files, by the name the node gives them.
type Bakes = Vec<(String, Arc<veylvik_rigid::Recording>)>;
static BAKES: Mutex<Bakes> = Mutex::new(Vec::new());
/// Bakes kept at once.
const KEPT_BAKES: usize = 16;
/// Keeps a bake read from the file `name` (as a Rigid bodies node names it), for the
/// node to read instead of simulating.
pub fn keep_bake(name: &str, bake: Arc<veylvik_rigid::Recording>) {
    if let Ok(mut kept) = BAKES.lock() {
        kept.retain(|b| b.0 != name);
        kept.push((name.to_owned(), bake));
        let over = kept.len().saturating_sub(KEPT_BAKES);
        kept.drain(..over);
    }
}
/// Whether the bake `name` has been read.
pub fn has_bake(name: &str) -> bool {
    baked(name).is_some()
}
fn baked(name: &str) -> Option<Arc<veylvik_rigid::Recording>> {
    BAKES
        .lock()
        .ok()?
        .iter()
        .find(|b| b.0 == name)
        .map(|b| b.1.clone())
}
/// The Rigid bodies node `id` of `doc`, its scene and colliders.
fn rigid_node(doc: &Composition, id: NodeId) -> Result<(RigidBodies3d, NodeId, Option<NodeId>)> {
    let n = doc
        .nodes
        .get(&id)
        .ok_or_else(|| Error("the Rigid bodies node is missing".into()))?;
    let Operation::RigidBodies3d(r) = &n.operation else {
        return fail(format!("{} is not a Rigid bodies node", n.label));
    };
    let child = n
        .inputs
        .get("scene")
        .copied()
        .ok_or_else(|| Error(format!("{}: Rigid bodies needs a scene", n.label)))?;
    Ok((r.clone(), child, n.inputs.get("colliders").copied()))
}
/// The motion of Rigid bodies node `id` worked out to `seconds` into the composition,
/// to keep in a file.
pub fn bake(doc: &Composition, id: NodeId, seconds: f64) -> Result<veylvik_rigid::Recording> {
    let (r, child, colliders) = rigid_node(doc, id)?;
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    let start = f64::from(r.start.at(Time::new(0, 1)?)?);
    let sim = shared(&graph, id, &r, child, colliders, start, 0)?;
    let mut sim = sim
        .lock()
        .map_err(|_| Error("a rigid body simulation failed earlier".into()))?;
    let placed_at = |at: Time| -> Result<Scene> {
        match colliders {
            Some(c) => node(&graph, c, at, 1),
            None => Ok(Scene::default()),
        }
    };
    let mut placed = |s: f32| -> Vec<math::Mat4> {
        seconds_to_time(start + f64::from(s))
            .and_then(&placed_at)
            .map(|s| colliders_of(&s).into_iter().map(|c| c.world).collect())
            .unwrap_or_default()
    };
    sim.world.advance(
        ((seconds - start).max(0.0) as f32).min(MOST_SECONDS),
        &mut placed,
    );
    let mut recording = sim.world.recording();
    recording.marks = marks(&sim.bodies);
    Ok(recording)
}
/// What a Rigid bodies node's bake is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BakeState {
    /// It has none: simulated.
    Simulated,
    /// Its file has not been read (missing, damaged or refused): simulated.
    Unread,
    /// Made for other pieces (the scene before it changed): simulated.
    Stale,
    /// Made with other settings (they changed since): simulated.
    Changed,
    /// Read from its file, which covers so many seconds from Start.
    Baked(f32),
}
/// The state of Rigid bodies node `id`'s bake in `doc`.
pub fn bake_state(doc: &Composition, id: NodeId) -> Result<BakeState> {
    let (r, child, _) = rigid_node(doc, id)?;
    if r.bake.is_empty() {
        return Ok(BakeState::Simulated);
    }
    let Some(bake) = baked(&r.bake) else {
        return Ok(BakeState::Unread);
    };
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    if !same_settings(r.baked_with.as_ref(), &Operation::RigidBodies3d(r.clone())) {
        return Ok(BakeState::Changed);
    }
    let start = f64::from(r.start.at(Time::new(0, 1)?)?);
    Ok(if fits(&bake, &bodies_at(&graph, child, start, 0)?) {
        BakeState::Baked(bake.seconds())
    } else {
        BakeState::Stale
    })
}
pub(crate) fn merge(scene: &mut Scene, part: Scene) {
    scene.objects.extend(part.objects);
    scene.volumes.extend(part.volumes);
    scene.cameras.extend(part.cameras);
    scene.lights.extend(part.lights);
    scene.environment = scene.environment.or(part.environment);
    scene.points.extend(part.points);
    scene.anchors.extend(part.anchors);
}
/// The colliders of a scene: everything solid in it but splats and copies at particles.
fn colliders_of(scene: &Scene) -> Vec<veylvik_rigid::Collider> {
    use veylvik_rigid::{Collider, ColliderShape};
    scene
        .objects
        .iter()
        .filter(|o| o.instanced.is_none())
        .filter_map(|o| {
            let shape = match &o.geometry {
                Geometry::Shape {
                    kind: ShapeKind::Plane,
                    size,
                    ..
                } => ColliderShape::Plane {
                    half: [size[0] * 0.5, size[1] * 0.5],
                },
                Geometry::Card { size, .. } => ColliderShape::Plane {
                    half: [size[0] * 0.5, size[1] * 0.5],
                },
                Geometry::Shape {
                    kind: ShapeKind::Cube,
                    size,
                    ..
                } => ColliderShape::Box {
                    half: size.map(|s| s * 0.5),
                },
                Geometry::Shape {
                    kind: ShapeKind::Sphere,
                    size,
                    ..
                } if (size[0] - size[1]).abs() < 1e-3 && (size[0] - size[2]).abs() < 1e-3 => {
                    ColliderShape::Ball {
                        radius: size[0] * 0.5,
                    }
                }
                Geometry::Model { size, extent, .. } => ColliderShape::Box {
                    half: extent.map(|e| e * size * 0.5),
                },
                Geometry::Splats { .. } => return None,
                _ => {
                    let mesh = built(o).ok()?;
                    let vertices: Vec<[f32; 3]> =
                        mesh.vertices.iter().map(|v| v.position).collect();
                    let triangles: Vec<[u32; 3]> = mesh.indices.as_chunks::<3>().0.to_vec();
                    ColliderShape::Balls(veylvik_rigid::proxy(&vertices, &triangles, 0.0, 4000))
                }
            };
            Some(Collider {
                shape,
                world: o.world,
            })
        })
        .collect()
}
/// A simulation set up from the scene as it is at `start`.
fn begin(
    doc: &Graph<'_>,
    r: &RigidBodies3d,
    child: NodeId,
    colliders: Option<NodeId>,
    start: f64,
    depth: usize,
) -> Result<Sim> {
    let at = seconds_to_time(start)?;
    let before = seconds_to_time(start - 1.0 / 120.0)?;
    let bodies = bodies_at(doc, child, start, depth)?;
    if bodies.len() > MOST_BODIES {
        return fail(format!(
            "Rigid bodies can move at most {MOST_BODIES} pieces at once ({} given)",
            bodies.len()
        ));
    }
    let earlier: Vec<Object> = node(doc, child, before, depth + 1)?
        .objects
        .into_iter()
        .filter(solid)
        .collect();
    let most = (r.detail.clamp(4, 256) as usize)
        .min(MOST_BALLS / bodies.len().max(1))
        .max(1);
    let centre = [doc.width as f32 * 0.5, doc.height as f32 * 0.5, 0.0];
    let burst_at = [
        centre[0] + r.burst_x.at(at)?,
        centre[1] + r.burst_y.at(at)?,
        centre[2] + r.burst_z.at(at)?,
    ];
    let (burst, reach) = (r.burst.at(at)?.max(0.0), r.burst_reach.at(at)?.max(1.0));
    let spin = r.spin.at(at)?.max(0.0).to_radians();
    let mut random = r.seed as u64 ^ 0x5851_f42d_4c95_7f2d;
    let mut draw = move || {
        random = random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    };
    let mut starts = Vec::with_capacity(bodies.len());
    for (i, body) in bodies.iter().enumerate() {
        let mesh = super::mesh(body)?;
        let vertices: Vec<[f32; 3]> = mesh
            .vertices
            .iter()
            .map(|v| math::point(&body.world, v.position))
            .collect();
        let triangles: Vec<[u32; 3]> = mesh.indices.as_chunks::<3>().0.to_vec();
        let proxy = veylvik_rigid::proxy(&vertices, &triangles, 0.0, most);
        // It sets off as it was moving just before.
        let (mut velocity, mut turning) = ([0.0f32; 3], [0.0f32; 3]);
        if let Some(was) = earlier.get(i).filter(|_| earlier.len() == bodies.len())
            && let Some(inverse) = math::linear_inverse(&body.world)
        {
            // (The inverse leaves the move out.)
            let from: [f32; 3] = std::array::from_fn(|k| proxy.centre[k] - body.world[k][3]);
            let local = math::point(&inverse, from);
            let then = math::point(&was.world, local);
            velocity = std::array::from_fn(|k| (proxy.centre[k] - then[k]) * 120.0);
            turning = spin_between(&was.world, &body.world).map(|w| w * 120.0);
        }
        let d: [f32; 3] = std::array::from_fn(|k| proxy.centre[k] - burst_at[k]);
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if burst > 0.0 && distance > 1e-3 {
            let speed = burst * reach * reach / (reach * reach + distance * distance);
            for k in 0..3 {
                velocity[k] += d[k] / distance * speed;
            }
        }
        if spin > 0.0 {
            let axis = [draw(), draw(), draw()];
            let l = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2])
                .sqrt()
                .max(1e-6);
            let amount = spin * (0.5 + 0.5 * draw().abs());
            for k in 0..3 {
                turning[k] += axis[k] / l * amount;
            }
        }
        starts.push(veylvik_rigid::Start {
            proxy,
            velocity,
            spin: turning,
        });
    }
    let settings = veylvik_rigid::Settings {
        gravity: [0.0, r.gravity.at(at)?, 0.0],
        bounce: r.bounce.at(at)?.clamp(0.0, 1.0),
        friction: r.friction.at(at)?.max(0.0),
        floor: r
            .floor
            .then(|| r.floor_offset.at(at).map(|o| doc.height as f32 + o))
            .transpose()?,
        drag: r.drag.at(at)?.max(0.0),
        scale: doc.width as f32 / 1920.0,
    };
    let fixed = match colliders {
        Some(c) => colliders_of(&node(doc, c, at, depth + 1)?),
        None => Vec::new(),
    };
    Ok(Sim {
        world: veylvik_rigid::World::new(settings, starts, fixed),
        bodies,
    })
}
/// The turn (radians about each axis) that takes `from`'s orientation to `to`'s.
fn spin_between(from: &math::Mat4, to: &math::Mat4) -> [f32; 3] {
    let unit = |m: &math::Mat4| -> [[f32; 3]; 3] {
        let mut r: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| m[i][j]));
        for c in 0..3 {
            let l = (0..3)
                .map(|i| r[i][c] * r[i][c])
                .sum::<f32>()
                .sqrt()
                .max(1e-12);
            for row in r.iter_mut() {
                row[c] /= l;
            }
        }
        r
    };
    let (a, b) = (unit(from), unit(to));
    // to * from^T
    let m: [[f32; 3]; 3] =
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| b[i][k] * a[j][k]).sum()));
    let trace = m[0][0] + m[1][1] + m[2][2];
    let angle = ((trace - 1.0) * 0.5).clamp(-1.0, 1.0).acos();
    if angle < 1e-6 {
        return [0.0; 3];
    }
    let axis = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
    let l = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if l < 1e-9 {
        return [0.0; 3];
    }
    axis.map(|v| v / l * angle)
}
