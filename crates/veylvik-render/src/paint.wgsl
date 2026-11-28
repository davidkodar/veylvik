// Paint strokes, laid in order over the image (`source`). The node's data image (`third`,
// three values a texel) holds a header, the strokes (kind, opacity, softness; colour), the
// dabs (centre, radius; clone point, stroke) and the frame's square bins, each listing the
// dabs that reach it in order. A pixel walks its bin: within one stroke its coverage is the
// most any dab gives (a stroke builds up to its opacity and no further), and each stroke is
// laid once, when the next one begins. p.values.x: 1 when the source input is wired (clones
// read `second`), else clones read the image.
fn paint_value(i: u32) -> vec3<f32> { return third[i].rgb; }
fn paint_number(i: u32) -> u32 { return u32(third[i / 3u][i % 3u] + 0.5); }
// What a stroke lays at this pixel: its colour, the picture `offset` away, or the image.
fn paint_target(kind: u32, stroke: u32, start: u32, pixel: vec2<f32>, copy_at: vec2<f32>, at: vec2<f32>, original: vec4<f32>) -> vec4<f32> {
    if kind == 0u { return vec4<f32>(paint_value(start + stroke * 2u + 1u), 1.0); }
    if kind == 1u {
        let q = pixel + (copy_at - at) - vec2<f32>(0.5);
        if p.values.x > 0.5 { return second_bilinear(q); }
        return bilinear(q);
    }
    return original;
}
@compute @workgroup_size(8,8)
fn paint(@builtin(global_invocation_id) gid: vec3<u32>) {
    if !inside(gid) { return; }
    let i = index(gid);
    let original = source[i];
    let header = paint_value(0u);
    let starts = paint_value(1u);
    let bins = vec2<u32>(u32(header.x), u32(header.y));
    let side = header.z;
    let dab_start = u32(starts.x);
    let bin_start = u32(starts.y);
    let entry_start = u32(starts.z);
    let stroke_start = 2u;
    let pixel = vec2<f32>(gid.xy) + vec2<f32>(0.5);
    let bin = min(vec2<u32>(pixel / side), bins - vec2<u32>(1u));
    let list = paint_value(bin_start + bin.y * bins.x + bin.x);
    let first = u32(list.x);
    let count = u32(list.y);
    var painted = original;
    var stroke = 0xffffffffu;
    var cover = 0.0;
    var at = vec2<f32>(0.0);
    var copy_at = vec2<f32>(0.0);
    for (var n = 0u; n < count; n++) {
        let d = paint_number(entry_start * 3u + first + n);
        let place = paint_value(dab_start + d * 2u);
        let clone = paint_value(dab_start + d * 2u + 1u);
        let s = u32(clone.z + 0.5);
        if s != stroke {
            if stroke != 0xffffffffu && cover > 0.0 {
                let kind = u32(paint_value(stroke_start + stroke * 2u).x + 0.5);
                painted = mix(painted, paint_target(kind, stroke, stroke_start, pixel, copy_at, at, original), cover);
            }
            stroke = s;
            cover = 0.0;
        }
        let radius = place.z;
        let distance = length(pixel - place.xy);
        if distance >= radius + 0.5 { continue; }
        let settings = paint_value(stroke_start + s * 2u);
        // Soft copy_at (1 - softness) of the radius out, and at least a pixel's edge.
        let inner = min(radius * (1.0 - settings.z), radius - 0.5);
        let c = (1.0 - smoothstep(inner, radius + 0.5, distance)) * settings.y;
        if c > cover {
            cover = c;
            // A clone copies along with the dab that covers the pixel most.
            at = place.xy;
            copy_at = clone.xy;
        }
    }
    if stroke != 0xffffffffu && cover > 0.0 {
        let kind = u32(paint_value(stroke_start + stroke * 2u).x + 0.5);
        painted = mix(painted, paint_target(kind, stroke, stroke_start, pixel, copy_at, at, original), cover);
    }
    result[i] = painted;
}
