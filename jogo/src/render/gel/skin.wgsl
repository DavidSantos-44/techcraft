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
 let pixel=vec2i((vec2f(f32(id%9u),f32(id/9u))+0.5)*(256./9.));
 let c=textureLoad(scales,pixel,0).rgb;
 let shade=0.88+0.16*s.normal.y+0.07*s.normal.x;
 let edge=select(0.,0.12,id>=64u);
 var rgb=mix(c*shade+vec3f(edge),vec3f(1.,0.025,0.01),s.effects.y);
 var alpha=s.effects.x;
 if alpha==0.31{
   let inner=max(max(abs(s.local.x),abs(s.local.y)),abs(s.local.z))<0.44;
   alpha=select(0.31+0.05*s.local.z,0.065,inner);
   // Reduce glare directly over the eyes and mouth.
   if s.local.y>0.35 {
     let w=smoothstep(0.22,0.42,max(abs(s.local.x),abs(s.local.z)));
     rgb*=mix(0.10,1.,w);
   }
 }
 return vec4f(rgb,alpha);
}
