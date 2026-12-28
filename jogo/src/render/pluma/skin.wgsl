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
 @location(2) uv:vec2f,
 @location(3) @interpolate(flat) mat:u32,
 @location(4) @interpolate(flat) effects:vec4f,
 @location(5) haze:vec2f,
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var q=p;
 var world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.local=p-n*0.002;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.4;
 o.mat=mat;
 o.effects=style;
 o.haze=vec2f(x.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 var cell=s.mat;
 let coat=u32(s.effects.x);
 let eye=cell==1u||cell==131u;
 if eye&&s.effects.y>0.5 {cell=108u;}
 if cell==85u||cell==95u||cell==108u||cell==119u||cell==125u{
   let level=select(select(0u,1u,cell==95u),select(2u,select(3u,4u,cell==125u),cell!=108u),cell>=108u);
   var palette=array<u32,20>(85u,95u,108u,119u,125u,26u,30u,36u,43u,50u,5u,9u,14u,19u,24u,86u,92u,107u,123u,130u);
   cell=palette[coat*5u+level];
 }
 let pixel=vec2i(i32(cell%12u),i32(cell/12u))*21+vec2i(10);
 let color=textureLoad(scales,pixel,0).rgb;
 let light=(0.74+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(mix(color*light,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
