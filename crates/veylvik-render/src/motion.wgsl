// Procedural motion: a Repeat node's copies placed from a table (`second`: texel 0.x the
// count, then three texels a copy: two rows of the way from an output point back to the
// image, and the copy's strength), each laid over the copies before it.
@compute @workgroup_size(8,8)
fn repeat_copies(@builtin(global_invocation_id) gid:vec3<u32>) {
    if !inside(gid) {return;}
    let count=min(u32(second[0].x),256u);
    let at=vec2<f32>(gid.xy);
    var colour=vec4<f32>(0.0);
    for(var i=0u;i<count;i++) {
        let row_x=second[1u+3u*i];
        let row_y=second[2u+3u*i];
        let back=vec2<f32>(dot(row_x.xy,at)+row_x.z,dot(row_y.xy,at)+row_y.z);
        let copy=bilinear(back)*second[3u+3u*i].x;
        colour=copy+colour*(1.0-copy.a);
    }
    result[index(gid)]=colour;
}
