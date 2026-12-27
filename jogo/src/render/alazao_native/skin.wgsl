struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
@group(1) @binding(1) var hairSampler:sampler;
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
 let kind=mat%16u;
 let time=origin.w;
 if kind==6u{
 let a=0.36*sin(time*2.8+sign(p.x)*1.6);
 let v=p.yz-vec2f(0.,0.18);
 let bent=vec2f(v.x*cos(a)-v.y*sin(a),v.y*cos(a)+v.x*sin(a)+0.18);q.y=bent.x;q.z=bent.y;
 }
 if kind==2u && x.w==3. {q.x+=0.075*p.z*p.z*sin(3.*time+p.z*3.);}
 if kind==2u && x.w==1. {q.x+=0.017*sin(4.*time+p.z*8.);}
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
 let kind=s.mat%16u;
 let tint=textureSample(scales,hairSampler,s.uv).rgb;
 let part=u32(round(s.haze.x));
 let coat=u32(s.effects.x);
 let marks=u32(s.effects.y);
 var skinColor=0xe8e4dau;
 var hair=0xf2eee4u;
 var muzzle=0xd8cfc2u;
 switch coat{
 case 1u:{skinColor=0x9a5426u;hair=0x4a2a12u;muzzle=0x7c421eu;}
 case 2u:{skinColor=0x2b2b30u;hair=0x17171bu;muzzle=0x1d1d21u;}
 case 3u:{skinColor=0x9aa0a4u;hair=0x3c4046u;muzzle=0x7e858bu;}
 case 4u:{skinColor=0xdfa94eu;hair=0xf0e2c0u;muzzle=0xc98f3au;}
 case 5u:{skinColor=0x8a4a22u;hair=0xe8e2d4u;muzzle=0x6e3a18u;}
 case 6u:{skinColor=0x7c421eu;hair=0x1d1712u;muzzle=0x4a2a14u;}
 // Native phenotype ordinal (white, creamy, chestnut, brown, black, gray, dark brown).
 case 8u:{skinColor=0xe8e4dau;hair=0xf2eee4u;muzzle=0xd8cfc2u;}
 case 9u:{skinColor=0xdfbe85u;hair=0xf1dfbeu;muzzle=0xb59467u;}
 case 10u:{skinColor=0xa45e35u;hair=0x774426u;muzzle=0x7c4426u;}
 case 11u:{skinColor=0x80502eu;hair=0x2c2017u;muzzle=0x5b3625u;}
 case 12u:{skinColor=0x2b2b30u;hair=0x17171bu;muzzle=0x1d1d21u;}
 case 13u:{skinColor=0x9aa0a4u;hair=0x555960u;muzzle=0x7e858bu;}
 case 14u:{skinColor=0x4a3024u;hair=0x201814u;muzzle=0x37251cu;}
 default:{}
 }
 let p=floor(s.local*32.)/32.;
 if coat==6u && part>=4u && part<12u {skinColor=0x241812u;}
 if coat==5u && sin(p.y*8.+p.x*5.)+cos(p.z*12.+p.y*3.)+0.37*sin(p.x*23.-p.z*18.)>0.47 {skinColor=0xf8f4ebu;}
 if coat==3u{
 let cell=p*6.;
 let drift=0.2*sin(floor(cell).yzx*32.+floor(cell).zxy*18.);
 if length(fract(cell)-0.5+drift)<0.36 {skinColor=0xc3c9ceu;}
 }
 var c=skinColor;
 switch kind{
 case 2u:{c=hair;}
 case 3u:{c=muzzle;}
 case 4u:{c=0x231f25u;}
 case 5u:{c=0x120d0cu;}
 case 7u:{c=0xffffffu;}
 case 8u:{c=0xac2126u;}
 case 9u:{c=0x512a16u;}
 case 10u:{c=0xe5bf62u;}
 case 11u:{
 c=0x8a5a34u;
 switch u32(s.effects.z){
 case 2u:{c=0xc9ccd2u;}
 case 3u:{c=0xe8c84au;}
 case 4u:{c=0x5fd8d2u;}
 default:{}
 }}
 default:{}
 }
 if marks<8u {
  if ((marks&1u)!=0u&&(s.mat&64u)!=0u)||((marks&2u)!=0u&&(s.mat&16u)!=0u)||((marks&4u)!=0u&&(s.mat&32u)!=0u){c=0xf9f6efu;}
 } else if kind==1u || kind==3u {
  let spot=sin(p.x*22.+p.z*13.)+cos(p.y*17.-p.z*9.);
  if marks==9u&&((s.mat&64u)!=0u||(s.mat&16u)!=0u){c=0xf9f6efu;}
  if marks==10u&&((s.mat&32u)!=0u||(part==0u&&spot> -0.30)){c=0xf9f6efu;}
  if marks==11u&&spot>1.30{c=0xf9f6efu;}
  if marks==12u&&spot>1.30{c=0x30251fu;}
 }
 let sun=max(0.,dot(s.normal,scene.sun.xyz));
 let light=(0.67+sun*0.51+s.normal.y*0.14)*(0.18+0.82*s.haze.y);
 let rgba=dye(c)*light*mix(vec3f(1.),tint,0.77);
 return vec4f(mix(rgba,vec3f(0.95,0.05,0.025),s.effects.w*0.74),1.);
}
