// ---- diffraction spikes (in the particle module: its output adds light atomically) ----
// values = (threshold, length in pixels, intensity, angle in radians),
// extra = (rays, secondary pair's strength, fringe). The picture comes in as `second`.

// Each star adds its rays: found at its brightest pixel (brighter than its eight
// neighbours), with its whole light (its 3 x 3 pixels less the light round it) and its
// light-weighted middle, so a star sliding across the pixels keeps the same rays in the
// same place instead of flickering as one pixel or another crosses the threshold. The
// rays fade in softly as a star's whole light rises from the threshold to twice it.
fn spikes_at(q: vec2<i32>, size: vec2<i32>) -> vec3<f32> {
    let c = clamp(q, vec2<i32>(0), size - vec2<i32>(1));
    return max(second[u32(c.y * size.x + c.x)].rgb, vec3<f32>(0.0));
}
fn spikes_luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
@compute @workgroup_size(8, 8)
fn spikes_scatter(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = vec2<i32>(p.size_op.xy);
    let at = vec2<i32>(gid.xy);
    if at.x >= size.x || at.y >= size.y { return; }
    let own = spikes_luma(spikes_at(at, size));
    if own <= 0.0 { return; }
    // Only a star's brightest pixel (ties go to the first in reading order).
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if dx == 0 && dy == 0 { continue; }
            let other = spikes_luma(spikes_at(at + vec2<i32>(dx, dy), size));
            if other > own || (other == own && (dy < 0 || (dy == 0 && dx < 0))) { return; }
        }
    }
    // The light round it: the ring of pixels two away.
    var ring = vec3<f32>(0.0);
    for (var k = -2; k <= 2; k++) {
        ring += spikes_at(at + vec2<i32>(k, -2), size) + spikes_at(at + vec2<i32>(k, 2), size);
    }
    for (var k = -1; k <= 1; k++) {
        ring += spikes_at(at + vec2<i32>(-2, k), size) + spikes_at(at + vec2<i32>(2, k), size);
    }
    let around = ring / 16.0;
    var light = vec3<f32>(0.0);
    var middle = vec2<f32>(0.0);
    var weight = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let c = max(spikes_at(at + vec2<i32>(dx, dy), size) - around, vec3<f32>(0.0));
            light += c;
            let w = spikes_luma(c);
            middle += vec2<f32>(f32(dx), f32(dy)) * w;
            weight += w;
        }
    }
    let threshold = max(p.values.x, 1e-4);
    let whole = spikes_luma(light);
    light *= smoothstep(threshold, 2.0 * threshold, whole);
    if whole <= 0.0 || max(light.r, max(light.g, light.b)) <= 0.0 { return; }
    let length = max(p.values.y, 1.0);
    let steps = i32(min(length, 2048.0));
    let rays = i32(clamp(p.extra.x, 2.0, 16.0));
    let centre = vec2<f32>(at) + vec2<f32>(0.5) + middle / max(weight, 1e-6);
    for (var r = 0; r < rays + 2; r++) {
        var strength = 1.0;
        var angle = p.values.w + 6.2831853 * f32(r) / f32(rays);
        // The fainter pair across the first ray.
        if r >= rays {
            strength = p.extra.y;
            angle = p.values.w + 1.5707963 + 3.1415927 * f32(r - rays);
        }
        if strength <= 0.0 { continue; }
        let dir = vec2<f32>(cos(angle), sin(angle));
        for (var s = 1; s <= steps; s++) {
            let t = f32(s) / length;
            // Bright by the light, fading out along the ray; the near part strongest.
            let fall = (1.0 - t) * (1.0 - t) * (1.0 - t) / (1.0 + 12.0 * t);
            // Bluish near the light, reddish far out, by the fringe.
            let tint = mix(vec3<f32>(1.0), vec3<f32>(0.55 + 0.9 * t, 1.0, 1.45 - 0.9 * t), p.extra.z);
            let amount = light * tint * (p.values.z * strength * fall * 0.25);
            // Split between the four pixels the point falls between.
            let q = centre + dir * f32(s) - vec2<f32>(0.5);
            let base = vec2<i32>(floor(q));
            let f = q - floor(q);
            add_light(base, vec4<f32>(amount * (1.0 - f.x) * (1.0 - f.y), 0.0));
            add_light(base + vec2<i32>(1, 0), vec4<f32>(amount * f.x * (1.0 - f.y), 0.0));
            add_light(base + vec2<i32>(0, 1), vec4<f32>(amount * (1.0 - f.x) * f.y, 0.0));
            add_light(base + vec2<i32>(1, 1), vec4<f32>(amount * f.x * f.y, 0.0));
        }
    }
}
// The picture (`second`) with the rays (`first`, the summed light) added; alpha is kept.
@compute @workgroup_size(8, 8)
fn spikes_resolve(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= p.size_op.x || gid.y >= p.size_op.y { return; }
    let i = gid.y * p.size_op.x + gid.x;
    let rays = vec4<f32>(first[i]) / SCALE;
    let c = second[i];
    store(i, vec4<f32>(c.rgb + rays.rgb, c.a));
}
