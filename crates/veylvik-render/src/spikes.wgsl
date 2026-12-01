// ---- diffraction spikes (in the particle module: its output adds light atomically) ----
// values = (threshold, length in pixels, intensity, angle in radians),
// extra = (rays, secondary pair's strength, fringe). The picture comes in as `second`.

// Each bright 2 x 2 block of the picture adds its rays: the light above the threshold,
// spread along each ray and fading out, split between the pixels it falls between.
@compute @workgroup_size(8, 8)
fn spikes_scatter(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = vec2<i32>(p.size_op.xy);
    let at = vec2<i32>(gid.xy) * 2;
    if at.x >= size.x || at.y >= size.y { return; }
    var light = vec3<f32>(0.0);
    for (var dy = 0; dy < 2; dy++) {
        for (var dx = 0; dx < 2; dx++) {
            let q = at + vec2<i32>(dx, dy);
            if q.x < size.x && q.y < size.y {
                light += max(second[u32(q.y * size.x + q.x)].rgb - vec3<f32>(p.values.x), vec3<f32>(0.0));
            }
        }
    }
    if max(light.r, max(light.g, light.b)) <= 0.0 { return; }
    let length = max(p.values.y, 1.0);
    let steps = i32(min(length, 2048.0));
    let rays = i32(clamp(p.extra.x, 2.0, 16.0));
    let centre = vec2<f32>(at) + vec2<f32>(1.0);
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
