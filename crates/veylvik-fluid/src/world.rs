//! The simulation: droplets moved by gravity, kept at the liquid's density by position-based steps (each droplet's crowding measured with smooth kernels over its neighbours and corrected a few rounds a step), blended towards their neighbours' speed by viscosity, drawn together at the surface by cohesion, kept off colliders and a floor; sources fill with droplets at the start or pour them out over time; recorded sixty times a second.
use crate::*;
use rayon::prelude::*;
use std::collections::HashMap;
use veylvik_cloth::Obstacles;

/// Records a second: what any moment is read back from.
pub const RECORDS: f32 = 60.0;
/// Steps between two records at the least, and the most when the liquid moves fast.
const STEPS: usize = 2;
const MOST_STEPS: usize = 12;
/// Rounds of density correction a step.
const ITERATIONS: usize = 3;
/// Droplets one simulation may hold.
pub const MOST_DROPLETS: usize = 262_144;
/// Neighbours one droplet looks at.
const MOST_NEIGHBOURS: usize = 48;
/// Bytes of records one simulation may keep.
const MOST_BYTES: usize = 1 << 30;
/// The most a droplet is moved in one round of correction, as a share of its spacing.
const MOST_SHIFT: f32 = 0.3;
/// How soft the density correction is, against a resting lattice's stiffness.
const SOFTNESS: f32 = 0.1;
/// How far a droplet's middle keeps off a floor or collider, as a share of the spacing:
/// as far as the surface drawn round the droplets reaches beyond them, so the drawn
/// liquid meets what it lies on.
const CLEARANCE: f32 = 0.85;
/// No two droplets come closer than this share of their spacing.
const APART: f32 = 0.85;
/// How fast liquid touching a surface stops sliding along it at Friction 1, a share a
/// second.
const STICK: f32 = 12.0;
/// How hard cohesion pulls at 1, pixels a second every second in a 1920-wide frame.
const COHESION: f32 = 30_000.0;

/// Whether about `droplets` recorded for `seconds` stay within what may be kept.
pub fn fits_in_memory(droplets: usize, seconds: f32) -> bool {
    ((seconds.max(0.0) * RECORDS) as usize + 2).saturating_mul(droplets.saturating_mul(6))
        <= MOST_BYTES
}

/// How the liquid behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Pixels a second, every second.
    pub gravity: V3,
    /// How far apart droplets sit, in pixels: the liquid's finest detail.
    pub spacing: f32,
    /// How much each droplet takes its neighbours' speed, 0 (water) to 1 (honey).
    pub viscosity: f32,
    /// How strongly the surface holds together, 0 to 1 (molten metal, ferrofluid).
    pub cohesion: f32,
    /// How hard it grips what it flows over (0 is ice).
    pub friction: f32,
    /// A floor at this height (y grows downwards), infinite in x and z.
    pub floor: Option<f32>,
    /// The frame's width over 1920.
    pub scale: f32,
    pub seed: u32,
}
/// Droplets pouring out of a source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pour {
    /// Their speed as they leave, pixels a second, in the world.
    pub velocity: V3,
    /// Droplets a second.
    pub rate: f32,
    /// Seconds from the start it stops pouring.
    pub until: f32,
}
/// Where liquid comes from: the lattice points inside a shape, in its own frame.
#[derive(Debug, Clone)]
pub struct Source {
    pub inside: Vec<V3>,
    /// Its frame when the simulation starts (later moments come from the caller).
    pub world: Mat4,
    /// Filled with droplets moving at this speed at the start (when it does not pour).
    pub velocity: V3,
    /// Pours instead of being full at the start.
    pub pour: Option<Pour>,
}

/// Droplets, sources, colliders and their motion so far.
pub struct World {
    settings: Settings,
    colliders: Vec<Collider>,
    collider_frames: [Vec<Mat4>; 2],
    source_frames: [Vec<Mat4>; 2],
    sources: Vec<Source>,
    /// How many droplets each pouring source owes so far.
    owed: Vec<f32>,
    random: Random,
    x: Vec<V3>,
    v: Vec<V3>,
    /// Which source each droplet came from.
    from: Vec<u16>,
    /// Kernel reach, and the density of liquid at rest.
    reach: f32,
    rest: f32,
    /// The density correction's softening.
    soft: f32,
    records: Vec<crate::recording::Record>,
}
fn poly6(r2: f32, h: f32) -> f32 {
    if r2 >= h * h {
        return 0.0;
    }
    let d = h * h - r2;
    315.0 / (64.0 * std::f32::consts::PI * h.powi(9)) * d * d * d
}
/// The spiky kernel's gradient at `d` (from the neighbour to the droplet).
fn spiky(d: V3, r: f32, h: f32) -> V3 {
    if r >= h || r < 1e-9 {
        return [0.0; 3];
    }
    let s = -45.0 / (std::f32::consts::PI * h.powi(6)) * (h - r) * (h - r) / r;
    scaled(d, s)
}
impl World {
    pub fn new(settings: Settings, sources: Vec<Source>, colliders: Vec<Collider>) -> Self {
        let spacing = settings.spacing.max(0.5);
        let reach = 2.0 * spacing;
        // The density of a resting lattice, and how its correction is softened.
        let (mut rest, mut grads, mut sum) = (0.0f32, 0.0f32, [0.0f32; 3]);
        for i in -3i32..=3 {
            for j in -3i32..=3 {
                for k in -3i32..=3 {
                    let d = [i, j, k].map(|c| c as f32 * spacing);
                    rest += poly6(dot(d, d), reach);
                    let g = spiky(d, length(d), reach);
                    grads += dot(g, g);
                    sum = add(sum, g);
                }
            }
        }
        let soft = SOFTNESS * (grads + dot(sum, sum)) / (rest * rest);
        let mut world = World {
            colliders: colliders.clone(),
            collider_frames: [
                colliders.iter().map(|c| c.world).collect(),
                colliders.iter().map(|c| c.world).collect(),
            ],
            source_frames: [
                sources.iter().map(|s| s.world).collect(),
                sources.iter().map(|s| s.world).collect(),
            ],
            owed: vec![0.0; sources.len()],
            random: Random::new(u64::from(settings.seed)),
            sources,
            settings: Settings {
                spacing,
                ..settings
            },
            x: Vec::new(),
            v: Vec::new(),
            from: Vec::new(),
            reach,
            rest,
            soft,
            records: Vec::new(),
        };
        for (s, source) in world.sources.iter().enumerate() {
            if source.pour.is_some() {
                continue;
            }
            for p in &source.inside {
                if world.x.len() >= MOST_DROPLETS {
                    break;
                }
                world.x.push(transform(&source.world, *p));
                world.v.push(source.velocity);
                world.from.push(s as u16);
            }
        }
        world.records.push(crate::recording::Record::new(&world.x));
        world
    }
    /// Seconds from the start worked out so far.
    pub fn recorded(&self) -> f32 {
        (self.records.len() - 1) as f32 / RECORDS
    }
    pub fn droplets(&self) -> usize {
        self.x.len()
    }
    /// Which source each droplet (as many as there are by now) came from.
    pub fn sources(&self) -> &[u16] {
        &self.from
    }
    /// Works the motion out to `seconds` from the start; `frames` gives the colliders'
    /// and the sources' frames at a moment (seconds from the start).
    pub fn advance(&mut self, seconds: f32, frames: &mut dyn FnMut(f32) -> (Vec<Mat4>, Vec<Mat4>)) {
        while self.recorded() < seconds
            && fits_in_memory(self.x.len().max(1), self.recorded() + 0.02)
        {
            let next = self.records.len() as f32 / RECORDS;
            let (colliders, sources) = frames(next);
            for (frames, moved) in [
                (&mut self.collider_frames, colliders),
                (&mut self.source_frames, sources),
            ] {
                frames[0] = std::mem::take(&mut frames[1]);
                frames[1] = if moved.len() == frames[0].len() {
                    moved
                } else {
                    frames[0].clone()
                };
            }
            self.pour(next);
            let obstacles = Obstacles::new(
                &self.colliders,
                &self.collider_frames[0],
                &self.collider_frames[1],
                CLEARANCE * self.settings.spacing,
                self.settings.spacing,
            );
            let fastest = self.v.iter().map(|v| length(*v)).fold(0.0, f32::max);
            // Small enough steps that no droplet moves more than half its spacing at once.
            let steps = ((fastest / RECORDS / (0.5 * self.settings.spacing)).ceil() as usize)
                .clamp(STEPS, MOST_STEPS);
            for s in 0..steps {
                self.step(
                    1.0 / (RECORDS * steps as f32),
                    s as f32 / steps as f32,
                    (s + 1) as f32 / steps as f32,
                    &obstacles,
                );
            }
            self.records.push(crate::recording::Record::new(&self.x));
        }
    }
    /// The droplets that pouring sources let out up to `now` seconds from the start.
    fn pour(&mut self, now: f32) {
        let spacing = self.settings.spacing;
        for (s, source) in self.sources.iter().enumerate() {
            let Some(pour) = source.pour else { continue };
            if now > pour.until || source.inside.is_empty() {
                continue;
            }
            let frame = self.source_frames[0][s];
            let velocity = pour.velocity;
            self.owed[s] += pour.rate.max(0.0) / RECORDS;
            // Droplets still crowding the source keep new ones back.
            let crowded: Vec<V3> = self
                .x
                .iter()
                .rev()
                .take((pour.rate / RECORDS * 3.0).ceil() as usize + 64)
                .copied()
                .collect();
            while self.owed[s] >= 1.0 && self.x.len() < MOST_DROPLETS {
                self.owed[s] -= 1.0;
                let tries = source.inside.len().min(32);
                let mut placed = false;
                for _ in 0..tries {
                    let pick = (self.random.next() * source.inside.len() as f32) as usize;
                    let at = transform(&frame, source.inside[pick.min(source.inside.len() - 1)]);
                    let free = crowded
                        .iter()
                        .chain(self.x.iter().rev().take(64))
                        .all(|p| length(sub(*p, at)) > 0.8 * spacing);
                    if free {
                        self.x.push(at);
                        self.v.push(velocity);
                        self.from.push(s as u16);
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    // The source is full: what it owes waits for room.
                    self.owed[s] = self.owed[s].min(pour.rate / RECORDS);
                    break;
                }
            }
        }
    }
    /// Each droplet's neighbours within the kernel's reach, in a fixed order.
    fn neighbours(&self, at: &[V3]) -> (Vec<u32>, Vec<u8>) {
        let reach = self.reach;
        let mut order: Vec<(u64, u32)> = at
            .iter()
            .enumerate()
            .map(|(i, p)| (pack(cell_of(*p, reach)), i as u32))
            .collect();
        order.par_sort_unstable();
        let mut cells: HashMap<u64, (u32, u32)> = HashMap::with_capacity(order.len());
        let mut start = 0;
        for i in 1..=order.len() {
            if i == order.len() || order[i].0 != order[start].0 {
                cells.insert(order[start].0, (start as u32, i as u32));
                start = i;
            }
        }
        let mut list = vec![0u32; at.len() * MOST_NEIGHBOURS];
        let mut counts = vec![0u8; at.len()];
        list.par_chunks_mut(MOST_NEIGHBOURS)
            .zip(counts.par_iter_mut())
            .enumerate()
            .for_each(|(i, (list, count))| {
                let p = at[i];
                let c = cell_of(p, reach);
                let mut n = 0;
                'cells: for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let Some(&(a, b)) = cells.get(&pack([c[0] + dx, c[1] + dy, c[2] + dz]))
                            else {
                                continue;
                            };
                            for &(_, j) in &order[a as usize..b as usize] {
                                if j as usize == i {
                                    continue;
                                }
                                let d = sub(p, at[j as usize]);
                                if dot(d, d) < reach * reach {
                                    list[n] = j;
                                    n += 1;
                                    if n == MOST_NEIGHBOURS {
                                        break 'cells;
                                    }
                                }
                            }
                        }
                    }
                }
                *count = n as u8;
            });
        (list, counts)
    }
    fn step(&mut self, h: f32, then: f32, now: f32, obstacles: &Obstacles) {
        let s = self.settings;
        let (reach, rest, soft) = (self.reach, self.rest, self.soft);
        let n = self.x.len();
        if n == 0 {
            return;
        }
        let mut p: Vec<V3> = (0..n)
            .into_par_iter()
            .map(|i| {
                let v = add(self.v[i], scaled(s.gravity, h));
                add(self.x[i], scaled(v, h))
            })
            .collect();
        let (list, counts) = self.neighbours(&p);
        let near = |i: usize| &list[i * MOST_NEIGHBOURS..i * MOST_NEIGHBOURS + counts[i] as usize];
        let w_q = poly6((0.2 * reach).powi(2), reach);
        let radius = CLEARANCE * s.spacing;
        let apart = APART * s.spacing;
        // Where each droplet last touched a floor or collider: the way it was pushed out.
        let mut touched = vec![[0.0f32; 3]; n];
        for _ in 0..ITERATIONS {
            let lambda: Vec<f32> = (0..n)
                .into_par_iter()
                .map(|i| {
                    let mut density = poly6(0.0, reach);
                    let mut own = [0.0f32; 3];
                    let mut sum2 = 0.0;
                    for &j in near(i) {
                        let d = sub(p[i], p[j as usize]);
                        let r2 = dot(d, d);
                        density += poly6(r2, reach);
                        let g = scaled(spiky(d, r2.sqrt(), reach), 1.0 / rest);
                        own = add(own, g);
                        sum2 += dot(g, g);
                    }
                    // Only crowding is corrected: a surface droplet may have fewer neighbours.
                    let c = (density / rest - 1.0).max(0.0);
                    -c / (sum2 + dot(own, own) + soft)
                })
                .collect();
            let moved: Vec<(V3, V3)> = (0..n)
                .into_par_iter()
                .map(|i| {
                    let mut shift = [0.0f32; 3];
                    for &j in near(i) {
                        let j = j as usize;
                        let d = sub(p[i], p[j]);
                        let r2 = dot(d, d);
                        // No two droplets closer than most of their spacing (where too few
                        // neighbours crowd them for the density to say so).
                        let r = r2.sqrt();
                        if r < apart && r > 1e-6 {
                            shift = add(shift, scaled(d, 0.5 * (apart - r) / r));
                        }
                        // A little push between close droplets keeps them from clumping.
                        let ratio = poly6(r2, reach) / w_q;
                        let corr = -0.02 * ratio * ratio * ratio * ratio;
                        let g = spiky(d, r2.sqrt(), reach);
                        shift = add(shift, scaled(g, (lambda[i] + lambda[j] + corr) / rest));
                    }
                    // A round moves a droplet at most a share of its spacing: a hard landing
                    // is undone over several rounds, not thrown back at once.
                    let l = length(shift);
                    let most = MOST_SHIFT * s.spacing;
                    if l > most {
                        shift = scaled(shift, most / l);
                    }
                    let mut q = add(p[i], shift);
                    let mut contact = [0.0f32; 3];
                    if let Some(floor) = s.floor {
                        let top = floor - radius;
                        if q[1] > top {
                            let depth = q[1] - top;
                            q[1] = top;
                            let along = sub(q, self.x[i]);
                            let slide = [along[0], 0.0, along[2]];
                            let l = length(slide);
                            if l > 1e-9 {
                                q = sub(q, scaled(slide, (s.friction * depth / l).min(1.0)));
                            }
                            contact = [0.0, -1.0, 0.0];
                        }
                    }
                    if !obstacles.is_empty() {
                        let before = q;
                        let (out, hit) =
                            obstacles.resolve(q, self.x[i], then, now, radius, s.friction);
                        if hit {
                            let push = sub(out, before);
                            let l = length(push);
                            if l > 1e-9 {
                                contact = scaled(push, 1.0 / l);
                            }
                        }
                        q = out;
                    }
                    (q, contact)
                })
                .collect();
            p = moved.iter().map(|m| m.0).collect();
            touched = moved.iter().map(|m| m.1).collect();
        }
        let v: Vec<V3> = (0..n)
            .into_par_iter()
            .map(|i| scaled(sub(p[i], self.x[i]), 1.0 / h))
            .collect();
        let pull = s.cohesion * COHESION * s.scale;
        self.v = (0..n)
            .into_par_iter()
            .map(|i| {
                let mut blend = [0.0f32; 3];
                let mut weight = 0.0;
                let mut together = [0.0f32; 3];
                for &j in near(i) {
                    let j = j as usize;
                    let d = sub(p[j], p[i]);
                    let r2 = dot(d, d);
                    let w = poly6(r2, reach);
                    blend = add(blend, scaled(sub(v[j], v[i]), w));
                    weight += w;
                    let q = r2.sqrt() / reach;
                    if q > 0.5 && q < 1.0 {
                        together = add(
                            together,
                            scaled(d, (std::f32::consts::PI * q).sin() / (q * reach)),
                        );
                    }
                }
                let mut out = v[i];
                if weight > 0.0 {
                    out = add(out, scaled(blend, s.viscosity.clamp(0.0, 1.0) / weight));
                }
                // Liquid touching a surface clings to it: its slide along it dies away.
                let n = touched[i];
                if n != [0.0; 3] {
                    let slide = sub(out, scaled(n, dot(out, n)));
                    let keep = (-STICK * s.friction * h).exp();
                    out = sub(out, scaled(slide, 1.0 - keep));
                }
                add(out, scaled(together, pull * h / 33.0))
            })
            .collect();
        self.x = p;
    }
    /// Where the droplets are `seconds` from the start, as many as there were by then.
    pub fn pose(&self, seconds: f32) -> Vec<V3> {
        crate::recording::pose_at(&self.records, seconds)
    }
    /// The motion so far, to keep.
    pub fn recording(&self) -> Recording {
        Recording::new(self.from.clone(), self.records.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const IDENTITY: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    fn settings() -> Settings {
        Settings {
            gravity: [0.0, 3000.0, 0.0],
            spacing: 10.0,
            viscosity: 0.02,
            cohesion: 0.0,
            friction: 0.1,
            floor: Some(500.0),
            scale: 1.0,
            seed: 0,
        }
    }
    /// A block of droplets `n` across in each direction, `spacing` apart, its corner at `at`.
    fn block(n: usize, spacing: f32, at: V3) -> Vec<V3> {
        let mut out = Vec::new();
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let q = [i, j, k].map(|c| c as f32 * spacing);
                    out.push(add(q, at));
                }
            }
        }
        out
    }
    fn source(inside: Vec<V3>) -> Source {
        Source {
            inside,
            world: IDENTITY,
            velocity: [0.0; 3],
            pour: None,
        }
    }
    #[test]
    fn a_block_of_liquid_falls_spreads_over_the_floor_and_keeps_its_volume() {
        let mut world = World::new(
            settings(),
            vec![source(block(12, 10.0, [0.0, 0.0, 0.0]))],
            Vec::new(),
        );
        world.advance(3.0, &mut |_| (Vec::new(), Vec::new()));
        let p = world.pose(3.0);
        assert_eq!(p.len(), 12 * 12 * 12);
        // Nothing below the floor; and it has spread out into a pool, far wider than it was.
        assert!(
            p.iter().all(|q| q[1] <= 495.01),
            "a droplet went through the floor"
        );
        let wide = p.iter().map(|q| q[0]).fold(f32::MIN, f32::max)
            - p.iter().map(|q| q[0]).fold(f32::MAX, f32::min);
        assert!(wide > 250.0, "the pool is only {wide} wide");
        // Not squashed: droplets stay about their spacing apart.
        let mut closest = f32::INFINITY;
        for i in (0..p.len()).step_by(7) {
            for j in 0..p.len() {
                if i != j {
                    closest = closest.min(length(sub(p[i], p[j])));
                }
            }
        }
        assert!(closest > 4.0, "two droplets came {closest} apart");
    }
    #[test]
    fn a_source_pours_droplets_out_at_its_rate_until_it_stops() {
        let mut s = source(block(4, 10.0, [0.0, 0.0, 0.0]));
        s.pour = Some(Pour {
            velocity: [600.0, 0.0, 0.0],
            rate: 600.0,
            until: 1.0,
        });
        let mut world = World::new(settings(), vec![s], Vec::new());
        world.advance(2.0, &mut |_| (Vec::new(), Vec::new()));
        let n = world.droplets();
        assert!(n > 450 && n <= 610, "{n} droplets poured");
        // They flowed off along the pour.
        let p = world.pose(2.0);
        let mean = p.iter().map(|q| q[0]).sum::<f32>() / p.len() as f32;
        assert!(mean > 150.0, "{mean}");
    }
    #[test]
    fn the_same_setup_moves_the_same_way_on_any_number_of_threads() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| {
                    let mut world = World::new(
                        Settings {
                            cohesion: 0.3,
                            viscosity: 0.2,
                            ..settings()
                        },
                        vec![source(block(8, 10.0, [0.0, 300.0, 0.0]))],
                        vec![Collider {
                            shape: ColliderShape::Ball { radius: 40.0 },
                            world: [
                                [1.0, 0.0, 0.0, 30.0],
                                [0.0, 1.0, 0.0, 460.0],
                                [0.0, 0.0, 1.0, 30.0],
                                [0.0, 0.0, 0.0, 1.0],
                            ],
                        }],
                    );
                    world.advance(1.0, &mut |_| {
                        (
                            vec![[
                                [1.0, 0.0, 0.0, 30.0],
                                [0.0, 1.0, 0.0, 460.0],
                                [0.0, 0.0, 1.0, 30.0],
                                [0.0, 0.0, 0.0, 1.0],
                            ]],
                            Vec::new(),
                        )
                    });
                    world.pose(1.0)
                })
        };
        assert_eq!(run(1), run(6));
    }
}
