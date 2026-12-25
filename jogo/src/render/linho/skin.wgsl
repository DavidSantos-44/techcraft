struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
struct Surface {
 @builtin(position) clip:vec4f,
 @location(0) local:vec3f,
 @location(1) light:vec3f,
 @location(2) @interpolate(flat) ids:vec4u,
 @location(3) effect:vec4f,
 @location(4) uv:vec2f,
}
// The voxel grid snaps independent pieces onto identical planes. Resolve
// ties in clip space without moving the silhouette, UVs or joint pivots.
fn layer(part:u32)->f32 {
 switch part {
  case 1u,7u,9u,10u:{return 1.;} // head, apron, legs
  case 3u,4u,8u:{return 2.;} // sleeves, belt
  case 11u,12u,13u,14u,16u,18u,19u,28u:{return 3.;} // outer cloth
  case 2u,6u,15u,30u:{return 4.;} // nose, lower forearm, flower, ingot
  case 5u,17u,20u:{return 5.;} // upper forearm and eyewear
  case 21u,22u,23u,24u,25u,26u,27u:{return 6.;} // tools
  default:{return 0.;}
 }
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 let world=origin.xyz+basis*p;
 let normal=normalize(basis*n);
 let sun=0.78+0.32*max(dot(normal,scene.sun.xyz),0.)+0.08*normal.y;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 // Use a bounded clip offset per layer, decreasing in NDC with distance
 // to keep the accessories behind nearby terrain.
 o.clip.z-=layer(u32(z.w))*min(o.clip.w,1.)*0.00000762939453125;
 o.light=max(vec3f(0.26),max(scene.daylight.rgb*style.x,vec3f(1.,0.8,0.6)*style.y))*sun;
 o.local=p-n*0.001;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*3.;
 o.ids=vec4u(mat,u32(x.w),u32(y.w),u32(z.w));
 o.effect=vec4f(origin.w,style.z,style.w,smoothstep(scene.eye.w,scene.fog.w,distance(scene.eye.xyz,world)));
 return o;
}
fn dye(b:u32)->u32{
 switch b {
 case 1u:{return 0xd6bf92u;} case 2u:{return 0xb0521cu;}
 case 3u:{return 0x33543au;} case 4u:{return 0xd7dee8u;}
 case 5u:{return 0x5c6038u;} case 6u:{return 0x437a28u;}
 default:{return 0x5d3a24u;}
 }}
fn cloth(job:u32,b:u32)->u32{
 switch job {
 case 1u:{return 0x7a1f1fu;} case 3u:{return 0x4d2472u;}
 case 5u:{return 0x47647bu;} case 9u:{return 0x408340u;}
 default:{return dye(b);}
 }}
fn rgb(c:u32)->vec3f{
 let v=vec3f(f32(c>>16u),f32((c>>8u)&255u),f32(c&255u))/255.;
 return pow(v,vec3f(2.2));
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let mat=s.ids.x; let b=s.ids.y; let job=s.ids.z; let part=s.ids.w;
 let cell=vec3i(floor(s.local*32.));
 let x=i32(floor(abs(s.local.x)*32.)); let z=cell.z;
 let u=cell.x+32; let front=cell.y>=6;
 let gold=0xf1bd56u;
 let cream=0xffedcfu;
 var c=cloth(job,b);
 var shade=1.;
 var glow=0.;
 let h=vec3u(cell+vec3i(64));
 let hash=(h.x*1973u+h.y*9277u+h.z*26699u)*2246822519u;
 let grain=(hash^(hash>>13u))%61u;
 switch mat {
 case 1u:{
  if part==12u||part==3u||part==4u||z<=15 {c=dye(b);}
  if part==0u {
   if z<=15 && z>=12 {
    switch b {
     case 0u:{if z==12||z==15||((u+z/2)%5)<2{c=gold;}}
     case 1u:{c=select(0x137674u,gold,z==12||z==15);}
     case 2u:{if abs(u%6-3)==z-12{c=cream;}else if z==12{c=0x582725u;}}
     case 3u:{if (u+z)%4==0||z==12{c=0xd6b588u;}}
     case 4u:{if (u+z)%4==0||z==12{c=0x6498bcu;}}
     case 5u:{if (u-z)%5<2{c=0xb9945cu;}}
     default:{if abs(u%6-3)+abs(z-14)<3{c=0xaed34cu;}}
    }
   }
   if z>15&&x%5==2{shade=0.78;}
   if front&&abs(z-37-x/2)==0{c=gold;}
   if job==5u&&z>15&&((u+z)%6==0||(u-z+64)%6==0){c=0xabc2b9u;}
   if (job==1u||job==3u)&&(x==1||z==16){c=gold;}
  }
  if part==5u||part==6u{
   shade=select(0.68,1.32,part==5u);
   if z==30||z==37{shade=0.46;}
   if part==5u&&cell.x==3||part==6u&&cell.x== -4{c=dye(b);shade=0.53;}
  }
 }
 case 2u:{
  c=0xbd7954u;
  if cell.y>=6{
   if x<=6&&z>=53&&z<=54{c=0x322021u;}
   if x>=2&&x<=6&&z>=50&&z<=51&&s.effect.x<0.5{
    c=select(0xfaf2dcu,0x199355u,x<=4);glow=0.18;
    if x==2{c=0x12352eu;} if x==4&&z==51{c=0x85f6b4u;}
   }
   if x>=5&&x<=7&&z==48{c=0xac5844u;}
   if x<4&&z==43{c=0x64312au;}
  }
 }
 case 3u:{if x>=1{shade=0.83;}c=select(0xa8593du,0x884632u,z<43);}
 case 4u,5u,6u:{
  c=0xbba083u;
  switch job{
   case 0u:{c=0xe2c690u;}
   case 2u:{c=0x69412eu;if grain<15u{c=0x3a302cu;}}
   case 4u:{c=0xf6ecddu;}
   case 6u:{c=select(0xedce8eu,0x818d73u,u%4==0||z%4==0);}
   default:{}
  }
  if mat==5u{shade=0.72;}
  if mat==6u{shade=1.16;}
  if (x==7&&z%2==0)||(z==12&&x%2==0)||(mat==5u&&(x==1||x==6)&&z%2==0){c=cream;}
 }
 case 7u:{c=0x462b21u;if part==8u{if job==8u{c=0xcca367u;}else if front&&x<3{c=gold;}}}
 case 8u:{c=select(gold,cream,b==3u);}
 case 9u:{c=0x584337u;} case 10u:{c=0x39241fu;} case 11u:{c=0x1c171au;}
 case 12u:{c=0xe2b879u;} case 13u:{c=0xeee4d1u;}
 case 14u:{c=cream;} case 15u:{c=gold;if part==29u{glow=1.;c=0x81ff83u;}}
 case 16u:{c=select(0xfe779eu,0xff8218u,b==6u);}
 case 17u:{c=select(0xd89732u,0xffda68u,(u+z)%3==0);}
 case 18u:{c=0xaa2926u;} case 19u:{c=0x283c5cu;}
 case 20u:{c=0x596776u;} case 21u:{c=0xc1cfdau;}
 case 22u:{c=select(0x96724bu,cream,(u+z)%4==0);}
 default:{}
 }
 // Fade the weave towards its mean before a pixel covers a whole thread.
 let footprint=fwidth(s.uv)*24.;
 let detail=1.-smoothstep(0.35,1.,max(footprint.x,footprint.y));
 let thread=vec2u(fract(s.uv)*24.);
 let weave=f32((thread.x+thread.y)%2u)*0.08+0.96;
 let tone=min(5u,(grain+((hash>>21u)%13u))/12u);
 let tint=shade*(0.825+0.07*f32(tone))*select(mix(1.,weave,detail),1.,s.effect.y>0.);
 let color=rgb(c)*(s.light*tint+vec3f(glow));
 return vec4f(mix(mix(color,vec3f(0.8,0.03,0.04),s.effect.z*0.46),scene.fog.rgb,s.effect.w),1.);
}
