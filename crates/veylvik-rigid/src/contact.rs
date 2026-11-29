//! Contacts: what touches what (found through a hash of cells, from moving balls only), pushing overlaps apart by moving and turning whole bodies, holding what has not slipped, and friction and bounce on velocities.
use crate::body::*;
use crate::world::*;
use crate::*;

/// `f` on every item, the items shared out between threads; the answers in order.
pub(crate) fn in_parallel<T: Send>(
    items: &mut [Contact],
    f: impl Fn(&mut Contact) -> T + Sync + Send,
) -> Vec<T> {
    use rayon::prelude::*;
    items.par_iter_mut().with_min_len(512).map(f).collect()
}
/// What a body's ball touches.
#[derive(Clone, Copy)]
pub(crate) enum Other {
    Body {
        index: usize,
        ball: V3,
        radius: f32,
    },
    /// A collider's ball, where it is now and how fast it moves.
    Fixed {
        at: V3,
        radius: f32,
        collider: usize,
    },
    Floor(f32),
    Shape(usize),
}
#[derive(Clone, Copy)]
pub(crate) struct Contact {
    /// The two balls (or a ball and the floor or a collider), named the same each step.
    pub(crate) key: (u32, u32),
    pub(crate) body: usize,
    pub(crate) ball: V3,
    pub(crate) radius: f32,
    pub(crate) other: Other,
    /// Their speed towards each other along the normal before the step.
    pub(crate) closing: f32,
    /// What the positional push added up to, its direction and arms, once solved.
    pub(crate) pushed: f32,
    pub(crate) n: V3,
    pub(crate) arms: [V3; 2],
    /// The other side's velocity when it is fixed.
    pub(crate) moving: V3,
    /// Not among the last step's contacts.
    pub(crate) fresh: bool,
}
impl World {
    /// Everything a moving body's balls may touch this step, found through a hash of
    /// cells two radii across; a resting body something moving reaches wakes.
    pub(crate) fn contacts(&mut self, now: &[Mat4], h: f32) -> Vec<Contact> {
        struct Ball {
            p: V3,
            r: f32,
            body: usize,
            local: V3,
            v: V3,
            speed: f32,
            awake: bool,
        }
        let fixed = self.bodies.len();
        let mut balls: Vec<Ball> = Vec::new();
        for (i, b) in self.bodies.iter().enumerate() {
            for l in &b.balls {
                let arm = apply(&b.frame, *l);
                let v = add(b.v, cross(b.w, arm));
                balls.push(Ball {
                    p: add(b.x, arm),
                    r: b.radius,
                    body: i,
                    local: *l,
                    v,
                    speed: length(v),
                    awake: !b.asleep,
                });
            }
        }
        for (c, shape) in self.colliders.iter().enumerate() {
            if let ColliderShape::Balls(proxy) = shape {
                for l in &proxy.balls {
                    let p = transform(&now[c], add(*l, proxy.centre));
                    let v = self.collider_velocity(&now[c], c, p);
                    balls.push(Ball {
                        p,
                        r: proxy.radius,
                        body: fixed + c,
                        local: *l,
                        v,
                        speed: length(v),
                        awake: false,
                    });
                }
            }
        }
        // Far enough ahead to catch what closes in during the step.
        let fastest = self
            .bodies
            .iter()
            .map(|b| length(b.v) + length(b.w) * b.reach)
            .fold(0.0, f32::max);
        let margin = 1.5 * 2.0 * fastest * h;
        let biggest = balls.iter().map(|b| b.r).fold(0.0, f32::max).max(1e-3);
        let cell = 2.0 * biggest + margin;
        let size = (balls.len() * 2).next_power_of_two().max(16);
        let mask = size - 1;
        let at = |p: V3| p.map(|v| (v / cell).floor() as i64);
        let bucket = |c: [i64; 3]| {
            let h = (c[0].wrapping_mul(73_856_093))
                ^ (c[1].wrapping_mul(19_349_663))
                ^ (c[2].wrapping_mul(83_492_791));
            (h as usize) & mask
        };
        let mut starts = vec![0usize; size + 1];
        for b in &balls {
            starts[bucket(at(b.p)) + 1] += 1;
        }
        for i in 0..size {
            starts[i + 1] += starts[i];
        }
        let mut fill = starts.clone();
        let mut order = vec![0usize; balls.len()];
        for (i, b) in balls.iter().enumerate() {
            let slot = &mut fill[bucket(at(b.p))];
            order[*slot] = i;
            *slot += 1;
        }
        let awake = |body: usize, bodies: &[Body]| body < fixed && !bodies[body].asleep;
        let wake_speed = 10.0 * self.settings.scale.max(1e-3);
        let mut found = Vec::new();
        let mut wake = vec![false; fixed];
        // Only moving balls look round them: what rests is found by what moves. Each
        // ball's neighbours are found side by side and gathered in the balls' order.
        use rayon::prelude::*;
        let near_ball = |a: usize| -> Vec<(Contact, [Option<usize>; 2])> {
            let ball = &balls[a];
            let mut found = Vec::new();
            if !ball.awake {
                return found;
            }
            let c = at(ball.p);
            let mut near = [0usize; 27];
            let mut k = 0;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        near[k] = bucket([c[0] + dx, c[1] + dy, c[2] + dz]);
                        k += 1;
                    }
                }
            }
            near.sort_unstable();
            for (j, &slot) in near.iter().enumerate() {
                if j > 0 && near[j - 1] == slot {
                    continue;
                }
                for &b in &order[starts[slot]..starts[slot + 1]] {
                    let other = &balls[b];
                    if other.body == ball.body {
                        continue;
                    }
                    // Two moving balls are met once, from the first.
                    if other.awake && b <= a {
                        continue;
                    }
                    let d = sub(ball.p, other.p);
                    // Far enough ahead to catch what these two close in during the step.
                    let ahead = (ball.speed + other.speed) * h * 1.5;
                    let reach = ball.r + other.r + ahead.min(margin);
                    if dot(d, d) >= reach * reach {
                        continue;
                    }
                    // Always from the body's side (a body's ball first).
                    let (one, two) = if ball.body < other.body {
                        (ball, other)
                    } else {
                        (other, ball)
                    };
                    // A resting body wakes when something moving reaches it (one merely
                    // touching it treats it as solid ground).
                    let moving = |b: &Ball| b.awake && b.speed > wake_speed;
                    let wakes = [
                        (two.body < fixed && moving(one)).then_some(two.body),
                        (one.body < fixed && moving(two)).then_some(one.body),
                    ];
                    let n = normalised(sub(one.p, two.p));
                    found.push((
                        Contact {
                            key: (a.min(b) as u32, a.max(b) as u32),
                            body: one.body,
                            ball: one.local,
                            radius: one.r,
                            other: if two.body < fixed {
                                Other::Body {
                                    index: two.body,
                                    ball: two.local,
                                    radius: two.r,
                                }
                            } else {
                                Other::Fixed {
                                    at: two.p,
                                    radius: two.r,
                                    collider: two.body - fixed,
                                }
                            },
                            closing: dot(sub(one.v, two.v), n),
                            pushed: 0.0,
                            n,
                            arms: [[0.0; 3]; 2],
                            moving: two.v,
                            fresh: true,
                        },
                        wakes,
                    ));
                }
            }
            found
        };
        let lists: Vec<Vec<(Contact, [Option<usize>; 2])>> = (0..balls.len())
            .into_par_iter()
            .with_min_len(64)
            .map(near_ball)
            .collect();
        for (contact, wakes) in lists.into_iter().flatten() {
            for body in wakes.into_iter().flatten() {
                wake[body] = true;
            }
            found.push(contact);
        }
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if wake[i] && b.asleep {
                b.asleep = false;
                b.quiet = 0.0;
                b.settled = Pose { x: b.x, q: b.q };
            }
        }
        // Each moving body's balls against the floor and the colliders' simple shapes.
        for (a, ball) in balls
            .iter()
            .enumerate()
            .filter(|(_, b)| awake(b.body, &self.bodies))
        {
            if let Some(floor) = self.settings.floor
                && ball.p[1] + ball.r + margin > floor
            {
                found.push(Contact {
                    key: (a as u32, u32::MAX),
                    body: ball.body,
                    ball: ball.local,
                    radius: ball.r,
                    other: Other::Floor(floor),
                    closing: -ball.v[1],
                    pushed: 0.0,
                    n: [0.0, -1.0, 0.0],
                    arms: [[0.0; 3]; 2],
                    moving: [0.0; 3],
                    fresh: true,
                });
            }
            for (c, shape) in self.colliders.iter().enumerate() {
                if matches!(shape, ColliderShape::Balls(_)) {
                    continue;
                }
                if let Some((n, _, point)) = touch(shape, &now[c], ball.p, ball.r + margin) {
                    let moving = self.collider_velocity(&now[c], c, point);
                    found.push(Contact {
                        key: (a as u32, u32::MAX - 1 - c as u32),
                        body: ball.body,
                        ball: ball.local,
                        radius: ball.r,
                        other: Other::Shape(c),
                        closing: dot(sub(ball.v, moving), n),
                        pushed: 0.0,
                        n,
                        arms: [[0.0; 3]; 2],
                        moving,
                        fresh: true,
                    });
                }
            }
        }
        for c in &mut found {
            c.fresh = !self.last.contains(&c.key);
        }
        self.last = found.iter().map(|c| c.key).collect();
        found
    }
    /// One contact's velocities put right: parting at the bounce's share of the speed
    /// they met at, sliding slowed by friction.
    pub(crate) fn settle_velocity(&mut self, c: &Contact, h: f32, bounce_from: f32) {
        let [ra, rb] = c.arms;
        let index = match c.other {
            Other::Body { index, .. } => Some(index),
            _ => None,
        };
        let relative = sub(
            self.bodies[c.body].velocity(ra),
            index.map_or(c.moving, |i| self.bodies[i].velocity(rb)),
        );
        let vn = dot(relative, c.n);
        let target = if -c.closing > bounce_from {
            -self.settings.bounce * c.closing
        } else {
            0.0
        };
        let give_n =
            self.bodies[c.body].give(ra, c.n) + index.map_or(0.0, |i| self.bodies[i].give(rb, c.n));
        if give_n <= 0.0 {
            return;
        }
        // Exactly: speed left over from pushing them apart is taken back, or a
        // squeezed pile would gain energy and spring apart.
        let mut change = scaled(c.n, target - vn);
        let slide = sub(relative, scaled(c.n, vn));
        let speed = length(slide);
        if speed > 1e-9 {
            // Sliding friction: the normal push over the step, times friction.
            let stop = (self.settings.friction * c.pushed * give_n / h).min(speed);
            change = add(change, scaled(slide, -stop / speed));
        }
        let size = length(change);
        if size < 1e-9 {
            return;
        }
        let dir = scaled(change, 1.0 / size);
        let give =
            self.bodies[c.body].give(ra, dir) + index.map_or(0.0, |i| self.bodies[i].give(rb, dir));
        if give <= 0.0 {
            return;
        }
        let p = scaled(dir, size / give);
        self.bodies[c.body].kick(p, ra);
        if let Some(i) = index {
            self.bodies[i].kick(scaled(p, -1.0), rb);
        }
    }
    /// How fast a contact's two sides close in now, along the line between them.
    pub(crate) fn closing(&self, c: &Contact) -> f32 {
        let a = &self.bodies[c.body];
        let arm = apply(&a.frame, c.ball);
        let pa = add(a.x, arm);
        let va = add(a.v, cross(a.w, arm));
        let (pb, vb) = match c.other {
            Other::Body { index, ball, .. } => {
                let b = &self.bodies[index];
                let arm = apply(&b.frame, ball);
                (add(b.x, arm), add(b.v, cross(b.w, arm)))
            }
            Other::Fixed { at, .. } => (at, c.moving),
            Other::Floor(_) | Other::Shape(_) => return dot(sub(va, c.moving), c.n),
        };
        dot(sub(va, vb), normalised(sub(pa, pb)))
    }
    pub(crate) fn allowance(&self, key: (u32, u32)) -> f32 {
        self.allowed
            .as_ref()
            .and_then(|a| a.get(&key))
            .copied()
            .unwrap_or(0.0)
    }
    /// How deep a contact's two sides overlap, allowance or not.
    pub(crate) fn depth(&self, c: &Contact, now: &[Mat4]) -> f32 {
        let pa = self.bodies[c.body].ball(c.ball);
        match c.other {
            Other::Body {
                index,
                ball,
                radius,
            } => c.radius + radius - length(sub(pa, self.bodies[index].ball(ball))),
            Other::Fixed { at, radius, .. } => c.radius + radius - length(sub(pa, at)),
            Other::Floor(floor) => pa[1] + c.radius - floor,
            Other::Shape(k) => {
                touch(&self.colliders[k], &now[k], pa, c.radius).map_or(0.0, |t| t.1)
            }
        }
    }
    /// Where a contact's two sides are now: the direction from the other side, how deep
    /// they overlap, and the arms from each body's middle to where they touch.
    pub(crate) fn geometry(&self, c: &Contact, now: &[Mat4]) -> Option<(V3, f32, [V3; 2])> {
        let pa = self.bodies[c.body].ball(c.ball);
        let (n, overlap, point) = match c.other {
            Other::Body {
                index,
                ball,
                radius,
            } => {
                let pb = self.bodies[index].ball(ball);
                let d = sub(pa, pb);
                let distance = length(d);
                if distance < 1e-9 {
                    return None;
                }
                let n = scaled(d, 1.0 / distance);
                (n, c.radius + radius - distance, add(pb, scaled(n, radius)))
            }
            Other::Fixed { at, radius, .. } => {
                let d = sub(pa, at);
                let distance = length(d);
                if distance < 1e-9 {
                    return None;
                }
                let n = scaled(d, 1.0 / distance);
                (n, c.radius + radius - distance, add(at, scaled(n, radius)))
            }
            Other::Floor(floor) => (
                [0.0, -1.0, 0.0],
                pa[1] + c.radius - floor,
                [pa[0], floor, pa[2]],
            ),
            Other::Shape(k) => touch(&self.colliders[k], &now[k], pa, c.radius)?,
        };
        let overlap = overlap - self.allowance(c.key);
        if overlap <= 0.0 {
            return None;
        }
        let ra = sub(sub(pa, scaled(n, c.radius)), self.bodies[c.body].x);
        let rb = match c.other {
            Other::Body { index, .. } => sub(point, self.bodies[index].x),
            _ => [0.0; 3],
        };
        Some((n, overlap, [ra, rb]))
    }
    /// What one contact asks for: the push on its body, its two arms and its size (or,
    /// with `holding`, the push undoing their sliding while friction can hold it).
    pub(crate) fn ask(
        &self,
        c: &mut Contact,
        now: &[Mat4],
        h: f32,
        holding: bool,
    ) -> Option<(V3, V3, V3, f32)> {
        if holding && c.pushed <= 0.0 {
            return None;
        }
        let (n, overlap, [ra, rb]) = self.geometry(c, now)?;
        let index = match c.other {
            Other::Body { index, .. } => Some(index),
            _ => None,
        };
        let (dir, distance) = if holding {
            let a_now = add(self.bodies[c.body].x, ra);
            let moved_a = sub(a_now, self.bodies[c.body].was(a_now));
            let moved_b = match index {
                Some(i) => {
                    let b_now = add(self.bodies[i].x, rb);
                    sub(b_now, self.bodies[i].was(b_now))
                }
                None => scaled(c.moving, h),
            };
            let slid = sub(moved_a, moved_b);
            let slid = sub(slid, scaled(n, dot(slid, n)));
            let distance = length(slid);
            if distance < 1e-9 {
                return None;
            }
            (scaled(slid, -1.0 / distance), distance)
        } else if c.fresh {
            // A pair found already pressed together (two resting pieces woken): what
            // closing in during this step made goes at once, anything older only slowly,
            // so they ease apart instead of springing.
            let new = (-c.closing).max(0.0) * h * 1.5;
            (
                n,
                overlap.min(new + EASE * self.settings.scale.max(1e-3) * h),
            )
        } else {
            (n, overlap)
        };
        let give =
            self.bodies[c.body].give(ra, dir) + index.map_or(0.0, |i| self.bodies[i].give(rb, dir));
        if give <= 0.0 {
            return None;
        }
        let push = distance / give;
        if holding {
            if push >= self.settings.friction * c.pushed {
                return None;
            }
        } else {
            c.n = n;
            c.arms = [ra, rb];
        }
        Some((scaled(dir, push), ra, rb, push))
    }
    /// One round over every contact, from the same poses: pushes apart what overlaps
    /// (or, with `holding`, undoes the sliding where they touch while friction can hold
    /// it), each body moved by the mean of what its contacts ask.
    pub(crate) fn relax(&mut self, contacts: &mut [Contact], now: &[Mat4], h: f32, holding: bool) {
        // What each contact asks, worked out side by side (from the same poses, so in any
        // order), then summed in the contacts' order: the same every time.
        let this: &World = self;
        let asks: Vec<Option<(V3, V3, V3, f32)>> =
            in_parallel(contacts, |c| this.ask(c, now, h, holding));
        let mut asked: Vec<(usize, V3, V3)> = Vec::new();
        let mut pushes: Vec<(usize, f32)> = Vec::new();
        let mut count = vec![0u32; self.bodies.len()];
        for (k, (c, ask)) in contacts.iter().zip(asks).enumerate() {
            let Some((p, ra, rb, push)) = ask else {
                continue;
            };
            asked.push((c.body, p, ra));
            count[c.body] += 1;
            if let Other::Body { index, .. } = c.other {
                asked.push((index, scaled(p, -1.0), rb));
                count[index] += 1;
            }
            if !holding {
                pushes.push((k, push));
            }
        }
        // What each contact really pushed: its share of its body's correction.
        for (k, push) in pushes {
            let c = &mut contacts[k];
            c.pushed += push / count[c.body].max(1) as f32;
        }
        for (body, p, r) in asked {
            let share = 1.0 / count[body].max(1) as f32;
            self.bodies[body].shift(scaled(p, share), r);
        }
        for (b, n) in self.bodies.iter_mut().zip(&count) {
            if *n > 0 {
                b.refresh();
            }
        }
    }
}
/// Where a ball at `p` of radius `r` presses into a collider placed at `world`: the
/// direction out of it, how deep, and where they touch.
pub(crate) fn touch(shape: &ColliderShape, world: &Mat4, p: V3, r: f32) -> Option<(V3, f32, V3)> {
    let out = |closest: V3| -> Option<(V3, f32, V3)> {
        let d = sub(p, closest);
        let distance = length(d);
        if distance >= r || distance < 1e-9 {
            return None;
        }
        Some((scaled(d, 1.0 / distance), r - distance, closest))
    };
    match shape {
        ColliderShape::Ball { radius } => {
            let centre = transform(world, [0.0; 3]);
            let big = radius * length([world[0][0], world[1][0], world[2][0]]);
            let d = sub(p, centre);
            let distance = length(d);
            if distance >= r + big || distance < 1e-9 {
                return None;
            }
            let n = scaled(d, 1.0 / distance);
            Some((n, r + big - distance, add(centre, scaled(n, big))))
        }
        ColliderShape::Plane { half } => {
            let local = transform(&affine_inverse(world)?, p);
            let closest = [
                local[0].clamp(-half[0], half[0]),
                local[1].clamp(-half[1], half[1]),
                0.0,
            ];
            let world_closest = transform(world, closest);
            out(world_closest).or_else(|| {
                // Right on the plane: out along its face, on the ball's side.
                let n = normalised(cross(
                    [world[0][0], world[1][0], world[2][0]],
                    [world[0][1], world[1][1], world[2][1]],
                ));
                let side = if local[2] >= 0.0 { 1.0 } else { -1.0 };
                (length(sub(p, world_closest)) < 1e-9).then_some((
                    scaled(n, side),
                    r,
                    world_closest,
                ))
            })
        }
        ColliderShape::Box { half } => {
            let local = transform(&affine_inverse(world)?, p);
            let closest: V3 = std::array::from_fn(|k| local[k].clamp(-half[k], half[k]));
            if closest != local {
                return out(transform(world, closest));
            }
            // Inside: out through the nearest face.
            let (axis, depth) = (0..3)
                .map(|k| (k, half[k] - local[k].abs()))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            let mut face = local;
            face[axis] = half[axis] * local[axis].signum();
            let world_face = transform(world, face);
            let column = normalised([world[0][axis], world[1][axis], world[2][axis]]);
            let n = scaled(column, local[axis].signum());
            Some((
                n,
                r + depth * length([world[0][axis], world[1][axis], world[2][axis]]),
                world_face,
            ))
        }
        // Collider balls are met with the bodies' balls.
        ColliderShape::Balls(_) => None,
    }
}
