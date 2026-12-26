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
 let cell=vec3u(floor(s.local*20.)+vec3f(160.));
 let a=(cell.x*1973u+cell.y*9277u+cell.z*26699u)*2246822519u;
 let h=(a^(a>>13u))*3266489917u;
 let fall=s.haze.y;
 if fall>0.&&f32(h%1024u)<fall*fall*1024.{discard;}
 let light=0.80+0.52*max(0.,dot(s.normal,scene.sun.xyz))+0.19*s.normal.y;
 let tint=mix(scale*1.17,1.,smoothstep(0.04,0.23,footprint));
 let grain=0.8+f32(h%6u)*0.08;
 let pulse=1.05+sin(s.haze.x)*0.32+0.37*s.effects.x+s.effects.y+s.effects.z+fall*3.;
 var c=0x26262du;
 var glow=0.;
 switch s.mat{
 case 2u:{c=0x2b2b31u;}
 case 3u:{c=0x4a4750u;}
 case 4u:{c=0x77727cu;}
 case 5u:{c=0xd8d4c8u;}
 case 6u:{c=0xf3e8ffu;glow=1.;}
 case 7u:{c=0xa855f7u;glow=pulse;}
 case 8u:{c=0xe9d5ffu;glow=pulse;}
 case 9u:{c=0x1d0b2au;}
 case 10u:{c=0x7b1fa2u;glow=0.51;}
 case 11u:{c=0x0a0a0cu;}
 case 12u:{
 let dist=length(s.local.xz*vec2f(4.,2.66667));
 if dist>1.{discard;}
 c=select(0xa855f7u,0xe9d5ffu,dist<0.54);glow=pulse;
 }
 default:{if h%431u==0u{c=0x7b1fa2u;}}
 }
 var rgb=dye(c)*(grain*light*tint+glow);
 if s.mat<=4u&&s.effects.x>0.5{
 let metal=pow(max(dot(s.normal,normalize(vec3f(0.42,0.73,0.65))),0.),6.);
 rgb+=vec3f(0.10,0.085,0.16)*grain*tint*(light+2.*metal);
 }
 rgb+=vec3f(0.06,0.028,0.18)*s.effects.y+vec3f(0.25,0.025,0.41)*(s.effects.w+fall);
 return vec4f(mix(rgb,vec3f(0.89,0.041,0.11),s.effects.z*0.75),1.);
}
