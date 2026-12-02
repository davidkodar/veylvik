// How much gas lies along the camera's rays, for particles in the scene: per 2 x 2 block of
// pixels (from vec4 lens.w of the buffer, rows of width / 2 rounded up)
// the camera distances (as particles measure them: straight ahead, not along the ray) where
// the gas begins, where half its optical depth lies and where it ends, and that whole
// optical depth (0: none). A particle at distance a is dimmed by exp(-depth x share), the
// share rising evenly from nought at the start to a half at the middle and one at the end.
// Appended to the shared volume.wgsl.
struct Gas {
    // Camera to world, as rows.
    camera: mat3x4<f32>,
    // focal length in pixels, width, height, where the blocks start (in vec4s)
    lens: vec4<f32>,
    // volumes, steps along each ray, 1 for the viewer's quick look (the baked grid)
    counts: vec4<f32>,
}
@group(0) @binding(0) var<uniform> gas: Gas;
@group(0) @binding(1) var<storage, read> media: array<vec4<f32>>;
@group(0) @binding(2) var field_grid: texture_3d<f32>;
@group(0) @binding(3) var<storage, read_write> along: array<vec4<f32>>;

fn medium_field(m: Medium, q: vec3<f32>) -> f32 {
    return medium_grid(field_grid, m, q);
}
fn gas_medium(k: u32) -> Medium {
    let b = MEDIUM_VEC4S * k;
    var m = medium_of(media[b], media[b + 1u], media[b + 2u], media[b + 3u], media[b + 4u], media[b + 5u], media[b + 6u], media[b + 7u], media[b + 8u], media[b + 9u], media[b + 10u], media[b + 11u]);
    // Outside the quick look the noise is worked out where it is read.
    if gas.counts.z < 0.5 { m.field = -1.0; }
    return m;
}
@compute @workgroup_size(8, 8)
fn gas_along_rays(@builtin(global_invocation_id) gid: vec3<u32>) {
    let w = (u32(gas.lens.y) + 1u) / 2u; let h = (u32(gas.lens.z) + 1u) / 2u;
    if gid.x >= w || gid.y >= h { return; }
    let index = u32(gas.lens.w) + gid.y * w + gid.x;
    let f = gas.lens.x;
    // Through the block's middle.
    let ray = normalize(vec3<f32>((f32(gid.x) * 2.0 + 1.0 - gas.lens.y * 0.5) / f, (f32(gid.y) * 2.0 + 1.0 - gas.lens.z * 0.5) / f, -1.0));
    // Distance along the ray to distance straight ahead.
    let ahead = -ray.z;
    let o = vec4<f32>(0.0, 0.0, 0.0, 1.0) * gas.camera;
    let d = normalize(vec4<f32>(ray, 0.0) * gas.camera);
    let count = u32(gas.counts.x);
    var start = 1.0e9;
    var end = 0.0;
    for (var k = 0u; k < count; k++) {
        let span = medium_span(gas_medium(k), o, d);
        if span.y > span.x {
            start = min(start, max(span.x, 0.0));
            end = max(end, span.y);
        }
    }
    if end <= start {
        along[index] = vec4<f32>(0.0);
        return;
    }
    let steps = u32(gas.counts.y);
    let step = (end - start) / f32(steps);
    // The optical depth step by step, kept to find where its half lies.
    var depth = 0.0;
    var first = -1.0;
    var last = start;
    var sums: array<f32, 64>;
    for (var s = 0u; s < steps; s++) {
        let q = o + d * (start + step * (f32(s) + 0.5));
        var sigma = 0.0;
        for (var k = 0u; k < count; k++) { sigma += medium_density(gas_medium(k), q); }
        if sigma > 0.0 {
            if first < 0.0 { first = start + step * f32(s); }
            last = start + step * f32(s + 1u);
        }
        depth += sigma * step;
        sums[s] = depth;
    }
    if depth <= 1e-5 || first < 0.0 {
        along[index] = vec4<f32>(0.0);
        return;
    }
    var middle = first;
    for (var s = 0u; s < steps; s++) {
        if sums[s] >= 0.5 * depth {
            // Between this step's start and end, by how far its share reaches.
            let before = select(0.0, sums[max(s, 1u) - 1u], s > 0u);
            let part = clamp((0.5 * depth - before) / max(sums[s] - before, 1e-9), 0.0, 1.0);
            middle = start + step * (f32(s) + part);
            break;
        }
    }
    along[index] = vec4<f32>(first * ahead, middle * ahead, last * ahead, depth);
}
