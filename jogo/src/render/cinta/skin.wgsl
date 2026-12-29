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
 @location(6) local:vec3f,
 @location(7) @interpolate(flat) part:u32,
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var o:Surface;
 var local=p;
 var world=origin.xyz+basis*local;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.mat=mat;
 o.part=u32(x.w);
 o.local=p*32.;
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let p=floor(s.local+0.0001);
 let m=s.mat%16u;
 let index=m;
 var color=textureLoad(scales,vec2i(i32(index),0),0).rgb;
 if m!=11u{color*=0.91+0.12*fract(sin(dot(p,vec3f(17.3,29.1,5.2)))*317.)+0.022*(f32(s.mat/16u)-3.);}
 if s.part>=1u && s.part<=9u {
   let ridge=abs(fract((s.local.y+0.83)/1.664)-0.5);
   color*=select(1.0,0.65,ridge>0.385);
 }
 if s.part==10u && m==10u && p.z>=1. && p.y==3. {color=vec3f(0.93);}
 let light=(0.72+0.33*max(0.,dot(s.normal,scene.sun.xyz))+0.14*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*light,1.);
}
