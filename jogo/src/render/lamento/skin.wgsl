struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
@group(1) @binding(1) var grainSampler:sampler;
struct Surface {
 @builtin(position) clip:vec4f,
 @location(0) local:vec3f,
 @location(1) normal:vec3f,

 @location(3) @interpolate(flat) mat:u32,
 @location(4) @interpolate(flat) effects:vec4f,

}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 let world=origin.xyz+basis*p;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.normal=normalize(basis*n);
 o.local=p;
 o.mat=mat;
 o.effects=style;
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let id=s.mat;
 let pixel=vec2i((vec2f(f32(id%12u),f32(id/12u))+0.5)*(256./12.));
 let c=textureLoad(scales,pixel,0).rgb;
 let kind=s.effects.x;
 if kind==5. {
 let r=length(s.local.xy)*32.;
 if r>1. {discard;}
 return vec4f(0.,0.,0.,0.45*(1.-r*r));
 }
 if kind==4. {
   if s.effects.z>1.5 {return vec4f(1.,0.32,0.015,s.effects.y);}
   if s.effects.z>0.5 {return vec4f(0.19,0.16,0.16,0.52*s.effects.y);}
   return vec4f(0.48,0.65,0.76,0.74*s.effects.y);
 }
 let hot=kind==3. || (kind==2. && (id==128u || id==100u || id==70u && s.local.z>0.));
 let shade=0.78+0.16*s.normal.y+0.12*s.normal.x;
 let gain=select(shade*(0.36+0.64*clamp(scene.daylight.g,0.,1.)),1.15,hot);
 return vec4f(mix(c*gain,vec3f(1.,0.03,0.01),s.effects.z),1.);
}
