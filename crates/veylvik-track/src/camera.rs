//! Footage to a 3D camera: follow features, solve the camera, and express it as scene nodes (an animated camera, a shadow-catching ground and a 3D render merged over the footage).
use crate::planar::PlanarTracker;
use crate::{Result, error, features};
use serde_json::{Value, json};
use veylvik_document::nodes::{self, MergeScenes, ShapeKind};
use veylvik_document::{Command, Composition, Interpolation, Node, NodeId, Operation, Time};
use veylvik_render::Renderer;
use veylvik_solve::linalg::*;
use veylvik_solve::{Pose, Solved, Track};

#[derive(Debug, Clone, Copy)]
pub struct Request {
    /// The footage node to solve.
    pub source: NodeId,
    pub frames: [i64; 2],
    /// The lens in millimetres when known; None finds it.
    pub focal_length: Option<f32>,
    pub sensor_width: f32,
}
impl Request {
    /// Arguments as the MCP tools give them: source, start, end, focal_length, sensor_width.
    pub fn from_json(args: &Value, frame_count: u32) -> Result<Self> {
        let source = args["source"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| error("source must be a node id"))?;
        let last = i64::from(frame_count.saturating_sub(1));
        let frame = |key: &str, default: i64| args[key].as_i64().unwrap_or(default);
        let frames = [frame("start", 0), frame("end", last)];
        if frames[0] < 0 || frames[1] > last || frames[1] - frames[0] < 2 {
            return Err(error(format!(
                "start and end must be at least two frames apart within 0..={last}"
            )));
        }
        if frames[1] - frames[0] >= 4096 {
            return Err(error("a camera solve is limited to 4096 frames"));
        }
        let mm = |key: &str| args[key].as_f64().map(|v| v as f32);
        let focal_length = mm("focal_length");
        let sensor_width = mm("sensor_width").unwrap_or(36.0);
        if focal_length.is_some_and(|f| !(1.0..=2000.0).contains(&f))
            || !(1.0..=100.0).contains(&sensor_width)
        {
            return Err(error(
                "focal_length must be 1..2000 mm and sensor_width 1..100 mm",
            ));
        }
        Ok(Self {
            source,
            frames,
            focal_length,
            sensor_width,
        })
    }
}
/// The solved shot and how many tracks fed it.
pub struct Outcome {
    pub solved: Solved,
    pub tracks: usize,
    pub width: u32,
    pub height: u32,
    /// The footage's grain, measured on the middle frame, for the CG to match.
    pub grain: Option<crate::grain::Grain>,
}
/// Follow features through the footage and solve its camera.
pub fn analyse(
    renderer: &Renderer,
    plan: &veylvik_render::Plan,
    inputs: &veylvik_render::ImageInputs,
    request: &Request,
    rate: Time,
    progress: &mut features::Progress<'_>,
) -> Result<Outcome> {
    let tracker = PlanarTracker::new(renderer);
    let found = features::track(
        &tracker,
        renderer,
        plan,
        inputs,
        request.frames,
        rate,
        features::Settings::default(),
        progress,
    )?;
    let tracks: Vec<Track> = found
        .tracks
        .iter()
        .map(|t| Track { points: t.clone() })
        .collect();
    let focal = request
        .focal_length
        .map(|mm| f64::from(mm) * f64::from(found.width) / f64::from(request.sensor_width));
    let solved = veylvik_solve::solve(
        &tracks,
        found.frames,
        &veylvik_solve::Settings {
            width: found.width,
            height: found.height,
            focal,
        },
    )
    .map_err(|e| error(e.to_string()))?;
    let middle = Time::at_frame((request.frames[0] + request.frames[1]) / 2, rate)
        .map_err(|e| error(e.to_string()))?;
    let grain = renderer
        .render_frame(plan, veylvik_render::RenderRequest::full(middle), inputs)
        .ok()
        .and_then(|frame| crate::grain::measure(&frame.pixels, found.width, found.height));
    Ok(Outcome {
        solved,
        tracks: tracks.len(),
        width: found.width,
        height: found.height,
        grain,
    })
}
/// The dominant plane below the first camera: (normal towards the cameras, a point
/// on it, the points on it), when enough points lie on one.
fn ground(solved: &Solved, first: &Pose) -> Option<(V3, V3, Vec<V3>)> {
    if solved.nodal {
        return None;
    }
    let eye = first.centre();
    let up = mat_vec(&transpose(&first.r), [0.0, -1.0, 0.0]);
    let mut depths: Vec<f64> = solved
        .points
        .iter()
        .flatten()
        .map(|p| first.apply(*p)[2])
        .collect();
    depths.sort_by(f64::total_cmp);
    let median = *depths.get(depths.len() / 2)?;
    // Distant background (little parallax, uncertain depth) is never the ground.
    let points: Vec<V3> = solved
        .points
        .iter()
        .flatten()
        .copied()
        .filter(|p| (0.0..median * 50.0).contains(&first.apply(*p)[2]))
        .collect();
    if points.len() < 30 {
        return None;
    }
    let tolerance = median * 0.01;
    let mut rng = Rng::new(0x9e0);
    let mut best: Option<(usize, V3, V3)> = None;
    for _ in 0..400 {
        let [a, b, c] = [0; 3].map(|_| points[rng.below(points.len())]);
        let n = cross(sub(b, a), sub(c, a));
        if norm(n) < 1e-12 {
            continue;
        }
        let mut n = normalize(n);
        if dot(n, sub(eye, a)) < 0.0 {
            n = scale(n, -1.0);
        }
        // A ground faces up, within 50 degrees, and lies below the camera.
        if dot(n, up) < 50f64.to_radians().cos() || dot(n, sub(eye, a)) <= 0.0 {
            continue;
        }
        let count = points
            .iter()
            .filter(|p| dot(n, sub(**p, a)).abs() < tolerance)
            .count();
        if best.as_ref().is_none_or(|(k, ..)| count > *k) {
            best = Some((count, n, a));
        }
    }
    let (count, n, a) = best?;
    if count < 20 || count * 100 < points.len() * 10 {
        return None;
    }
    let on: Vec<V3> = points
        .iter()
        .copied()
        .filter(|p| dot(n, sub(*p, a)).abs() < tolerance)
        .collect();
    // Refit the plane through its points: centroid and the smallest spread direction.
    let centre = scale(
        on.iter().fold([0.0; 3], |s, p| add(s, *p)),
        1.0 / on.len() as f64,
    );
    let mut cov = vec![0.0; 9];
    for p in &on {
        let d = sub(*p, centre);
        for i in 0..3 {
            for j in 0..3 {
                cov[i * 3 + j] += d[i] * d[j];
            }
        }
    }
    let (_, vectors) = symmetric_eigen(cov, 3);
    let mut normal = normalize([vectors[0], vectors[3], vectors[6]]);
    if dot(normal, n) < 0.0 {
        normal = scale(normal, -1.0);
    }
    Some((normal, centre, on))
}
/// Degrees (x, y, z) such that Rz·Ry·Rx = `r`, nearest to `near` turn for turn.
fn euler(r: &M3, near: [f64; 3]) -> [f64; 3] {
    let y = (-r[2][0]).clamp(-1.0, 1.0).asin();
    let x = r[2][1].atan2(r[2][2]);
    let z = r[1][0].atan2(r[0][0]);
    let mut out = [x, y, z].map(f64::to_degrees);
    for k in 0..3 {
        out[k] += ((near[k] - out[k]) / 360.0).round() * 360.0;
    }
    out
}
/// A node type's registered default operation.
fn default_of(kind: &veylvik_document::registry::NodeType) -> Result<Operation> {
    serde_json::from_value(kind.default_operation()).map_err(|e| error(e.to_string()))
}
/// Mirror z: the solver's world is right-handed with z forward, Veylvik's has z towards the viewer.
const MIRROR: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
/// What [`scene`] builds.
pub struct Built {
    pub commands: Vec<Command>,
    pub report: Value,
    /// The Merge scenes node that new 3D objects go into.
    pub scene: NodeId,
    /// Each track's point in the composition's 3D space, for guides.
    pub points: Vec<Option<[f32; 3]>>,
}
/// Scene nodes for a solve of `request` on `doc`: the animated camera, a ground that
/// catches shadows, a Render scene of them and a Merge of that render over the
/// footage. The output is left alone.
pub fn scene(doc: &Composition, request: &Request, outcome: &Outcome) -> Result<Built> {
    let solved = &outcome.solved;
    let (w, h) = (f64::from(doc.width), f64::from(doc.height));
    let first_frame = solved
        .poses
        .iter()
        .position(Option::is_some)
        .ok_or_else(|| error("No frame was solved"))?;
    let first = solved.poses[first_frame].ok_or_else(|| error("No frame was solved"))?;
    // The solve's pixels are the footage's; the composition may differ in size.
    let focal_mm = solved.focal * f64::from(request.sensor_width) / f64::from(outcome.width);
    let distance = f64::from(veylvik_scene::home_distance(
        doc.width,
        focal_mm as f32,
        request.sensor_width,
    ));
    let home = [w * 0.5, h * 0.5, distance];
    // World alignment: level with the ground (when found), facing the first camera's way.
    let floor = ground(solved, &first);
    let align: M3 = match &floor {
        Some((normal, ..)) => {
            let down = scale(*normal, -1.0);
            let forward = mat_vec(&transpose(&first.r), [0.0, 0.0, 1.0]);
            let level = normalize(sub(forward, scale(down, dot(forward, down))));
            [cross(down, level), down, level]
        }
        None => first.r,
    };
    // Scale: the median depth seen from the first camera lands at the home distance.
    let mut depths: Vec<f64> = solved
        .points
        .iter()
        .flatten()
        .map(|p| first.apply(*p)[2])
        .filter(|d| *d > 0.0)
        .collect();
    depths.sort_by(f64::total_cmp);
    let size = depths
        .get(depths.len() / 2)
        .copied()
        .unwrap_or(1.0)
        .max(1e-9);
    let s = distance / size;
    let eye = first.centre();
    let place = |x: V3| {
        add(
            mat_vec(&MIRROR, scale(mat_vec(&align, sub(x, eye)), s)),
            home,
        )
    };
    // The camera, keyed on every solved frame.
    let Operation::Camera3d(mut camera) = default_of(&nodes::CAMERA_3D)? else {
        return Err(error("camera default"));
    };
    camera.focal_length = (focal_mm as f32).into();
    camera.sensor_width = request.sensor_width.into();
    let mut turn = [0.0; 3];
    let mut keyed = 0;
    for (k, pose) in solved.poses.iter().enumerate() {
        let Some(pose) = pose else { continue };
        let at = Time::at_frame(request.frames[0] + k as i64, doc.frame_rate)
            .map_err(|e| error(e.to_string()))?;
        let rotation = mat_mul(
            &mat_mul(&MIRROR, &mat_mul(&align, &transpose(&pose.r))),
            &MIRROR,
        );
        turn = euler(&rotation, turn);
        let position = sub(place(pose.centre()), home);
        let f32s = |v: [f64; 3]| v.map(|x| x as f32);
        camera
            .placement
            .position
            .set_key_at(at, f32s(position))
            .map_err(|e| error(e.to_string()))?;
        camera
            .placement
            .rotation
            .set_key_at(at, f32s(turn))
            .map_err(|e| error(e.to_string()))?;
        keyed += 1;
    }
    camera
        .placement
        .position
        .set_interpolation(Interpolation::Linear);
    camera
        .placement
        .rotation
        .set_interpolation(Interpolation::Linear);
    let camera = Node::new("Solved camera", Operation::Camera3d(camera), &[]);
    let mut commands = Vec::new();
    let mut parts = vec![("scene", camera.id)];
    let mut ground_report = Value::Null;
    if let Some((_, centre, on)) = &floor {
        let placed: Vec<V3> = on.iter().map(|p| place(*p)).collect();
        let c = place(*centre);
        let spread = placed
            .iter()
            .map(|p| (p[0] - c[0]).hypot(p[2] - c[2]))
            .fold(0.0, f64::max);
        let extent = (spread * 3.0).max(w * 4.0).min(100_000.0) as f32;
        let Operation::Shape3d(mut plane) = default_of(&nodes::SHAPE_3D)? else {
            return Err(error("shape default"));
        };
        plane.kind = ShapeKind::Plane;
        plane.size_x = extent.into();
        plane.size_y = extent.into();
        plane.shadow_catcher = true;
        // Sand, grass or a floor is lit from all round: full black reads as a hole.
        plane.shadow_strength = 0.65.into();
        plane.placement.position = [
            (c[0] - w * 0.5) as f32,
            (c[1] - h * 0.5) as f32,
            c[2] as f32,
        ]
        .into();
        plane.placement.rotation = [90.0, 0.0, 0.0].into();
        let plane = Node::new("Ground (shadow catcher)", Operation::Shape3d(plane), &[]);
        parts.push(("scene_2", plane.id));
        ground_report = json!({"node": plane.id, "points": on.len(), "height": c[1]});
        commands.push(Command::Put {
            node: Box::new(plane),
        });
    }
    // The solved points, as guides for placing objects.
    let cloud: Vec<[f32; 3]> = solved
        .points
        .iter()
        .flatten()
        .map(|p| {
            let v = place(*p);
            [
                (v[0] - w * 0.5) as f32,
                (v[1] - h * 0.5) as f32,
                v[2] as f32,
            ]
        })
        // Points near infinity (distant background with no parallax) are no help as guides.
        .filter(|p| p.iter().all(|v| v.is_finite() && v.abs() < 1.0e6))
        .take(nodes::MAX_CLOUD_POINTS)
        .collect();
    let cloud = Node::new(
        "Solved points",
        Operation::PointCloud(nodes::PointCloud { points: cloud }),
        &[],
    );
    parts.push((
        if parts.len() == 1 {
            "scene_2"
        } else {
            "scene_3"
        },
        cloud.id,
    ));
    commands.push(Command::Put {
        node: Box::new(cloud),
    });
    let merged = Node::new(
        "Solved scene",
        Operation::MergeScenes(MergeScenes {}),
        &parts,
    );
    let Operation::RenderScene(mut render) = default_of(&nodes::RENDER_SCENE)? else {
        return Err(error("render default"));
    };
    render.camera = 1.0.into();
    let render = Node::new(
        "Render solved scene",
        Operation::RenderScene(render),
        &[("scene", merged.id)],
    );
    // The CG is made through an ideal lens: bend it like the footage's.
    let k = solved.distortion;
    let lens = (k != veylvik_solve::Distortion::NONE).then(|| {
        Node::new(
            "Footage lens",
            Operation::LensDistortion(nodes::LensDistortion {
                redistort: true,
                k1: (k.k1 as f32).into(),
                k2: (k.k2 as f32).into(),
                fill: false,
            }),
            &[("image", render.id)],
        )
    });
    // The CG gets the footage's grain before it goes over the footage.
    let Operation::MatchGrain(mut grain) = default_of(&nodes::MATCH_GRAIN)? else {
        return Err(error("grain default"));
    };
    if let Some(g) = &outcome.grain {
        grain.size = (g.size as f32).into();
        grain.shadows = g.shadows.into();
        grain.midtones = g.midtones.into();
        grain.highlights = g.highlights.into();
        grain.red = g.red.into();
        grain.blue = g.blue.into();
        grain.colour = g.colour.into();
    }
    let grain = Node::new(
        "Footage grain",
        Operation::MatchGrain(grain),
        &[
            ("image", lens.as_ref().map_or(render.id, |l| l.id)),
            ("plate", request.source),
        ],
    );
    let over = Node::new(
        "3D over footage",
        Operation::Merge(nodes::Merge {}),
        &[("background", request.source), ("foreground", grain.id)],
    );
    let worst = solved
        .frame_error
        .iter()
        .flatten()
        .fold(0.0_f64, |a, b| a.max(*b));
    // Millimetres, like the lens itself.
    let lens_range = solved
        .focal_range
        .map(|range| range.map(|f| f * f64::from(request.sensor_width) / f64::from(outcome.width)));
    let report = json!({
        "frames": solved.poses.len(), "solved_frames": keyed, "tracks": outcome.tracks,
        "points": solved.points.iter().flatten().count(), "rms_pixels": solved.rms, "worst_frame_pixels": worst,
        "focal_length": focal_mm, "sensor_width": request.sensor_width, "tripod": solved.nodal, "lens_measured": solved.focal_measured,
        "lens_range": lens_range, "lens_sure": solved.focal_measured && lens_range.is_some_and(|[low, high]| high / low < 1.2),
        "lens_distortion": (k != veylvik_solve::Distortion::NONE).then(|| json!({"k1": k.k1, "k2": k.k2})),
        "lens_node": lens.as_ref().map(|l| l.id),
        "camera": camera.id, "ground": ground_report, "scene": merged.id, "render": render.id, "composite": over.id, "grain": grain.id, "grain_measured": outcome.grain.is_some(),
        "next": "Add 3D objects to the Solved scene node and view 3D over footage",
    });
    let scene = merged.id;
    commands.push(Command::Put {
        node: Box::new(camera),
    });
    commands.push(Command::Put {
        node: Box::new(merged),
    });
    commands.push(Command::Put {
        node: Box::new(render),
    });
    if let Some(lens) = lens {
        commands.push(Command::Put {
            node: Box::new(lens),
        });
    }
    commands.push(Command::Put {
        node: Box::new(grain),
    });
    let over_id = over.id;
    commands.push(Command::Put {
        node: Box::new(over),
    });
    // The 3D goes into the picture at once: whatever showed the footage shows it with
    // the 3D over it (the output, or a node that read it), so an export has the 3D in
    // it. What reads the footage to analyse it (a planar track, a grain plate) keeps
    // the plain footage.
    for consumer in doc.nodes.values() {
        if matches!(consumer.operation, Operation::PlanarTrack(_)) {
            continue;
        }
        for (port, from) in &consumer.inputs {
            if *from == request.source && port != "plate" {
                commands.push(Command::Connect {
                    id: consumer.id,
                    input: port.clone(),
                    source: Some(over_id),
                });
            }
        }
    }
    if doc.output == request.source {
        commands.push(Command::Output { id: over_id });
    }
    let points = solved
        .points
        .iter()
        .map(|p| p.map(|p| place(p).map(|v| v as f32)))
        .collect();
    Ok(Built {
        commands,
        report,
        scene,
        points,
    })
}

impl Request {
    /// The tool's arguments as a JSON schema's `properties` (a server adds its own
    /// `revision`, and `session` when live).
    pub fn schema() -> serde_json::Value {
        serde_json::json!({"source":{"type":"string","format":"uuid"},"start":{"type":"integer","minimum":0},"end":{"type":"integer","minimum":0},"focal_length":{"type":"number","minimum":1,"maximum":2000},"sensor_width":{"type":"number","minimum":1,"maximum":100}})
    }
    /// The arguments a call must give, besides the server's own.
    pub const REQUIRED: &'static [&'static str] = &["source"];
    /// Whether the request fits `doc`: the footage node exists (the frames were checked
    /// against it when parsed).
    pub fn check(&self, doc: &Composition) -> std::result::Result<(), String> {
        if !doc.nodes.contains_key(&self.source) {
            return Err("the footage node does not exist".into());
        }
        Ok(())
    }
}
