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
 var color=textureLoad(scales,pixel,0).rgb;
 if s.mat>=50u && s.mat!=55u && s.mat!=59u {return vec4f(color*1.45,1.);}
 if s.haze.x!=10. && s.mat<40u {var dye=array<vec3f,16>(vec3f(0.94896,1.0,0.99139),vec3f(0.94896,0.21952,0.00837),vec3f(0.57955,0.07383,0.5174),vec3f(0.03847,0.45908,0.7083),vec3f(0.99139,0.69408,0.04299),vec3f(0.21952,0.57955,0.0097),vec3f(0.89938,0.26317,0.40983),vec3f(0.06003,0.07593,0.08241),vec3f(0.34403,0.34403,0.31576),vec3f(0.00456,0.33922,0.33922),vec3f(0.25492,0.02776,0.48777),vec3f(0.04145,0.05459,0.40983),vec3f(0.231,0.0869,0.02776),vec3f(0.1113,0.20471,0.00456),vec3f(0.44232,0.0231,0.01518),vec3f(0.00837,0.00837,0.01113));color=dye[u32(round(s.haze.x))]*(color.b/0.262);}
 let light=(0.84+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(color*light,1.);
}
