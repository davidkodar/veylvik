//! Path tracing for Veylvik's 3D scenes: each mesh gets a bounding volume hierarchy built once on the CPU, a small top level over the placed objects is built each frame, and both are walked on the GPU in compute shaders, so it runs on any Vulkan device with no ray-tracing hardware or experimental API.
pub mod bvh;
mod denoise;
pub mod gpu;
pub mod passes;
pub mod scene;
pub mod volume;
pub use bvh::{Bvh, Hit, Node};
pub use gpu::{
    Environment, Gather, Job, Light, Look, Settings, SplatBuffers, Texture, Tracer, View,
};
pub use passes::{Moved, Pass, PassJob};
pub use scene::{
    CARD, CATCHER, CUT, GLASS, Instance, MeshTree, Packed, Placed, Projection, SPLATS, STRAIGHT,
    SplatColour, Surface, UNLIT, pack,
};
pub use volume::{
    MEDIUM_VEC4S, Medium, NOISE_SIDE, NoiseLattice, Shape as VolumeShape, Slab, VOLUME_WGSL,
    noise_lattice_value,
};
