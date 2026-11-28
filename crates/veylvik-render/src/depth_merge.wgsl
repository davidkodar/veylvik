// Depth merge: the image (`source`) with its depth (`second`) and the other layer (`third`)
// with its depth (`fourth`), red = distance, put together by which is nearer at each pixel.
// An empty depth pixel takes the nearest distance of its 3 x 3 neighbours (a picture's soft rim
// keeps the depth of the object it belongs to), else it is infinitely far. p.values.x =
// softness (scene units: the front changes over that much difference in distance), p.values.y
// = 1 for a holdout (the image alone, cut where the other depth is in front).
const DEPTH_FAR: f32 = 3.0e38;
fn depth_texel(other: bool, q: vec2<i32>) -> vec4<f32> {
    let c = clamp(q, vec2<i32>(0), vec2<i32>(p.size_op.xy) - vec2<i32>(1));
    let i = u32(c.y) * p.size_op.x + u32(c.x);
    if other { return fourth[i]; }
    return second[i];
}
fn depth_near(other: bool, at: vec2<i32>) -> f32 {
    let here = depth_texel(other, at);
    if here.a > 0.0 { return here.r / here.a; }
    var nearest = DEPTH_FAR;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let t = depth_texel(other, at + vec2<i32>(x, y));
            if t.a > 0.0 { nearest = min(nearest, t.r / t.a); }
        }
    }
    return nearest;
}
// How much the image is in front: 1 in front, 0 behind, between where they are close.
fn image_in_front(a: f32, b: f32) -> f32 {
    if a >= DEPTH_FAR && b >= DEPTH_FAR { return 1.0; }
    if p.values.x > 0.0 && a < DEPTH_FAR && b < DEPTH_FAR {
        return smoothstep(-p.values.x, p.values.x, b - a);
    }
    return select(0.0, 1.0, a <= b);
}
@compute @workgroup_size(8,8)
fn depth_merge(@builtin(global_invocation_id) gid: vec3<u32>) {
    if !inside(gid) { return; }
    let i = index(gid);
    let at = vec2<i32>(gid.xy);
    let a = depth_near(false, at);
    let b = depth_near(true, at);
    let front = image_in_front(a, b);
    let image = source[i];
    if p.values.y > 0.5 {
        // Cut where the other layer's depth covers this pixel and stands in front.
        let cover = clamp(fourth[i].a, 0.0, 1.0);
        result[i] = image * (1.0 - (1.0 - front) * cover);
        return;
    }
    let other = third[i];
    let over = image + other * (1.0 - image.a);
    let under = other + image * (1.0 - other.a);
    result[i] = mix(under, over, front);
}
