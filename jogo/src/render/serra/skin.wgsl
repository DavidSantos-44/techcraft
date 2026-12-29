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
 if x.w==10. {q.y+=max(0.,-p.z-0.16)*(fract(origin.w)-0.45);}
 var world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.mat=mat;
 if x.w==10. {
 let dye=u32(origin.w);
 if mat==7u {o.mat=select(dye,9u,dye==32u);}
 if dye==32u && mat==9u {o.mat=11u;}
 if dye==32u && mat==8u && p.z< -0.18 {o.mat=11u;}
 }
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 var id=s.mat;
 var color=textureLoad(scales,vec2i(i32(id),0),0).rgb;
 if id<=3u {
 if s.haze.x==1. {color*=vec3f(0.35,0.19,0.12);}
 if s.haze.x==2. {color*=vec3f(0.37,0.46,0.62);}
 if s.haze.x==3. {color*=vec3f(1.28,1.46,1.91);}
 }
 let light=(0.62+0.45*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*light,1.);
}
