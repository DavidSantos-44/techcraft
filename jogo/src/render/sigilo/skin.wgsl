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
 var point=p;
 if style.x==11. && p.z < -0.18 {
   point.y+=sin(style.y*8.+p.x*14.)*(-p.z-0.18)*0.32;
 }
 let world=origin.xyz+basis*point;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.normal=normalize(basis*n);
 o.local=p;
 o.mat=mat;
 o.effects=style;
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let c=textureLoad(scales,vec2i(i32(s.mat),0),0).rgb;
 let kind=s.effects.x;
 let magic=kind==8. || kind==9.;
 let eye=s.mat==154u || s.mat==150u;
 let gain=(0.82+0.16*s.normal.y+0.10*s.normal.x)*(0.38+0.62*clamp(scene.daylight.g,0.,1.));
 if magic { return vec4f(c*(1.55+0.4*sin(s.effects.y*9.)),1.); }
 if eye {return vec4f(c*select(1.,1.5,s.mat==154u),1.);}
 return vec4f(c*gain,s.effects.z);
}
@fragment fn trace(s:Surface)->@location(0) vec4f{
 return vec4f(0.38,0.59,1.,s.effects.z*select(0.13,0.86,s.mat>=150u));
}
