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
 let pixel=vec2i((vec2f(f32(id%11u),f32(id/11u))+0.5)*(256./11.));
 let c=textureLoad(scales,pixel,0).rgb;
 let kind=s.effects.x;
 if kind==5. {
 let r=length(s.local.xy)*32.;
 if r>1. {discard;}
 return vec4f(0.,0.,0.,0.45*(1.-r*r));
 }
 if kind==4. {
 if s.effects.y<0. {return vec4f(0.26,0.25,0.28,-s.effects.y);}
 return vec4f(1.,0.38+0.45*s.effects.y,0.045,s.effects.y);
 }
 let gain=0.93+0.09*s.normal.y+0.05*s.normal.x;
 return vec4f(mix(c*gain,vec3f(1.,0.03,0.01),s.effects.z),1.);
}
