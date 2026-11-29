// Drawn layers laid together: a stroke over its fill, a blurring text's levels added to it,
// a Shapes node's shapes over one another.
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
// A Shapes node's shapes laid together first to last: `source` holds a table (texel 0.x: how
// many parts; then for each part its box in the frame, where its coverage starts with its
// shape's opacity and whether it ends its shape, and its straight colour, all as bits) and
// then each part's coverage over its box. A shape's parts are laid together first, then the
// whole shape over what lies below at its opacity.
@compute @workgroup_size(8,8)
fn shapes_over(@builtin(global_invocation_id) gid:vec3<u32>) {
    if !inside(gid) {return;}
    let count=min(bitcast<u32>(source[0].x),128u);
    var out=vec4<f32>(0.0);
    var shape=vec4<f32>(0.0);
    for(var i=0u;i<count;i++) {
        let place=bitcast<vec4<u32>>(source[1u+3u*i]);
        let info=bitcast<vec4<u32>>(source[2u+3u*i]);
        if gid.x>=place.x && gid.y>=place.y && gid.x-place.x<place.z && gid.y-place.y<place.w {
            let colour=source[3u+3u*i];
            let a=source[info.x+(gid.y-place.y)*place.z+gid.x-place.x].a*colour.a;
            shape=vec4<f32>(colour.rgb*a,a)+shape*(1.0-a);
        }
        if info.z==1u {
            let laid=shape*bitcast<f32>(info.y);
            out=laid+out*(1.0-laid.a);
            shape=vec4<f32>(0.0);
        }
    }
    result[index(gid)]=out;
}
