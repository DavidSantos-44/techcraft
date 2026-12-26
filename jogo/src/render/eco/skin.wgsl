struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
struct Surface {
 @builtin(position) clip:vec4f,
 @location(0) local:vec3f,
 @location(1) normal:vec3f,
 @location(2) uv:vec2f,
 @location(3) @interpolate(flat) mat:u32,
 @location(4) effects:vec4f,
 @location(5) haze:vec2f,
}
fn body_shared(p:vec3f,n:vec3f,mat:u32,x:vec4f,y:vec4f,z:vec4f,origin:vec4f,style:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 let world=origin.xyz+basis*p;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000001;
 o.normal=normalize(basis*n);
 o.local=p-n*0.002;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.2;
 o.mat=select(mat,12u,x.w==1.&&y.w==2.);
 o.effects=style;
 o.haze=vec2f(origin.w,z.w);
 return o;
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 return body_shared(p,n,mat,x,y,z,origin,style);
}
@vertex fn body_packed(@location(0) p:vec3f,@location(2) mat_normal:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 var normals=array<vec3f,6>(vec3f(1.,0.,0.),vec3f(-1.,0.,0.),vec3f(0.,1.,0.),vec3f(0.,-1.,0.),vec3f(0.,0.,1.),vec3f(0.,0.,-1.));
 let n=normals[min(mat_normal>>29u,5u)];
 return body_shared(p,n,mat_normal&0x1fffffffu,x,y,z,origin,style);
}
fn dye(id:u32)->vec3f{
 let v=vec3f(f32(id>>16u),f32((id>>8u)&255u),f32(id&255u))/255.;
 return pow(v,vec3f(2.2));
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let footprint=max(fwidth(s.uv).x,fwidth(s.uv).y);
 let scale=textureLoad(scales,vec2i(fract(s.uv)*512.),0).r;
 let cell=vec3u(floor(s.local*(32.))+vec3f(160.));
 let a=(cell.x*1973u+cell.y*9277u+cell.z*26699u)*2246822519u;
 let h=(a^(a>>13u))*3266489917u;
 let fall=s.haze.y;
 if fall>0.&&f32(h%1024u)<fall*fall*1024.{discard;}
 let light=0.80+0.52*max(0.,dot(s.normal,scene.sun.xyz))+0.19*s.normal.y;
 let tint=mix(scale*1.17,1.,smoothstep(0.04,0.23,footprint));
 let grain=0.8+f32(s.mat>>4u)*0.08;
 let rage=s.effects.x;
 let pulse=(1.0+sin(s.haze.x)*0.28+rage*0.65+s.effects.y*3.+s.effects.z)*(1.-fall);
 var c=0x0f363du;
 var glow=0.;
 let material=s.mat&15u;
 switch material{
 case 2u:{c=0x0e3038u;}
 case 3u:{c=0x0a242bu;}
 case 4u:{c=0x232c4eu;if s.local.z>1.&&h%11u==0u{c=0x37e8dcu;glow=0.6;}}
 case 7u:{c=0x2ee6d6u;glow=pulse;}
 case 8u:{c=0xd8fffbu;glow=pulse;}
 case 9u:{c=select(0x150f2cu,0x2c2152u,h%3u==0u);if h%3u==1u{c=0x211842u;}}
 case 10u:{c=0x37e8dcu;glow=0.88;}
 case 11u:{c=0x04141au;}
 case 12u:{
 let dist=length(s.local.xz*vec2f(2.5,2.38));
 if dist>1.{discard;}
 c=select(0x2ee6d6u,0xd8fffbu,dist<0.44);glow=pulse;
 }
 default:{
 let p=floor(s.local*32.)/32.;
 let mottle=sin(p.x*14.+sin(p.z*17.))+cos(p.y*14.+p.z*9.);
 if mottle< -1.2{c=0x061a20u;}else if mottle<0.{c=0x0b282fu;}else if mottle>1.25{c=0x14484cu;}
 if abs(mottle+0.62+scale*0.31)<0.048&&h%5u!=0u{c=0x2bd8cbu;glow=0.16+rage*0.66;}
 }
 }
 var rgb=dye(c)*(grain*light*tint+glow);
 if material==7u||material==8u||material==12u{rgb*=1.-smoothstep(0.02,0.56,fall);}
 rgb+=vec3f(0.,0.021,0.022)*s.effects.y;
 return vec4f(mix(rgb,vec3f(0.89,0.041,0.11),s.effects.z*0.75),1.);
}
