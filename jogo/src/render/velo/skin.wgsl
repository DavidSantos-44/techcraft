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
 if style.y==2. && p.y>0.15 && p.z< -0.17 {
    q.x+=0.013*sin(style.w*9.);
 }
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

 var wool=array<u32,16>(368u,360u,313u,216u,384u,226u,348u,123u,260u,50u,198u,56u,197u,106u,281u,19u);
 var natural=array<u32,11>(2u,368u,349u,276u,84u,0u,371u,152u,364u,248u,128u);
 var cell=natural[s.mat];
 var shade=1.;
 if s.mat==1u || s.mat==2u || s.mat==8u {
    var dye=u32(s.effects.x);
    if dye==16u {
      var bands=array<u32,7>(14u,1u,4u,5u,9u,11u,10u);
      let y=select(select(0.7,-0.7,s.effects.y==6.),s.local.y,s.effects.y==1.);
      dye=bands[u32(clamp((0.6-y)*5.84,0.,6.))];
    }
    cell=wool[dye];
    shade=select(select(1.,0.78,s.mat==8u),0.55,s.mat==2u);
 }
 let pixel=vec2i((vec2f(f32(cell%20u),f32(cell/20u))+0.5)*12.8);
 let color=textureLoad(scales,pixel,0).rgb;
 let light=(0.74+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(mix(color*light*shade,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
