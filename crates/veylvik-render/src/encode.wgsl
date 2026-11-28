// hdr: 0 SDR, 1 PQ (HDR10), 2 HLG; nits of reference white (1.0); a PQ picture's peak.
struct Params { size: vec4<u32>, matte: vec4<f32>, options: vec4<u32>, hdr: vec4<f32> }
@group(0) @binding(0) var<storage, read> pixels: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> packed: array<u32>;
@group(0) @binding(2) var<uniform> p: Params;
// An HDR10 frame's light as written, in nits: sums of each pixel's brightest channel over
// 256 slots, then the brightest of all.
@group(0) @binding(3) var<storage, read_write> light: array<atomic<u32>, 257>;
var<workgroup> group_sum: atomic<u32>;
var<workgroup> group_brightest: atomic<u32>;
fn pixel(x:i32,y:i32)->vec4<f32> { let q=vec2<u32>(clamp(vec2<i32>(x,y),vec2<i32>(0),vec2<i32>(p.size.xy)-1)); return pixels[q.y*p.size.x+q.x]; }
fn sample_at(q:vec2<f32>)->vec4<f32> {
 let lo=vec2<i32>(floor(q)); let f=fract(q);
 return mix(mix(pixel(lo.x,lo.y),pixel(lo.x+1,lo.y),f.x),mix(pixel(lo.x,lo.y+1),pixel(lo.x+1,lo.y+1),f.x),f.y);
}
// ACES 1.0 RRT + sRGB ODT, Stephen Hill's fit; mirrors veylvik_render::display::filmic.
fn filmic(rgb:vec3<f32>)->vec3<f32> {
 let input=mat3x3<f32>(vec3<f32>(0.59719,0.07600,0.02840),vec3<f32>(0.35458,0.90834,0.13383),vec3<f32>(0.04823,0.01566,0.83777));
 let output=mat3x3<f32>(vec3<f32>(1.60475,-0.10208,-0.00327),vec3<f32>(-0.53108,1.10813,-0.07276),vec3<f32>(-0.07367,-0.00605,1.07602));
 let v=input*max(rgb,vec3<f32>(0.0));
 let t=(v*(v+0.0245786)-0.000090537)/(v*(0.983729*v+0.4329510)+0.238081);
 return clamp(output*t,vec3<f32>(0.0),vec3<f32>(1.0));
}
// The PQ curve (SMPTE ST 2084) of light in nits.
fn pq(nits:vec3<f32>)->vec3<f32> {
 let y=pow(clamp(nits/10000.0,vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(0.1593017578125));
 return pow((0.8359375+18.8515625*y)/(1.0+18.6875*y),vec3<f32>(78.84375));
}
// The HLG curve (BT.2100) of normalised scene light.
fn hlg(e:vec3<f32>)->vec3<f32> {
 let c=clamp(e,vec3<f32>(0.0),vec3<f32>(1.0));
 return select(0.17883277*log(max(12.0*c-0.28466892,vec3<f32>(1e-6)))+0.55991073,sqrt(3.0*c),c<=vec3<f32>(1.0/12.0));
}
fn hdr()->bool { return p.hdr.x>0.5; }
fn hlg_mode()->bool { return p.hdr.x>1.5; }
// The picture at one output pixel: resized and cropped, premultiplied.
fn sampled(x:u32,y:u32)->vec4<f32> {
 let scale=min(f32(p.size.z)/f32(p.size.x),f32(p.size.w)/f32(p.size.y));
 let offset=(vec2<f32>(p.size.zw)-vec2<f32>(p.size.xy)*scale)*0.5;
 let centre=(vec2<f32>(f32(x)+0.5,f32(y)+0.5)-offset)/scale;
 var c=vec4<f32>(0.0);
 if all(centre>=vec2<f32>(0.0)) && all(centre<vec2<f32>(p.size.xy)) {
  if scale>=1.0 { c=sample_at(centre-0.5); }
  else {
   let low=max(centre-vec2<f32>(0.5/scale),vec2<f32>(0.0));
   let high=min(centre+vec2<f32>(0.5/scale),vec2<f32>(p.size.xy));
   var sum=vec4<f32>(0.0);var weight=0.0;
   for(var sy=i32(floor(low.y));sy<i32(ceil(high.y));sy++) {
    for(var sx=i32(floor(low.x));sx<i32(ceil(high.x));sx++) {
     let w=max(0.0,min(high.x,f32(sx+1))-max(low.x,f32(sx)))*max(0.0,min(high.y,f32(sy+1))-max(low.y,f32(sy)));
     sum+=pixel(sx,sy)*w;weight+=w;
    }
   }
   c=sum/max(weight,0.00001);
  }
 }
 return c;
}
// HDR light of a sampled pixel: the matte under, Rec.709 primaries to Rec.2020 (BT.2087).
// PQ: nits (1.0 at reference white), held under the peak by scaling the whole pixel so its
// hue stays; HLG: normalised scene light (reference white 0.265, 75% signal), held under 1.
fn hdr_light(c:vec4<f32>)->vec3<f32> {
 let scene=c.rgb+p.matte.rgb*(1.0-clamp(c.a,0.0,1.0));
 let to2020=mat3x3<f32>(vec3<f32>(0.6274039,0.0690973,0.0163914),vec3<f32>(0.3292830,0.9195404,0.0880133),vec3<f32>(0.0433131,0.0113623,0.8955953));
 let wide=max(to2020*scene,vec3<f32>(0.0));
 let value=select(wide*p.hdr.y,wide*0.26496256,hlg_mode());
 let top=select(p.hdr.z,1.0,hlg_mode());
 let most=max(value.x,max(value.y,value.z));
 return select(value,value*(top/most),most>top);
}
fn hdr_code(l:vec3<f32>)->vec3<f32> { return select(pq(l),hlg(l),hlg_mode()); }
fn rgb(x:u32,y:u32)->vec3<f32> {
 let c=sampled(x,y);
 if hdr() { return hdr_code(hdr_light(c)); }
 var colour=c.rgb;
 // Filmic display transform (matte.w = 1) on unpremultiplied colour, before the matte.
 if p.matte.w>0.5 && c.a>0.0 { let a=clamp(c.a,0.0,1.0); colour=filmic(c.rgb/a)*a; }
 let linear=clamp(colour+p.matte.rgb*(1.0-clamp(c.a,0.0,1.0)),vec3<f32>(0.0),vec3<f32>(1.0));
 return select(1.099*pow(linear,vec3<f32>(0.45))-0.099,4.5*linear,linear<vec3<f32>(0.018));
}
fn channel(i:u32)->u32 {
 let area=p.size.z*p.size.w; var value=0.0;var chroma=false;
 // Rec.709's luma weights, or Rec.2020's (non-constant luminance) for HDR10.
 var k=vec3<f32>(0.2126,0.7152,0.0722); var spread=vec2<f32>(1.8556,1.5748);
 if hdr() { k=vec3<f32>(0.2627,0.6780,0.0593); spread=vec2<f32>(1.8814,1.4746); }
 if i<area {
  var c:vec3<f32>;
  if hdr() {
   let l=hdr_light(sampled(i%p.size.z,i/p.size.z));
   // HDR10's light levels: each pixel's brightest channel, as written.
   if !hlg_mode() {
    let most=u32(round(max(l.x,max(l.y,l.z))));
    atomicAdd(&group_sum,most); atomicMax(&group_brightest,most);
   }
   c=hdr_code(l);
  } else { c=rgb(i%p.size.z,i/p.size.z); }
  value=dot(c,k);
 }
 else {
  chroma=true;let uv=i-area;let cx=(uv/2u)%(p.size.z/2u);let cy=(uv/2u)/(p.size.z/2u);
  let c=(rgb(cx*2u,cy*2u)+rgb(cx*2u+1u,cy*2u)+rgb(cx*2u,cy*2u+1u)+rgb(cx*2u+1u,cy*2u+1u))*0.25;
  let l=dot(c,k);value=select((c.b-l)/spread.x,(c.r-l)/spread.y,(uv%2u)==1u);
 }
 if p.options.x==10u { return u32(round(clamp(select(64.0+876.0*value,512.0+896.0*value,chroma),0.0,1023.0)))<<6u; }
 return u32(round(clamp(select(16.0+219.0*value,128.0+224.0*value,chroma),0.0,255.0)));
}
// Optional linear DMA-BUF layout includes row padding and a page-aligned UV plane.
fn stored_channel(i:u32)->u32 {
 if p.options.y==0u { return channel(i); }
 let pitch=p.options.y; let uv=p.options.z;
 if i<uv {
  let x=i%pitch;let y=i/pitch;
  if x>=p.size.z || y>=p.size.w { return 0u; }
  return channel(y*p.size.z+x);
 }
 let x=(i-uv)%pitch;let y=(i-uv)/pitch;
 if x>=p.size.z || y>=p.size.w/2u { return 0u; }
 return channel(p.size.z*p.size.w+y*p.size.z+x);
}
@compute @workgroup_size(64) fn encode(@builtin(global_invocation_id) id:vec3<u32>, @builtin(num_workgroups) groups:vec3<u32>, @builtin(workgroup_id) group:vec3<u32>, @builtin(local_invocation_index) local:u32) {
 if local==0u { atomicStore(&group_sum,0u); atomicStore(&group_brightest,0u); }
 workgroupBarrier();
 let index=id.x+id.y*groups.x*64u;
 let per=select(4u,2u,p.options.x==10u);let count=select(p.size.z*p.size.w*3u/2u,p.options.w,p.options.y!=0u);
 if index*per<count {
  var value=0u;
  for(var n=0u;n<per;n++) { let i=index*per+n; if i<count { value|=stored_channel(i)<<(n*(32u/per)); } }
  packed[index]=value;
 }
 workgroupBarrier();
 // One workgroup's light goes to the totals at once (a slot holds at most a 256th of the
 // pixels, so 8192 x 8192 at 10000 nits stays inside 32 bits).
 if local==0u {
  let sum=atomicLoad(&group_sum);
  if sum>0u { atomicAdd(&light[(group.x+group.y*groups.x)%256u],sum); }
  atomicMax(&light[256],atomicLoad(&group_brightest));
 }
}
