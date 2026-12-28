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
 let kind=mat%32u;
 let time=origin.w;
 if kind==13u {q.x+=0.018*sin(time*3.+p.z*9.);}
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
fn dye(id:u32)->vec3f{
 let v=vec3f(f32(id>>16u),f32((id>>8u)&255u),f32(id&255u))/255.;
 return pow(v,vec3f(2.2));
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let kind=s.mat%32u;
 let v=u32(s.effects.x);
 // Palette tiles of the supplied 15 x 15 swatch sheet.
 var ids=array<u32,17>(0u,107u,40u,12u,88u,22u,200u,166u,35u,124u,196u,183u,165u,56u,192u,116u,188u);
 var index=ids[kind];
 if v==1u {
   if kind==1u {index=176u;}
   if kind==2u {index=124u;}
   if kind==3u||kind==4u {index=112u;}
 }
 if v==2u {
   if kind==1u {index=76u;}
   if kind==2u {index=24u;}
   if kind==3u {index=4u;}
 }
 if v==3u && kind==3u {index=96u;}
 let pixel=vec2i(i32(index%15u),i32(index/15u))*17+vec2i(8);
 var color=textureLoad(scales,pixel,0).rgb;
 if kind==16u {
 var metal=array<u32,6>(0x0u,0x905730u,0xc8ccd6u,0xf6ce54u,0x58dddcu,0x757d88u);
 color=dye(metal[u32(s.effects.y)]);
 if s.effects.y==5. && (u32(floor(s.uv.x*21.+100.))+u32(floor(s.uv.y*21.+100.)))%2u==0u{color=dye(0xb2b7b9u);}
 }
 let light=(0.72+0.41*max(0.,dot(s.normal,scene.sun.xyz))+0.16*s.normal.y)*(0.18+0.82*s.haze.y);
 let shade=1.-0.36*f32(s.mat/32u);
 let rgb=select(color*light*shade,color*1.45,kind==6u);
 return vec4f(mix(rgb,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
