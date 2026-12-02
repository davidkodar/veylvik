// Bakes one medium's density share into its slab of the shared grid (volume.wgsl's
// `medium_shape`, at the middle of each voxel): worked out once when its shape, noise or
// drift changes instead of at every step of every ray, for the viewer's quick look.
struct Bake {
    // The medium's number in `media` (its slab and voxels are in it).
    medium: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}
@group(0) @binding(0) var<uniform> bake: Bake;
@group(0) @binding(1) var<storage, read> media: array<vec4<f32>>;
@group(0) @binding(2) var grid: texture_storage_3d<r32float, write>;
@group(0) @binding(3) var noise_table: texture_3d<f32>;
@group(0) @binding(4) var noise_filter: sampler;
fn medium_lattice(at: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_table, noise_filter, at, 0.0).x;
}

// Never called while baking: the medium is worked out, not read back.
fn medium_field(m: Medium, q: vec3<f32>) -> f32 {
    return 0.0;
}
@compute @workgroup_size(4, 4, 4)
fn bake_medium(@builtin(global_invocation_id) gid: vec3<u32>) {
    let b = MEDIUM_VEC4S * bake.medium;
    let m = medium_of(media[b], media[b + 1u], media[b + 2u], media[b + 3u], media[b + 4u], media[b + 5u], media[b + 6u], media[b + 7u], media[b + 8u], media[b + 9u], media[b + 10u], media[b + 11u], media[b + 12u], media[b + 13u]);
    if any(gid >= m.cells) { return; }
    let q = ((vec3<f32>(gid) + vec3<f32>(0.5)) / vec3<f32>(m.cells) * 2.0 - vec3<f32>(1.0)) * m.half;
    textureStore(grid, vec3<u32>(gid.x, gid.y, u32(m.field) + gid.z), vec4<f32>(medium_shape(m, q), 0.0, 0.0, 0.0));
}
