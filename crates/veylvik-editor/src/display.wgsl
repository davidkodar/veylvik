struct Parameters { size: vec4<u32>, region: vec4<u32>, view: vec4<f32> }
@group(0) @binding(0) var<storage, read> pixels: array<vec4<f32>>;
@group(0) @binding(1) var<uniform> params: Parameters;
// A host's display of the same picture (flag 512; 1024: its texels are sRGB-decoded).
@group(0) @binding(2) var host_picture: texture_2d<f32>;
struct Vertex { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vertex(@builtin(vertex_index) index: u32) -> Vertex {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return Vertex(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv);
}
fn srgb(v: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), 12.92 * v, v <= vec3<f32>(0.0031308));
}
// Light to the screen: encoded as sRGB, or (flag 2048) as Rec.709 video is (its code values,
// which a player sends to the screen as they are). An sRGB target encodes what it is given,
// so there the video curve's code values are handed over sRGB-decoded.
fn to_screen(v: vec3<f32>) -> vec3<f32> {
    if (params.size.z & 2048u) != 0u {
        let c = max(v, vec3<f32>(0.0));
        let code = select(1.099 * pow(c, vec3<f32>(0.45)) - vec3<f32>(0.099), 4.5 * c, c < vec3<f32>(0.018));
        if (params.size.z & 1u) != 0u {
            return select(pow((code + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), code / 12.92, code <= vec3<f32>(0.04045));
        }
        return code;
    }
    if (params.size.z & 1u) == 0u { return srgb(v); }
    return v;
}
// ACES 1.0 RRT + sRGB ODT, Stephen Hill's fit; mirrors veylvik_render::display::filmic.
fn filmic(rgb: vec3<f32>) -> vec3<f32> {
    let input = mat3x3<f32>(vec3<f32>(0.59719, 0.07600, 0.02840), vec3<f32>(0.35458, 0.90834, 0.13383), vec3<f32>(0.04823, 0.01566, 0.83777));
    let output = mat3x3<f32>(vec3<f32>(1.60475, -0.10208, -0.00327), vec3<f32>(-0.53108, 1.10813, -0.07276), vec3<f32>(-0.07367, -0.00605, 1.07602));
    let v = input * max(rgb, vec3<f32>(0.0));
    let t = (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.4329510) + 0.238081);
    return clamp(output * t, vec3<f32>(0.0), vec3<f32>(1.0));
}
fn sample_pixel(position: vec2<i32>) -> vec4<f32> {
    let local = vec2<u32>(clamp(position, vec2<i32>(0), vec2<i32>(params.region.zw) - vec2<i32>(1)));
    let xy = local + params.region.xy;
    return pixels[xy.y * params.size.x + xy.x];
}
@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> {
    // Filter scene-linear premultiplied samples before applying the display
    // transform. Clamp to the crop, so neighboring storage pixels never bleed.
    let uv = (v.uv - params.view.xy) / params.view.zw;
    let position = uv * vec2<f32>(params.region.zw) - vec2<f32>(0.5);
    let footprint=max(abs(dpdx(position))+abs(dpdy(position)),vec2<f32>(1.0));
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        var background = vec3<f32>(24.0,27.0,33.0) / 255.0;
        if (params.size.z & 1u) != 0u { background = pow((background + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)); }
        return vec4<f32>(background,1.0);
    }
    let count=select(vec2<u32>(clamp(ceil(footprint),vec2<f32>(1.0),vec2<f32>(8.0))),vec2<u32>(1u),(params.size.z & 8u)!=0u);
    var pixel=vec4<f32>(0.0);
    for(var y=0u;y<count.y;y++) {for(var x=0u;x<count.x;x++) {
        let offset=(vec2<f32>(f32(x)+0.5,f32(y)+0.5)/vec2<f32>(count)-vec2<f32>(0.5))*footprint;
        pixel+=filtered_pixel(position+offset);
    }}
    pixel/=f32(count.x*count.y);
    // The host's display in the colour view: its picture, filtered the same way, over the
    // same backdrop. (Alpha and the single channels stay the editor's own views.)
    if (params.size.z & 512u) != 0u && ((params.size.z >> 4u) & 7u) == 0u && (params.size.z & 2u) == 0u {
        var shown = vec4<f32>(0.0);
        for(var y=0u;y<count.y;y++) {for(var x=0u;x<count.x;x++) {
            let offset=(vec2<f32>(f32(x)+0.5,f32(y)+0.5)/vec2<f32>(count)-vec2<f32>(0.5))*footprint;
            shown+=host_filtered(position+offset);
        }}
        shown/=f32(count.x*count.y);
        let coverage = clamp(shown.a, 0.0, 1.0);
        var color = shown.rgb + vec3<f32>(backdrop_at(v.position.xy) * (1.0 - coverage));
        if (params.size.z & 1u) == 0u { color = srgb(color); }
        return vec4<f32>(color, 1.0);
    }
    let alpha = clamp(pixel.a, 0.0, 1.0);
    if (params.size.z & 2u) != 0u {
        // Coverage is displayed directly as gray, independent of exposure.
        var gray = alpha;
        if (params.size.z & 1u) != 0u {
            gray = select(pow((alpha + 0.055) / 1.055, 2.4), alpha / 12.92, alpha <= 0.04045);
        }
        return vec4<f32>(vec3<f32>(gray), 1.0);
    }
    let gain = exp2(bitcast<f32>(params.size.w));
    var color = vec3<f32>(0.0);
    let hdr = (params.size.z >> 12u) & 3u;
    if alpha > 0.0 {
        if hdr == 1u { color = hdr_preview(pixel.rgb * gain / alpha) * alpha; }
        else if hdr == 2u { color = false_colour(pixel.rgb / alpha) * alpha; }
        else if (params.size.z & 4u) != 0u { color = filmic(pixel.rgb * gain / alpha) * alpha; }
        else { color = clamp(pixel.rgb * gain / alpha, vec3<f32>(0.0), vec3<f32>(1.0)) * alpha; }
    }
    // One channel, or luminance, as grey: taken after exposure and the display transform.
    let channel = (params.size.z >> 4u) & 7u;
    if channel == 1u { color = vec3<f32>(color.r); }
    else if channel == 2u { color = vec3<f32>(color.g); }
    else if channel == 3u { color = vec3<f32>(color.b); }
    else if channel == 4u { color = vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722))); }
    let grid = (u32(v.position.x) / 12u + u32(v.position.y) / 12u) % 2u;
    var checker = select(0.045, 0.075, grid == 0u);
    // A plain backdrop when asked for: black, mid grey or white.
    let backdrop = (params.size.z >> 7u) & 3u;
    if backdrop == 1u { checker = 0.0; } else if backdrop == 2u { checker = 0.18; } else if backdrop == 3u { checker = 1.0; }
    color += vec3<f32>(checker * (1.0 - alpha));
    return vec4<f32>(to_screen(color), 1.0);
}

// HDR light (1.0 at reference white) brought into SDR: unchanged up to 0.75, then rolled off
// towards 1 without reaching it, so highlights stay ordered and visible.
fn hdr_preview(v: vec3<f32>) -> vec3<f32> {
    let c = max(v, vec3<f32>(0.0));
    let t = (c - vec3<f32>(0.75)) / 0.25;
    return select(vec3<f32>(0.75) + 0.25 * t / (vec3<f32>(1.0) + t), c, c <= vec3<f32>(0.75));
}
// The band of a pixel's level: its brightest channel in Rec.2020, in nits (1.0 = 203), as in
// HDR10's light levels. Bands mirror display::FALSE_COLOUR, given in sRGB bytes.
fn false_colour(v: vec3<f32>) -> vec3<f32> {
    let to2020 = mat3x3<f32>(vec3<f32>(0.6274039, 0.0690973, 0.0163914), vec3<f32>(0.3292830, 0.9195404, 0.0880133), vec3<f32>(0.0433131, 0.0113623, 0.8955953));
    let wide = to2020 * v;
    let nits = max(wide.x, max(wide.y, wide.z)) * 203.0;
    var band = vec3<f32>(0.0);
    if nits >= 0.1 { band = vec3<f32>(30.0, 30.0, 90.0); }
    if nits >= 5.0 { band = vec3<f32>(0.0, 110.0, 160.0); }
    if nits >= 20.0 { band = vec3<f32>(110.0); }
    if nits >= 32.0 { band = vec3<f32>(60.0, 140.0, 60.0); }
    if nits >= 180.0 { band = vec3<f32>(240.0); }
    if nits >= 230.0 { band = vec3<f32>(240.0, 170.0, 40.0); }
    if nits >= 900.0 { band = vec3<f32>(230.0, 40.0, 40.0); }
    let s = band / 255.0;
    return select(pow((s + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}
// What shows through where the picture is clear: the checkerboard or a plain backdrop.
fn backdrop_at(at: vec2<f32>) -> f32 {
    let grid = (u32(at.x) / 12u + u32(at.y) / 12u) % 2u;
    var checker = select(0.045, 0.075, grid == 0u);
    let backdrop = (params.size.z >> 7u) & 3u;
    if backdrop == 1u { checker = 0.0; } else if backdrop == 2u { checker = 0.18; } else if backdrop == 3u { checker = 1.0; }
    return checker;
}
// A texel of the host's picture as light (premultiplied), clamped to its edge.
fn host_texel(position: vec2<i32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(host_picture));
    let texel = textureLoad(host_picture, clamp(position, vec2<i32>(0), size - vec2<i32>(1)), 0);
    if (params.size.z & 1024u) != 0u { return texel; }
    let decoded = select(pow((texel.rgb + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), texel.rgb / 12.92, texel.rgb <= vec3<f32>(0.04045));
    return vec4<f32>(decoded, texel.a);
}
fn host_filtered(position:vec2<f32>)->vec4<f32> {
    let base=vec2<i32>(floor(position));let weight=fract(position);
    let top=mix(host_texel(base),host_texel(base+vec2<i32>(1,0)),weight.x);
    let bottom=mix(host_texel(base+vec2<i32>(0,1)),host_texel(base+vec2<i32>(1,1)),weight.x);
    return mix(top,bottom,weight.y);
}
fn filtered_pixel(position:vec2<f32>)->vec4<f32> {
    let base=vec2<i32>(floor(position));let weight=fract(position);
    let top=mix(sample_pixel(base),sample_pixel(base+vec2<i32>(1,0)),weight.x);
    let bottom=mix(sample_pixel(base+vec2<i32>(0,1)),sample_pixel(base+vec2<i32>(1,1)),weight.x);
    return mix(top,bottom,weight.y);
}
