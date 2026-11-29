//! A body as the simulation moves it: where it is and how it is turned, how it moves, and how hard it is to push and to turn at a point; with the small matrix and turn sums they need.
use crate::*;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Pose {
    pub(crate) x: V3,
    pub(crate) q: [f32; 4],
}
pub(crate) struct Body {
    pub(crate) balls: Vec<V3>,
    pub(crate) radius: f32,
    pub(crate) reach: f32,
    pub(crate) mass: f32,
    pub(crate) inverse_inertia: [[f32; 3]; 3],
    pub(crate) rest: V3,
    pub(crate) x: V3,
    pub(crate) q: [f32; 4],
    pub(crate) v: V3,
    /// Radians a second about each world axis.
    pub(crate) w: V3,
    /// Where it was at the start of the step.
    pub(crate) before: Pose,
    pub(crate) asleep: bool,
    /// Seconds it has stayed within a hair of `settled`.
    pub(crate) quiet: f32,
    pub(crate) settled: Pose,
    /// Its turn as a matrix, and its inverse inertia in the world, for `q`.
    pub(crate) frame: [[f32; 3]; 3],
    pub(crate) turning: [[f32; 3]; 3],
    /// `before`'s turn as a matrix.
    pub(crate) was_frame: [[f32; 3]; 3],
}
impl Body {
    /// Works out `frame` and `turning` again once `q` has changed.
    pub(crate) fn refresh(&mut self) {
        self.frame = rotation(self.q);
        self.turning = multiply(
            &multiply(&self.frame, &self.inverse_inertia),
            &transposed(&self.frame),
        );
    }
    pub(crate) fn ball(&self, local: V3) -> V3 {
        add(self.x, apply(&self.frame, local))
    }
    /// The inverse inertia in the world, as the body is turned now.
    pub(crate) fn turning(&self) -> [[f32; 3]; 3] {
        self.turning
    }
    /// How hard the body is to move along `n` at the arm `r` from its middle (its
    /// generalised inverse mass); 0 when it rests.
    pub(crate) fn give(&self, r: V3, n: V3) -> f32 {
        if self.asleep {
            return 0.0;
        }
        let rn = cross(r, n);
        1.0 / self.mass + dot(rn, apply(&self.turning(), rn))
    }
    /// Moved and turned by the positional push `p` at arm `r`.
    /// (Its frame is worked out again by the caller, once all pushes are in.)
    pub(crate) fn shift(&mut self, p: V3, r: V3) {
        if self.asleep {
            return;
        }
        self.x = add(self.x, scaled(p, 1.0 / self.mass));
        let turn = apply(&self.turning, cross(r, p));
        self.q = turned(self.q, turn, 1.0);
    }
    /// Its velocity changed by the impulse `p` at arm `r`.
    pub(crate) fn kick(&mut self, p: V3, r: V3) {
        if self.asleep {
            return;
        }
        self.v = add(self.v, scaled(p, 1.0 / self.mass));
        self.w = add(self.w, apply(&self.turning(), cross(r, p)));
    }
    /// Where the material point now at `at` was at the start of the step.
    pub(crate) fn was(&self, at: V3) -> V3 {
        let local = apply(&transposed(&self.frame), sub(at, self.x));
        add(self.before.x, apply(&self.was_frame, local))
    }
    /// The velocity of its material point at arm `r`.
    pub(crate) fn velocity(&self, r: V3) -> V3 {
        add(self.v, cross(self.w, r))
    }
}
/// `q` turned by the small rotation vector `w` times `t`.
pub(crate) fn turned(q: [f32; 4], w: V3, t: f32) -> [f32; 4] {
    let [wx, wy, wz] = w;
    let [qx, qy, qz, qw] = q;
    let d = [
        wx * qw + wy * qz - wz * qy,
        wy * qw + wz * qx - wx * qz,
        wz * qw + wx * qy - wy * qx,
        -wx * qx - wy * qy - wz * qz,
    ];
    normal4(std::array::from_fn(|k| q[k] + 0.5 * t * d[k]))
}
pub(crate) fn dot4(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}
pub(crate) fn normal4(q: [f32; 4]) -> [f32; 4] {
    let l = dot4(q, q).sqrt().max(1e-20);
    q.map(|v| v / l)
}
pub(crate) fn transposed(m: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r]))
}
pub(crate) fn multiply(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}
pub(crate) fn inverse(m: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let c = |r: usize, k: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (k1, k2) = ((k + 1) % 3, (k + 2) % 3);
        m[r1][k1] * m[r2][k2] - m[r1][k2] * m[r2][k1]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    if det.abs() < 1e-30 {
        return [[0.0; 3]; 3];
    }
    std::array::from_fn(|r| std::array::from_fn(|k| c(k, r) / det))
}
/// The inverse of a placing matrix (any turn, scale and move), None when it flattens.
pub(crate) fn affine_inverse(m: &Mat4) -> Option<Mat4> {
    let linear: [[f32; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| m[r][c]));
    let inv = inverse(&linear);
    if inv == [[0.0; 3]; 3] {
        return None;
    }
    let t = apply(&inv, [m[0][3], m[1][3], m[2][3]]);
    Some(std::array::from_fn(|r| {
        if r == 3 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [inv[r][0], inv[r][1], inv[r][2], -t[r]]
        }
    }))
}
