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
 let flags=u32(origin.w);
 if ((flags&7u)==3u && mat<=4u){
 let cell=vec3i(floor(p*4.0));
 var h=bitcast<u32>(cell.x)*743u ^ bitcast<u32>(cell.y)*157u ^ bitcast<u32>(cell.z)*991u ^ (flags>>4u) ^ u32(x.w)*71u;
 h=(h^(h>>16u))*2654435761u;
 o.mat=mat+select(16u,0u,(h>>24u)<102u);
 }
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 var id=s.mat;
 let flags=u32(round(s.haze.x));
 let coat=flags&7u;
 let row=select(coat,id>>4u,coat==3u && (id&15u)<=4u);
 let color=textureLoad(scales,vec2i(i32(id&15u),i32(row)),0).rgb;
 if coat==5u && id==7u{return vec4f(color,1.);}
 let light=(0.7+0.32*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(select(color,color*vec3f(1.,0.26,0.26)+vec3f(0.28,0.,0.),(flags&8u)!=0u)*light,1.);
}
