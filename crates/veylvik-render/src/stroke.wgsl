// A stroke laid over a node's own picture (`source`): `second` is the stroke's coverage, kept
// over its own box (values = width, height, left, top); extra = its straight colour.
@compute @workgroup_size(8,8)
fn stroke_over(@builtin(global_invocation_id) gid:vec3<u32>) {
    if !inside(gid) {return;}
    let w=u32(p.values.x);let h=u32(p.values.y);let ox=u32(p.values.z);let oy=u32(p.values.w);
    var coverage=0.0;
    if gid.x>=ox && gid.y>=oy && gid.x-ox<w && gid.y-oy<h {coverage=second[(gid.y-oy)*w+gid.x-ox].a;}
    let a=coverage*p.extra.a;
    let i=index(gid);
    result[i]=vec4<f32>(p.extra.rgb*a,a)+source[i]*(1.0-a);
}
