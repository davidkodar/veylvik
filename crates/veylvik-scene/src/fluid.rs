//! Liquid in a scene: its closed solids become liquid from a moment on (filled with it or pouring it out), flowing over the scene's other solids and the colliders by a simulation worked out once per setup and kept (or read from a bake); each source's droplets are drawn as one smooth surface in its look, made once per moment and kept.
use super::*;
use cloth::{collider_shape, mesh_bounds};
use rigid::{fnv, seconds_to_time, setup_key};
use std::sync::{Arc, Mutex};
use veylvik_document::nodes::{Fluid3d, FluidSource};

/// Seconds of liquid one setup may run to.
pub const MOST_SECONDS: f32 = 300.0;

/// What becomes liquid: closed solids.
fn is_source(o: &Object) -> bool {
    o.instanced.is_none()
        && !o.surface.catcher
        && o.shaped.is_none()
        && match &o.geometry {
            Geometry::Shape { kind, .. } => !matches!(kind, ShapeKind::Plane | ShapeKind::Ring),
            Geometry::Text { .. } | Geometry::Piece(_) => true,
            _ => false,
        }
}
/// What liquid flows over: everything else that has a surface.
fn collides(o: &Object) -> bool {
    o.instanced.is_none() && !is_source(o) && !matches!(o.geometry, Geometry::Splats { .. })
}
/// What the liquid is kept off on the Colliders input: everything with a surface (a
/// solid there is an obstacle, never liquid itself).
fn hit(o: &Object) -> bool {
    o.instanced.is_none() && !matches!(o.geometry, Geometry::Splats { .. })
}
fn largest_scale(m: &math::Mat4) -> f32 {
    (0..3)
        .map(|c| (m[0][c] * m[0][c] + m[1][c] * m[1][c] + m[2][c] * m[2][c]).sqrt())
        .fold(0.0, f32::max)
        .max(1e-6)
}

/// A simulation and the solids it came from, as they were when it began.
struct Sim {
    world: veylvik_fluid::World,
    sources: Vec<Object>,
}
type Shared = Arc<Mutex<Sim>>;
static SIMS: Mutex<Vec<(u64, Shared)>> = Mutex::new(Vec::new());
const KEPT_SIMS: usize = 8;
/// Surfaces already made, by setup, source and moment.
static SURFACES: Mutex<Vec<(u64, Arc<Shaped>)>> = Mutex::new(Vec::new());
const KEPT_SURFACES: usize = 32;

/// The scene below a Fluid node at `time`: before Start as it is, from Start on its
/// solids as liquid where the simulation has taken it.
pub(crate) fn simulate(
    doc: &Graph<'_>,
    id: NodeId,
    f: &Fluid3d,
    child: NodeId,
    colliders: Option<NodeId>,
    time: Time,
    depth: usize,
) -> Result<Scene> {
    let start = f64::from(f.start.at(Time::new(0, 1)?)?);
    let now = time.seconds()?;
    let mut scene = node(doc, child, time, depth + 1)?;
    let colliders_scene = |at: Time| -> Result<Scene> {
        match colliders {
            Some(c) => node(doc, c, at, depth + 1),
            None => Ok(Scene::default()),
        }
    };
    if now <= start {
        rigid::merge(&mut scene, colliders_scene(time)?);
        return Ok(scene);
    }
    let since = ((now - start) as f32).min(MOST_SECONDS);
    scene.objects.retain(|o| !is_source(o));
    let key = setup_key(doc, id);
    let spacing = f.droplet.at(seconds_to_time(start)?)?.clamp(2.0, 200.0);
    let smooth = f.smooth.min(8) as usize;
    let bake = (!f.bake.is_empty()).then(|| baked(&f.bake)).flatten();
    let (sources, points, from) = match bake {
        Some(bake)
            if rigid::same_settings(f.baked_with.as_ref(), &Operation::Fluid3d(f.clone()))
                && fits(&bake, &sources_at(doc, child, start, depth)?, spacing) =>
        {
            (
                sources_at(doc, child, start, depth)?,
                bake.pose(since),
                bake.sources().to_vec(),
            )
        }
        _ => {
            let sim = shared(doc, id, f, child, colliders, start, depth)?;
            let mut sim = sim
                .lock()
                .map_err(|_| Error("a liquid simulation failed earlier".into()))?;
            let pouring = if f.source == FluidSource::Pour {
                let at = seconds_to_time(start)?;
                let seconds = f.pour_for.at(at)?.clamp(0.0, since);
                (f.rate.at(at)?.max(0.0) * seconds * sim.sources.len() as f32) as usize
            } else {
                0
            };
            let droplets = sim.world.droplets().max(pouring);
            if !veylvik_fluid::fits_in_memory(droplets, since) {
                return fail(format!(
                    "Fluid: {droplets} droplets for {since:.0} seconds is more than can be kept; raise Droplet"
                ));
            }
            let mut frames = |s: f32| frames_at(doc, child, colliders, start + f64::from(s), depth);
            sim.world.advance(since, &mut frames);
            (
                sim.sources.clone(),
                sim.world.pose(since),
                sim.world.sources().to_vec(),
            )
        }
    };
    for (s, source) in sources.iter().enumerate() {
        let name = fnv(&format!("{key}:{s}:{}:{smooth}", since.to_bits()));
        let found = SURFACES
            .lock()
            .ok()
            .and_then(|kept| kept.iter().find(|k| k.0 == name).map(|k| k.1.clone()));
        let shaped = match found {
            Some(shaped) => shaped,
            None => {
                let mine: Vec<[f32; 3]> = points
                    .iter()
                    .zip(&from)
                    .filter(|(_, f)| **f as usize == s)
                    .map(|(p, _)| *p)
                    .collect();
                let surface = veylvik_fluid::surface(&mine, spacing, smooth);
                let mut mesh = Mesh::default();
                for (p, n) in surface.positions.iter().zip(&surface.normals) {
                    mesh.vertices.push(veylvik_mesh::Vertex {
                        position: *p,
                        normal: *n,
                        uv: [p[0] / 1000.0, p[1] / 1000.0],
                    });
                }
                mesh.indices = surface.indices;
                let made = Arc::new(Shaped {
                    key: name,
                    bounds: mesh_bounds(&mesh),
                    mesh,
                });
                if let Ok(mut kept) = SURFACES.lock() {
                    kept.push((name, made.clone()));
                    let over = kept.len().saturating_sub(KEPT_SURFACES);
                    kept.drain(..over);
                }
                made
            }
        };
        if shaped.mesh.indices.is_empty() {
            continue;
        }
        let mut o = source.clone();
        o.world = math::IDENTITY;
        o.flutter = None;
        o.aim = None;
        o.inside = None;
        o.shaped = Some(shaped);
        scene.objects.push(o);
    }
    rigid::merge(&mut scene, colliders_scene(time)?);
    Ok(scene)
}
/// The solids that become liquid, as they are when it lets go.
fn sources_at(doc: &Graph<'_>, child: NodeId, start: f64, depth: usize) -> Result<Vec<Object>> {
    Ok(node(doc, child, seconds_to_time(start)?, depth + 1)?
        .objects
        .into_iter()
        .filter(is_source)
        .collect())
}
/// What the liquid flows over at a moment (the scene's other solids, then the
/// colliders) and the solids it comes from.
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
    let sources = scene.objects.into_iter().filter(is_source).collect();
    Ok((solids, sources))
}
fn frames_at(
    doc: &Graph<'_>,
    child: NodeId,
    colliders: Option<NodeId>,
    seconds: f64,
    depth: usize,
) -> (Vec<math::Mat4>, Vec<math::Mat4>) {
    seconds_to_time(seconds)
        .and_then(|at| colliders_at(doc, child, colliders, at, depth))
        .map(|(solids, sources)| {
            (
                solids.iter().map(|o| o.world).collect(),
                sources.iter().map(|o| o.world).collect(),
            )
        })
        .unwrap_or_default()
}
fn shared(
    doc: &Graph<'_>,
    id: NodeId,
    f: &Fluid3d,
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
    let made = Arc::new(Mutex::new(begin(doc, f, child, colliders, start, depth)?));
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
    f: &Fluid3d,
    child: NodeId,
    colliders: Option<NodeId>,
    start: f64,
    depth: usize,
) -> Result<Sim> {
    let at = seconds_to_time(start)?;
    let (solids, sources) = colliders_at(doc, child, colliders, at, depth)?;
    let (_, earlier) = colliders_at(
        doc,
        child,
        colliders,
        seconds_to_time(start - 1.0 / 120.0)?,
        depth,
    )?;
    let spacing = f.droplet.at(at)?.clamp(2.0, 200.0);
    let most = veylvik_fluid::MOST_DROPLETS;
    let pour = (f.source == FluidSource::Pour).then(|| -> Result<veylvik_fluid::Pour> {
        Ok(veylvik_fluid::Pour {
            velocity: [f.pour_x.at(at)?, f.pour_y.at(at)?, f.pour_z.at(at)?],
            rate: f.rate.at(at)?.max(0.0),
            until: f.pour_for.at(at)?.max(0.0),
        })
    });
    let pour = pour.transpose()?;
    let mut starts = Vec::with_capacity(sources.len());
    let mut filled = 0usize;
    for (s, source) in sources.iter().enumerate() {
        let mesh = mesh(source)?;
        let vertices: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
        let triangles: Vec<[u32; 3]> = mesh.indices.as_chunks::<3>().0.to_vec();
        let inside = veylvik_fluid::inside_points(
            &vertices,
            &triangles,
            spacing / largest_scale(&source.world),
            most + 1,
        );
        if pour.is_none() {
            filled += inside.len();
            if filled > most {
                return fail(format!(
                    "Fluid: the solids hold more than {most} droplets {spacing} pixels apart; raise Droplet"
                ));
            }
        }
        // A solid that becomes liquid sets off as it was moving just before.
        let velocity = match earlier.get(s).filter(|_| earlier.len() == sources.len()) {
            Some(was) => std::array::from_fn(|k| (source.world[k][3] - was.world[k][3]) * 120.0),
            None => [0.0; 3],
        };
        starts.push(veylvik_fluid::Source {
            inside,
            world: source.world,
            velocity,
            pour,
        });
    }
    let fixed = solids
        .iter()
        .map(|o| veylvik_fluid::Collider {
            shape: collider_shape(o).unwrap_or(veylvik_fluid::ColliderShape::Mesh {
                vertices: Vec::new(),
                triangles: Vec::new(),
            }),
            world: o.world,
        })
        .collect();
    let settings = veylvik_fluid::Settings {
        gravity: [0.0, f.gravity.at(at)?, 0.0],
        spacing,
        viscosity: f.viscosity.at(at)?.clamp(0.0, 1.0),
        cohesion: f.cohesion.at(at)?.clamp(0.0, 1.0),
        friction: f.friction.at(at)?.max(0.0),
        floor: f
            .floor
            .then(|| f.floor_offset.at(at).map(|o| doc.height as f32 + o))
            .transpose()?,
        scale: doc.width as f32 / 1920.0,
        seed: f.seed,
    };
    Ok(Sim {
        world: veylvik_fluid::World::new(settings, starts, fixed),
        sources,
    })
}
/// Where each source was as the liquid let go, and the droplets' spacing: what a bake
/// recognises its sources by.
fn marks(sources: &[Object], spacing: f32) -> Vec<[f32; 3]> {
    sources
        .iter()
        .map(|o| [o.world[0][3], o.world[1][3], o.world[2][3]])
        .chain([[spacing, sources.len() as f32, 0.0]])
        .collect()
}
fn fits(bake: &veylvik_fluid::Recording, sources: &[Object], spacing: f32) -> bool {
    let want = marks(sources, spacing);
    bake.marks.len() == want.len()
        && bake
            .marks
            .iter()
            .zip(want)
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 0.5))
}
type Bakes = Vec<(String, Arc<veylvik_fluid::Recording>)>;
static BAKES: Mutex<Bakes> = Mutex::new(Vec::new());
const KEPT_BAKES: usize = 8;
/// Keeps a bake read from the file `name` (as a Fluid node names it), for the node to
/// read instead of simulating.
pub fn keep_fluid_bake(name: &str, bake: Arc<veylvik_fluid::Recording>) {
    if let Ok(mut kept) = BAKES.lock() {
        kept.retain(|b| b.0 != name);
        kept.push((name.to_owned(), bake));
        let over = kept.len().saturating_sub(KEPT_BAKES);
        kept.drain(..over);
    }
}
/// Whether the liquid bake `name` has been read.
pub fn has_fluid_bake(name: &str) -> bool {
    baked(name).is_some()
}
fn baked(name: &str) -> Option<Arc<veylvik_fluid::Recording>> {
    BAKES
        .lock()
        .ok()?
        .iter()
        .find(|b| b.0 == name)
        .map(|b| b.1.clone())
}
fn fluid_node(doc: &Composition, id: NodeId) -> Result<(Fluid3d, NodeId, Option<NodeId>)> {
    let n = doc
        .nodes
        .get(&id)
        .ok_or_else(|| Error("the Fluid node is missing".into()))?;
    let Operation::Fluid3d(f) = &n.operation else {
        return fail(format!("{} is not a Fluid node", n.label));
    };
    let child = n
        .inputs
        .get("scene")
        .copied()
        .ok_or_else(|| Error(format!("{}: Fluid needs a scene", n.label)))?;
    Ok((f.clone(), child, n.inputs.get("colliders").copied()))
}
/// The motion of Fluid node `id` worked out to `seconds` into the composition, to keep
/// in a file.
pub fn bake_fluid(doc: &Composition, id: NodeId, seconds: f64) -> Result<veylvik_fluid::Recording> {
    let (f, child, colliders) = fluid_node(doc, id)?;
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    let start = f64::from(f.start.at(Time::new(0, 1)?)?);
    let spacing = f.droplet.at(seconds_to_time(start)?)?.clamp(2.0, 200.0);
    let sim = shared(&graph, id, &f, child, colliders, start, 0)?;
    let mut sim = sim
        .lock()
        .map_err(|_| Error("a liquid simulation failed earlier".into()))?;
    let until = ((seconds - start).max(0.0) as f32).min(MOST_SECONDS);
    let mut frames = |s: f32| frames_at(&graph, child, colliders, start + f64::from(s), 0);
    sim.world.advance(until, &mut frames);
    if sim.world.recorded() + 0.02 < until {
        return fail("Fluid: too many droplets for that long to bake; raise Droplet".to_string());
    }
    let mut recording = sim.world.recording();
    recording.marks = marks(&sim.sources, spacing);
    Ok(recording)
}
/// The state of Fluid node `id`'s bake in `doc`.
pub fn fluid_bake_state(doc: &Composition, id: NodeId) -> Result<rigid::BakeState> {
    let (f, child, _) = fluid_node(doc, id)?;
    if f.bake.is_empty() {
        return Ok(rigid::BakeState::Simulated);
    }
    let Some(bake) = baked(&f.bake) else {
        return Ok(rigid::BakeState::Unread);
    };
    let lookup = |id: NodeId| doc.nodes.get(&id);
    let graph = Graph {
        width: doc.width,
        height: doc.height,
        node: &lookup,
    };
    if !rigid::same_settings(f.baked_with.as_ref(), &Operation::Fluid3d(f.clone())) {
        return Ok(rigid::BakeState::Changed);
    }
    let start = f64::from(f.start.at(Time::new(0, 1)?)?);
    let spacing = f.droplet.at(seconds_to_time(start)?)?.clamp(2.0, 200.0);
    Ok(
        if fits(&bake, &sources_at(&graph, child, start, 0)?, spacing) {
            rigid::BakeState::Baked(bake.seconds())
        } else {
            rigid::BakeState::Stale
        },
    )
}
