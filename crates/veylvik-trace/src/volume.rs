//! Volumes (smoke, mist, haze) as both renderers read them: one medium in eight vec4s for the shared `volume.wgsl`, which says what the medium is at any point.
use crate::scene::Mat4;

/// How many vec4s one medium takes (MEDIUM_VEC4S in the WGSL).
pub const MEDIUM_VEC4S: usize = 14;
/// How many lattice points the noise's table holds along each side (it repeats after so
/// many cells of any one layer; each layer and seed reads it from another place).
pub const NOISE_SIDE: u32 = 256;
/// The noise's random value at lattice point `c` of the table (0 to 255 each way), as
/// the texture holds it (eight bits): the shared WGSL's `medium_noise` blends these, and
/// veylvik-scene's twin of it works the same values out.
pub fn noise_lattice_value(c: [u32; 3]) -> u8 {
    let mut h = c[0].wrapping_mul(73856093)
        ^ c[1].wrapping_mul(19349663)
        ^ c[2].wrapping_mul(83492791)
        ^ 0x2545_f491u32.wrapping_mul(2654435761);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    (h >> 24) as u8
}
/// The noise's table on the card: a repeating 3D texture of random values the card
/// blends itself, so a layer of noise costs one read instead of eight hashes. Each
/// renderer binds it with its sampler for the shared WGSL's `medium_lattice`.
pub struct NoiseLattice {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}
impl NoiseLattice {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let n = NOISE_SIDE;
        let size = wgpu::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: n,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("volume noise"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut values = Vec::with_capacity((n * n * n) as usize);
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    values.push(noise_lattice_value([x, y, z]));
                }
            }
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &values,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n),
                rows_per_image: Some(n),
            },
            size,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("volume noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        Self {
            view: texture.create_view(&Default::default()),
            sampler,
        }
    }
}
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
    /// How far slow noise pushes its outline in and out (0 to 1).
    pub ragged: f32,
    /// The share of its shape, from the middle out, that is empty (0 to 0.95).
    pub hollow: f32,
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
                self.ragged.clamp(0.0, 1.0),
                self.hollow.clamp(0.0, 0.95),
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
