//! Volumes (smoke, mist, haze) as both renderers read them: one medium in eight vec4s for the shared `volume.wgsl`, which says what the medium is at any point.
use crate::scene::Mat4;

/// How many vec4s one medium takes (MEDIUM_VEC4S in the WGSL).
pub const MEDIUM_VEC4S: usize = 14;
/// The shared WGSL: a medium's density, edges, noise and phase function (no bindings).
pub const VOLUME_WGSL: &str = include_str!("volume.wgsl");
/// What a volume fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Sphere,
    /// Lying on the bottom of the box (+y is down), thinning upwards.
    Ground,
}
/// Where a medium's baked densities are in a renderer's grid: the slab's first voxel
/// along z and its voxels along x, y and z (at most 1023 each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slab {
    pub z: u32,
    pub cells: [u32; 3],
}
/// A medium filling a box placed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    /// Box frame to world (row-major); the box spans minus to plus half of `size`.
    pub world: Mat4,
    pub size: [f32; 3],
    pub shape: Shape,
    /// Extinction per world unit.
    pub sigma: f32,
    /// The share of what it stops that it absorbs rather than scatters.
    pub absorption: f32,
    /// The scattering's forward lean (Henyey-Greenstein g).
    pub forward: f32,
    pub softness: f32,
    pub colour: [f32; 3],
    pub noise: f32,
    pub noise_size: f32,
    pub detail: f32,
    pub seed: u32,
    pub drift: [f32; 3],
    /// Light it gives off: per world unit at its density, in proportion to how dense it is
    /// (0: none); its colour where thin and where densest.
    pub glow: f32,
    pub glow_colour: [f32; 3],
    pub core_colour: [f32; 3],
    /// How far its noise is drawn out into filaments and sheets (0 to 1).
    pub wisps: f32,
    /// How far its noise turns about its own y axis at its middle (radians), and how fast
    /// that falls away towards its rim (1: evenly; more: only near the middle).
    pub swirl: f32,
    pub swirl_falloff: f32,
    /// The colour its glow takes at its very heart.
    pub heart_colour: [f32; 3],
    /// Its densities come from a file's grid: its glow is coloured by how dense it is,
    /// not by how far in it is.
    pub from_file: bool,
    /// How strongly finer noise breaks it up where the camera is near (0 to 1).
    pub fine: f32,
    /// Glow is its brightness where thick (light given off follows its density).
    pub glow_by_thickness: bool,
    /// The share of its room its noise leaves gas in (1: all).
    pub coverage: f32,
    /// How brightly it glows its own colours where the scene's lights reach it.
    pub lit_glow: f32,
    /// How far a slow noise turns its glow's hues from place to place (0 to 1).
    pub hue_spread: f32,
    /// Spiral arms gathering its gas in its own x-z plane (0: none), their pitch
    /// (degrees), width (share of the room between arms) and the gas between them.
    pub arms: u32,
    pub arm_pitch: f32,
    pub arm_width: f32,
    pub between_arms: f32,
    /// Its slab in the renderer's baked grid of densities (see `medium_field` in the
    /// WGSL), or None when its density is worked out at each point.
    pub field: Option<Slab>,
}
impl Medium {
    /// The vec4s `medium_of` reads, or None when its placing cannot be undone (flat).
    pub fn packed(&self) -> Option<[[f32; 4]; MEDIUM_VEC4S]> {
        let to_box = crate::scene::affine_inverse(&self.world)?;
        let shape = match self.shape {
            Shape::Box => 0.0,
            Shape::Sphere => 1.0,
            Shape::Ground => 2.0,
        };
        let [x, y, z] = self.size.map(|s| s.max(1e-3) * 0.5);
        let [r, g, b] = self.colour;
        let [dx, dy, dz] = self.drift;
        Some([
            to_box[0],
            to_box[1],
            to_box[2],
            [x, y, z, shape],
            [
                self.sigma.max(0.0),
                self.absorption.clamp(0.0, 1.0),
                self.forward.clamp(-0.95, 0.95),
                self.softness.clamp(0.0, 1.0),
            ],
            [r, g, b, self.noise.clamp(0.0, 1.0)],
            [
                self.noise_size.max(1e-3),
                self.detail.clamp(1.0, 6.0),
                f32::from_bits(self.seed),
                f32::from_bits(self.field.map_or(0, |s| {
                    let [x, y, z] = s.cells.map(|c| c.min(1023));
                    x | y << 10 | z << 20
                })),
            ],
            [dx, dy, dz, self.field.map_or(-1.0, |s| s.z as f32)],
            [
                self.glow_colour[0],
                self.glow_colour[1],
                self.glow_colour[2],
                self.glow.max(0.0),
            ],
            [
                self.core_colour[0],
                self.core_colour[1],
                self.core_colour[2],
                self.wisps.clamp(0.0, 1.0),
            ],
            [
                self.swirl,
                self.swirl_falloff.clamp(0.05, 16.0),
                // Flags: 1 a file's grid, 2 glow by thickness.
                f32::from(u8::from(self.from_file) | u8::from(self.glow_by_thickness) << 1),
                self.fine.clamp(0.0, 1.0),
            ],
            [
                self.heart_colour[0],
                self.heart_colour[1],
                self.heart_colour[2],
                self.coverage.clamp(0.0, 1.0),
            ],
            [
                self.lit_glow.max(0.0),
                self.hue_spread.clamp(0.0, 1.0),
                0.0,
                0.0,
            ],
            [
                self.arms.min(8) as f32,
                // How fast the arms turn with the log of the radius.
                1.0 / self.arm_pitch.clamp(3.0, 80.0).to_radians().tan(),
                self.arm_width.clamp(0.05, 1.0),
                self.between_arms.clamp(0.0, 1.0),
            ],
        ])
    }
}
