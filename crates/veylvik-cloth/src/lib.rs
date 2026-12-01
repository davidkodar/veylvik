//! Cloth: sheets of points held together by their threads, pulled by gravity and blown by wind, kept off solids, a floor and themselves, recorded sixty times a second so any moment can be asked for again.
//!
//! Space is the scene's: x right, y down, z towards the viewer, in pixels. Everything is
//! computed on the CPU in a fixed order, so the same setup always gives the same motion.
mod collide;
mod recording;
mod world;
pub use collide::{Collider, ColliderShape, Obstacles};
pub use recording::Recording;
pub use world::{MOST_VERTICES, RECORDS, Settings, Sheet, World, fits_in_memory};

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
pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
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
/// Smooth noise from 0 to 1 over space, a lattice of seeded values eased between.
pub(crate) fn noise(p: V3, seed: u32) -> f32 {
    let cell = p.map(f32::floor);
    let f: V3 = std::array::from_fn(|k| p[k] - cell[k]);
    let ease = f.map(|t| t * t * (3.0 - 2.0 * t));
    let corner = |dx: i32, dy: i32, dz: i32| {
        let mut h = (cell[0] as i32).wrapping_add(dx) as u32;
        h = h.wrapping_mul(0x8da6_b343)
            ^ ((cell[1] as i32).wrapping_add(dy) as u32).wrapping_mul(0xd816_3841);
        h ^= ((cell[2] as i32).wrapping_add(dz) as u32).wrapping_mul(0xcb1a_b31f)
            ^ seed.wrapping_mul(0x9e37_79b9);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297a_2d39);
        h ^= h >> 15;
        (h >> 8) as f32 / (1u32 << 24) as f32
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x0 = mix(
        mix(corner(0, 0, 0), corner(1, 0, 0), ease[0]),
        mix(corner(0, 1, 0), corner(1, 1, 0), ease[0]),
        ease[1],
    );
    let x1 = mix(
        mix(corner(0, 0, 1), corner(1, 0, 1), ease[0]),
        mix(corner(0, 1, 1), corner(1, 1, 1), ease[0]),
        ease[1],
    );
    mix(x0, x1, ease[2])
}
