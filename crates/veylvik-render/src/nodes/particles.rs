//! GPU passes and uniforms for particles: prepare and fields passes pack the inputs, a splat pass runs over particle threads, and a resolve pass over pixels. The node's settings travel in a data image as rows through time, so a particle reads the settings of its own birth.
use super::{Cx, From, Passes, RenderNode, Step};
use crate::{Kernel, Params, Result, error};
use veylvik_document::{Operation, Scalar, Time, nodes::Particles};

/// Most particle threads from a box, and the threads each emitter cell has.
const MAX_BOX: f32 = 2_000_000.0;
const SLOTS: f32 = 4.0;
/// Threads in one dispatch row (1024 workgroups of 64).
pub(crate) const ROW: u32 = 65536;
/// Settings in a row, and rows through the last life (as in particle_system.wgsl).
pub(crate) const COUNT: usize = 153;
pub(crate) const ROWS: usize = 16;
/// The target's tile size for a frame (as in particle_system.wgsl).
fn tile(pixels: u64) -> u32 {
    if pixels > 2_500_000 { 32 } else { 16 }
}
const MIP: u32 = 64;

/// The timing of a particle born at `time`: the system's whole life (every particle's,
/// as threads emit one a life apart), how long it holds its place, how long it flies away
/// after, and its flight onto its place. Without Release: life plus hold, the hold, none,
/// none (the flight is the rest). With it: the whole life reaches from Start through the
/// release and the flight away; each particle flies for Life, holds until the release
/// (however early it arrived) and flies away for Release life.
struct Timing {
    whole: f32,
    hold: f32,
    away: f32,
    flight: f32,
}
fn timing(node: &Particles, time: Time) -> Result<Timing> {
    let at = |s: &Scalar| s.at(time).map_err(error);
    let (life, release) = (at(&node.life)?, at(&node.release)?);
    if release <= 0.0 {
        let hold = at(&node.hold)?;
        return Ok(Timing {
            whole: life + hold,
            hold,
            away: 0.0,
            flight: 0.0,
        });
    }
    let away = at(&node.release_life)?;
    let born = time.seconds().map_err(error)? as f32;
    Ok(Timing {
        whole: life.max(release - at(&node.start)?) + away,
        hold: (release - born - life).max(0.0),
        away,
        flight: life,
    })
}
fn settings(node: &Particles, time: Time) -> Result<[f32; COUNT]> {
    let at = |scalar: &Scalar| scalar.at(time).map_err(error);
    let mut row = [0.0; COUNT];
    let values = [
        // The whole life: the flight, the hold after it (also at 126) and, released, the
        // flight away (also at 139). Released particles hold until the release, however
        // early they were born: the hold is worked out for a birth at `time`.
        timing(node, time)?.whole,
        at(&node.speed)?,
        at(&node.direction)?,
        at(&node.spread)?,
        at(&node.gravity)?,
        at(&node.wind)?,
        at(&node.turbulence)?,
        at(&node.turbulence_scale)?,
        at(&node.size)?,
        at(&node.glow)?,
        at(&node.variation)?,
        at(&node.fade)?,
        at(&node.start)?,
        at(&node.duration)?,
        at(&node.rate)?,
        at(&node.density)?,
        at(&node.x)?,
        at(&node.y)?,
        at(&node.width)?,
        at(&node.height)?,
        node.colour[0],
        node.colour[1],
        node.colour[2],
        node.end_colour[0],
        node.end_colour[1],
        node.end_colour[2],
        node.colour[3],
        node.end_colour[3],
        at(&node.inherit)?,
        at(&node.homing)?,
        at(&node.streak)?,
        at(&node.field_push)?,
        at(&node.field_flow)?,
        at(&node.bounce)?,
        at(&node.pull_x)?,
        at(&node.pull_y)?,
        at(&node.pull)?,
        at(&node.vortex)?,
        at(&node.spin)?,
        at(&node.grow)?,
        at(&node.colour_variation)?,
        at(&node.depth)?,
        at(&node.z)?,
        at(&node.reach)?,
        at(&node.towards)?,
        at(&node.burst)?,
        at(&node.burst_speed)?,
        at(&node.burst_spread)?,
        at(&node.burst_life)?,
        at(&node.burst_size)?,
        node.burst_colour[0],
        node.burst_colour[1],
        node.burst_colour[2],
        node.burst_colour[3],
        at(&node.trail)?,
        at(&node.trail_width)?,
        at(&node.light_limit)?,
        at(&node.link_distance)?,
        at(&node.link_opacity)?,
        at(&node.link_width)?,
    ];
    row[..values.len()].copy_from_slice(&values);
    // Curves over the life (not keyed): which are set, then their values and colours.
    let flags = u8::from(node.size_over_life.is_some())
        | u8::from(node.opacity_over_life.is_some()) << 1
        | u8::from(node.speed_over_life.is_some()) << 2
        | u8::from(node.colour_over_life.is_some()) << 3;
    row[60] = f32::from(flags);
    for (base, curve) in [
        (61, node.size_over_life),
        (69, node.opacity_over_life),
        (77, node.speed_over_life),
    ] {
        if let Some(curve) = curve {
            row[base..base + 8].copy_from_slice(&curve);
        }
    }
    row[117] = at(&node.lit)?;
    row[118] = at(&node.ambient)?;
    row[119] = at(&node.scatter)?;
    row[120] = at(&node.flock_radius)?;
    row[121] = at(&node.cohesion)?;
    row[122] = at(&node.separation)?;
    row[123] = at(&node.alignment)?;
    row[124] = at(&node.top_speed)?;
    row[138] = at(&node.friction)?;
    row[141] = at(&node.floor)?;
    row[125] = at(&node.sprite_rate)?;
    let timing = timing(node, time)?;
    row[126] = timing.hold;
    row[139] = timing.away;
    row[140] = timing.flight;
    row[127] = at(&node.sparkle)?;
    row[128] = at(&node.sparkle_turn)?;
    row[129] = at(&node.shading)?;
    row[130] = at(&node.bokeh)?;
    row[131] = at(&node.clump)?;
    row[132] = at(&node.clump_radius)?;
    row[133] = at(&node.self_shadow)?;
    row[134] = at(&node.glint_white)?;
    row[135] = at(&node.sparkle_spread)?;
    row[136] = at(&node.ribbon_shading)?;
    row[144] = at(&node.coolest)?;
    row[145] = at(&node.hottest)?;
    row[146] = at(&node.brightness_spread)?;
    row[147] = at(&node.spikes)?;
    row[148] = at(&node.spike_length)?;
    row[149] = node.spike_points.clamp(2, 16) as f32;
    row[150] = at(&node.spike_angle)?.to_radians();
    row[151] = at(&node.star_distance)?;
    if let Some(ramp) = node.colour_over_life {
        for (k, colour) in ramp.iter().enumerate() {
            row[85 + 4 * k..89 + 4 * k].copy_from_slice(colour);
        }
    }
    Ok(row)
}
fn scalars(node: &Particles) -> [&Scalar; 79] {
    [
        &node.life,
        &node.star_distance,
        &node.spikes,
        &node.spike_length,
        &node.spike_angle,
        &node.coolest,
        &node.hottest,
        &node.brightness_spread,
        &node.release,
        &node.release_life,
        &node.ribbon_shading,
        &node.sparkle_spread,
        &node.self_shadow,
        &node.glint_white,
        &node.clump,
        &node.clump_radius,
        &node.bokeh,
        &node.shading,
        &node.hold,
        &node.sparkle,
        &node.sparkle_turn,
        &node.speed,
        &node.direction,
        &node.spread,
        &node.gravity,
        &node.wind,
        &node.turbulence,
        &node.turbulence_scale,
        &node.size,
        &node.glow,
        &node.light_limit,
        &node.variation,
        &node.fade,
        &node.start,
        &node.duration,
        &node.rate,
        &node.density,
        &node.x,
        &node.y,
        &node.width,
        &node.height,
        &node.inherit,
        &node.homing,
        &node.streak,
        &node.field_push,
        &node.field_flow,
        &node.bounce,
        &node.pull_x,
        &node.pull_y,
        &node.pull,
        &node.vortex,
        &node.spin,
        &node.grow,
        &node.colour_variation,
        &node.depth,
        &node.z,
        &node.reach,
        &node.towards,
        &node.rate,
        &node.density,
        &node.burst,
        &node.burst_speed,
        &node.burst_spread,
        &node.burst_life,
        &node.burst_size,
        &node.trail,
        &node.trail_width,
        &node.link_distance,
        &node.link_opacity,
        &node.link_width,
        &node.lit,
        &node.ambient,
        &node.scatter,
        &node.flock_radius,
        &node.cohesion,
        &node.separation,
        &node.alignment,
        &node.top_speed,
        &node.sprite_rate,
    ]
}
/// Most particles lines may join: each is checked against every later one.
pub(crate) const LINKED_MOST: u32 = 8192;
/// Whether this node may draw lines at all (then it runs the passes that draw them).
fn linking(node: &Particles) -> bool {
    !matches!(node.link_distance, Scalar::Constant { value } if value <= 0.0)
}
/// The settings in force over the last life before `time`, oldest first. Unkeyed
/// settings give equal rows without sampling each.
fn rows(node: &Particles, time: Time) -> Result<Vec<[f32; COUNT]>> {
    let now = settings(node, time)?;
    // A release makes each particle's hold depend on its birth, keyed or not.
    let released = !matches!(node.release, Scalar::Constant { value } if value <= 0.0);
    if !released
        && scalars(node)
            .iter()
            .all(|s| matches!(s, Scalar::Constant { .. }))
    {
        return Ok(vec![now; ROWS]);
    }
    // Keyed: the rows sit on a grid fixed in time (not sliding with the frame), so a
    // particle reads the same settings for its birth on every frame, and each row holds its
    // settings averaged over its slice of the grid, so a keyed change shorter than a slice
    // (a burst of Rate) is spread over the slice, its total kept, never missed. The grid
    // covers the last life: a slice is a fourteenth of it, the first row at or before the
    // oldest living particle's birth and the last at or after the frame. Each row's time is
    // in its value ROW_TIME, from which the shader finds the grid.
    let life = f64::from(now[0]).max(1e-3);
    let seconds = time.seconds().map_err(error)?;
    let slice = life / (ROWS - 2) as f64;
    let first = ((seconds - life) / slice).floor() * slice;
    const SAMPLES: usize = 8;
    (0..ROWS)
        .map(|r| {
            let middle = first + slice * r as f64;
            let mut sum = [0.0f64; COUNT];
            for k in 0..SAMPLES {
                let at = middle + slice * ((k as f64 + 0.5) / SAMPLES as f64 - 0.5);
                let row = settings(
                    node,
                    Time::new((at * 24000.0).round() as i64, 24000).map_err(error)?,
                )?;
                for (total, value) in sum.iter_mut().zip(row) {
                    *total += f64::from(value);
                }
            }
            let mut row = sum.map(|v| (v / SAMPLES as f64) as f32);
            row[ROW_TIME] = middle as f32;
            Ok(row)
        })
        .collect()
}
/// Where a settings row keeps the moment it was sampled at (0 in unkeyed rows: they are
/// all the same, so which one is read does not matter).
const ROW_TIME: usize = 137;
/// How many times the forces are sampled over the last life when any of them is keyed.
pub(crate) const FORCE_ROWS: usize = 64;
/// The settings that move particles, as the shader's `forces_at` reads them: gravity,
/// wind, turbulence and its scale, field push and flow, bounce, pull x and y, pull and
/// vortex (their indices in a settings row).
const FORCE_SETTINGS: [usize; 11] = [4, 5, 6, 7, 31, 32, 33, 34, 35, 36, 37];
/// The forces over the last life before `time`, finer than the settings rows: a force
/// switched on, off or changed during a long life then takes effect when it is keyed,
/// not up to a sixteenth of the life later. Empty when no force is keyed.
fn force_table(node: &Particles, time: Time, life: f32) -> Result<Vec<f32>> {
    let keyed = [
        &node.gravity,
        &node.wind,
        &node.turbulence,
        &node.turbulence_scale,
        &node.field_push,
        &node.field_flow,
        &node.bounce,
        &node.pull_x,
        &node.pull_y,
        &node.pull,
        &node.vortex,
    ]
    .iter()
    .any(|s| !matches!(s, Scalar::Constant { .. }));
    if !keyed {
        return Ok(Vec::new());
    }
    let seconds = time.seconds().map_err(error)?;
    let life = f64::from(life);
    let mut table = Vec::with_capacity(FORCE_ROWS * FORCE_SETTINGS.len());
    for r in 0..FORCE_ROWS {
        let at = seconds - life + life * r as f64 / (FORCE_ROWS - 1) as f64;
        let row = settings(
            node,
            Time::new((at * 24000.0).round() as i64, 24000).map_err(error)?,
        )?;
        table.extend(FORCE_SETTINGS.iter().map(|&k| row[k]));
    }
    Ok(table)
}
/// Threads from a box, and the emitter cell's stride, for these rows.
fn layout(rows: &[[f32; COUNT]], width: u32, height: u32) -> (u32, u32) {
    let life = rows[ROWS - 1][0];
    let most = |k: usize| rows.iter().map(|r| r[k]).fold(0.0f32, f32::max);
    // Released in a burst shorter than the (long) whole life: one birth a thread, inside
    // the burst (see `burst_window` in the shader).
    let duration = rows[ROWS - 1][13];
    let burst = rows[ROWS - 1][139] > 0.0 && duration > 0.0 && duration < life;
    let threads = (most(14) * if burst { duration } else { life })
        .ceil()
        .clamp(1.0, MAX_BOX);
    // A cell of stride x stride pixels holds SLOTS threads; make cells as large as the
    // density allows, so sparse systems cost little, and as small as one pixel where it
    // asks for more than one particle a pixel, while the frame's cells hold at most
    // EMITTER_THREADS threads (so a 4K frame keeps cells of two pixels).
    let per_pixel = most(15) * life / 10_000.0;
    let smallest = ((f64::from(width) * f64::from(height) * f64::from(SLOTS) / EMITTER_THREADS)
        .sqrt()
        .ceil() as f32)
        .clamp(1.0, 16.0);
    let stride = if per_pixel > 0.0 {
        (SLOTS / per_pixel).sqrt().floor().clamp(smallest, 16.0)
    } else {
        16.0
    };
    (threads as u32, stride as u32)
}
/// Most threads an emitter's cells may hold over the frame.
const EMITTER_THREADS: f64 = 8_400_000.0;
/// Most scene lights that light particles (each may have a shadow map).
const LIGHTS: usize = crate::scene_hook::SHADOW_LIGHTS;
/// The scene's lights that light particles, by index: those that shine, the first six.
pub(crate) fn shining(lights: &[veylvik_scene::Light]) -> Vec<usize> {
    (0..lights.len())
        .filter(|&i| lights[i].intensity > 0.0)
        .take(LIGHTS)
        .collect()
}
/// Whether particles may be lit by a scene, and so shadowed by its solids.
fn shadowing(node: &Particles, wiring: &veylvik_document::Node) -> bool {
    wiring.inputs.contains_key("scene")
        && !matches!(node.lit, Scalar::Constant { value } if value <= 0.0)
}
/// Whether particles are dimmed by the gas (volumes) of their scene that lies in front of
/// them: filmed in a scene and not carried along with its camera.
pub(crate) fn in_gas(node: &Particles, wiring: &veylvik_document::Node) -> bool {
    wiring.inputs.contains_key("scene") && !node.with_camera && !node.counting
}
/// Where in the buffer the scene's gas lies (in vec4s): after the first quarter, which
/// the shadow maps may fill; one texel a 2 x 2 block of pixels.
pub(crate) fn gas_at(width: u32, height: u32) -> u32 {
    (width * height).div_ceil(4)
}
/// Whether lit particles shade one another, and so are first counted into a grid.
pub(crate) fn self_shadowing(node: &Particles, wiring: &veylvik_document::Node) -> bool {
    shadowing(node, wiring)
        && !matches!(node.self_shadow, Scalar::Constant { value } if value <= 0.0)
}
/// Whether another system's grains shade these too: counted apart into a grid of their
/// own (see `plan`'s shade branch) and added to this system's own.
pub(crate) fn shaded_by_another(node: &Particles, wiring: &veylvik_document::Node) -> bool {
    node.shaded_by.is_some() && !node.counting && self_shadowing(node, wiring)
}
/// Made only to count its grains for a system it shades: prepared, counted into its grid
/// as Self shadow counts them, and the grid laid out from the buffer's start with its
/// cells' numbers and the grains' size.
const COUNT_STEPS: [Step; 4] = [
    Step {
        kernel: Kernel::ParticlePrepare,
        inputs: [
            From::Port(TARGET),
            From::Port(SPRITE),
            From::Port(DEPTH),
            From::None,
        ],
    },
    Step {
        kernel: Kernel::ParticleFields,
        inputs: [
            From::Port(FIELD),
            From::Port(OBSTACLE),
            From::Step(0),
            From::Data,
        ],
    },
    Step {
        kernel: Kernel::ParticleOcclusion,
        inputs: [
            From::Port(EMITTER),
            From::Port(TARGET),
            From::Step(1),
            From::Step(0),
        ],
    },
    Step {
        kernel: Kernel::ParticleGridOut,
        inputs: [From::Step(2), From::None, From::Step(1), From::None],
    },
];
/// Texels of the prepare pass's copy of the sprite: MIP x MIP for each cell of its sheet.
pub(crate) fn sheet(node: &Particles) -> u32 {
    MIP * MIP * node.sprite_columns.clamp(1, 8) * node.sprite_rows.clamp(1, 8)
}
/// Where the prepare pass keeps the shadow maps: after the tile table and the sprite.
pub(crate) fn shadows_at(width: u32, height: u32, sheet: u32) -> u32 {
    let t = tile(u64::from(width) * u64::from(height));
    width.div_ceil(t) * height.div_ceil(t) + sheet
}
/// The shadow maps' side for `lights` maps in a frame: as large as fits after their
/// header in the prepare pass's frame-sized buffer, a power of two from 64 to 1024.
pub(crate) fn shadow_side(width: u32, height: u32, sheet: u32, lights: usize) -> u32 {
    let pixels = u64::from(width) * u64::from(height);
    let room = pixels.saturating_sub(u64::from(shadows_at(width, height, sheet)) + 128);
    let mut side = 1024u32;
    while side > 64 && (lights.max(1) as u64) * u64::from(side) * u64::from(side) > room {
        side /= 2;
    }
    side
}
/// A light as the particles read it, as the 3D renderer packs it: position and kind (0
/// point, 1 spot, 2 sun, 3 area), the way it shines and its cone's outer cosine, its
/// colour times its intensity and the cone's inner cosine.
fn light_values(light: &veylvik_scene::Light, width: u32) -> [f32; 12] {
    use veylvik_document::nodes::LightKind;
    let p = light.position();
    let d = light.direction();
    let outer = (light.cone * 0.5).to_radians();
    let inner = outer * (1.0 - light.softness).max(0.0);
    let kind = match light.kind {
        LightKind::Point => 0.0,
        LightKind::Spot => 1.0,
        LightKind::Sun => 2.0,
        LightKind::Area => 3.0,
    };
    // Particles take an area light as a point at its middle, falling off over pixels as a
    // point light does (3D surfaces take it by how much of their view the panel fills,
    // which no frame size changes), so it follows the frame as a point light does.
    let strength = match light.kind {
        LightKind::Area => light.strength(width) * (width as f32 / 1920.0).powi(2),
        _ => light.strength(width),
    };
    [
        p[0],
        p[1],
        p[2],
        kind,
        d[0],
        d[1],
        d[2],
        outer.cos(),
        light.colour[0] * strength,
        light.colour[1] * strength,
        light.colour[2] * strength,
        inner.cos().max(outer.cos() + 1e-4),
    ]
}
/// Most triangles of a surface particles are born on.
const SURFACE_MOST: usize = 100_000;
/// The surface particles are born on, as data after the camera row: how many triangles
/// and objects; each object's world rows (three of four values) at the ROWS moments of
/// the last life, as settings are kept; then each triangle in its object's own space:
/// object, a corner, its two edges from that corner, and the running total of the areas
/// in the world at the frame. Empty without an object to emit from.
// The moment `r` decides both when the scene is sampled and where its rows go.
#[allow(clippy::needless_range_loop)]
fn surface(node: &Particles, cx: &Cx<'_>, life: f32) -> Result<Vec<f32>> {
    match node.emit_from {
        Some(object) => surface_of(object, cx, life),
        None => Ok(Vec::new()),
    }
}
/// `object`'s surface, as `surface` packs it, for particles to be born on or gather onto.
// The moment's number picks both the time it is sampled at and its slot.
#[allow(clippy::needless_range_loop)]
fn surface_of(object: veylvik_document::NodeId, cx: &Cx<'_>, life: f32) -> Result<Vec<f32>> {
    let Some(root) = cx.node.inputs.get("scene") else {
        return Ok(Vec::new());
    };
    let by_id: std::collections::BTreeMap<_, _> = cx.nodes.iter().map(|n| (n.id, n)).collect();
    let lookup = |id| by_id.get(&id).copied();
    let scene_at = |time: Time| {
        veylvik_scene::evaluate_in(
            &veylvik_scene::Graph {
                width: cx.width,
                height: cx.height,
                node: &lookup,
            },
            *root,
            time,
        )
        .map_err(error)
    };
    let now = scene_at(cx.time)?;
    let pieces: Vec<&veylvik_scene::Object> =
        now.objects.iter().filter(|o| o.node == object).collect();
    if pieces.is_empty() {
        // A volume: born through it, as thickly as its gas lies.
        return match now.volumes.iter().find(|v| v.node == object) {
            Some(volume) => volume_births(object, volume, cx, life, &scene_at),
            None => Ok(Vec::new()),
        };
    }
    // Each piece's place at the moments a particle may have been born.
    let seconds = cx.time.seconds().map_err(error)?;
    let mut worlds = vec![vec![[[0.0f32; 4]; 3]; ROWS]; pieces.len()];
    for r in 0..ROWS {
        let at = seconds - f64::from(life) + f64::from(life) * r as f64 / (ROWS - 1) as f64;
        let scene = if r == ROWS - 1 {
            None
        } else {
            Some(scene_at(
                Time::new((at * 24000.0).round() as i64, 24000).map_err(error)?,
            )?)
        };
        let then: Vec<&veylvik_scene::Object> = scene.as_ref().map_or_else(
            || pieces.clone(),
            |s| s.objects.iter().filter(|o| o.node == object).collect(),
        );
        for (k, piece) in pieces.iter().enumerate() {
            let world = then.get(k).map_or(piece.world, |o| o.world);
            worlds[k][r] = [world[0], world[1], world[2]];
        }
    }
    let mut triangles: Vec<[f32; 11]> = Vec::new();
    let mut total = 0.0f32;
    for (k, piece) in pieces.iter().enumerate() {
        // An imported model's parts as loaded, at the model's size (its file is in the
        // normalised box the 3D renderer scales by Size); anything else as the scene makes it.
        let meshes = match &piece.geometry {
            veylvik_scene::Geometry::Model {
                path, size, extent, ..
            } => cx
                .models
                .and_then(|m| m.get(path))
                .map(|model| {
                    model
                        .parts
                        .iter()
                        .map(|part| {
                            let mut mesh = part.mesh.clone();
                            for v in &mut mesh.vertices {
                                v.position = v.position.map(|c| c * size);
                            }
                            // Waving as one, across the whole model.
                            if let Some(waves) = &piece.flutter {
                                let half = extent[0] * size * 0.5;
                                veylvik_scene::flutter(&mut mesh, waves, Some([-half, half]));
                            }
                            mesh
                        })
                        .collect()
                })
                .unwrap_or_default(),
            _ => vec![veylvik_scene::mesh(piece).map_err(error)?],
        };
        let in_world = |p: [f32; 3]| veylvik_scene::math::point(&piece.world, p);
        for (mesh, corners) in meshes.iter().flat_map(|mesh| {
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(move |c| (mesh, c))
        }) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[corners[i] as usize].position);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let [wa, wb, wc] = [in_world(a), in_world(b), in_world(c)];
            let u = [wb[0] - wa[0], wb[1] - wa[1], wb[2] - wa[2]];
            let v = [wc[0] - wa[0], wc[1] - wa[1], wc[2] - wa[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let area =
                0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            if area <= 0.0 {
                continue;
            }
            total += area;
            triangles.push([
                k as f32, a[0], a[1], a[2], e1[0], e1[1], e1[2], e2[0], e2[1], e2[2], total,
            ]);
        }
    }
    // Too many to carry: every few, their areas added up again.
    let room = (u64::from(cx.width) * u64::from(cx.height))
        .saturating_sub(u64::from(tiles_of(cx.width, cx.height)) + (COUNT * (ROWS + 1)) as u64 + 2)
        .saturating_sub((pieces.len() * ROWS * 12) as u64)
        / 11;
    let most = (room as usize).min(SURFACE_MOST);
    if triangles.len() > most {
        let step = triangles.len().div_ceil(most.max(1));
        let mut kept: Vec<[f32; 11]> = Vec::new();
        let mut before = 0.0;
        let mut running = 0.0;
        for (n, t) in triangles.iter().enumerate() {
            let own = t[10] - before;
            before = t[10];
            if n % step == 0 {
                running += own;
                let mut t = *t;
                t[10] = running;
                kept.push(t);
            }
        }
        triangles = kept;
    }
    if triangles.is_empty() {
        return Ok(Vec::new());
    }
    let mut values = vec![triangles.len() as f32, pieces.len() as f32];
    for piece in &worlds {
        for rows in piece {
            for row in rows {
                values.extend_from_slice(row);
            }
        }
    }
    for t in &triangles {
        values.extend_from_slice(t);
    }
    Ok(values)
}
/// Candidate places tried through a volume when particles are born in it.
const VOLUME_TRIES: u32 = 98304;
/// Births through a volume, in the surface table's form: tiny triangles at places tried
/// through its box (the same places every frame), each weighted by how much gas the
/// renderers draw there, so the particles lie where its gas does; the volume's place at
/// the moments they may have been born carries them along with it.
/// The triangles particles are born on through a volume's gas, in its own frame, with
/// their running total of its density: they depend on its shape and noise only (not on
/// where it is), so they are kept and made again only when those change (a hundred
/// thousand tries of the gas on the CPU each frame were a sixth of a nebula frame).
fn volume_triangles(volume: &veylvik_scene::Volume) -> std::sync::Arc<Vec<[f32; 11]>> {
    use std::hash::{Hash, Hasher};
    type Kept = Vec<(u64, std::sync::Arc<Vec<[f32; 11]>>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut shape = *volume;
    shape.world = [[0.0; 4]; 4];
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{shape:?}").hash(&mut hasher);
    let key = hasher.finish();
    if let Ok(kept) = KEPT.lock()
        && let Some((_, found)) = kept.iter().find(|(k, _)| *k == key)
    {
        return found.clone();
    }
    let half = volume.size.map(|s| s * 0.5);
    // Each try's room: as near a cube as the volume allows (a flat disk's room was its
    // width over the cube root of the tries, several times wider than the tries' spacing
    // across it, so what was born there spread over far more than its own clump).
    let even = (volume.size.iter().product::<f32>() / VOLUME_TRIES as f32).cbrt();
    let cell = volume.size.map(|s| even.min(s));
    // Its two widest ways and its thinnest (the triangles lie across the widest, so in a
    // flat disk they lie flat in it, not on edge).
    let size = volume.size;
    let thin = (0..3)
        .min_by(|&a, &b| size[a].total_cmp(&size[b]))
        .unwrap_or(1);
    let wide = match thin {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let random = |n: u32, k: u32| {
        let mut h = n.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b) ^ 0x2545_f491;
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
        (h ^ (h >> 16)) as f32 / 4294967295.0
    };
    let mut triangles: Vec<[f32; 11]> = Vec::new();
    let mut total = 0.0f32;
    for n in 0..VOLUME_TRIES {
        let q = [0usize, 1, 2].map(|a| (random(n, a as u32) * 2.0 - 1.0) * half[a]);
        let share = volume.density_share(q);
        if share <= 0.01 {
            continue;
        }
        // A triangle round the place, about two tries' room across, so the particles born
        // on neighbouring ones fill the space between rather than gathering in flat little
        // patches: its sides at right angles across the try's room, turned at random, so it
        // is never a sliver (random sides made many, which showed as scratches of stars in
        // thin volumes such as a galaxy's disk), and tilted at random along the third way.
        let turn = random(n, 3) * std::f32::consts::TAU;
        let (s, c) = turn.sin_cos();
        let tilt = |k: u32| (random(n, k) - 0.5) * 2.0 * cell[thin];
        let mut e1 = [0.0; 3];
        let mut e2 = [0.0; 3];
        e1[wide.0] = 2.0 * cell[wide.0] * c;
        e1[wide.1] = 2.0 * cell[wide.1] * s;
        e1[thin] = tilt(4);
        e2[wide.0] = -2.0 * cell[wide.0] * s;
        e2[wide.1] = 2.0 * cell[wide.1] * c;
        e2[thin] = tilt(5);
        let a = [0, 1, 2].map(|i| q[i] - (e1[i] + e2[i]) / 3.0);
        total += share;
        triangles.push([
            0.0, a[0], a[1], a[2], e1[0], e1[1], e1[2], e2[0], e2[1], e2[2], total,
        ]);
    }
    let made = std::sync::Arc::new(triangles);
    if let Ok(mut kept) = KEPT.lock() {
        if kept.len() >= 32 {
            kept.remove(0);
        }
        kept.push((key, made.clone()));
    }
    made
}
fn volume_births(
    object: veylvik_document::NodeId,
    volume: &veylvik_scene::Volume,
    cx: &Cx<'_>,
    life: f32,
    scene_at: &dyn Fn(Time) -> Result<veylvik_scene::Scene>,
) -> Result<Vec<f32>> {
    let seconds = cx.time.seconds().map_err(error)?;
    let mut rows = Vec::with_capacity(ROWS);
    for r in 0..ROWS {
        let at = seconds - f64::from(life) + f64::from(life) * r as f64 / (ROWS - 1) as f64;
        let world = if r == ROWS - 1 {
            volume.world
        } else {
            scene_at(Time::new((at * 24000.0).round() as i64, 24000).map_err(error)?)?
                .volumes
                .iter()
                .find(|v| v.node == object)
                .map_or(volume.world, |v| v.world)
        };
        rows.push([world[0], world[1], world[2]]);
    }
    let mut triangles: Vec<[f32; 11]> = volume_triangles(volume).as_ref().clone();
    let room = (u64::from(cx.width) * u64::from(cx.height))
        .saturating_sub(u64::from(tiles_of(cx.width, cx.height)) + (COUNT * (ROWS + 1)) as u64 + 2)
        .saturating_sub((ROWS * 12) as u64)
        / 11;
    triangles.truncate((room as usize).min(SURFACE_MOST));
    if triangles.is_empty() {
        return Ok(Vec::new());
    }
    let mut values = vec![triangles.len() as f32, 1.0];
    for row in &rows {
        for line in row {
            values.extend_from_slice(line);
        }
    }
    for t in &triangles {
        values.extend_from_slice(t);
    }
    Ok(values)
}
pub(crate) fn tiles_of(width: u32, height: u32) -> u32 {
    let t = tile(u64::from(width) * u64::from(height));
    width.div_ceil(t) * height.div_ceil(t)
}
/// Most threads in one splat, burst particles included.
const MAX_THREADS: u64 = 4_000_000;
/// The splat's threads: (particles, burst particles each, all threads). Particles come
/// first, then each one's burst; a burst too large for the limit is made smaller.
/// Particle features compiled into a particle program only when a system uses them:
/// bouncing off a scene's solids, and Force nodes.
pub(crate) const SOLIDS: u32 = 1;
pub(crate) const FORCES: u32 = 2;
pub(crate) const ALL_FEATURES: u32 = SOLIDS | FORCES;
/// The features a node's particle programs need (none for other nodes).
pub(crate) fn features_of(node: &veylvik_document::Node) -> u32 {
    match &node.operation {
        Operation::Particles(p) => {
            let scene = node.inputs.contains_key("scene");
            (u32::from(p.collide && scene) * SOLIDS)
                | (u32::from(node.inputs.contains_key("forces")) * FORCES)
        }
        _ => 0,
    }
}
/// Most particles in a flock (two values each of the frame's buffer hold its state).
pub(crate) const FLOCK_MOST: u32 = 65_536;
/// Whether particles steer by one another or pile up as grains, and so are simulated.
pub(crate) fn simulating(node: &Particles) -> bool {
    node.grains || !matches!(node.flock_radius, Scalar::Constant { value } if value <= 0.0)
}
fn threads(cx: &Cx<'_>, rows: &[[f32; COUNT]]) -> (u32, u32, u32) {
    let (box_threads, stride) = layout(rows, cx.width, cx.height);
    if let Operation::Particles(node) = &cx.node.operation
        && simulating(node)
    {
        // A flock has no bursts, and its state must fit in a frame's buffer. Born in a
        // burst shorter than its life, it needs a thread for each bird of the burst only
        // (each thread's one birth falls inside the burst: `burst_window` in the shader).
        let most = FLOCK_MOST.min(cx.width * cx.height / 2);
        let (life, duration) = (rows[ROWS - 1][0], rows[ROWS - 1][13]);
        let windowed = duration > 0.0 && duration < life;
        let wanted = if windowed {
            let rate = rows.iter().map(|r| r[14]).fold(0.0f32, f32::max);
            (rate * duration).ceil().clamp(1.0, MAX_BOX) as u32
        } else {
            box_threads
        };
        let parents = wanted.min(most);
        return (parents, 0, parents);
    }
    let parents = if cx.node.inputs.contains_key("emitter") {
        cx.width.div_ceil(stride) * cx.height.div_ceil(stride) * SLOTS as u32
    } else {
        box_threads
    };
    let wanted = rows
        .iter()
        .map(|r| r[45].round())
        .fold(0.0f32, f32::max)
        .clamp(0.0, 64.0) as u64;
    let room = (MAX_THREADS / u64::from(parents.max(1))).saturating_sub(1);
    let each = wanted.min(room) as u32;
    (parents, each, parents + parents * each)
}
/// The camera filming the particles at the frame, as a last row: the world-to-camera
/// matrix's three rows, the focal length in pixels, then its lens: the blur in
/// pixels of a point infinitely far away (0 without depth of field), the distance
/// in focus (0: whatever is at the frame centre) and the largest blur. With a
/// shutter, the same camera as it was that long before follows from value 18 (its
/// matrix and focal length), with the shutter itself at 17.
fn camera(node: &Particles, cx: &Cx<'_>) -> Result<[f32; COUNT]> {
    let home = veylvik_scene::home_camera(cx.width, cx.height);
    let mut focus = 0.0;
    let mut lights = Vec::new();
    let shutter = node.shutter.at(cx.time).map_err(error)?.clamp(0.0, 0.5);
    let mut earlier = None;
    let camera = match cx.node.inputs.get("scene") {
        Some(root) => {
            let by_id: std::collections::BTreeMap<_, _> =
                cx.nodes.iter().map(|n| (n.id, n)).collect();
            let lookup = |id| by_id.get(&id).copied();
            let scene = veylvik_scene::evaluate_in(
                &veylvik_scene::Graph {
                    width: cx.width,
                    height: cx.height,
                    node: &lookup,
                },
                *root,
                cx.time,
            )
            .map_err(error)?;
            let index = node
                .camera
                .at(cx.time)
                .map_err(error)?
                .round()
                .clamp(0.0, 64.0);
            let camera = scene.camera(index as usize, cx.width, cx.height);
            focus = camera.focus(&scene);
            lights = scene.lights.clone();
            if shutter > 0.0 {
                // The camera as it was when the exposure began.
                let seconds = cx.time.seconds().map_err(error)? - f64::from(shutter);
                let before = Time::new((seconds * 24000.0).round() as i64, 24000).map_err(error)?;
                let scene = veylvik_scene::evaluate_in(
                    &veylvik_scene::Graph {
                        width: cx.width,
                        height: cx.height,
                        node: &lookup,
                    },
                    *root,
                    before,
                )
                .map_err(error)?;
                earlier = Some(scene.camera(index as usize, cx.width, cx.height));
            }
            camera
        }
        None => home,
    };
    // With the camera: filmed as from its home view wherever it is, so they stay in front
    // of the lens; the scene camera's lens (below) still blurs them, and its move during the
    // exposure does not streak them.
    let framing = if node.with_camera {
        earlier = None;
        &home
    } else {
        &camera
    };
    let view = veylvik_scene::math::rigid_inverse(&framing.world);
    let mut row = [0.0; COUNT];
    for (i, line) in view.iter().take(3).enumerate() {
        row[i * 4..i * 4 + 4].copy_from_slice(line);
    }
    row[12] = veylvik_scene::home_distance(cx.width, framing.focal_length, framing.sensor_width);
    // As the 3D render's lens: one scene unit is a millimetre, and a point at
    // distance d blurs by f^2 / N / (s - f) * |1 - s / d| on the sensor.
    // In focus: the lens leaves these particles alone.
    if camera.f_stop > 0.0 && !node.in_focus {
        let f = camera.focal_length.max(1.0);
        row[13] = f * f / camera.f_stop * (cx.width as f32 / camera.sensor_width.max(1e-3)) * 0.5;
        row[14] = focus;
        row[15] = f;
        row[16] = 64.0 * cx.width as f32 / 1920.0;
    }
    row[31] = f32::from(node.points);
    // The scene's lights that light the particles: from 40, twelve values each.
    let shining = shining(&lights);
    row[36] = shining.len() as f32;
    for (i, &light) in shining.iter().enumerate() {
        row[40 + 12 * i..52 + 12 * i].copy_from_slice(&light_values(&lights[light], cx.width));
    }
    // Their shadow maps, when the scene's solids are in their way: the maps' side, where
    // the prepare pass keeps them, and whether it does.
    if shadowing(node, cx.node) {
        row[37] = shadow_side(cx.width, cx.height, sheet(node), shining.len()) as f32;
        row[38] = shadows_at(cx.width, cx.height, sheet(node)) as f32;
        row[39] = 1.0;
    }
    // Row 32 on (particles, burst particles each, set off by impact) are the
    // splat's thread layout, filled in by `data` from the rows.
    if let Some(before) = earlier {
        row[17] = shutter;
        let view = veylvik_scene::math::rigid_inverse(&before.world);
        for (i, line) in view.iter().take(3).enumerate() {
            row[18 + i * 4..22 + i * 4].copy_from_slice(line);
        }
        row[30] = veylvik_scene::home_distance(cx.width, before.focal_length, before.sensor_width);
    }
    Ok(row)
}
const EMITTER: usize = 0;
const TARGET: usize = 1;
const FIELD: usize = 2;
const OBSTACLE: usize = 3;
const SPRITE: usize = 4;
const DEPTH: usize = 6;
const PREPARE: Step = Step {
    kernel: Kernel::ParticlePrepare,
    inputs: [
        From::Port(TARGET),
        From::Port(SPRITE),
        From::Port(DEPTH),
        From::None,
    ],
};
const FIELDS: Step = Step {
    kernel: Kernel::ParticleFields,
    inputs: [
        From::Port(FIELD),
        From::Port(OBSTACLE),
        From::Step(0),
        From::Data,
    ],
};
const RESOLVE: Step = Step {
    kernel: Kernel::ParticleResolve,
    inputs: [From::Step(2), From::Step(1), From::None, From::None],
};
static STEPS: [Step; 4] = [
    PREPARE,
    FIELDS,
    Step {
        kernel: Kernel::ParticleSplat,
        inputs: [
            From::Port(EMITTER),
            From::Port(TARGET),
            From::Step(1),
            From::Step(0),
        ],
    },
    RESOLVE,
];
/// The same, for depth without a target: the splat reads the depth picture in the
/// target's place instead of a copy the prepare pass makes over the whole frame.
static DEPTH_STEPS: [Step; 4] = [
    PREPARE,
    FIELDS,
    Step {
        kernel: Kernel::ParticleSplat,
        inputs: [
            From::Port(EMITTER),
            From::Port(DEPTH),
            From::Step(1),
            From::Step(0),
        ],
    },
    RESOLVE,
];
/// With lines: positions of the linked particles after the splat, then the lines, whose
/// light the resolve adds.
const LINKS: Step = Step {
    kernel: Kernel::ParticleLinks,
    inputs: [From::None, From::Step(3), From::Step(1), From::None],
};
const RESOLVE_LINKED: Step = Step {
    kernel: Kernel::ParticleResolve,
    inputs: [From::Step(2), From::Step(1), From::Step(4), From::None],
};
static LINK_STEPS: [Step; 6] = [
    PREPARE,
    FIELDS,
    Step {
        kernel: Kernel::ParticleSplat,
        inputs: [
            From::Port(EMITTER),
            From::Port(TARGET),
            From::Step(1),
            From::Step(0),
        ],
    },
    Step {
        kernel: Kernel::ParticlePositions,
        inputs: [
            From::Port(EMITTER),
            From::Port(TARGET),
            From::Step(1),
            From::Step(0),
        ],
    },
    LINKS,
    RESOLVE_LINKED,
];
static DEPTH_LINK_STEPS: [Step; 6] = [
    PREPARE,
    FIELDS,
    Step {
        kernel: Kernel::ParticleSplat,
        inputs: [
            From::Port(EMITTER),
            From::Port(DEPTH),
            From::Step(1),
            From::Step(0),
        ],
    },
    Step {
        kernel: Kernel::ParticlePositions,
        inputs: [
            From::Port(EMITTER),
            From::Port(DEPTH),
            From::Step(1),
            From::Step(0),
        ],
    },
    LINKS,
    RESOLVE_LINKED,
];
impl RenderNode for Particles {
    /// No particle is alive: none is born before Start, and with a Duration the last
    /// born is gone one Life (and its Hold) after it ends, and its burst one Burst life after that.
    /// Only said when those are not keyed, since a particle lives by the settings of its
    /// own birth.
    fn empty(&self, _: &dyn Fn(&str) -> Result<f32>, time: veylvik_document::Time) -> Result<bool> {
        use veylvik_document::Scalar::Constant;
        // Released particles live on past the release: never said to be gone.
        if !matches!(self.release, Constant { value } if value <= 0.0) {
            return Ok(false);
        }
        let (
            Constant { value: start },
            Constant { value: duration },
            Constant { value: life },
            Constant { value: hold },
        ) = (&self.start, &self.duration, &self.life, &self.hold)
        else {
            return Ok(false);
        };
        let life = life + hold;
        let after = match (&self.burst, &self.burst_life) {
            (Constant { value: burst }, _) if *burst < 0.5 => 0.0,
            (Constant { .. }, Constant { value: burst_life }) => f64::from(*burst_life),
            _ => return Ok(false),
        };
        let now = time.seconds()?;
        Ok(now < f64::from(*start)
            || (*duration > 0.0
                && now >= f64::from(*start) + f64::from(*duration) + f64::from(life) + after))
    }
    fn passes(&self) -> Passes {
        Passes::chain(&STEPS)
    }
    fn passes_for(&self, node: &veylvik_document::Node) -> Passes {
        let passes = plain_passes(self, node);
        if !simulating(self) {
            return passes;
        }
        // A flock: its simulated state first, read in place of the emitter (the simulation
        // itself reads the emitter: the picture its birds are born on).
        let Passes::Chain(steps) = passes else {
            return passes;
        };
        let mut chain = vec![Step {
            kernel: Kernel::ParticleSimulation,
            inputs: [From::Port(EMITTER), From::None, From::None, From::None],
        }];
        chain.extend(steps.iter().map(|step| Step {
            kernel: step.kernel,
            inputs: step.inputs.map(|from| match from {
                From::Port(EMITTER) => From::Step(0),
                From::Step(n) => From::Step(n + 1),
                other => other,
            }),
        }));
        Passes::Chain(std::borrow::Cow::Owned(chain))
    }
    fn has_data(&self) -> bool {
        true
    }
    /// The settings rows at `time` as an image, three values a texel; equal settings
    /// share one image, so an unkeyed system stays cached.
    fn data(&self, cx: &Cx<'_>) -> Result<Option<std::sync::Arc<crate::Image>>> {
        let time = cx.time;
        type Kept = Vec<(Vec<u32>, std::sync::Arc<crate::Image>)>;
        static BLOCKS: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
        let mut rows = rows(self, time)?;
        let (parents, each, _) = threads(cx, &rows);
        let mut last = camera(self, cx)?;
        last[32] = parents as f32;
        last[33] = each as f32;
        last[34] = f32::from(self.burst_on_impact);
        // The first particles (two values each in a frame's buffer) are joined.
        let surface = surface(self, cx, rows[ROWS - 1][0])?;
        // The solids particles bounce off, in the room the frame's buffer has left.
        let solids = match (self.collide, cx.node.inputs.get("scene")) {
            (true, Some(root)) => {
                let room = (u64::from(cx.width) * u64::from(cx.height)).saturating_sub(
                    u64::from(tiles_of(cx.width, cx.height))
                        + (COUNT * (ROWS + 1)) as u64
                        + surface.len() as u64,
                );
                let scenes = super::particle_solids::scenes(cx, *root, rows[ROWS - 1][0])?;
                super::particle_solids::fitting(&scenes, room as usize)
            }
            _ => Vec::new(),
        };
        let forces = super::particle_forces::forces(cx, rows[ROWS - 1][0])?;
        let table = force_table(self, time, rows[ROWS - 1][0])?;
        // How much data follows the camera row: the surface, the solids, the force
        // nodes and the keyed forces' table.
        last[112] = (surface.len() + solids.len() + forces.len() + table.len()) as f32;
        last[119] = (surface.len() + solids.len() + forces.len()) as f32;
        last[120] = if table.is_empty() {
            0.0
        } else {
            FORCE_ROWS as f32
        };
        last[113] = f32::from(!surface.is_empty());
        // The surface particles gather onto, after everything else.
        let gather = match self.gather_on {
            Some(object) => {
                if cx.node.inputs.contains_key("target") {
                    return Err(error(format!(
                        "{}: particles gather onto a target picture or onto a 3D object (Gather on), not both",
                        cx.node.label
                    )));
                }
                if simulating(self) {
                    return Err(error(format!(
                        "{}: a flock cannot gather onto a 3D object; clear Gather on or set Flock radius to 0",
                        cx.node.label
                    )));
                }
                surface_of(object, cx, rows[ROWS - 1][0])?
            }
            None => Vec::new(),
        };
        last[121] = f32::from(!gather.is_empty());
        last[122] = (surface.len() + solids.len() + forces.len() + table.len()) as f32;
        last[112] += gather.len() as f32;
        last[114] = surface.len() as f32;
        last[115] = f32::from(!solids.is_empty());
        last[116] = (surface.len() + solids.len()) as f32;
        last[117] = f32::from(!forces.is_empty());
        // A flock is simulated; it is born in the box, on its emitter or on a 3D object.
        last[118] = f32::from(simulating(self));
        last[124] = f32::from(self.grains);
        last[123] = f32::from(!matches!(self.release, Scalar::Constant { value } if value <= 0.0));
        if simulating(self)
            && let Some(port) = ["target", "field", "obstacle"]
                .into_iter()
                .find(|port| cx.node.inputs.contains_key(*port))
        {
            return Err(error(format!(
                "{}: a flock (Flock radius above 0) cannot use the {port} input yet; disconnect it or set Flock radius to 0",
                cx.node.label
            )));
        }
        last[35] = if linking(self) {
            parents.min(LINKED_MOST).min(cx.width * cx.height / 2) as f32
        } else {
            0.0
        };
        rows.push(last);
        let extra: Vec<f32> = surface
            .into_iter()
            .chain(solids)
            .chain(forces)
            .chain(table)
            .chain(gather)
            .collect();
        for chunk in extra.chunks(COUNT) {
            let mut row = [0.0; COUNT];
            row[..chunk.len()].copy_from_slice(chunk);
            rows.push(row);
        }
        let key: Vec<u32> = rows.iter().flatten().map(|v| v.to_bits()).collect();
        let mut kept = BLOCKS
            .lock()
            .map_err(|_| error("particle settings lock poisoned"))?;
        if let Some((_, image)) = kept.iter().find(|(k, _)| *k == key) {
            return Ok(Some(image.clone()));
        }
        let texels: Vec<[f32; 4]> = rows
            .iter()
            .flat_map(|row| row.chunks(3).map(|v| [v[0], v[1], v[2], 1.0]))
            .collect();
        let image = std::sync::Arc::new(crate::Image::data(
            (COUNT / 3) as u32,
            rows.len() as u32,
            texels,
        )?);
        if kept.len() >= 32 {
            kept.remove(0);
        }
        kept.push((key, image.clone()));
        Ok(Some(image))
    }
    fn params(
        &self,
        cx: &Cx<'_>,
        _sample: &dyn Fn(&str) -> Result<f32>,
        p: &mut Params,
    ) -> Result<()> {
        let rows = rows(self, cx.time)?;
        let (_, stride) = layout(&rows, cx.width, cx.height);
        let (_, _, threads) = threads(cx, &rows);
        let wired = |port: &str| cx.node.inputs.contains_key(port);
        let pixels = u64::from(cx.width) * u64::from(cx.height);
        let tile = tile(pixels);
        let tiles = u64::from(cx.width.div_ceil(tile) * cx.height.div_ceil(tile));
        if pixels < tiles + (COUNT * (ROWS + 1)) as u64 {
            return Err(error("Particles need a frame of at least 46 x 46 pixels"));
        }
        // The sprite's small copy sits after the tile table; without room, dots are drawn.
        let sprite = wired("sprite") && pixels >= tiles + u64::from(sheet(self));
        p.size_op[2] = (cx.time.seconds()? as f32).to_bits();
        p.size_op[3] = self.seed;
        p.values = [
            threads as f32,
            threads.min(ROW) as f32,
            stride as f32,
            SLOTS,
        ];
        p.extra = [
            // 1: the emitter as it is; 2 to 4: an atlas of its past, that many tiles a side.
            // (A flock reads its emitter in the simulation, not here: see `born`.)
            if wired("emitter") && !simulating(self) {
                crate::history::grid(self.history).max(1) as f32
            } else {
                0.0
            },
            f32::from(u8::from(wired("target"))),
            f32::from(
                u8::from(wired("field"))
                    | u8::from(wired("obstacle")) << 1
                    | u8::from(sprite) << 2
                    | u8::from(wired("depth") && wired("target")) << 3
                    | u8::from(wired("depth") && !wired("target")) << 4
                    // Counting for another system, its own light and shadows do not count.
                    | u8::from(shadowing(self, cx.node) && !self.counting) << 5
                    | u8::from(self_shadowing(self, cx.node) && !self.counting) << 6
                    | u8::from(shaded_by_another(self, cx.node)) << 7,
            ) + f32::from(u8::from(in_gas(self, cx.node))) * (1 << 20) as f32
                + {
                    // The sprite sheet's cells across and down less one, and how cells play.
                    let play = veylvik_document::nodes::SpritePlay::ALL
                        .iter()
                        .position(|p| serde_json::to_value(self.sprite_play).is_ok_and(|v| v == *p))
                        .unwrap_or(0) as u32;
                    ((self.sprite_columns.clamp(1, 8) - 1) << 8
                        | (self.sprite_rows.clamp(1, 8) - 1) << 12
                        | play << 16) as f32
                },
            rows[ROWS - 1][0],
        ];
        Ok(())
    }
}
fn plain_passes(this: &Particles, node: &veylvik_document::Node) -> Passes {
    if this.counting {
        return Passes::chain(&COUNT_STEPS);
    }
    let direct_depth = node.inputs.contains_key("depth") && !node.inputs.contains_key("target");
    if !shadowing(this, node) {
        let steps: &[Step] = match (direct_depth, linking(this)) {
            (true, false) => &DEPTH_STEPS,
            (false, false) => &STEPS,
            (true, true) => &DEPTH_LINK_STEPS,
            (false, true) => &LINK_STEPS,
        };
        if !in_gas(this, node) {
            return Passes::chain(steps);
        }
        // The scene's gas first, which the prepare pass takes in (as it takes the shadow
        // maps when lit: the shadows pass then measures the gas too).
        let mut chain = vec![Step {
            kernel: Kernel::ParticleGas,
            inputs: [From::None; 4],
        }];
        chain.extend(steps.iter().map(|step| Step {
            kernel: step.kernel,
            inputs: if step.kernel == Kernel::ParticlePrepare {
                let [a, b, c, _] = step.inputs;
                [a, b, c, From::Step(0)]
            } else {
                step.inputs.map(|from| match from {
                    From::Step(n) => From::Step(n + 1),
                    other => other,
                })
            },
        }));
        return Passes::Chain(std::borrow::Cow::Owned(chain));
    }
    // Shadows: the scene's depth maps first, which the prepare pass takes in.
    let seen = if direct_depth { DEPTH } else { TARGET };
    let mut steps = vec![
        Step {
            kernel: Kernel::ParticleShadows,
            inputs: [From::None; 4],
        },
        Step {
            kernel: Kernel::ParticlePrepare,
            inputs: [
                From::Port(TARGET),
                From::Port(SPRITE),
                From::Port(DEPTH),
                From::Step(0),
            ],
        },
        Step {
            kernel: Kernel::ParticleFields,
            inputs: [
                From::Port(FIELD),
                From::Port(OBSTACLE),
                From::Step(1),
                From::Data,
            ],
        },
        Step {
            kernel: Kernel::ParticleSplat,
            inputs: [
                From::Port(EMITTER),
                From::Port(seen),
                From::Step(2),
                From::Step(1),
            ],
        },
    ];
    if linking(this) {
        steps.extend([
            Step {
                kernel: Kernel::ParticlePositions,
                inputs: [
                    From::Port(EMITTER),
                    From::Port(seen),
                    From::Step(2),
                    From::Step(1),
                ],
            },
            Step {
                kernel: Kernel::ParticleLinks,
                inputs: [From::None, From::Step(4), From::Step(2), From::None],
            },
            Step {
                kernel: Kernel::ParticleResolve,
                inputs: [From::Step(3), From::Step(2), From::Step(5), From::None],
            },
        ]);
    } else {
        steps.push(Step {
            kernel: Kernel::ParticleResolve,
            inputs: [From::Step(3), From::Step(2), From::None, From::None],
        });
    }
    if self_shadowing(this, node) {
        // Shading one another: the grains are first counted into a grid (drawn as the
        // splat draws them), which is carried into the prepare pass's buffer that the
        // splat and the positions read in its place.
        for step in steps.iter_mut().skip(3) {
            let kernel = step.kernel;
            step.inputs = step.inputs.map(|from| match from {
                From::Step(1) if kernel != Kernel::ParticleResolve => From::Step(4),
                From::Step(n) if n >= 3 => From::Step(n + 2),
                other => other,
            });
        }
        let counted = Step {
            kernel: Kernel::ParticleOcclusion,
            inputs: steps[3].inputs,
        };
        steps.splice(
            3..3,
            [
                Step {
                    kernel: counted.kernel,
                    inputs: counted.inputs.map(|from| match from {
                        From::Step(4) => From::Step(1),
                        other => other,
                    }),
                },
                Step {
                    kernel: Kernel::ParticleCarry,
                    // With another system's grid (and the settings, for the grains' size).
                    inputs: if shaded_by_another(this, node) {
                        [From::Step(1), From::Step(3), From::Step(2), From::Shade]
                    } else {
                        [From::Step(1), From::Step(3), From::None, From::None]
                    },
                },
            ],
        );
    }
    Passes::Chain(std::borrow::Cow::Owned(steps))
}
