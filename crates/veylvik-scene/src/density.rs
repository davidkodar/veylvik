//! How much gas a volume holds at a point of its own frame, on the CPU: a twin of veylvik-trace's volume.wgsl `medium_shape` (the same noise table, layers, swirl, filaments and coverage), so particles born in a volume land where the renderers draw its gas. Finer detail near the camera is left out (it changes where, not whether, gas is).
use crate::Volume;
use veylvik_document::nodes::VolumeShape;

/// The lattice's random value at a table point (as veylvik-trace's `noise_lattice_value`
/// and the card's eight-bit texture hold it).
fn lattice(c: [u32; 3]) -> f32 {
    let mut h = c[0].wrapping_mul(73856093)
        ^ c[1].wrapping_mul(19349663)
        ^ c[2].wrapping_mul(83492791)
        ^ 0x2545_f491u32.wrapping_mul(2654435761);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    (h >> 24) as f32 / 255.0
}
/// Where a seed reads the table from (the WGSL's `medium_seed_shift`).
fn seed_shift(seed: u32) -> [i64; 3] {
    let mut h = seed.wrapping_mul(2654435761).wrapping_add(0x9e3779b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    [
        i64::from(h & 255),
        i64::from((h >> 8) & 255),
        i64::from((h >> 16) & 255),
    ]
}
const SIDE: i64 = 256;
fn noise(p: [f32; 3], seed: u32) -> f32 {
    let shift = seed_shift(seed);
    let i = [0, 1, 2].map(|a| p[a].floor() as i64 + shift[a]);
    let f = [
        p[0] - p[0].floor(),
        p[1] - p[1].floor(),
        p[2] - p[2].floor(),
    ];
    let s = f.map(|f| f * f * (3.0 - 2.0 * f));
    let at = |dx: i64, dy: i64, dz: i64| {
        lattice([i[0] + dx, i[1] + dy, i[2] + dz].map(|c| c.rem_euclid(SIDE) as u32))
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = mix(at(0, 0, 0), at(1, 0, 0), s[0]);
    let x10 = mix(at(0, 1, 0), at(1, 1, 0), s[0]);
    let x01 = mix(at(0, 0, 1), at(1, 0, 1), s[0]);
    let x11 = mix(at(0, 1, 1), at(1, 1, 1), s[0]);
    mix(mix(x00, x10, s[1]), mix(x01, x11, s[1]), s[2])
}
fn fbm(p: [f32; 3], detail: f32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut amplitude, mut q) = (0.0, 0.0, 1.0, p);
    for k in 0..6u32 {
        let share = (detail - k as f32).clamp(0.0, 1.0);
        if share <= 0.0 {
            break;
        }
        sum += noise(q, seed.wrapping_add(k.wrapping_mul(7919))) * amplitude * share;
        weight += amplitude * share;
        amplitude *= 0.5;
        q = [q[0] * 2.03 + 17.1, q[1] * 2.03 + 31.7, q[2] * 2.03 + 47.3];
    }
    sum / weight.max(1e-6)
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
impl Volume {
    /// Its spiral arms' share of its gas at `q` (Between arms to 1), as `medium_arms`.
    fn arms_share(&self, q: [f32; 3], raw: f32) -> f32 {
        let r =
            (q[0] * q[0] + q[2] * q[2]).sqrt() / (self.size[0].max(self.size[2]) * 0.5).max(1e-3);
        let turn = 1.0 / self.arm_pitch.clamp(3.0, 80.0).to_radians().tan();
        let phase = self.arms.min(8) as f32 * (q[2].atan2(q[0]) - r.max(1e-3).ln() * turn)
            + (raw - 0.5) * 4.0 * self.noise;
        let crest = 0.5 + 0.5 * phase.cos();
        let width = self.arm_width.clamp(0.05, 1.0);
        let arm = crest.powf(0.3 / (width * width));
        let shaped = self.between_arms + (1.0 - self.between_arms) * arm;
        1.0 + (shaped - 1.0) * smoothstep(0.04, 0.2, r)
    }
    /// Its share of its density at point `q` of its own frame (0 to 2), as the renderers
    /// read it; from its file's grid when it has one.
    pub fn density_share(&self, q: [f32; 3]) -> f32 {
        let half = self.size.map(|s| s * 0.5);
        if let Some(grid) = self.grid.and_then(crate::volume_grid_by_id) {
            if (0..3).any(|a| q[a].abs() > half[a]) {
                return 0.0;
            }
            // The nearest voxel (rows top first, as the grid holds them).
            let cell = |a: usize| {
                let n = grid.cells[a] as f32;
                (((q[a] / half[a]) * 0.5 + 0.5) * n)
                    .floor()
                    .clamp(0.0, n - 1.0) as usize
            };
            let [x, y, z] = [cell(0), cell(1), cell(2)];
            let [cx, cy, _] = grid.cells.map(|c| c as usize);
            return grid
                .values
                .get(x + cx * (y + cy * z))
                .copied()
                .unwrap_or(0.0)
                .max(0.0);
        }
        let mut falloff = 1.0;
        let a = [0, 1, 2].map(|i| q[i].abs() / half[i].max(1e-3));
        let edge = match self.shape {
            VolumeShape::Sphere => 1.0 - (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(),
            VolumeShape::Box => 1.0 - a[0].max(a[1]).max(a[2]),
            VolumeShape::Ground => {
                let up = ((half[1] - q[1]) / (2.0 * half[1])).clamp(0.0, 1.0);
                falloff = (-4.0 * up).exp();
                1.0 - a[0].max(a[2]).max(if q[1] < 0.0 { a[1] } else { 0.0 })
            }
        };
        let mut edge = edge;
        if self.ragged > 0.0 && self.noise > 0.0 {
            let at = [0, 1, 2]
                .map(|i| (q[i] + self.drift[i]) / (2.0 * self.noise_size) + [71.3, 19.9, 43.1][i]);
            let slow = fbm(at, 3.0, self.seed.wrapping_add(613));
            edge -= (slow - 0.2).clamp(0.0, 1.0) * 0.9 * self.ragged;
        }
        if edge <= 0.0 {
            return 0.0;
        }
        let mut wall = 1.0;
        if self.hollow > 0.0 {
            wall = smoothstep(self.hollow * 0.7, self.hollow, 1.0 - edge);
            if wall <= 0.0 {
                return 0.0;
            }
        }
        let fade = if self.softness > 0.0 {
            smoothstep(0.0, self.softness, edge)
        } else {
            1.0
        };
        let mut shaped = fade;
        let mut raw = 0.5;
        if self.noise > 0.0 {
            // Turned about its y axis, more towards its middle.
            let mut t = q;
            let swirl = self.swirl.to_radians();
            if swirl != 0.0 {
                let r = (q[0] * q[0] + q[2] * q[2]).sqrt() / half[0].max(half[2]).max(1e-3);
                let angle = swirl * (1.0 - r).max(0.0).powf(self.swirl_falloff);
                let (s, c) = angle.sin_cos();
                t = [c * q[0] - s * q[2], q[1], s * q[0] + c * q[2]];
            }
            let base = [0, 1, 2].map(|i| (t[i] + self.drift[i]) / self.noise_size);
            raw = fbm(base, self.detail, self.seed);
            if self.wisps > 0.0 {
                let shift = |o: [f32; 3], seed: u32| {
                    fbm(
                        [
                            base[0] * 0.6 + o[0],
                            base[1] * 0.6 + o[1],
                            base[2] * 0.6 + o[2],
                        ],
                        2.0,
                        self.seed.wrapping_add(seed),
                    ) - 0.5
                };
                let shove = [
                    shift([31.4, 0.0, 0.0], 101),
                    shift([0.0, 57.1, 0.0], 211),
                    shift([0.0, 0.0, 93.7], 307),
                ];
                let bent_at = [0, 1, 2].map(|i| base[i] + shove[i] * (2.4 * self.wisps));
                let bent = fbm(bent_at, self.detail, self.seed.wrapping_add(409));
                let ridge = 1.0 - (2.0 * bent - 1.0).abs();
                raw += (ridge * ridge * ridge * 0.9 + 0.05 - raw) * self.wisps;
            }
            let mut n = ((raw - 0.5) * 2.5 + 0.5).clamp(0.0, 1.0);
            if self.coverage < 1.0 {
                let c = self.coverage.max(0.02);
                n = ((n - (1.0 - c)) / c).clamp(0.0, 1.0);
            }
            let eroded = ((n - (1.0 - fade)) / fade.max(1e-3)).clamp(0.0, 1.0);
            shaped = fade + (2.0 * eroded - fade) * self.noise;
            shaped *= 1.0 + (fade - 1.0) * self.wisps;
        }
        if self.arms > 0 {
            shaped *= self.arms_share(q, raw);
        }
        falloff * shaped * wall
    }
}
