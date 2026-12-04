// Volumes in the interactive renderer: each pixel's camera ray steps through the scene's
// media up to the nearest solid, adding the light they scatter towards the camera (every
// light, shaded by its shadow map and dimmed on its way through the media, and the
// environment's average light) and dimming what lies behind. Appended to scene.wgsl (its
// lights, shadow maps and environment), the shared volume.wgsl and the environment code.
struct Fog {
    // Camera to world, as rows.
    camera: mat3x4<f32>,
    // focal length in pixels, width, height, the depth's constant (distance = it / depth)
    lens: vec4<f32>,
    // volumes, lights, environment strength, steps along each ray
    counts: vec4<f32>,
    // 1: what the camera sees is read from the baked grid too (the viewer's quick look);
    // 0: worked out in full (the light's way through the gas always reads the grid);
    // 1: the light grid holds how much gas lies towards the lights (see `light_cells`)
    modes: vec4<f32>,
}
@group(1) @binding(0) var<uniform> fog: Fog;
@group(1) @binding(1) var fog_resolved: texture_2d<f32>;
@group(1) @binding(2) var fog_depth: texture_depth_multisampled_2d;
@group(1) @binding(3) var fogged: texture_storage_2d<rgba16float, write>;
@group(1) @binding(4) var<storage, read> media: array<vec4<f32>>;
@group(1) @binding(5) var field_grid: texture_3d<f32>;
@group(1) @binding(10) var noise_table: texture_3d<f32>;
@group(1) @binding(11) var noise_filter: sampler;
fn medium_lattice(at: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_table, noise_filter, at, 0.0).x;
}

// A medium's baked density (volume.wgsl's `medium_grid` over this pass's grid).
fn medium_field(m: Medium, q: vec3<f32>) -> f32 {
    return medium_grid(field_grid, m, q);
}

// A medium as the light's way through the gas reads it: from its baked grid when it has
// one. Shadows inside gas are soft, so its coarse shape shades as its full detail would,
// at a fraction of the cost (tracing every light through the full noise every few steps
// was four fifths of a frame).
fn medium_at(k: u32) -> Medium {
    let b = MEDIUM_VEC4S * k;
    return medium_of(media[b], media[b + 1u], media[b + 2u], media[b + 3u], media[b + 4u], media[b + 5u], media[b + 6u], media[b + 7u], media[b + 8u], media[b + 9u], media[b + 10u], media[b + 11u], media[b + 12u], media[b + 13u]);
}
// ---- The light grid: for each volume, a coarse grid of cells each holding how much gas
// lies between it and the sky above (the environment's light) and each of the first
// three lights (optical depths), worked out once a frame by `light_cells`. The camera's
// steps read it instead of tracing every light through the gas again: light in gas
// changes smoothly, and this costs the same however many pixels there are.
const LIGHT_SLAB_VEC4S: u32 = 8u;
const LIGHTS_IN_GRID: u32 = 3u;
@group(1) @binding(12) var light_cells_out: texture_storage_3d<rgba32float, write>;
@group(1) @binding(13) var light_cells_in: texture_3d<f32>;
// For each volume: world to its box (3 rows), its box to world (3 rows), its slab (first
// cell along z, cells along x, y and z) and half its box with its volume.
@group(1) @binding(14) var<storage, read> light_slabs: array<vec4<f32>>;
@compute @workgroup_size(4, 4, 4)
fn light_cells(@builtin(global_invocation_id) gid: vec3<u32>) {
    let count = u32(fog.counts.x);
    for (var k = 0u; k < count; k++) {
        let b = LIGHT_SLAB_VEC4S * k;
        let slab = light_slabs[b + 6u];
        let z0 = u32(slab.x);
        let cells = vec3<u32>(u32(slab.y), u32(slab.z), u32(slab.w));
        if gid.z < z0 || gid.z >= z0 + cells.z { continue; }
        let local = vec3<u32>(gid.x, gid.y, gid.z - z0);
        if any(local >= cells) { return; }
        let half = light_slabs[b + 7u].xyz;
        let lq = vec4<f32>(((vec3<f32>(local) + vec3<f32>(0.5)) / vec3<f32>(cells) * 2.0 - vec3<f32>(1.0)) * half, 1.0);
        let p = vec3<f32>(dot(light_slabs[b + 3u], lq), dot(light_slabs[b + 4u], lq), dot(light_slabs[b + 5u], lq));
        var depths = vec4<f32>(through_media(p, vec3<f32>(0.0, -1.0, 0.0), 1.0e9, 0.5), 0.0, 0.0, 0.0);
        for (var i = 0u; i < min(u32(fog.counts.y), LIGHTS_IN_GRID); i++) {
            let a = arriving(lights[i], p);
            if dot(a.light, a.light) <= 0.0 { continue; }
            depths[i + 1u] = through_media(p, a.toward, a.far, 0.5);
        }
        textureStore(light_cells_out, gid, depths);
        return;
    }
}
// The optical depths towards the sky and the first three lights at world point `q`, from
// the finest volume's light grid holding it; x below 0 when none holds it.
fn light_depths(q: vec3<f32>) -> vec4<f32> {
    let count = u32(fog.counts.x);
    var best = -1;
    var least = 1.0e38;
    var at = vec3<f32>(0.0);
    for (var k = 0u; k < count; k++) {
        let b = LIGHT_SLAB_VEC4S * k;
        let q4 = vec4<f32>(q, 1.0);
        let lq = vec3<f32>(dot(light_slabs[b], q4), dot(light_slabs[b + 1u], q4), dot(light_slabs[b + 2u], q4));
        let half = light_slabs[b + 7u];
        if all(abs(lq) <= half.xyz) && half.w < least {
            least = half.w;
            best = i32(k);
            at = lq;
        }
    }
    if best < 0 { return vec4<f32>(-1.0); }
    let b = LIGHT_SLAB_VEC4S * u32(best);
    let slab = light_slabs[b + 6u];
    let cells = vec3<u32>(u32(slab.y), u32(slab.z), u32(slab.w));
    let n = vec3<f32>(cells);
    let g = clamp((at / light_slabs[b + 7u].xyz * 0.5 + vec3<f32>(0.5)) * n - vec3<f32>(0.5), vec3<f32>(0.0), n - vec3<f32>(1.0));
    let a = vec3<u32>(floor(g));
    let c = min(a + vec3<u32>(1u), cells - vec3<u32>(1u));
    let f = g - floor(g);
    let z0 = u32(slab.x);
    let x0 = mix(mix(textureLoad(light_cells_in, vec3<u32>(a.x, a.y, z0 + a.z), 0), textureLoad(light_cells_in, vec3<u32>(c.x, a.y, z0 + a.z), 0), f.x),
                 mix(textureLoad(light_cells_in, vec3<u32>(a.x, c.y, z0 + a.z), 0), textureLoad(light_cells_in, vec3<u32>(c.x, c.y, z0 + a.z), 0), f.x), f.y);
    let x1 = mix(mix(textureLoad(light_cells_in, vec3<u32>(a.x, a.y, z0 + c.z), 0), textureLoad(light_cells_in, vec3<u32>(c.x, a.y, z0 + c.z), 0), f.x),
                 mix(textureLoad(light_cells_in, vec3<u32>(a.x, c.y, z0 + c.z), 0), textureLoad(light_cells_in, vec3<u32>(c.x, c.y, z0 + c.z), 0), f.x), f.y);
    return mix(x0, x1, f.z);
}
// A medium as the camera sees it: its full noise in output renders, the grid in the
// viewer's quick look (a file's grid is its gas either way).
fn medium_seen(k: u32) -> Medium {
    var m = medium_at(k);
    if fog.modes.x < 0.5 && m.from_file < 0.5 { m.field = -1.0; }
    return m;
}
// The light reaching `p` from light `i` as irradiance on a surface facing it (its colour
// times pi, as surfaces are lit), and the way to it; w is how far it is.
struct Arriving { light: vec3<f32>, toward: vec3<f32>, far: f32 }
fn arriving(light: Light, p: vec3<f32>) -> Arriving {
    var l = -light.direction.xyz;
    var e = light.colour.rgb * 3.14159265;
    var far = 1.0e9;
    if light.position.w > 2.5 {
        let to = light.position.xyz - p;
        let d2 = max(dot(to, to), 1.0);
        far = sqrt(d2);
        l = to / far;
        let front = max(dot(-l, light.direction.xyz), 0.0);
        e = light.colour.rgb * 4.0 * length(light.right.xyz) * length(light.up.xyz) * front / d2;
    } else if light.position.w < 1.5 {
        let to = light.position.xyz - p;
        let d2 = max(dot(to, to), 1.0);
        far = sqrt(d2);
        l = to / far;
        e *= 1.0e6 / d2;
        if light.position.w > 0.5 {
            e *= smoothstep(light.direction.w, light.colour.w, dot(-l, light.direction.xyz));
        }
    }
    return Arriving(e, l, far);
}
// How much medium lies from `p` along `l` (up to `far`), as optical depth: a few steps.
fn through_media(p: vec3<f32>, l: vec3<f32>, far: f32, jitter: f32) -> f32 {
    let count = u32(fog.counts.x);
    var reach = 0.0;
    for (var k = 0u; k < count; k++) {
        let span = medium_span(medium_at(k), p, l);
        if span.y > span.x { reach = max(reach, min(span.y, far)); }
    }
    if reach <= 0.0 { return 0.0; }
    let steps = 6u;
    let step = reach / f32(steps);
    // Its steps are coarse: the finer layers it cannot follow are left out along it, and
    // the camera ray's own step is put back after.
    let along = medium_along;
    medium_along = max(along, step);
    var depth = 0.0;
    for (var s = 0u; s < steps; s++) {
        let q = p + l * (step * (f32(s) + jitter));
        for (var k = 0u; k < count; k++) {
            depth += medium_density(medium_at(k), q);
        }
    }
    medium_along = along;
    return depth * step;
}
// Light scattered once and, approximately, many times (Wrenninge's octaves, as real-time
// cloud renderers do): each further octave weaker, less forward and less dimmed, so thick
// media glow from within as the path tracer finds.
fn scattered_from(g: f32, travelling: vec3<f32>, onward: vec3<f32>, depth: f32) -> f32 {
    var sum = 0.0;
    var a = 1.0;
    var b = 1.0;
    var c = 1.0;
    for (var n = 0u; n < 3u; n++) {
        sum += a * medium_phase(g * c, travelling, onward) * exp(-b * depth);
        a *= 0.5;
        b *= 0.5;
        c *= 0.5;
    }
    return sum;
}
// The same for light from all around (isotropic), dimmed by the medium above.
fn scattered_around(depth: f32) -> f32 {
    return exp(-depth) + 0.5 * exp(-0.5 * depth) + 0.25 * exp(-0.25 * depth);
}
// The light the media along pixel `px`'s camera ray add (rgb) and how much of what lies
// behind them comes through (a), up to the nearest solid there.
// ---- The march in stretches: no ray is walked in one go. Each dispatch walks every ray
// at most STRETCH steps on from where the last one stopped (`ray_state`, two vec4s a ray:
// the light gathered and how much comes through, then where it is, its dense-gas step
// and whether it is done), so no thread of the card runs long: the card can only turn to
// other programs (the desktop) between groups of threads, and a ray of up to 2048 steps
// held it for tens of milliseconds. `fog.modes.w` is the stretch's number.
const STRETCH: u32 = 128u;
const STRETCHES: u32 = 16u;
@group(1) @binding(18) var<storage, read_write> ray_state: array<vec4<f32>>;
struct Marched { light: vec4<f32>, done: bool }
fn march(px: vec2<u32>, slot: u32) -> Marched {
    let stretch = u32(fog.modes.w);
    let first = stretch == 0u;
    if !first && ray_state[2u * slot + 1u].z > 0.5 {
        return Marched(vec4<f32>(0.0), false);
    }
    let p = vec2<i32>(px);
    // The camera's ray through the pixel's middle (y down, looking along -z).
    let f = fog.lens.x;
    let ray = normalize(vec3<f32>((f32(px.x) + 0.5 - fog.lens.y * 0.5) / f, (f32(px.y) + 0.5 - fog.lens.z * 0.5) / f, -1.0));
    let o = vec4<f32>(0.0, 0.0, 0.0, 1.0) * fog.camera;
    let d = normalize(vec4<f32>(ray, 0.0) * fog.camera);
    medium_eye = o;
    medium_pixel = 1.0 / f;
    // How far to the nearest solid along it.
    let z = textureLoad(fog_depth, p, 0);
    var solid = 1.0e9;
    if z > 0.0 { solid = (fog.lens.w / z) / max(-ray.z, 1e-6); }
    let count = u32(fog.counts.x);
    // Where along the ray each medium is, up to the solid.
    var spans: array<vec2<f32>, 64>;
    // Each medium's step along the ray: its stretch over as many steps as the gas it may
    // hold there needs (Steps for gas thick enough to hide what is behind it, fewer for a
    // wide faint haze, none for a volume with no density).
    var strides: array<f32, 64>;
    var start = solid;
    var end = 0.0;
    for (var k = 0u; k < count; k++) {
        let m = medium_at(k);
        var span = medium_span(m, o, d);
        span.y = min(span.y, solid);
        if m.sigma <= 0.0 { span = vec2<f32>(1.0, 0.0); }
        spans[k] = span;
        // Thin gas that only dims needs few steps; gas that glows is seen all along the
        // ray however thin it is, and too few steps through it show as grain.
        var share = clamp(medium_most(m) * max(span.y - span.x, 0.0) / 3.0, 0.05, 1.0);
        if m.glow > 0.0 || m.lit_glow > 0.0 { share = 1.0; }
        strides[k] = max(span.y - span.x, 0.0) / max(f32(fog.counts.w) * share, 16.0);
        if span.y > span.x {
            start = min(start, span.x);
            end = max(end, span.y);
        }
    }
    if end <= start {
        ray_state[2u * slot + 1u] = vec4<f32>(0.0, 0.0, 1.0, 0.0);
        return Marched(vec4<f32>(0.0, 0.0, 0.0, 1.0), true);
    }
    // The environment's average light, for light scattered in from all around.
    let strength = fog.counts.z;
    let around = (environment_layer(vec3<f32>(1.0, 0.0, 0.0), 9u) + environment_layer(vec3<f32>(-1.0, 0.0, 0.0), 9u)
        + environment_layer(vec3<f32>(0.0, 1.0, 0.0), 9u) + environment_layer(vec3<f32>(0.0, -1.0, 0.0), 9u)
        + environment_layer(vec3<f32>(0.0, 0.0, 1.0), 9u) + environment_layer(vec3<f32>(0.0, 0.0, -1.0), 9u)) / 6.0 * strength;
    // Each step's sample sits in its middle, the same for every pixel. A per-pixel offset
    // turned too few steps into grain that, as the camera moved, sparkled from frame to
    // frame across all the gas; steps follow the gas closely enough (by its own size, its
    // density and the distance) that without it there is neither grain nor banding.
    let jitter = 0.5;
    var through = 1.0;
    var gathered = vec3<f32>(0.0);
    var resumed_t = start;
    var resumed_dense = 1.0e30;
    if !first {
        let kept = ray_state[2u * slot];
        let at = ray_state[2u * slot + 1u];
        gathered = kept.rgb;
        through = kept.a;
        resumed_t = at.x;
        resumed_dense = at.y;
    }
    // Steps through each medium of its own (see `strides`), the finest where media overlap (a dense nebula inside a wide faint haze
    // keeps all its steps), shorter near the camera (under a tenth of the distance) and
    // none across the gaps between media.
    var t = resumed_t;
    // The light falling on the gas, for each medium as it scatters it and in all (for Lit
    // glow): it changes slowly along the ray, so it is worked out on every eighth step with
    // gas and kept for the steps between (tracing each light through the media is most of
    // the pass's work).
    var lit: array<vec3<f32>, 64>;
    var falling = vec3<f32>(0.0);
    // Read from the light grid, the light is cheap and is looked up every other step;
    // traced, on every eighth.
    let refresh = select(8u, 2u, fog.modes.y > 0.5);
    var lit_age = refresh;
    // Steps through dense gas are kept short enough that each dims the light by a third at
    // most (from the extinction the last step met): a coarse step there decides alone how
    // dark a pixel is, and as its samples slide through the gas from frame to frame dense
    // dust would flicker and show grain.
    var dense = resumed_dense;
    var done = stretch + 1u >= STRETCHES;
    for (var s = 0u; s < STRETCH; s++) {
        if t >= end { done = true; break; }
        var step = 1.0e30;
        var next = end;
        // Where the next medium begins or one the ray is in ends: a step stops there, so
        // the last step through a cloud counts no gas beyond its edge (it used to count up
        // to a whole step more).
        for (var k = 0u; k < count; k++) {
            let span = spans[k];
            if span.y <= span.x { continue; }
            if span.x <= t && t < span.y {
                step = min(step, strides[k]);
                next = min(next, span.y);
            } else if span.x > t {
                next = min(next, span.x);
            }
        }
        if step >= 1.0e30 {
            // Between media: on to the next one.
            t = next;
            continue;
        }
        step = min(step, 0.08 * t + 1.0);
        step = min(step, dense);
        step = min(step, max(next - t, 1e-3));
        let t_here = t + step * jitter;
        medium_along = step;
        t += step;
        let q = o + d * t_here;
        // Each medium's extinction here; the light falling here is worked out once for
        // all of them (it is the same light, whichever gas it then meets).
        var sigmas: array<f32, 64>;
        var extinction = 0.0;
        for (var k = 0u; k < count; k++) {
            sigmas[k] = medium_density(medium_seen(k), q);
            extinction += max(sigmas[k], 0.0);
        }
        dense = select(1.0e30, 0.4 / extinction, extinction > 0.0);
        var scattered = vec3<f32>(0.0);
        if extinction > 0.0 && lit_age >= refresh {
            lit_age = 0u;
            // How much gas lies towards the sky and the first lights: from the light grid
            // where it holds this point, else traced.
            var depths = vec4<f32>(-1.0);
            if fog.modes.y > 0.5 { depths = light_depths(q); }
            // Light from all around, dimmed by the medium above (the sky is mostly up).
            var up = depths.x;
            if up < 0.0 { up = through_media(q, vec3<f32>(0.0, -1.0, 0.0), 1.0e9, jitter); }
            let ambient = around * scattered_around(up) / 1.75;
            for (var k = 0u; k < count; k++) { lit[k] = ambient; }
            // The lights' light falling here through the gas between, for Lit glow.
            falling = vec3<f32>(0.0);
            for (var i = 0u; i < u32(fog.counts.y); i++) {
                let light = lights[i];
                let a = arriving(light, q);
                if dot(a.light, a.light) <= 0.0 { continue; }
                var seen = 1.0;
                if light.shadow_info.x >= 0.0 {
                    seen = shadow_of(q, vec3<f32>(0.0), light.shadow, light.shadow_info);
                }
                if seen <= 0.0 { continue; }
                var depth = -1.0;
                if i < LIGHTS_IN_GRID && depths.x >= 0.0 { depth = depths[i + 1u]; }
                if depth < 0.0 { depth = through_media(q, a.toward, a.far, jitter); }
                falling += a.light * seen * exp(-depth);
                for (var k = 0u; k < count; k++) {
                    lit[k] += a.light * seen * scattered_from(medium_at(k).forward, -a.toward, -d, depth);
                }
            }
        } else if extinction > 0.0 {
            lit_age += 1u;
        }
        if extinction > 0.0 {
            for (var k = 0u; k < count; k++) {
                let sigma = sigmas[k];
                if sigma <= 0.0 { continue; }
                let m = medium_seen(k);
                // Its own glow, a source along the ray like the light it scatters.
                scattered += medium_albedo(m) * sigma * lit[k] + medium_glow(m, q, sigma) + medium_lit_glow(m, q, sigma, falling);
            }
        }
        // This step's light, dimmed by what lies before it, and its own dimming.
        let dim = exp(-extinction * step);
        if extinction > 0.0 {
            gathered += through * scattered / extinction * (1.0 - dim);
        }
        through *= dim;
        if through < 1e-3 { done = true; break; }
    }
    if t >= end { done = true; }
    ray_state[2u * slot] = vec4<f32>(gathered, through);
    ray_state[2u * slot + 1u] = vec4<f32>(t, dense, select(0.0, 1.0, done), 0.0);
    return Marched(vec4<f32>(gathered, through), done);
}
fn over(behind: vec4<f32>, media: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(behind.rgb * media.a + media.rgb, behind.a * media.a + (1.0 - media.a));
}
@compute @workgroup_size(8, 8)
fn through_volumes(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(fog_resolved);
    if gid.x >= size.x || gid.y >= size.y { return; }
    let p = vec2<i32>(gid.xy);
    let marched = march(gid.xy, gid.y * size.x + gid.x);
    if marched.done { textureStore(fogged, p, over(textureLoad(fog_resolved, p, 0), marched.light)); }
}

// ---- Rough: the media stepped through at one pixel of each 2 x 2 block, then brought
// back up to every pixel from the four nearest, those whose solid lies about as far as
// the pixel's own counting most (so the media stop at the solids' edges). ----
@group(1) @binding(6) var half_light: texture_storage_2d<rgba16float, write>;
@group(1) @binding(7) var half_far: texture_storage_2d<r32float, write>;
@group(1) @binding(8) var half_light_in: texture_2d<f32>;
@group(1) @binding(9) var half_far_in: texture_2d<f32>;
// How far to the nearest solid at a pixel (1e9: none), straight ahead.
fn solid_at(p: vec2<i32>) -> f32 {
    let z = textureLoad(fog_depth, p, 0);
    if z > 0.0 { return fog.lens.w / z; }
    return 1.0e9;
}
@compute @workgroup_size(8, 8)
fn through_volumes_half(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(fog_resolved);
    let px = gid.xy * 2u;
    if px.x >= size.x || px.y >= size.y { return; }
    let marched = march(px, gid.y * ((size.x + 1u) / 2u) + gid.x);
    if !marched.done { return; }
    textureStore(half_light, vec2<i32>(gid.xy), marched.light);
    textureStore(half_far, vec2<i32>(gid.xy), vec4<f32>(solid_at(vec2<i32>(px)), 0.0, 0.0, 0.0));
}
@compute @workgroup_size(8, 8)
fn volumes_up(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(fog_resolved);
    if gid.x >= size.x || gid.y >= size.y { return; }
    let p = vec2<i32>(gid.xy);
    let own = solid_at(p);
    let half = vec2<i32>(textureDimensions(half_light_in));
    // Samples sit at even pixels: this pixel lies at p / 2 among them.
    let at = vec2<f32>(gid.xy) * 0.5;
    let base = vec2<i32>(floor(at));
    let part = at - vec2<f32>(base);
    var sum = vec4<f32>(0.0);
    var weights = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k % 2, k / 2);
        let q = min(base + o, half - vec2<i32>(1));
        let bilinear = select(1.0 - part.x, part.x, o.x == 1) * select(1.0 - part.y, part.y, o.y == 1);
        let far = textureLoad(half_far_in, q, 0).r;
        let alike = 1.0 / (1e-3 + abs(far - own) / max(min(far, own), 1.0));
        let w = (bilinear + 1e-3) * alike;
        sum += w * textureLoad(half_light_in, q, 0);
        weights += w;
    }
    textureStore(fogged, p, over(textureLoad(fog_resolved, p, 0), sum / weights));
}

// ---- Lights seen as stars: each light with a star size (`light_stars`, in the lights'
// order: x its size in pixels, y its brightness) drawn over the finished picture where it is, a sharp core
// in its colour with a halo and six faint spikes, dimmed by the gas between it and the
// camera and hidden behind the nearest solid. ----
@group(1) @binding(15) var<storage, read> light_stars: array<vec4<f32>>;
@group(1) @binding(16) var stars_under: texture_2d<f32>;
@group(1) @binding(17) var starred: texture_storage_2d<rgba16float, write>;
// How much gas lies along a ray up to `far`: each medium stepped over its own stretch
// of it (a thin slab far along the ray is not stepped past).
fn gas_before(p: vec3<f32>, l: vec3<f32>, far: f32) -> f32 {
    var depth = 0.0;
    for (var k = 0u; k < u32(fog.counts.x); k++) {
        let m = medium_at(k);
        let span = medium_span(m, p, l);
        let end = min(span.y, far);
        if end <= span.x { continue; }
        let step = (end - span.x) / 12.0;
        for (var s = 0u; s < 12u; s++) {
            depth += medium_density(m, p + l * (span.x + step * (f32(s) + 0.5))) * step;
        }
    }
    return depth;
}
@compute @workgroup_size(8, 8)
fn lights_as_stars(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(stars_under);
    if gid.x >= size.x || gid.y >= size.y { return; }
    let p = vec2<i32>(gid.xy);
    let under = textureLoad(stars_under, p, 0);
    let f = fog.lens.x;
    let half = vec2<f32>(fog.lens.y, fog.lens.z) * 0.5;
    let ray = normalize(vec3<f32>((f32(gid.x) + 0.5 - half.x) / f, (f32(gid.y) + 0.5 - half.y) / f, -1.0));
    let o = vec4<f32>(0.0, 0.0, 0.0, 1.0) * fog.camera;
    let right = vec4<f32>(1.0, 0.0, 0.0, 0.0) * fog.camera;
    let down = vec4<f32>(0.0, 1.0, 0.0, 0.0) * fog.camera;
    let ahead = vec4<f32>(0.0, 0.0, -1.0, 0.0) * fog.camera;
    let z = textureLoad(fog_depth, p, 0);
    var solid = 1.0e9;
    if z > 0.0 { solid = fog.lens.w / z; }
    var added = vec3<f32>(0.0);
    for (var i = 0u; i < u32(fog.counts.y); i++) {
        let star = light_stars[i].x;
        if star <= 0.0 { continue; }
        let light = lights[i];
        // Suns are infinitely far: no place to draw them.
        if light.position.w > 1.5 && light.position.w < 2.5 { continue; }
        let v = light.position.xyz - o;
        let forward = dot(v, ahead);
        if forward <= 1.0 { continue; }
        // Behind a solid at this pixel.
        if forward > solid { continue; }
        let at = half + f * vec2<f32>(dot(v, right), dot(v, down)) / forward;
        let delta = vec2<f32>(gid.xy) + vec2<f32>(0.5) - at;
        let r = length(delta);
        if r > star * 6.0 + 4.0 { continue; }
        // The core (about a pixel), the halo (Star across) and six spikes.
        let core = exp(-r * r / 0.9);
        let glow = 0.35 * exp(-r / max(star * 0.25, 0.5));
        let angle = atan2(delta.y, delta.x);
        let k = round((angle - 0.5235988) / 1.0471976);
        let off = angle - (0.5235988 + k * 1.0471976);
        let across = r * abs(sin(off));
        let spike = 0.25 * exp(-across * across / 0.6) * exp(-r / max(star * 1.5, 1.0));
        // Its own colour, at most 1 in any channel, bright enough to bloom white at
        // its core; dimmed by the gas between.
        let hue = light.colour.rgb / max(max(light.colour.r, max(light.colour.g, light.colour.b)), 1e-6);
        let dist = length(v);
        let through = exp(-gas_before(o, v / dist, dist));
        added += hue * 6.0 * light_stars[i].y * (core + glow + spike) * through;
    }
    textureStore(starred, p, vec4<f32>(under.rgb + added, under.a));
}
