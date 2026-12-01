//! The simulation: each sheet a grid of points held by its threads (along, across, slanting and skipping one for stiffness against folding), moved by gravity and the wind on its faces in small position-based steps, kept off colliders, a floor and itself, its pinned points carried where their sheet's frame goes; recorded sixty times a second.
use crate::collide::*;
use crate::*;
use rayon::prelude::*;

/// Records a second: what any moment is read back from.
pub const RECORDS: f32 = 60.0;
/// Steps between two records at the least; more when the cloth moves fast.
const STEPS: usize = 20;
const MOST_STEPS: usize = 80;
/// Points all the sheets of one simulation may hold.
pub const MOST_VERTICES: usize = 65_536;
/// Bytes of records one simulation may keep.
const MOST_BYTES: usize = 1 << 30;
/// Steps between two searches for points of the cloth near each other.
const NEIGHBOURS_EVERY: usize = 4;
/// Points of the cloth one point is kept off at once.
const MOST_NEIGHBOURS: usize = 24;
/// The share of a weave thread's firmness it keeps against being squeezed.
const SQUASH: f32 = 0.1;
/// The air's speed, pixels a second in a 1920-wide frame, at which Air is the share of
/// that speed a face loses each second (faster, more: drag grows with the square).
const REFERENCE_SPEED: f32 = 1000.0;
/// The share of the air's push along a face that it feels as it ripples.
const SKIM: f32 = 0.3;
/// How large a gust is, in pixels of a 1920-wide frame, and how fast gusts pass.
const GUST_SIZE: f32 = 600.0;
const GUST_SPEED: f32 = 0.7;

/// Whether `vertices` points recorded for `seconds` stay within what may be kept.
pub fn fits_in_memory(vertices: usize, seconds: f32) -> bool {
    ((seconds.max(0.0) * RECORDS) as usize + 2).saturating_mul(vertices.saturating_mul(12))
        <= MOST_BYTES
}

/// How the cloth behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Pixels a second, every second.
    pub gravity: V3,
    /// The share of its speed the cloth loses each second whatever its shape.
    pub drag: f32,
    /// How strongly the air pushes on its faces: a face meeting the air straight on at
    /// 1000 pixels a second (in a 1920-wide frame) is slowed by this many times that speed
    /// a second; the push grows with the square of the speed.
    pub air: f32,
    /// The wind, pixels a second.
    pub wind: V3,
    /// How much the wind comes and goes, 0 (steady) to 1.
    pub gusts: f32,
    /// How much the threads stretch, 0 (not at all) to 1.
    pub stretch: f32,
    /// How stiffly it resists folding, 0 (silk) to 1 (card).
    pub bend: f32,
    /// How hard it grips what it lies on (0 is ice).
    pub friction: f32,
    /// How far it keeps off surfaces, itself included, in pixels.
    pub thickness: f32,
    /// A floor at this height (y grows downwards), infinite in x and z.
    pub floor: Option<f32>,
    /// Whether it is kept off itself where it folds.
    pub self_collision: bool,
    /// The frame's width over 1920.
    pub scale: f32,
    /// Which gusts.
    pub seed: u32,
}
/// A sheet as it starts: a grid of `columns` x `rows` points.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub columns: usize,
    pub rows: usize,
    /// Each point in the sheet's own frame, row after row.
    pub local: Vec<V3>,
    /// The points that do not move with the cloth but with the sheet's frame.
    pub pinned: Vec<bool>,
    /// The sheet's frame when the simulation starts (later moments come from the caller).
    pub world: Mat4,
    /// Each point's speed as it starts, pixels a second.
    pub velocity: Vec<V3>,
}
/// Two points a thread keeps `rest` apart, giving this share of the way each step.
#[derive(Debug, Clone, Copy)]
struct Thread {
    a: u32,
    b: u32,
    rest: f32,
    give: f32,
    /// The share it gives back when pushed shorter than it is.
    squash: f32,
}
/// Cloth sheets, colliders and their motion so far.
pub struct World {
    settings: Settings,
    colliders: Vec<Collider>,
    /// Colliders' and sheets' frames at the last record and the next.
    collider_frames: [Vec<Mat4>; 2],
    sheet_frames: [Vec<Mat4>; 2],
    /// Each sheet's first point, columns and rows.
    sheets: Vec<(usize, usize, usize)>,
    /// Each point's sheet, column and row.
    place: Vec<(u32, u32, u32)>,
    local: Vec<V3>,
    x: Vec<V3>,
    prev: Vec<V3>,
    v: Vec<V3>,
    /// 1 for a point that moves, 0 for a pinned one.
    w: Vec<f32>,
    /// One over the area of cloth each point stands for.
    share: Vec<f32>,
    threads: Vec<Thread>,
    triangles: Vec<[u32; 3]>,
    spacing: f32,
    /// How far apart folds of the cloth are kept.
    apart: f32,
    near: Vec<(u32, u32)>,
    steps: usize,
    records: Vec<Vec<V3>>,
}
impl World {
    pub fn new(settings: Settings, sheets: Vec<Sheet>, colliders: Vec<Collider>) -> Self {
        let mut world = World {
            settings,
            collider_frames: [
                colliders.iter().map(|c| c.world).collect(),
                colliders.iter().map(|c| c.world).collect(),
            ],
            sheet_frames: [
                sheets.iter().map(|s| s.world).collect(),
                sheets.iter().map(|s| s.world).collect(),
            ],
            colliders,
            sheets: Vec::new(),
            place: Vec::new(),
            local: Vec::new(),
            x: Vec::new(),
            prev: Vec::new(),
            v: Vec::new(),
            w: Vec::new(),
            share: Vec::new(),
            threads: Vec::new(),
            triangles: Vec::new(),
            spacing: 1.0,
            apart: 1.0,
            near: Vec::new(),
            steps: 0,
            records: Vec::new(),
        };
        let stretch = 1.0 - 0.97 * settings.stretch.clamp(0.0, 1.0);
        let bend = 0.6 * settings.bend.clamp(0.0, 1.0).powi(2);
        let (mut along, mut threads_along) = (0.0f64, 0usize);
        for (s, sheet) in sheets.iter().enumerate() {
            let (columns, rows) = (sheet.columns.max(2), sheet.rows.max(2));
            if sheet.local.len() != columns * rows || world.x.len() + columns * rows > MOST_VERTICES
            {
                continue;
            }
            let base = world.x.len();
            world.sheets.push((base, columns, rows));
            for (k, p) in sheet.local.iter().enumerate() {
                let at = transform(&sheet.world, *p);
                world
                    .place
                    .push((s as u32, (k % columns) as u32, (k / columns) as u32));
                world.local.push(*p);
                world.x.push(at);
                world.prev.push(at);
                world
                    .v
                    .push(sheet.velocity.get(k).copied().unwrap_or([0.0; 3]));
                world
                    .w
                    .push(if sheet.pinned.get(k).copied().unwrap_or(false) {
                        0.0
                    } else {
                        1.0
                    });
            }
            let at = |i: usize, j: usize| (base + j * columns + i) as u32;
            // Cloth buckles rather than be pushed shorter: its weave threads give way to
            // squeezing (a sheet landing on its edge folds down instead of bouncing up
            // like a rod); the threads skipping one, which make it stiff against folding,
            // hold both ways.
            let thread = |world: &mut World, a: u32, b: u32, give: f32, squash: f32| {
                let rest = length(sub(world.x[b as usize], world.x[a as usize]));
                world.threads.push(Thread {
                    a,
                    b,
                    rest,
                    give,
                    squash,
                });
                rest
            };
            let woven = |give: f32| (give, give * SQUASH);
            for j in 0..rows {
                for i in 0..columns {
                    if i + 1 < columns {
                        let (g, q) = woven(stretch);
                        along += f64::from(thread(&mut world, at(i, j), at(i + 1, j), g, q));
                        threads_along += 1;
                    }
                    if j + 1 < rows {
                        let (g, q) = woven(stretch);
                        along += f64::from(thread(&mut world, at(i, j), at(i, j + 1), g, q));
                        threads_along += 1;
                    }
                    if i + 1 < columns && j + 1 < rows {
                        let (g, q) = woven(stretch * 0.5);
                        thread(&mut world, at(i, j), at(i + 1, j + 1), g, q);
                        thread(&mut world, at(i + 1, j), at(i, j + 1), g, q);
                    }
                    if bend > 0.0 {
                        if i + 2 < columns {
                            thread(&mut world, at(i, j), at(i + 2, j), bend, bend);
                        }
                        if j + 2 < rows {
                            thread(&mut world, at(i, j), at(i, j + 2), bend, bend);
                        }
                    }
                    if i + 1 < columns && j + 1 < rows {
                        let a = at(i, j);
                        let (b, c, d) = (at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                        world.triangles.push([a, b, c]);
                        world.triangles.push([a, c, d]);
                    }
                }
            }
        }
        let mut area = vec![0.0f32; world.x.len()];
        for t in &world.triangles {
            let [p, q, r] = t.map(|k| world.x[k as usize]);
            let third = length(cross(sub(q, p), sub(r, p))) / 6.0;
            for &k in t {
                area[k as usize] += third;
            }
        }
        world.share = area
            .iter()
            .map(|a| if *a > 1e-9 { 1.0 / a } else { 0.0 })
            .collect();
        world.spacing = if threads_along > 0 {
            (along / threads_along as f64) as f32
        } else {
            1.0
        }
        .max(1e-3);
        world.apart = (2.0 * settings.thickness).max(0.5 * world.spacing);
        world.records.push(world.x.clone());
        world
    }
    /// Seconds from the start worked out so far.
    pub fn recorded(&self) -> f32 {
        (self.records.len() - 1) as f32 / RECORDS
    }
    /// Points in all the sheets.
    pub fn vertices(&self) -> usize {
        self.x.len()
    }
    /// Each sheet's columns and rows.
    pub fn grids(&self) -> Vec<(usize, usize)> {
        self.sheets.iter().map(|s| (s.1, s.2)).collect()
    }
    /// Works the motion out to `seconds` from the start; `frames` gives the colliders'
    /// and the sheets' frames at a moment (seconds from the start).
    pub fn advance(&mut self, seconds: f32, frames: &mut dyn FnMut(f32) -> (Vec<Mat4>, Vec<Mat4>)) {
        while self.recorded() < seconds && fits_in_memory(self.x.len(), self.recorded() + 0.02) {
            let next = self.records.len() as f32 / RECORDS;
            let (colliders, sheets) = frames(next);
            for (frames, moved) in [
                (&mut self.collider_frames, colliders),
                (&mut self.sheet_frames, sheets),
            ] {
                frames[0] = std::mem::take(&mut frames[1]);
                frames[1] = if moved.len() == frames[0].len() {
                    moved
                } else {
                    frames[0].clone()
                };
            }
            let placed = Obstacles::new(
                &self.colliders,
                &self.collider_frames[0],
                &self.collider_frames[1],
                self.settings.thickness,
                self.spacing,
            );
            let fastest = self.v.iter().map(|v| length(*v)).fold(0.0, f32::max);
            // Small enough steps that nothing crosses half its thickness at once.
            let thin = (0.5 * self.settings.thickness).max(0.25 * self.settings.scale);
            let steps = ((fastest / RECORDS / thin).ceil() as usize).clamp(STEPS, MOST_STEPS);
            for s in 0..steps {
                self.step(
                    1.0 / (RECORDS * steps as f32),
                    s as f32 / steps as f32,
                    (s + 1) as f32 / steps as f32,
                    &placed,
                );
            }
            self.records.push(self.x.clone());
        }
    }
    /// Where sheet `index`'s points are `seconds` from the start.
    pub fn pose(&self, index: usize, seconds: f32) -> Vec<V3> {
        let (base, columns, rows) = self.sheets[index];
        crate::recording::pose_at(&self.records, base, columns * rows, seconds)
    }
    /// The motion so far, to keep.
    pub fn recording(&self) -> crate::Recording {
        crate::Recording::new(self.grids(), self.records.clone())
    }
    /// The sheet frame `sheet` takes a point to, `t` of the way to the next record.
    fn pinned_at(&self, k: usize, t: f32) -> V3 {
        let s = self.place[k].0 as usize;
        let (a, b) = (&self.sheet_frames[0][s], &self.sheet_frames[1][s]);
        lerp(transform(a, self.local[k]), transform(b, self.local[k]), t)
    }
    fn step(&mut self, h: f32, then: f32, now: f32, placed: &Obstacles) {
        let s = self.settings;
        let n = self.x.len();
        let mut push = vec![[0.0f32; 3]; n];
        if s.air > 0.0 {
            let moment = (self.records.len() - 1) as f32 / RECORDS + then * (1.0 / RECORDS);
            let size = GUST_SIZE * s.scale.max(1e-3);
            for t in &self.triangles {
                let [i, j, k] = t.map(|q| q as usize);
                let (p, q, r) = (self.x[i], self.x[j], self.x[k]);
                let centre = scaled(add(add(p, q), r), 1.0 / 3.0);
                let speed = scaled(add(add(self.v[i], self.v[j]), self.v[k]), 1.0 / 3.0);
                let gust = if s.gusts > 0.0 {
                    let at = [
                        centre[0] / size - moment * GUST_SPEED,
                        centre[1] / size,
                        centre[2] / size + moment * GUST_SPEED * 0.37,
                    ];
                    (1.0 + s.gusts * 2.0 * (2.0 * noise(at, s.seed) - 1.0)).max(0.0)
                } else {
                    1.0
                };
                let through = sub(scaled(s.wind, gust), speed);
                let face = cross(sub(q, p), sub(r, p));
                let twice = length(face);
                if twice < 1e-9 {
                    continue;
                }
                let normal = scaled(face, 1.0 / twice);
                let square = dot(through, normal);
                let skim = sub(through, scaled(normal, square));
                // Air pushes with the square of the speed it meets the face at: straight
                // on, and (as a flag's ripples catch it) a share along the face. Area
                // times the push, a third to each corner.
                // (Slow air still damps a slow swing, as a cloth's own weave would.)
                let speed = (length(through) / (REFERENCE_SPEED * s.scale.max(1e-3))).max(0.3);
                let force = scaled(
                    add(scaled(normal, square), scaled(skim, SKIM)),
                    s.air * speed * twice / 6.0,
                );
                for q in [i, j, k] {
                    push[q] = add(push[q], force);
                }
            }
        }
        let keep = (1.0 - s.drag * h).max(0.0);
        for (k, push) in push.iter().enumerate() {
            self.prev[k] = self.x[k];
            if self.w[k] == 0.0 {
                self.x[k] = self.pinned_at(k, now);
                continue;
            }
            let a = add(s.gravity, scaled(*push, self.share[k]));
            self.v[k] = scaled(add(self.v[k], scaled(a, h)), keep);
            self.x[k] = add(self.x[k], scaled(self.v[k], h));
        }
        for t in &self.threads {
            let (a, b) = (t.a as usize, t.b as usize);
            let weights = self.w[a] + self.w[b];
            if weights == 0.0 {
                continue;
            }
            let d = sub(self.x[b], self.x[a]);
            let l = length(d);
            if l < 1e-9 {
                continue;
            }
            let give = if l < t.rest { t.squash } else { t.give };
            let shift = scaled(d, give * (l - t.rest) / (l * weights));
            self.x[a] = add(self.x[a], scaled(shift, self.w[a]));
            self.x[b] = sub(self.x[b], scaled(shift, self.w[b]));
        }
        let (thickness, friction, floor) = (s.thickness, s.friction, s.floor);
        if !placed.is_empty() || floor.is_some() {
            self.x
                .par_iter_mut()
                .zip(self.prev.par_iter())
                .zip(self.w.par_iter())
                .for_each(|((x, prev), w)| {
                    if *w == 0.0 {
                        return;
                    }
                    if let Some(floor) = floor {
                        let top = floor - thickness;
                        if x[1] > top {
                            let depth = x[1] - top;
                            x[1] = top;
                            *x = slowed(*x, *prev, [0.0; 3], [0.0, -1.0, 0.0], depth, friction);
                        }
                    }
                    if !placed.is_empty() {
                        *x = placed.resolve(*x, *prev, then, now, thickness, friction).0;
                    }
                });
        }
        if s.self_collision {
            if self.steps.is_multiple_of(NEIGHBOURS_EVERY) {
                self.find_neighbours();
            }
            // Each point takes the average of the pushes it gets, not their sum: in a
            // heap a point has many neighbours, and pushed by each in turn it would leap
            // many times its thickness in one step (and that leap would be its speed).
            let apart = self.apart;
            let mut moves = vec![([0.0f32; 3], 0u32); n];
            for &(i, j) in &self.near {
                let (i, j) = (i as usize, j as usize);
                let weights = self.w[i] + self.w[j];
                if weights == 0.0 {
                    continue;
                }
                let d = sub(self.x[j], self.x[i]);
                let l = length(d);
                if l >= apart || l < 1e-9 {
                    continue;
                }
                let shift = scaled(d, (apart - l) / (l * weights));
                moves[i].0 = sub(moves[i].0, scaled(shift, self.w[i]));
                moves[j].0 = add(moves[j].0, scaled(shift, self.w[j]));
                moves[i].1 += 1;
                moves[j].1 += 1;
            }
            for (x, (shift, count)) in self.x.iter_mut().zip(&moves) {
                if *count > 0 {
                    *x = add(*x, scaled(*shift, 1.0 / *count as f32));
                }
            }
            // Pushed apart, a fold must not be pushed through the floor.
            if let Some(floor) = floor {
                let top = floor - thickness;
                for x in &mut self.x {
                    x[1] = x[1].min(top);
                }
            }
        }
        self.steps += 1;
        for k in 0..n {
            self.v[k] = scaled(sub(self.x[k], self.prev[k]), 1.0 / h);
        }
    }
    /// The pairs of points of the cloth near enough to each other to be kept apart (not
    /// close neighbours on the same sheet, which their threads keep).
    fn find_neighbours(&mut self) {
        let reach = 2.0 * self.apart;
        let mut cells: Cells<u32> = Cells::default();
        for (k, p) in self.x.iter().enumerate() {
            cells.entry(cell_of(*p, reach)).or_default().push(k as u32);
        }
        let (x, place) = (&self.x, &self.place);
        let lists: Vec<Vec<(u32, u32)>> = (0..x.len())
            .into_par_iter()
            .map(|i| {
                let mut found = Vec::new();
                let c = cell_of(x[i], reach);
                let (s, ci, cj) = place[i];
                'cells: for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            let Some(list) = cells.get(&[
                                c[0].saturating_add(dx),
                                c[1].saturating_add(dy),
                                c[2].saturating_add(dz),
                            ]) else {
                                continue;
                            };
                            for &j in list {
                                if j as usize <= i {
                                    continue;
                                }
                                let (t, tj, tk) = place[j as usize];
                                if s == t && ci.abs_diff(tj) <= 2 && cj.abs_diff(tk) <= 2 {
                                    continue;
                                }
                                if length(sub(x[j as usize], x[i])) < reach {
                                    found.push((i as u32, j));
                                    if found.len() >= MOST_NEIGHBOURS {
                                        break 'cells;
                                    }
                                }
                            }
                        }
                    }
                }
                found
            })
            .collect();
        self.near = lists.into_iter().flatten().collect();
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
            drag: 0.0,
            air: 1.0,
            wind: [0.0; 3],
            gusts: 0.0,
            stretch: 0.05,
            bend: 0.1,
            friction: 0.5,
            thickness: 3.0,
            floor: None,
            self_collision: true,
            scale: 1.0,
            seed: 0,
        }
    }
    /// A flat square sheet `size` across, lying level (in x and z) at height `y`.
    fn level(size: f32, n: usize, y: f32, pin: impl Fn(usize, usize) -> bool) -> Sheet {
        let mut local = Vec::new();
        let mut pinned = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let (u, v) = (i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32);
                local.push([(u - 0.5) * size, y, (v - 0.5) * size]);
                pinned.push(pin(i, j));
            }
        }
        Sheet {
            columns: n,
            rows: n,
            local,
            pinned,
            world: IDENTITY,
            velocity: Vec::new(),
        }
    }
    fn still(_: f32) -> (Vec<Mat4>, Vec<Mat4>) {
        (Vec::new(), Vec::new())
    }
    #[test]
    fn a_sheet_dropped_on_a_ball_drapes_over_it_and_keeps_off_it() {
        let ball = Collider {
            shape: ColliderShape::Ball { radius: 100.0 },
            world: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 300.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        let mut world = World::new(
            settings(),
            vec![level(400.0, 25, 150.0, |_, _| false)],
            vec![ball],
        );
        world.advance(2.0, &mut |_| (vec![ball_frame()], Vec::new()));
        let pose = world.pose(0, 2.0);
        let inside = pose
            .iter()
            .map(|p| length(sub(*p, [0.0, 300.0, 0.0])))
            .fold(f32::INFINITY, f32::min);
        assert!(inside > 100.0, "a point went into the ball ({inside})");
        // The middle rests on top; the corners hang well below the ball's top.
        let middle = pose[12 * 25 + 12];
        assert!(
            (middle[1] - 197.0).abs() < 4.0,
            "the middle is at {middle:?}"
        );
        assert!(pose[0][1] > 300.0, "a corner did not fall: {:?}", pose[0]);
    }
    fn ball_frame() -> Mat4 {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 300.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }
    #[test]
    fn a_sheet_pinned_along_one_edge_hangs_from_it_about_as_long_as_it_is() {
        let mut world = World::new(
            settings(),
            vec![level(300.0, 21, 0.0, |_, j| j == 0)],
            Vec::new(),
        );
        world.advance(4.0, &mut still);
        let pose = world.pose(0, 4.0);
        assert_eq!(pose[10], [0.0, 0.0, -150.0], "a pinned point moved");
        let bottom = pose[20 * 21 + 10];
        assert!(
            bottom[1] > 270.0 && bottom[1] < 320.0,
            "the free edge hangs at {bottom:?}"
        );
        assert!((bottom[2] + 150.0).abs() < 40.0, "{bottom:?}");
    }
    #[test]
    fn wind_blows_a_hanging_sheet_aside() {
        let hang = |wind: V3| {
            let mut world = World::new(
                Settings { wind, ..settings() },
                vec![level(300.0, 15, 0.0, |_, j| j == 0)],
                Vec::new(),
            );
            world.advance(3.0, &mut still);
            world.pose(0, 3.0)[14 * 15 + 7]
        };
        let calm = hang([0.0; 3]);
        let blown = hang([0.0, 0.0, 2000.0]);
        assert!(blown[2] > calm[2] + 80.0, "calm {calm:?}, blown {blown:?}");
    }
    #[test]
    fn a_sheet_falling_on_the_floor_lies_on_it_without_going_through() {
        let mut world = World::new(
            Settings {
                floor: Some(500.0),
                ..settings()
            },
            vec![level(200.0, 11, 100.0, |_, _| false)],
            Vec::new(),
        );
        world.advance(2.0, &mut still);
        for p in world.pose(0, 2.0) {
            assert!(p[1] <= 497.01 && p[1] > 490.0, "a point at {p:?}");
        }
    }
    #[test]
    fn a_sheet_folding_onto_itself_keeps_its_layers_apart() {
        // Draped over a thin bar it folds in two; the halves hang side by side.
        let bar = Collider {
            shape: ColliderShape::Mesh {
                vertices: vec![
                    [-200.0, 0.0, -2.0],
                    [200.0, 0.0, -2.0],
                    [200.0, 0.0, 2.0],
                    [-200.0, 0.0, 2.0],
                ],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
            },
            world: IDENTITY,
        };
        let mut world = World::new(
            Settings {
                floor: Some(200.0),
                ..settings()
            },
            vec![level(300.0, 21, -20.0, |_, _| false)],
            vec![bar],
        );
        world.advance(3.0, &mut still);
        let pose = world.pose(0, 3.0);
        let mut closest = f32::INFINITY;
        for (a, p) in pose.iter().enumerate() {
            for (b, q) in pose.iter().enumerate() {
                let (ai, aj, bi, bj) = (a % 21, a / 21, b % 21, b / 21);
                if ai.abs_diff(bi) > 2 || aj.abs_diff(bj) > 2 {
                    closest = closest.min(length(sub(*p, *q)));
                }
            }
        }
        assert!(closest > 4.0, "two layers came {closest} px close");
    }
    #[test]
    fn an_upright_sheet_landing_on_its_edge_folds_onto_the_floor_and_stays_whole() {
        // Stood on its edge and dropped, it lands edge first and crumples down; nothing
        // may fly off or go through the floor.
        let n = 48;
        let mut local = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let (u, v) = (i as f32 / (n - 1) as f32, j as f32 / (n - 1) as f32);
                local.push([(u - 0.5) * 300.0, (v - 0.5) * 300.0, 0.0]);
            }
        }
        let sheet = Sheet {
            columns: n,
            rows: n,
            pinned: vec![false; n * n],
            local,
            world: IDENTITY,
            velocity: Vec::new(),
        };
        let mut world = World::new(
            Settings {
                air: 1.5,
                gusts: 0.3,
                bend: 0.15,
                floor: Some(1080.0),
                scale: 2.0,
                ..settings()
            },
            vec![sheet],
            Vec::new(),
        );
        world.advance(4.0, &mut still);
        for t in [1.0, 2.0, 3.0, 4.0] {
            for p in world.pose(0, t) {
                assert!(
                    p.iter().all(|v| v.is_finite()) && p[1] <= 1077.01 && p[1] > 700.0,
                    "at {t} s a point is at {p:?}"
                );
            }
        }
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
                            wind: [400.0, 0.0, 900.0],
                            gusts: 0.6,
                            floor: Some(400.0),
                            ..settings()
                        },
                        vec![level(300.0, 17, 0.0, |i, j| j == 0 && i % 8 == 0)],
                        vec![Collider {
                            shape: ColliderShape::Ball { radius: 60.0 },
                            world: ball_frame(),
                        }],
                    );
                    world.advance(1.5, &mut |_| (vec![ball_frame()], Vec::new()));
                    world.pose(0, 1.5)
                })
        };
        assert_eq!(run(1), run(6));
    }
}
