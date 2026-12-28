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
 var world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.mat=mat;
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let pixel=vec2i(i32(s.mat%8u),i32(s.mat/8u))*32+vec2i(16);
 let texel=textureLoad(scales,pixel,0);
 var color=texel.rgb;
 let v=u32(round(s.haze.x));
 if v>0u && s.mat>4u && s.mat!=48u {
 var body=array<vec3f,5>(vec3f(1.),vec3f(0.39,0.19,0.092),vec3f(1.,0.63,0.05),vec3f(0.19,0.78,0.83),vec3f(0.12,0.20,0.96));
 var gill=array<vec3f,5>(vec3f(1.),vec3f(0.24,0.09,0.055),vec3f(1.,0.28,0.03),vec3f(0.02,0.56,0.58),vec3f(0.37,0.09,0.89));
 let plume=s.mat==25u || s.mat==32u || s.mat==43u;
 color=select(body[v],gill[v],plume)*(0.35*color.r+0.65*color.g+0.4);
 }
 let light=(0.84+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(color*light,texel.a);
}
