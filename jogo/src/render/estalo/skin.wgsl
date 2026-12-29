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
 if s.effects.x==11. && s.effects.z>0. {return vec4f(0.36,0.28,0.17,1.);}
 let resin=s.mat>=70u;
 let dormant=s.effects.x==10. && s.effects.z==0. && resin;
 let id=select(s.mat,4u+s.mat%4u,dormant);
 let pixel=vec2i((vec2f(f32(id%10u),f32(id/10u))+0.5)*51.2);
 let c=textureLoad(scales,pixel,0).rgb;
 let light=clamp(scene.daylight.g,0.,1.);
 if resin && !dormant {
   let core=select(c,vec3f(1.,0.72,0.12),id==84u);
   return vec4f(core*s.effects.y*(1.45-0.35*light),1.);
 }
 let shade=0.81+0.16*s.normal.y+0.11*s.normal.x;
 return vec4f(c*shade*(0.24+0.76*light),1.);
}
