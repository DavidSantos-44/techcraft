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
 let flags=u32(round(s.haze.x));
 let pixel=vec2i(i32(s.mat%13u),i32(s.mat/13u)) * 256 / 13 + vec2i(9);
 let texel=textureLoad(scales,pixel,0);
 if s.mat==43u && (flags&1u)==0u && (flags&4u)==0u {return vec4f(vec3f(0.88,0.46,0.0)*(0.14+0.86*s.haze.y),1.);}
 var color=texel.rgb;
 if (flags&8u)!=0u {
   return vec4f(color*(0.53+0.53*s.haze.y),select(texel.a,0.22,(flags&16u)!=0u));
 }
 if (flags&4u)!=0u {return vec4f(1.,0.08,0.03,1.);}
 if (flags&2u)!=0u && (s.mat==2u || s.mat==122u){color=vec3f(0.86,0.44,0.01);}
 if (flags&1u)!=0u {
   if s.mat==2u || s.mat==122u {return vec4f(1.,0.012,0.006,1.);}
   if s.mat==43u {color=vec3f(0.01,0.006,0.003);}
   else if s.mat>=100u{color.g*=0.34;}
   if s.mat==36u {color=vec3f(0.75,0.01,0.003);}
 }
 let light=(0.88+0.31*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*light,1.);
}
