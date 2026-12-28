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
 o.mat=select(mat,4u,mat==1u && p.z < -0.092);
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let pixel=vec2i(i32(s.mat%8u),i32(s.mat/8u))*32+vec2i(16);
 var color=textureLoad(scales,pixel,0).rgb;
 if s.mat==37u || s.mat==48u || s.mat==52u {
  let alpha=textureLoad(scales,pixel,0).a;
  return vec4f(color*(0.52+0.55*s.haze.y),alpha);
 }
 if s.haze.x>1.5 && (s.mat==1u || s.mat==58u){color=vec3f(0.02,0.32,0.77);}
 if fract(s.haze.x*0.5)>0.25{color=mix(color,vec3f(1.,0.02,0.01),0.65);}
 let light=(0.84+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(color*light,1.);
}
