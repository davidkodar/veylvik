//! Liquids: droplets that fill a shape or pour from it, kept at their density by position-based steps, slowed by their viscosity, held together by cohesion, kept off solids and a floor, recorded sixty times a second; and the smooth surface round them at any moment.
//!
//! Space is the scene's: x right, y down, z towards the viewer, in pixels. Everything is
//! computed on the CPU in a fixed order, so the same setup always gives the same motion.
mod fill;
mod recording;
mod surface;
mod world;
pub use fill::inside_points;
pub use recording::Recording;
pub use surface::{Surface, surface};
pub use veylvik_cloth::{Collider, ColliderShape};
pub use world::{MOST_DROPLETS, Pour, RECORDS, Settings, Source, World, fits_in_memory};

pub type Mat4 = [[f32; 4]; 4];
pub type V3 = [f32; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn scaled(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub(crate) fn lerp(a: V3, b: V3, t: f32) -> V3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
/// A point moved by a row-major matrix (translation in the last column).
pub fn transform(m: &Mat4, p: V3) -> V3 {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}
/// A grid cell, packed into one number that sorts the cells in a fixed order.
pub(crate) fn pack(c: [i32; 3]) -> u64 {
    let part = |v: i32| (v.clamp(-(1 << 20), (1 << 20) - 1) + (1 << 20)) as u64;
    (part(c[0]) << 42) | (part(c[1]) << 21) | part(c[2])
}
pub(crate) fn cell_of(p: V3, cell: f32) -> [i32; 3] {
    p.map(|v| (v / cell).floor() as i32)
}
/// A small seeded random stream (splitmix64), giving numbers from 0 to 1.
pub(crate) struct Random(u64);
impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}
