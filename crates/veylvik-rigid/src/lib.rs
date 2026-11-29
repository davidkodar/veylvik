//! Rigid bodies: a closed mesh broken into closed pieces (Voronoi cells with capped cuts), and a deterministic simulation of solids that fall, collide, slide and come to rest, recorded so any moment can be asked for again.
//!
//! Space is the scene's: x right, y down, z towards the viewer, in pixels. Everything is
//! computed on the CPU in a fixed order, so the same setup always gives the same motion.
mod body;
mod contact;
mod fracture;
mod recording;
mod shape;
mod world;
pub use fracture::{Cut, MAX_PIECES, fracture};
pub use recording::Recording;
pub use shape::{Proxy, proxy};
pub use world::{Collider, ColliderShape, Settings, Start, World};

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
pub(crate) fn normalised(a: V3) -> V3 {
    scaled(a, 1.0 / length(a).max(1e-20))
}
/// A point moved by a row-major matrix (translation in the last column).
pub fn transform(m: &Mat4, p: V3) -> V3 {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}
/// A 3x3 matrix times a vector.
pub(crate) fn apply(m: &[[f32; 3]; 3], v: V3) -> V3 {
    std::array::from_fn(|r| dot(m[r], v))
}
/// Rotation matrix of a unit quaternion [x, y, z, w].
pub(crate) fn rotation(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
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
