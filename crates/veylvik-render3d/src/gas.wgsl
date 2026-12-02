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
@group(0) @binding(4) var noise_table: texture_3d<f32>;
@group(0) @binding(5) var noise_filter: sampler;
fn medium_lattice(at: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_table, noise_filter, at, 0.0).x;
}

fn medium_field(m: Medium, q: vec3<f32>) -> f32 {
    return medium_grid(field_grid, m, q);
}
fn gas_medium(k: u32) -> Medium {
    let b = MEDIUM_VEC4S * k;
    // Read from the baked grid (the dimming of particles is soft) in every render.
    return medium_of(media[b], media[b + 1u], media[b + 2u], media[b + 3u], media[b + 4u], media[b + 5u], media[b + 6u], media[b + 7u], media[b + 8u], media[b + 9u], media[b + 10u], media[b + 11u], media[b + 12u], media[b + 13u]);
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
    // Its blocks are two pixels across.
    medium_eye = o;
    medium_pixel = 2.0 / f;
    let count = u32(gas.counts.x);
    // Where along the ray each medium is, and its own step there: its stretch over as many
    // steps as the gas it may hold needs (as the volume pass steps), so a thin dust cloud
    // inside a wide faint haze is followed closely instead of falling between samples (which
    // made stars behind it blink from frame to frame).
    var spans: array<vec2<f32>, 64>;
    var strides: array<f32, 64>;
    var start = 1.0e9;
    var end = 0.0;
    for (var k = 0u; k < count; k++) {
        let m = gas_medium(k);
        var span = medium_span(m, o, d);
        span.x = max(span.x, 0.0);
        if m.sigma <= 0.0 { span = vec2<f32>(1.0, 0.0); }
        spans[k] = span;
        let thickest = medium_most(m) * max(span.y - span.x, 0.0);
        strides[k] = max(span.y - span.x, 0.0) / max(gas.counts.y * clamp(thickest / 3.0, 0.05, 1.0), 16.0);
        if span.y > span.x {
            start = min(start, span.x);
            end = max(end, span.y);
        }
    }
    if end <= start {
        along[index] = vec4<f32>(0.0);
        return;
    }
    // Twice along the same steps: the whole depth first, then where half of it is reached.
    var depth = 0.0;
    var first = -1.0;
    var last = start;
    var middle = start;
    for (var pass_ = 0u; pass_ < 2u; pass_++) {
        var t = start;
        var running = 0.0;
        for (var s = 0u; s < 1024u; s++) {
            if t >= end { break; }
            var step = 1.0e30;
            var next = end;
            for (var k = 0u; k < count; k++) {
                let span = spans[k];
                if span.y <= span.x { continue; }
                if span.x <= t && t < span.y { step = min(step, strides[k]); next = min(next, span.y); }
                else if span.x > t { next = min(next, span.x); }
            }
            if step >= 1.0e30 { t = next; continue; }
            step = min(step, 0.08 * t + 1.0);
            step = min(step, max(next - t, 1e-3));
            let q = o + d * (t + 0.5 * step);
            medium_along = step;
            var sigma = 0.0;
            for (var k = 0u; k < count; k++) { sigma += medium_density(gas_medium(k), q); }
            if pass_ == 0u {
                if sigma > 0.0 {
                    if first < 0.0 { first = t; }
                    last = t + step;
                }
                depth += sigma * step;
            } else {
                let before = running;
                running += sigma * step;
                if running >= 0.5 * depth {
                    let part = clamp((0.5 * depth - before) / max(running - before, 1e-9), 0.0, 1.0);
                    middle = t + step * part;
                    break;
                }
            }
            t += step;
        }
        if pass_ == 0u && (depth <= 1e-5 || first < 0.0) {
            along[index] = vec4<f32>(0.0);
            return;
        }
    }
    along[index] = vec4<f32>(first * ahead, middle * ahead, last * ahead, depth);
}
