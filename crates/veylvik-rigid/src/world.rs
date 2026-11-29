//! The simulation: solid bodies whose surfaces are stood in for by balls, moved by gravity and kept from passing through each other, a floor and fixed or moving colliders by position-based rigid-body steps (small substeps, contacts corrected by moving and turning whole bodies, then friction and bounce on their velocities), recorded sixty times a second; quiet bodies rest until something touches them.
use crate::body::*;
use crate::contact::*;
use crate::*;
use std::collections::HashMap;

/// Records a second: what any moment is read back from.
pub const RECORDS: f32 = 60.0;
/// Steps between two records at the least; more when things move fast.
pub(crate) const STEPS: usize = 16;
pub(crate) const MOST_STEPS: usize = 160;
/// Seconds a body must stay within a hair of one place, touching something, to rest.
pub(crate) const SETTLE: f32 = 0.4;
/// Rounds over the contacts each step.
pub(crate) const ITERATIONS: usize = 2;
/// Steps between two searches for what touches what.
pub(crate) const DETECT: usize = 4;
/// Pixels a second (in a 1920-wide frame) at which overlap older than a step is undone.
pub(crate) const EASE: f32 = 100.0;
/// Sweeps over the contacts' velocities each step.
pub(crate) const VELOCITY_SWEEPS: usize = 4;
/// How fast a touching body's turning dies away, a share a second.
pub(crate) const ROLLING: f32 = 3.0;

/// How the world behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Pixels a second, every second.
    pub gravity: V3,
    /// How much of its speed a body keeps when it hits something, 0 to 1.
    pub bounce: f32,
    /// How hard things grip as they slide over each other (0 is ice).
    pub friction: f32,
    /// A floor at this height (y grows downwards), infinite in x and z.
    pub floor: Option<f32>,
    /// Air: the share of its speed a body loses each second.
    pub drag: f32,
    /// The frame's width over 1920: distances counted as still grow with it.
    pub scale: f32,
}
/// A body as it starts: its shape, where it is (its proxy's centre) and how it moves.
#[derive(Debug, Clone)]
pub struct Start {
    pub proxy: Proxy,
    pub velocity: V3,
    /// Radians a second about each world axis.
    pub spin: V3,
}
/// A thing bodies hit but never move: its shape in its own frame.
#[derive(Debug, Clone)]
pub enum ColliderShape {
    /// A flat rectangle in its own xy, `half` its half size.
    Plane {
        half: [f32; 2],
    },
    Box {
        half: V3,
    },
    Ball {
        radius: f32,
    },
    /// Any other solid, as balls.
    Balls(Proxy),
}
#[derive(Debug, Clone)]
pub struct Collider {
    pub shape: ColliderShape,
    /// Where it is at the start.
    pub world: Mat4,
}
/// A running simulation and every moment it has recorded.
pub struct World {
    pub(crate) settings: Settings,
    pub(crate) bodies: Vec<Body>,
    pub(crate) colliders: Vec<ColliderShape>,
    /// Where the colliders are at the last record and at the next.
    pub(crate) placed: [Vec<Mat4>; 2],
    pub(crate) records: Vec<Vec<Pose>>,
    /// Overlaps there from the start (pieces of one thing cut apart touch, and their
    /// balls reach a little past their faces): allowed, never pushed apart, only ever
    /// shrinking as the two separate. None until the first step finds them.
    pub(crate) allowed: Option<HashMap<(u32, u32), f32>>,
    /// The last step's contacts.
    pub(crate) last: std::collections::HashSet<(u32, u32)>,
    /// The contacts last found, and steps since the world began.
    pub(crate) found: Vec<Contact>,
    pub(crate) age: usize,
}
impl World {
    pub fn new(settings: Settings, starts: Vec<Start>, colliders: Vec<Collider>) -> Self {
        let bodies: Vec<Body> = starts
            .into_iter()
            .map(|s| {
                let p = s.proxy;
                let reach = p.balls.iter().map(|b| length(*b)).fold(0.0, f32::max) + p.radius;
                let at = Pose {
                    x: p.centre,
                    q: [0.0, 0.0, 0.0, 1.0],
                };
                Body {
                    inverse_inertia: inverse(&p.inertia),
                    radius: p.radius,
                    reach,
                    mass: p.mass.max(1e-6),
                    rest: p.centre,
                    x: p.centre,
                    q: at.q,
                    v: s.velocity,
                    w: s.spin,
                    balls: p.balls,
                    before: at,
                    asleep: false,
                    quiet: 0.0,
                    settled: at,
                    frame: [[0.0; 3]; 3],
                    turning: [[0.0; 3]; 3],
                    was_frame: [[0.0; 3]; 3],
                }
            })
            .map(|mut b: Body| {
                b.refresh();
                b
            })
            .collect();
        let placed: Vec<Mat4> = colliders.iter().map(|c| c.world).collect();
        let first = bodies.iter().map(|b| Pose { x: b.x, q: b.q }).collect();
        Self {
            settings,
            bodies,
            colliders: colliders.into_iter().map(|c| c.shape).collect(),
            placed: [placed.clone(), placed],
            records: vec![first],
            allowed: None,
            last: Default::default(),
            found: Vec::new(),
            age: 0,
        }
    }
    /// Seconds from the start that have been worked out.
    pub fn recorded(&self) -> f32 {
        (self.records.len() - 1) as f32 / RECORDS
    }
    /// Memory the records take.
    pub fn bytes(&self) -> usize {
        self.records.len() * self.bodies.len() * std::mem::size_of::<Pose>()
    }
    /// Works the world out up to `seconds` from the start; `colliders` tells where the
    /// colliders are at a moment (one matrix each, in the order given).
    pub fn advance(&mut self, seconds: f32, colliders: &mut dyn FnMut(f32) -> Vec<Mat4>) {
        while self.recorded() < seconds {
            let next = self.records.len() as f32 / RECORDS;
            let moved = colliders(next);
            self.placed[0] = std::mem::take(&mut self.placed[1]);
            self.placed[1] = if moved.len() == self.colliders.len() {
                moved
            } else {
                self.placed[0].clone()
            };
            let fastest = self
                .bodies
                .iter()
                .filter(|b| !b.asleep)
                .map(|b| length(b.v) + length(b.w) * b.reach)
                .fold(0.0, f32::max);
            let thinnest = self
                .bodies
                .iter()
                .map(|b| b.radius)
                .fold(f32::INFINITY, f32::min)
                .max(0.25);
            // Small enough steps that nothing moves more than a third of a ball at once.
            let steps =
                ((fastest / RECORDS / (0.33 * thinnest)).ceil() as usize).clamp(STEPS, MOST_STEPS);
            for s in 0..steps {
                self.step(
                    1.0 / (RECORDS * steps as f32),
                    (s as f32 + 0.5) / steps as f32,
                );
            }
            self.records.push(
                self.bodies
                    .iter()
                    .map(|b| Pose { x: b.x, q: b.q })
                    .collect(),
            );
        }
    }
    /// Body `index` moved from where it started to where it is `seconds` from the start
    /// (between records, eased linearly): a rigid motion.
    pub fn pose(&self, index: usize, seconds: f32) -> Mat4 {
        crate::recording::pose_at(&self.records, index, self.bodies[index].rest, seconds)
    }
    /// What has been worked out so far, to keep.
    pub fn recording(&self) -> crate::Recording {
        crate::Recording::new(
            self.bodies.iter().map(|b| b.rest).collect(),
            self.records.clone(),
        )
    }
    /// How many bodies are resting now.
    pub fn resting(&self) -> usize {
        self.bodies.iter().filter(|b| b.asleep).count()
    }
    /// Where collider `c` is `along` of the way through this record, and how fast a
    /// point at `p` on it moves.
    pub(crate) fn collider_at(&self, c: usize, along: f32) -> Mat4 {
        let (a, b) = (&self.placed[0][c], &self.placed[1][c]);
        std::array::from_fn(|r| std::array::from_fn(|k| a[r][k] + (b[r][k] - a[r][k]) * along))
    }
    pub(crate) fn collider_velocity(&self, now: &Mat4, c: usize, p: V3) -> V3 {
        let Some(inv) = affine_inverse(now) else {
            return [0.0; 3];
        };
        let local = transform(&inv, p);
        scaled(
            sub(
                transform(&self.placed[1][c], local),
                transform(&self.placed[0][c], local),
            ),
            RECORDS,
        )
    }
    /// One substep of `h` seconds, `along` of the way between two records.
    fn step(&mut self, h: f32, along: f32) {
        let set = self.settings;
        let now: Vec<Mat4> = (0..self.colliders.len())
            .map(|c| self.collider_at(c, along))
            .collect();
        // Found every few steps, far enough ahead to cover them; in between the same
        // list is used again, its speeds brought up to date.
        let contacts = if self.found.is_empty() || self.age.is_multiple_of(DETECT) {
            self.found = self.contacts(&now, h * DETECT as f32);
            self.found.clone()
        } else {
            let mut again = self.found.clone();
            for c in &mut again {
                c.fresh = false;
                c.closing = self.closing(c);
            }
            again
        };
        self.age += 1;
        if self.allowed.is_none() {
            let start: HashMap<(u32, u32), f32> = contacts
                .iter()
                .map(|c| (c.key, self.depth(c, &now)))
                .filter(|(_, depth)| *depth > 0.0)
                .collect();
            self.allowed = Some(start);
        }
        // Move freely under gravity.
        for b in self.bodies.iter_mut() {
            b.before = Pose { x: b.x, q: b.q };
            b.was_frame = b.frame;
            if b.asleep {
                continue;
            }
            b.v = scaled(
                add(b.v, scaled(set.gravity, h)),
                (1.0 - set.drag * h).max(0.0),
            );
            b.x = add(b.x, scaled(b.v, h));
            b.q = turned(b.q, b.w, h);
            b.refresh();
        }
        // Push apart what overlaps, then hold what has not slipped: each correction
        // worked out from the same poses and shared out between a body's contacts, so
        // a face landing flat lands flat.
        let mut contacts = contacts;
        let mut touched = vec![false; self.bodies.len()];
        for _ in 0..ITERATIONS {
            self.relax(&mut contacts, &now, h, false);
            self.relax(&mut contacts, &now, h, true);
        }
        if self.allowed.as_ref().is_some_and(|a| !a.is_empty()) {
            let depths: Vec<((u32, u32), f32)> = contacts
                .iter()
                .map(|c| (c.key, self.depth(c, &now)))
                .collect();
            if let Some(allowed) = &mut self.allowed {
                // Never growing again, and gone once the two are seen apart; a pair out
                // of sight (both resting) keeps what it had.
                for (key, depth) in depths {
                    if let Some(a) = allowed.get_mut(&key) {
                        *a = a.min(depth);
                    }
                }
                allowed.retain(|_, a| *a > 0.0);
            }
        }
        for c in &contacts {
            if c.pushed > 0.0 {
                touched[c.body] = true;
                if let Other::Body { index, .. } = c.other {
                    touched[index] = true;
                }
            }
        }
        // Velocities from the motion, then friction and bounce on them.
        for b in self.bodies.iter_mut().filter(|b| !b.asleep) {
            b.v = scaled(sub(b.x, b.before.x), 1.0 / h);
            let [x, y, z, w] = b.q;
            let [px, py, pz, pw] = b.before.q;
            // The turn from before to now: q * conjugate(before).
            let d = [
                w * -px + x * pw + y * -pz - z * -py,
                w * -py + y * pw + z * -px - x * -pz,
                w * -pz + z * pw + x * -py - y * -px,
                w * pw - x * -px - y * -py - z * -pz,
            ];
            let sign = if d[3] < 0.0 { -1.0 } else { 1.0 };
            b.w = scaled([d[0], d[1], d[2]], 2.0 * sign / h);
        }
        // Friction and bounce on the velocities: sweeps back and forth over the contacts,
        // each bringing its two sides to the speed they should part at and slowing their
        // sliding by what friction allows.
        let bounce_from = 2.0 * length(set.gravity) * h;
        // Each pair's contacts made one, at the mean of where they press: a face landing
        // flat is met at its middle, a corner at the corner.
        let mut pairs: Vec<Contact> = Vec::new();
        let mut which: HashMap<(usize, u64), usize> = HashMap::new();
        for c in contacts.iter().filter(|c| c.pushed > 0.0) {
            let other = match c.other {
                Other::Body { index, .. } => index as u64,
                Other::Fixed { collider, .. } | Other::Shape(collider) => {
                    (1 << 40) + collider as u64
                }
                Other::Floor(_) => 1 << 41,
            };
            let w = c.pushed;
            match which.get(&(c.body, other)) {
                Some(&k) => {
                    let p = &mut pairs[k];
                    p.n = add(p.n, scaled(c.n, w));
                    p.arms = [
                        add(p.arms[0], scaled(c.arms[0], w)),
                        add(p.arms[1], scaled(c.arms[1], w)),
                    ];
                    p.closing += c.closing * w;
                    p.moving = add(p.moving, scaled(c.moving, w));
                    p.pushed += w;
                }
                None => {
                    which.insert((c.body, other), pairs.len());
                    pairs.push(Contact {
                        n: scaled(c.n, w),
                        arms: [scaled(c.arms[0], w), scaled(c.arms[1], w)],
                        closing: c.closing * w,
                        moving: scaled(c.moving, w),
                        ..*c
                    });
                }
            }
        }
        for p in &mut pairs {
            let w = p.pushed;
            p.n = normalised(p.n);
            p.arms = p.arms.map(|a| scaled(a, 1.0 / w));
            p.closing /= w;
            p.moving = scaled(p.moving, 1.0 / w);
        }
        for sweep in 0..VELOCITY_SWEEPS {
            for j in 0..pairs.len() {
                let k = if sweep % 2 == 0 {
                    j
                } else {
                    pairs.len() - 1 - j
                };
                let c = pairs[k];
                self.settle_velocity(&c, h, bounce_from);
            }
        }
        // Rolling and twisting resistance: balls round a piece's edges off, so without it a
        // piece that should tip onto a face and stop would roll on and on.
        for (b, touching) in self.bodies.iter_mut().zip(&touched) {
            if *touching && !b.asleep {
                b.w = scaled(b.w, (1.0 - ROLLING * h).max(0.0));
            }
        }
        // A body that has stayed within a hair of one place while touching something
        // rests (a pile trembling by a thousandth of a pixel is at rest).
        let still = 0.25 * set.scale.max(1e-3);
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if b.asleep {
                continue;
            }
            let turned = (1.0 - dot4(b.q, b.settled.q).abs()).max(0.0).sqrt() * 2.0 * b.reach;
            if touched[i] && length(sub(b.x, b.settled.x)) + turned < still {
                b.quiet += h;
                if b.quiet > SETTLE {
                    b.asleep = true;
                    b.v = [0.0; 3];
                    b.w = [0.0; 3];
                }
            } else {
                b.quiet = 0.0;
                b.settled = Pose { x: b.x, q: b.q };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube_proxy(side: f32, at: V3) -> Proxy {
        let mesh = veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [side; 3], 3).unwrap();
        let vertices: Vec<V3> = mesh.vertices.iter().map(|v| add(v.position, at)).collect();
        let triangles: Vec<[u32; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        proxy(&vertices, &triangles, side / 5.0, 200)
    }
    fn settings() -> Settings {
        Settings {
            gravity: [0.0, 2000.0, 0.0],
            bounce: 0.1,
            friction: 0.6,
            floor: Some(1000.0),
            drag: 0.0,
            scale: 1.0,
        }
    }
    fn start(proxy: Proxy) -> Start {
        Start {
            proxy,
            velocity: [0.0; 3],
            spin: [0.0; 3],
        }
    }
    fn centre(world: &World, i: usize, t: f32) -> V3 {
        transform(&world.pose(i, t), world.bodies[i].rest)
    }
    #[test]
    fn a_dropped_box_falls_as_gravity_says_and_comes_to_rest_on_the_floor() {
        let mut world = World::new(
            settings(),
            vec![start(cube_proxy(100.0, [0.0, 0.0, 0.0]))],
            vec![],
        );
        world.advance(0.3, &mut |_| vec![]);
        // Free fall: half g t squared.
        let fallen = centre(&world, 0, 0.3)[1];
        assert!((fallen - 0.5 * 2000.0 * 0.09).abs() < 3.0, "{fallen}");
        world.advance(3.0, &mut |_| vec![]);
        let rest = centre(&world, 0, 3.0);
        // On the floor (its balls reach a little past its faces).
        assert!((rest[1] - 950.0).abs() < 6.0, "{rest:?}");
        assert_eq!(world.resting(), 1);
        // Asked again, any moment is the same.
        let again = centre(&world, 0, 1.234);
        assert_eq!(again, centre(&world, 0, 1.234));
    }
    #[test]
    fn boxes_set_on_one_another_stack_and_stay() {
        // Each lowered onto the one below, a little to one side.
        let bodies = (0..3)
            .map(|i| {
                start(cube_proxy(
                    80.0,
                    [i as f32 * 4.0, 955.0 - i as f32 * 84.0, 0.0],
                ))
            })
            .collect();
        let mut world = World::new(settings(), bodies, vec![]);
        world.advance(4.0, &mut |_| vec![]);
        assert_eq!(world.resting(), 3);
        assert!((0..3).all(|i| (centre(&world, i, 4.0)[0] - i as f32 * 4.0).abs() < 2.0));
        let heights: Vec<f32> = (0..3).map(|i| centre(&world, i, 4.0)[1]).collect();
        // Each sits about one box above the last.
        assert!((heights[0] - 955.0).abs() < 8.0, "{heights:?}");
        assert!((heights[0] - heights[1] - 82.0).abs() < 6.0, "{heights:?}");
        assert!((heights[1] - heights[2] - 82.0).abs() < 6.0, "{heights:?}");
    }
    #[test]
    fn a_body_lands_on_a_collider_and_slides_off_a_tilted_one() {
        let ground = Collider {
            shape: ColliderShape::Box {
                half: [200.0, 20.0, 200.0],
            },
            world: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 500.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        let mut world = World::new(
            Settings {
                floor: None,
                ..settings()
            },
            vec![start(cube_proxy(60.0, [0.0, 300.0, 0.0]))],
            vec![ground],
        );
        world.advance(3.0, &mut |_| vec![]);
        let on = centre(&world, 0, 3.0);
        assert!((on[1] - 450.0).abs() < 6.0, "{on:?}");
        // The same box over a slope slides down it and off: a plane turned to face up
        // (a quarter turn about x), then tilted down to the right about z.
        let (sz, cz) = (0.4f32.sin(), 0.4f32.cos());
        let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        let rx = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
        let turn = multiply(&rz, &rx);
        let tilted = Collider {
            shape: ColliderShape::Plane {
                half: [300.0, 300.0],
            },
            world: std::array::from_fn(|r| {
                if r == 3 {
                    [0.0, 0.0, 0.0, 1.0]
                } else {
                    [
                        turn[r][0],
                        turn[r][1],
                        turn[r][2],
                        if r == 1 { 500.0 } else { 0.0 },
                    ]
                }
            }),
        };
        let mut world = World::new(
            Settings {
                floor: None,
                friction: 0.1,
                ..settings()
            },
            vec![start(cube_proxy(60.0, [0.0, 400.0, 0.0]))],
            vec![tilted],
        );
        world.advance(2.0, &mut |_| vec![]);
        let slid = centre(&world, 0, 2.0);
        assert!(slid[0] > 150.0, "{slid:?}");
    }
    #[test]
    fn a_body_bounces_back_with_the_share_of_its_speed_asked_for() {
        for bounce in [0.0, 0.5, 0.8] {
            let mut world = World::new(
                Settings {
                    bounce,
                    ..settings()
                },
                vec![start(cube_proxy(60.0, [0.0, 600.0, 0.0]))],
                vec![],
            );
            let (mut fastest_down, mut fastest_up) = (0.0f32, 0.0f32);
            for k in 1..=90 {
                world.advance(k as f32 / RECORDS, &mut |_| vec![]);
                let v = world.bodies[0].v[1];
                fastest_down = fastest_down.max(v);
                fastest_up = fastest_up.max(-v);
            }
            let kept = fastest_up / fastest_down;
            assert!((kept - bounce).abs() < 0.08, "bounce {bounce}: kept {kept}");
        }
    }
    #[test]
    fn a_broken_cube_falls_into_a_pile_that_comes_to_rest_on_the_floor() {
        let mesh = veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [200.0; 3], 3).unwrap();
        let cuts = crate::fracture(&mesh, usize::MAX, 30, 5, None);
        let starts: Vec<Start> = cuts
            .iter()
            .map(|cut| {
                let vertices: Vec<V3> = cut
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| add(add(v.position, cut.centre), [0.0, 500.0, 0.0]))
                    .collect();
                let triangles: Vec<[u32; 3]> = cut
                    .mesh
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| [t[0], t[1], t[2]])
                    .collect();
                start(proxy(&vertices, &triangles, 12.0, 64))
            })
            .collect();
        let count = starts.len();
        let mut world = World::new(settings(), starts, vec![]);
        let clock = std::time::Instant::now();
        world.advance(6.0, &mut |_| vec![]);
        eprintln!(
            "{count} pieces, 6 s in {:?}, {} resting",
            clock.elapsed(),
            world.resting()
        );
        assert!(
            world.resting() >= count * 9 / 10,
            "{} of {count} resting",
            world.resting()
        );
        for i in 0..count {
            let at = centre(&world, i, 8.0);
            // On (not in) the floor, and not flung far.
            assert!(at[1] < 1000.0 && at[1] > 700.0, "{at:?}");
            assert!(at[0].abs() < 600.0 && at[2].abs() < 600.0, "{at:?}");
        }
        // Once at rest the pile stays where it is.
        let before: Vec<V3> = (0..count).map(|i| centre(&world, i, 6.0)).collect();
        let moved = (0..count)
            .map(|i| length(sub(centre(&world, i, 8.0), before[i])))
            .fold(0.0, f32::max);
        assert!(moved < 1.0, "{moved}");
    }
    #[test]
    fn the_motion_is_the_same_whatever_the_number_of_threads() {
        let run = |threads: usize| {
            let mesh =
                veylvik_mesh::primitive(veylvik_mesh::Primitive::Cube, [200.0; 3], 3).unwrap();
            let starts: Vec<Start> = crate::fracture(&mesh, usize::MAX, 40, 9, None)
                .iter()
                .map(|cut| {
                    let vertices: Vec<V3> = cut
                        .mesh
                        .vertices
                        .iter()
                        .map(|v| add(add(v.position, cut.centre), [0.0, 600.0, 0.0]))
                        .collect();
                    let triangles: Vec<[u32; 3]> = cut.mesh.indices.as_chunks::<3>().0.to_vec();
                    start(proxy(&vertices, &triangles, 8.0, 64))
                })
                .collect();
            let count = starts.len();
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| {
                    let mut world = World::new(settings(), starts, vec![]);
                    world.advance(1.5, &mut |_| vec![]);
                    (0..count).map(|i| world.pose(i, 1.5)).collect::<Vec<_>>()
                })
        };
        assert_eq!(run(1), run(4));
    }
    #[test]
    fn a_recording_reads_back_as_the_world_moved() {
        let mut world = World::new(
            settings(),
            vec![
                start(cube_proxy(60.0, [0.0, 600.0, 0.0])),
                start(cube_proxy(40.0, [100.0, 500.0, 0.0])),
            ],
            vec![],
        );
        world.advance(1.0, &mut |_| vec![]);
        let mut kept = world.recording();
        kept.marks = vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]];
        let again = crate::Recording::from_bytes(&kept.to_bytes()).unwrap();
        assert_eq!(again.marks, kept.marks);
        for t in [0.0, 0.33, 0.9, 1.0, 2.0] {
            for i in 0..2 {
                assert_eq!(again.pose(i, t), world.pose(i, t));
            }
        }
        // Damaged files are refused.
        let bytes = kept.to_bytes();
        assert!(crate::Recording::from_bytes(&bytes[..bytes.len() - 1]).is_err());
        assert!(crate::Recording::from_bytes(b"VEYFLOCK").is_err());
    }
}
