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
 if kind==8u && x.w==12. {q+=vec3f(0.234,-0.345,0.105)*style.w*max(0.,1.-abs(p.z)/0.615);}
 if kind==12u {q.y+=0.062*max(0.,0.25-p.z)*sin(3.*time+p.x*5.+p.z*3.);}
 if kind==14u {q.x+=0.015*sin(time*3.+p.z*9.);}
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
 let part=u32(round(s.haze.x));
 var mat=s.mat;
 // Exact base geometry of static, unscaled joints. Original material
 // variation is evaluated from the same interior voxel coordinate.
 if (mat&0x80000000u)!=0u {
  mat=mat&0x7fffffffu;
  let lo=select(vec3i(-16,-16,-20),vec3i(-8,-8,-16),part>=4u);
  let dim=select(vec3i(32,32,44),vec3i(16,20,20),part>=4u);
  let p=clamp(vec3i(floor(s.local*32.))-lo,vec3i(0),dim-vec3i(1));
  let k=u32((p.z*dim.y+p.y)*dim.x+p.x);
  let h=k*2246822519u;
  let roll=((h^(h>>13u))*3266489917u)>>24u;
  if mat%32u!=8u&&roll<42u{mat+=32u*(1u+roll%4u);}
 }
 let kind=mat%32u;
 let tint=textureSample(scales,grainSampler,s.uv).rgb;
 let v=u32(s.effects.x);
 var palette=array<u32,20>(0xf2eee2u,0xe3ded0u,0xcfc9b8u,0xb3ac99u,0x8f8875u,0x55555cu,0x424248u,0x323238u,0x232328u,0x151518u,0xeef0eau,0xdde2dau,0xc3cbc4u,0xa4aea6u,0x7e8a82u,0xe9ead8u,0xd5d8bau,0xb9bf97u,0x939a72u,0x6d7554u);
 let index=min(4u,select(kind-1u,mat/32u,mat>=32u));
 var c=palette[5u*v+index];
 if v==3u && (part==0u||part==1u||part==2u||part==8u||part==10u){
 let p=floor(s.local*32.)/32.;
 if sin(22.*p.x+13.*p.y)+cos(19.*p.z+7.*p.y)>0.95{c=0x587c36u;}
 }
 if v==2u && part==1u {c=0x809cadu;}
 switch kind{
 case 6u:{c=0x09080cu;}
 case 7u:{c=0x80502au;}
 case 8u:{c=0xe2d8c3u;}
 case 9u:{c=0x472b19u;}
 case 10u:{c=0x939296u;}
 case 11u:{c=0x4a6b81u;}
 case 12u:{c=0x7292a6u;}
 case 13u:{c=0x42682au;}
 case 14u:{c=0x729044u;}
 case 15u:{c=0xd93a23u;}
 case 16u,17u:{
 var metal=array<u32,6>(0x0u,0x905730u,0xc8ccd6u,0xf6ce54u,0x58dddcu,0x757d88u);
 c=metal[u32(s.effects.y)];
 if s.effects.y==5. && (u32(floor(s.uv.x*21.+100.))+u32(floor(s.uv.y*21.+100.)))%2u==0u{c=0xb2b7b9u;}
 }
 default:{}
 }
 let light=(0.72+0.41*max(0.,dot(s.normal,scene.sun.xyz))+0.16*s.normal.y)*(0.18+0.82*s.haze.y);
 let shade=select(1.,1.-0.068*f32(mat/32u),kind>=7u);
 let rgb=dye(c)*light*shade*mix(vec3f(1.),tint,0.78);
 return vec4f(mix(rgb,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
