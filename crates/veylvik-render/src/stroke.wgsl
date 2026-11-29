// Drawn layers laid together: a stroke over its fill, a blurring text's levels added to it.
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
// A blurring text's level added to it: `second` is that level's coverage, placed in the frame
// and blurred; extra = the text's straight colour. Each piece is split between levels whose
// shares add up to one, so the levels add; where letters overlap the sum is held at opaque.
@compute @workgroup_size(8,8)
fn text_level_add(@builtin(global_invocation_id) gid:vec3<u32>) {
    if !inside(gid) {return;}
    let i=index(gid);
    let a=second[i].a*p.extra.a;
    var sum=source[i]+vec4<f32>(p.extra.rgb*a,a);
    if sum.a>1.0 {sum=sum/sum.a;}
    result[i]=sum;
}
