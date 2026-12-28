struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
@group(1) @binding(1) var grainSampler:sampler;
struct Surface {
 @builtin(position) clip:vec4f,
 @location(1) normal:vec3f,
 @location(3) @interpolate(flat) mat:u32,
 @location(5) haze:vec2f,
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var q=p;
 if x.w==4. || x.w==5. {
  let fold=floor(origin.w/1024.)/1023.;
  let lag=(origin.w%1024.)/511.-1.;
  let tip=max(0.,p.x-0.36);
  let a=lag*smoothstep(0.30,0.85,p.x);
  let flex=vec3f(p.x+tip*(cos(a)-1.)-p.z*sin(a),p.y,p.z*cos(a)+tip*sin(a));
  let arc=p.z*3.2;
  let cloak=vec3f(0.16*cos(arc)-0.11*p.x+0.15*sin(arc),0.27*sin(arc)+p.y,0.70*p.x+0.06*p.z);
  q=mix(flex,cloak,fold);
 }
 var world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.mat=select(mat,10u,x.w==1. && mat==14u);
 if x.w==1. && origin.w>0.5 && (mat==10u || mat==11u) {o.mat=2u;}
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 var id=s.mat;
 let color=textureLoad(scales,vec2i(i32(id),0),0).rgb;
 let light=(0.7+0.32*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*light,1.);
}
