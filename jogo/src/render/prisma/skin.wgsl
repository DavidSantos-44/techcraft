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
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var q=p;
 if x.w>=9.&&x.w<=12. {
  let outer=x.w==10.||x.w==12.;
  let u=clamp(abs(p.x)/select(3.,4.2,outer),0.,1.);
  q.z+=0.025*sin(3.14159*u)*sin(y.w-u*1.2)*(1.-z.w)*max(-p.y,0.);
 }
 let world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.normal=normalize(basis*n);
 o.local=p-n*0.003;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.2;
 o.mat=mat;
 o.effects=style;
 o.haze=vec2f(smoothstep(scene.eye.w,scene.fog.w,distance(scene.eye.xyz,world)),origin.w);
 return o;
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
 if s.haze.y>0.&&f32(h%1024u)<s.haze.y*s.haze.y*1024.{discard;}
 let detail=1.-smoothstep(0.03,0.24,footprint);
 let relief=(scale-0.5)*0.83*detail;
 let grain=0.75+f32(h%6u)*0.1;
 let light=0.69+0.44*max(0.,dot(s.normal,scene.sun.xyz))+0.19*s.normal.y;
 var c=0x232329u;
 var glow=0.;
 let power=1.+s.effects.x*1.75+s.effects.y*0.9;
 switch s.mat{
 case 2u:{c=0x9aa0a8u;}
 case 3u:{c=0x7e858eu;}
 case 4u:{c=0x8a8f96u;}
 case 5u:{c=0xc026ffu;glow=2.*power;}
 case 6u:{c=0x8e24aau;glow=power*(0.54+max(0.,s.normal.y)*0.67);}
 case 7u:{c=0x241a30u;}
 case 8u:{c=0x7b1fa2u;glow=0.48;}
 case 9u:{c=0xeee3dbu;}
 case 10u:{c=0x100d17u;}
 case 11u:{c=0x68284bu;}
 default:{if h%113u==0u{c=0x63288au;}}
 }
 var rgb=dye(c)*(light*(grain+relief)+glow*grain);
 if s.mat==5u||s.mat==6u{rgb+=vec3f(0.065,0.015,0.14)*glow;}
 rgb+=vec3f(0.46,0.024,0.055)*s.effects.z+vec3f(0.38,0.035,0.7)*s.haze.y*s.haze.y;
 return vec4f(mix(rgb,scene.fog.rgb,s.haze.x),1.);
}
