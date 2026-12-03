// What a volume (smoke, mist, haze) is at a point, shared by the interactive renderer and
// the path tracer so both see the same medium. Binding-free: each renderer reads a volume's
// vec4s (MEDIUM_VEC4S, packed by veylvik-trace's `Medium`) from its own buffer and
// calls `medium_of`. Distances are scene units (pixels at the home view); density is the
// medium's extinction per unit of length in the world.
const MEDIUM_VEC4S: u32 = 14u;
struct Medium {
    // World to the volume's own box frame, as rows (x = dot(row, (p, 1))).
    to_box: mat3x4<f32>,
    // Half the box's size; the shape (0 box, 1 sphere, 2 ground mist).
    half: vec3<f32>,
    shape: u32,
    // Extinction per world unit; the share absorbed; the scattering's forward lean (-1 to 1);
    // how far in from its edges it fades, as a share of its half size.
    sigma: f32,
    absorption: f32,
    forward: f32,
    softness: f32,
    // The colour of the light it scatters; how much noise breaks it up.
    colour: vec3<f32>,
    noise: f32,
    // The noise's largest clumps (units); its layers (1 to 6); which noise.
    noise_size: f32,
    detail: f32,
    seed: u32,
    // How far the noise has drifted, in the box frame; where its slab of the renderer's
    // baked grid starts along z (`medium_field`), or below 0 when it has none and is worked
    // out at each point; the slab's voxels along x, y and z.
    drift: vec3<f32>,
    field: f32,
    cells: vec3<u32>,
    // The light it gives off where thin, with its strength; the colour of its densest parts.
    glow_colour: vec3<f32>,
    glow: f32,
    core_colour: vec3<f32>,
    // How far its noise is drawn out into filaments and sheets (0 to 1).
    wisps: f32,
    // How far its noise turns about its own y axis at its middle (radians), and how fast
    // that falls away towards its rim; the colour its glow takes at its very heart.
    swirl: f32,
    swirl_falloff: f32,
    heart_colour: vec3<f32>,
    // 1: its densities come from a file's grid (its glow coloured by how dense it is).
    from_file: f32,
    // How strongly finer layers of noise break it up where the camera is near enough to
    // see them (0: none).
    fine: f32,
    // 1: Glow is its brightness where thick (its light given off follows its density).
    glow_thick: f32,
    // The share of its room its noise leaves gas in (1: all of it): lower keeps only the
    // densest clumps, with clear space between them.
    coverage: f32,
    // How brightly it glows its own colours where the scene's lights reach it (as gas
    // round hot stars does): its rims facing them bright, its far sides dark.
    lit_glow: f32,
    // How far a slow noise turns its glow's hues from place to place (1: all the way round).
    hue_spread: f32,
    // How far slow noise pushes its outline in and out (0 to 1).
    ragged: f32,
    // The share of its shape, from the middle out, that is empty (0 to 0.95).
    hollow: f32,
    // Spiral arms in its own x-z plane (0: none); how fast they turn with the log of the
    // radius (1 / tan pitch); their width as a share of the room between arms; the share
    // of its gas left between them.
    arms: f32,
    arm_turn: f32,
    arm_width: f32,
    between_arms: f32,
}
// Where the camera is and how wide one of its pixels is a unit away (0: no finer detail,
// as when baking): set by each renderer before it reads the media, so detail grows where
// the camera comes close and stays as it was far away.
var<private> medium_eye: vec3<f32>;
var<private> medium_pixel: f32;
// How long the renderer's steps along the ray are where it reads the media (0: it does
// not step, as the path tracer does not): finer layers shorter than a few steps cannot
// be followed along the ray and, sampled, only shimmer from frame to frame as the steps
// slide through them, so they are left out there.
var<private> medium_along: f32;
// A slab's voxels along x, y and z, ten bits each.
fn medium_cells(packed: u32) -> vec3<u32> {
    return vec3<u32>(packed & 1023u, (packed >> 10u) & 1023u, (packed >> 20u) & 1023u);
}
fn medium_of(a0: vec4<f32>, a1: vec4<f32>, a2: vec4<f32>, a3: vec4<f32>, a4: vec4<f32>, a5: vec4<f32>, a6: vec4<f32>, a7: vec4<f32>, a8: vec4<f32>, a9: vec4<f32>, a10: vec4<f32>, a11: vec4<f32>, a12: vec4<f32>, a13: vec4<f32>) -> Medium {
    return Medium(mat3x4<f32>(a0, a1, a2), a3.xyz, u32(a3.w), a4.x, a4.y, a4.z, a4.w, a5.xyz, a5.w, a6.x, a6.y, bitcast<u32>(a6.z), a7.xyz, a7.w, medium_cells(bitcast<u32>(a6.w)), a8.xyz, a8.w, a9.xyz, a9.w, a10.x, a10.y, a11.xyz, f32(u32(a10.z) & 1u), a10.w, f32((u32(a10.z) >> 1u) & 1u), a11.w, a12.x, a12.y, a12.z, a12.w, a13.x, a13.y, a13.z, a13.w);
}
fn medium_local(m: Medium, p: vec3<f32>) -> vec3<f32> {
    return vec4<f32>(p, 1.0) * m.to_box;
}
// Where a world ray (o + t d, t >= 0) is inside the volume's box: (enter, leave); enter >
// leave when it misses.
fn medium_span(m: Medium, o: vec3<f32>, d: vec3<f32>) -> vec2<f32> {
    let lo = medium_local(m, o);
    let ld = (vec4<f32>(d, 0.0) * m.to_box);
    let inv = 1.0 / select(ld, vec3<f32>(1e-20), abs(ld) < vec3<f32>(1e-20));
    let a = (-m.half - lo) * inv;
    let b = (m.half - lo) * inv;
    let near = max(max(min(a.x, b.x), min(a.y, b.y)), max(min(a.z, b.z), 0.0));
    let far = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z));
    return vec2<f32>(near, far);
}
fn medium_hash(p: vec3<i32>, seed: u32) -> f32 {
    var h = (bitcast<u32>(p.x) * 73856093u) ^ (bitcast<u32>(p.y) * 19349663u) ^ (bitcast<u32>(p.z) * 83492791u) ^ (seed * 2654435761u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}
// Smooth value noise in 0 to 1: random values at the lattice's points, blended
// smoothly between them. The values come from a repeating table on the card
// (`medium_lattice`, which each renderer defines from its own binding of veylvik-trace's
// `NoiseLattice`): the smooth blend is made by moving the point within its cell
// (smoothstep) and letting the card's own filtering blend the eight values, one read
// where working them out took eight hashes. Each seed reads the table from its own place.
const NOISE_SIDE: f32 = 256.0;
// Where a seed reads the table from: three bytes of one hash of it.
fn medium_seed_shift(seed: u32) -> vec3<f32> {
    var h = seed * 2654435761u + 0x9e3779b9u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return vec3<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u));
}
fn medium_noise(p: vec3<f32>, seed: u32) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let c = i + medium_seed_shift(seed);
    let cell = c - NOISE_SIDE * floor(c / NOISE_SIDE);
    return medium_lattice((cell + s + vec3<f32>(0.5)) / NOISE_SIDE);
}
// Layers of noise, each twice as fine and half as strong; a fractional `detail` fades the
// last layer in.
fn medium_fbm(p: vec3<f32>, detail: f32, seed: u32) -> f32 {
    var sum = 0.0;
    var weight = 0.0;
    var amplitude = 1.0;
    var q = p;
    for (var k = 0u; k < 6u; k++) {
        let share = clamp(detail - f32(k), 0.0, 1.0);
        if share <= 0.0 { break; }
        sum += medium_noise(q, seed + k * 7919u) * amplitude * share;
        weight += amplitude * share;
        amplitude *= 0.5;
        q = q * 2.03 + vec3<f32>(17.1, 31.7, 47.3);
    }
    return sum / max(weight, 1e-6);
}
// The extinction (per world unit) at world point `p`.
// How far inside its shape a point in its own frame is: 1 at the middle, 0 at the edge,
// below 0 outside (the ground's bottom does not count as an edge).
fn medium_edge(m: Medium, q: vec3<f32>) -> f32 {
    if m.shape == 1u { return 1.0 - length(q / m.half); }
    let a = abs(q) / m.half;
    if m.shape == 2u { return 1.0 - max(max(a.x, a.z), select(0.0, a.y, q.y < 0.0)); }
    return 1.0 - max(max(a.x, a.y), a.z);
}
// The extinction (per world unit) at world point `p`: from the renderer's baked grid
// when the medium has a slab there (the viewer's quick look), else worked out here.
fn medium_density(m: Medium, p: vec3<f32>) -> f32 {
    let q = medium_local(m, p);
    var share: f32;
    if m.field >= 0.0 {
        if any(abs(q) > m.half) { return 0.0; }
        share = medium_field(m, q);
    } else {
        share = medium_shape(m, q);
    }
    if share <= 0.0 { return 0.0; }
    return m.sigma * share * medium_finer(m, q, p);
}
// Finer layers of the medium's noise, past its own Detail, each fading in where it is a
// few of the camera's pixels across: they carve the gas (empty where thin, up to twice as
// dense where thick, mean about 1), so up close it breaks into ever smaller wisps with
// clear space between them, and from afar it is unchanged.
const FINE_MOST: f32 = 1.0;
fn medium_finer(m: Medium, q: vec3<f32>, p: vec3<f32>) -> f32 {
    if m.fine <= 0.0 || m.noise <= 0.0 || m.from_file > 0.5 || medium_pixel <= 0.0 { return 1.0; }
    let footprint = max(medium_pixel * distance(p, medium_eye), 1e-3);
    var wavelength = m.noise_size / pow(2.03, ceil(m.detail));
    var sum = 0.0;
    var weight = 0.0;
    var amplitude = 1.0;
    var at = (medium_twisted(m, q) + m.drift) / wavelength;
    for (var k = 0u; k < 6u; k++) {
        var seen = smoothstep(3.0, 8.0, wavelength / footprint);
        if medium_along > 0.0 { seen *= smoothstep(1.5, 4.0, wavelength / medium_along); }
        if seen <= 0.0 { break; }
        var n = medium_noise(at, m.seed + 5003u + k * 7919u);
        // Ridged where the medium is drawn out into filaments.
        n = mix(n, 1.0 - abs(2.0 * n - 1.0), m.wisps);
        sum += (2.0 * n - 1.0) * amplitude * seen;
        weight += amplitude;
        amplitude *= 0.62;
        wavelength /= 2.03;
        at = at * 2.03 + vec3<f32>(11.3, 23.9, 5.7);
    }
    if weight <= 0.0 { return 1.0; }
    return max(1.0 + FINE_MOST * m.fine * clamp(sum / weight * 3.0, -1.0, 1.0), 0.0);
}
// A medium's baked density share at point `q` of its own frame, read from its slab of
// `grid` (slabs one after another along z, each voxel at the middle of its cell, as many
// along each side as the medium's `cells`); blended between the eight nearest by hand
// (the grid is 32-bit, which not every card filters).
fn medium_grid(grid: texture_3d<f32>, m: Medium, q: vec3<f32>) -> f32 {
    let n = vec3<f32>(m.cells);
    let g = clamp((q / m.half * 0.5 + vec3<f32>(0.5)) * n - vec3<f32>(0.5), vec3<f32>(0.0), n - vec3<f32>(1.0));
    let a = vec3<u32>(floor(g));
    let b = min(a + vec3<u32>(1u), m.cells - vec3<u32>(1u));
    let f = g - floor(g);
    let z0 = u32(m.field);
    let c000 = textureLoad(grid, vec3<u32>(a.x, a.y, z0 + a.z), 0).r;
    let c100 = textureLoad(grid, vec3<u32>(b.x, a.y, z0 + a.z), 0).r;
    let c010 = textureLoad(grid, vec3<u32>(a.x, b.y, z0 + a.z), 0).r;
    let c110 = textureLoad(grid, vec3<u32>(b.x, b.y, z0 + a.z), 0).r;
    let c001 = textureLoad(grid, vec3<u32>(a.x, a.y, z0 + b.z), 0).r;
    let c101 = textureLoad(grid, vec3<u32>(b.x, a.y, z0 + b.z), 0).r;
    let c011 = textureLoad(grid, vec3<u32>(a.x, b.y, z0 + b.z), 0).r;
    let c111 = textureLoad(grid, vec3<u32>(b.x, b.y, z0 + b.z), 0).r;
    let x0 = mix(mix(c000, c100, f.x), mix(c010, c110, f.x), f.y);
    let x1 = mix(mix(c001, c101, f.x), mix(c011, c111, f.x), f.y);
    return mix(x0, x1, f.z);
}
// Point `q` of the medium's frame turned about its y axis, more towards its middle: the
// noise read there is drawn round into spiral arms, as a galaxy's or a disk's.
fn medium_twisted(m: Medium, q: vec3<f32>) -> vec3<f32> {
    if m.swirl == 0.0 { return q; }
    let r = length(q.xz) / max(max(m.half.x, m.half.z), 1e-3);
    let angle = m.swirl * pow(max(1.0 - r, 0.0), m.swirl_falloff);
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(c * q.x - s * q.z, q.y, s * q.x + c * q.z);
}
// Spiral arms: logarithmic spirals round the y axis (the angle grows with the log of the
// radius), bent by the noise (`raw`, 0.5 when none) so they fray and branch, faded in from
// the middle where arms cannot be told apart; the share of its gas at `q` (Between arms to 1).
fn medium_arms(m: Medium, q: vec3<f32>, raw: f32) -> f32 {
    let r = length(q.xz) / max(max(m.half.x, m.half.z), 1e-3);
    let phase = m.arms * (atan2(q.z, q.x) - log(max(r, 1e-3)) * m.arm_turn) + (raw - 0.5) * 4.0 * m.noise;
    let crest = 0.5 + 0.5 * cos(phase);
    let arm = pow(crest, 0.3 / (m.arm_width * m.arm_width));
    let shaped = mix(m.between_arms, 1.0, arm);
    return mix(1.0, shaped, smoothstep(0.04, 0.2, r));
}
// How much of its density the medium has at point `q` of its own frame (0 to 2): its
// shape, its edges' fade and its noise. What a renderer bakes into its grid.
fn medium_shape(m: Medium, q: vec3<f32>) -> f32 {
    var edge: f32;
    var falloff = 1.0;
    if m.shape == 1u {
        edge = 1.0 - length(q / m.half);
    } else {
        let a = abs(q) / m.half;
        edge = 1.0 - max(max(a.x, a.y), a.z);
        if m.shape == 2u {
            // Lying on the bottom (+y is down), thinning upwards.
            let up = clamp((m.half.y - q.y) / (2.0 * m.half.y), 0.0, 1.0);
            falloff = exp(-4.0 * up);
            // Only the sides and the top fade; it rests on the bottom.
            edge = 1.0 - max(max(a.x, a.z), select(0.0, a.y, q.y < 0.0));
        }
    }
    // A ragged outline: slow noise, about twice the noise's largest clumps across, tears
    // the edge inwards, as far as half the way to the middle. Only inwards: pushed out,
    // the gas would reach the volume's box and be cut off straight there.
    if m.ragged > 0.0 && m.noise > 0.0 {
        let slow = medium_fbm((q + m.drift) / (2.0 * m.noise_size) + vec3<f32>(71.3, 19.9, 43.1), 3.0, m.seed + 613u);
        edge -= clamp(slow - 0.2, 0.0, 1.0) * 0.9 * m.ragged;
    }
    if edge <= 0.0 { return 0.0; }
    // A cavity: empty within Hollow of the way out (its ragged edge moves its walls too),
    // its walls coming in over the last part of the way.
    var wall = 1.0;
    if m.hollow > 0.0 {
        wall = smoothstep(m.hollow * 0.7, m.hollow, 1.0 - edge);
        if wall <= 0.0 { return 0.0; }
    }
    var fade = 1.0;
    if m.softness > 0.0 { fade = smoothstep(0.0, m.softness, edge); }
    var shaped = fade;
    var raw = 0.5;
    if m.noise > 0.0 {
        // The noise, with more contrast, eats into the medium where it fades towards its
        // edges (as cloud renderers shape clouds): wisps at the edges, clumps inside.
        let base = (medium_twisted(m, q) + m.drift) / m.noise_size;
        raw = medium_fbm(base, m.detail, m.seed);
        if m.wisps > 0.0 {
            // Bent through itself (two coarse noises push it about), then folded into
            // ridges: stretched filaments and sheets, as glowing gas and torn smoke are.
            let shove = vec3<f32>(
                medium_fbm(base * 0.6 + vec3<f32>(31.4, 0.0, 0.0), 2.0, m.seed + 101u),
                medium_fbm(base * 0.6 + vec3<f32>(0.0, 57.1, 0.0), 2.0, m.seed + 211u),
                medium_fbm(base * 0.6 + vec3<f32>(0.0, 0.0, 93.7), 2.0, m.seed + 307u)) - vec3<f32>(0.5);
            let bent = medium_fbm(base + shove * (2.4 * m.wisps), m.detail, m.seed + 409u);
            let ridge = 1.0 - abs(2.0 * bent - 1.0);
            raw = mix(raw, ridge * ridge * ridge * 0.9 + 0.05, m.wisps);
        }
        var n = clamp((raw - 0.5) * 2.5 + 0.5, 0.0, 1.0);
        // Only the densest share of the noise left, reaching full again at its peaks.
        if m.coverage < 1.0 {
            let c = max(m.coverage, 0.02);
            n = clamp((n - (1.0 - c)) / c, 0.0, 1.0);
        }
        let eroded = clamp((n - (1.0 - fade)) / max(fade, 1e-3), 0.0, 1.0);
        shaped = mix(fade, 2.0 * eroded, m.noise);
        // Filaments thin out towards the edge instead of ending at it.
        shaped *= mix(1.0, fade, m.wisps);
    }
    if m.arms > 0.0 { shaped *= medium_arms(m, q, raw); }
    return falloff * shaped * wall;
}
// The most extinction anywhere in the volume (for drawing free paths through it).
fn medium_most(m: Medium) -> f32 {
    var finer = 1.0;
    if m.fine > 0.0 && m.noise > 0.0 && m.from_file < 0.5 { finer = 1.0 + FINE_MOST * m.fine; }
    return m.sigma * (1.0 + m.noise) * finer;
}
// The light it gives off per world unit at world point `p`, where its extinction is
// `sigma`: in proportion to how dense it is there (a slab 100 units thick at its own
// density glows about Glow bright): its glow colour in its outskirts, its core colour
// further in and its heart colour at its very middle, as a nebula's outskirts glow with
// hydrogen, its inner gas with oxygen and its heart white-hot round the stars that light it.
// The colour its glow takes at world point `p`, where its extinction is `sigma`: its glow
// colour in its outskirts, its core colour further in and its heart colour at its very
// middle (by position, or by density for a file's grid), its hue turned from place to
// place by Hue spread.
fn medium_glow_colour(m: Medium, p: vec3<f32>, sigma: f32) -> vec3<f32> {
    let q = medium_local(m, p);
    var inside = medium_edge(m, q);
    if m.from_file > 0.5 { inside = clamp(sigma / max(m.sigma, 1e-9), 0.0, 1.0); }
    var colour = mix(m.glow_colour, m.core_colour, smoothstep(0.25, 0.6, inside));
    colour = mix(colour, m.heart_colour, smoothstep(0.65, 0.95, inside));
    if m.hue_spread > 0.0 {
        // A slow noise three times the noise's size, turning the hue about grey.
        let n = medium_fbm((q + m.drift) / (3.0 * m.noise_size), 2.0, m.seed + 7121u);
        let angle = (n - 0.5) * 2.0 * 3.14159265 * m.hue_spread * 1.6;
        let k = vec3<f32>(0.57735027);
        let c = cos(angle);
        colour = colour * c + cross(k, colour) * sin(angle) + k * dot(k, colour) * (1.0 - c);
        colour = max(colour, vec3<f32>(0.0));
    }
    return colour;
}
// The light it gives off per world unit at world point `p`, where its extinction is
// `sigma`, in its glow colours: with Glow by thickness in proportion to the extinction
// (opaque gas shows Glow x its colour), else Glow per 100 units at its density.
fn medium_glow(m: Medium, p: vec3<f32>, sigma: f32) -> vec3<f32> {
    if m.glow <= 0.0 || m.sigma <= 0.0 { return vec3<f32>(0.0); }
    let colour = medium_glow_colour(m, p, sigma);
    if m.glow_thick > 0.5 { return colour * (m.glow * sigma); }
    return colour * (m.glow * 0.01 * sigma / m.sigma);
}
// The light it gives off per world unit where `light` (the light falling on it there, as
// irradiance, through the gas between) reaches it: in its glow colours, rising with the
// light and levelling off at Lit glow (opaque gas fully lit shows Lit glow x its colour,
// as gas round a star cannot glow brighter once all of it is lit), so the side of a
// cloud facing its stars shines and the far side, shaded by the cloud itself, stays dark.
fn medium_lit_glow(m: Medium, p: vec3<f32>, sigma: f32, light: vec3<f32>) -> vec3<f32> {
    if m.lit_glow <= 0.0 || sigma <= 0.0 { return vec3<f32>(0.0); }
    let falling = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722)) / 3.14159265;
    return medium_glow_colour(m, p, sigma) * (m.lit_glow * (1.0 - exp(-falling)) * sigma);
}
// The share of light it scatters (the rest of what it stops is absorbed), by colour.
fn medium_albedo(m: Medium) -> vec3<f32> {
    return clamp(m.colour, vec3<f32>(0.0), vec3<f32>(1.0)) * (1.0 - m.absorption);
}
// The Henyey-Greenstein phase function: how much of the light arriving along `from_light`
// (travelling) goes on along `onward`, per steradian.
fn medium_phase(g: f32, travelling: vec3<f32>, onward: vec3<f32>) -> f32 {
    let c = dot(travelling, onward);
    let d = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (12.566371 * d * sqrt(max(d, 1e-6)));
}
// A direction drawn by the phase function about `travelling`, from two random numbers.
fn medium_draw(g: f32, travelling: vec3<f32>, u1: f32, u2: f32) -> vec3<f32> {
    var c: f32;
    if abs(g) < 1e-3 {
        c = 1.0 - 2.0 * u1;
    } else {
        let s = (1.0 - g * g) / (1.0 - g + 2.0 * g * u1);
        c = (1.0 + g * g - s * s) / (2.0 * g);
    }
    let sine = sqrt(max(1.0 - c * c, 0.0));
    let phi = 6.2831853 * u2;
    var t = cross(travelling, vec3<f32>(0.0, 1.0, 0.0));
    if dot(t, t) < 1e-6 { t = cross(travelling, vec3<f32>(1.0, 0.0, 0.0)); }
    t = normalize(t);
    let b = cross(travelling, t);
    return normalize(travelling * c + (t * cos(phi) + b * sin(phi)) * sine);
}
