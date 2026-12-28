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
 let pixel=vec2i(i32(s.mat%10u),i32(s.mat/10u))*25+vec2i(13);
 var color=textureLoad(scales,pixel,0).rgb;
 let breed=s.haze.x;
 if s.mat==83u && breed==2. {color=vec3f(1.,0.58,0.07);}
 if s.mat==57u || s.mat==52u {
 if breed==0. {color=vec3f(1.,0.83,0.53)*color.g;}
 }
 if (s.mat>=11u && s.mat<=20u) || s.mat==43u {
 let shade=0.18+color.g*1.95;
 if breed==0. {color=vec3f(1.,0.21,0.017)*shade;}
 if breed==2. {color=vec3f(1.,0.96,0.86)*shade;}
 if s.mat==43u && breed==1. {color=vec3f(0.32,0.75,0.92);}
 if s.mat==43u && breed==2. {color=vec3f(1.,0.57,0.38);}
 }
 let light=(0.74+0.35*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*light,1.);
}
