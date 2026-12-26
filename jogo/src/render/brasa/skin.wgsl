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
 let kind=mat%16u;
 let time=origin.w;
 if kind==9u||kind==11u{
 let tick=floor(time*9.);
 q.x+=0.052*sin(29.*p.z+tick*7.1);q.y+=0.061*cos(21.*p.z+tick*4.7);
 }
 if kind==10u{q.z+=fract(time*0.67+p.x*7.+p.y*11.)*0.48;}
 var world=origin.xyz+basis*q;
 if (kind==3u||kind==4u)&&y.w==0.{world.x+=0.014*sin(time*2.+p.z*4.+x.w);}
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000001;
 o.normal=normalize(basis*n);
 o.local=p-n*0.002;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.4;
 o.mat=mat;
 o.effects=style;
 o.haze=vec2f(origin.w,z.w);
 return o;
}
@vertex fn body_packed(@location(0) p:vec3f,@location(2) mat_normal:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f,@location(7) style:vec4f)->Surface {
 var normals=array<vec3f,6>(vec3f(1.,0.,0.),vec3f(-1.,0.,0.),vec3f(0.,1.,0.),vec3f(0.,-1.,0.),vec3f(0.,0.,1.),vec3f(0.,0.,-1.));
 let n=normals[min(mat_normal>>29u,5u)];
 let mat=mat_normal&0x1fffffffu;
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var q=p;
 let kind=mat%16u;
 let time=origin.w;
 if kind==9u||kind==11u{
 let tick=floor(time*9.);
 q.x+=0.052*sin(29.*p.z+tick*7.1);q.y+=0.061*cos(21.*p.z+tick*4.7);
 }
 if kind==10u{q.z+=fract(time*0.67+p.x*7.+p.y*11.)*0.48;}
 var world=origin.xyz+basis*q;
 if (kind==3u||kind==4u)&&y.w==0.{world.x+=0.014*sin(time*2.+p.z*4.+x.w);}
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000001;
 o.normal=normalize(basis*n);
 o.local=p-n*0.002;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.4;
 o.mat=mat;
 o.effects=style;
 o.haze=vec2f(origin.w,z.w);
 return o;
}
fn dye(id:u32)->vec3f{
 let v=vec3f(f32(id>>16u),f32((id>>8u)&255u),f32(id&255u))/255.;
 return pow(v,vec3f(2.2));
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let kind=s.mat%16u;
 let tint=textureLoad(scales,vec2i(fract(s.uv)*512.),0).rgb;
 let tone=0.69+0.125*f32(s.mat/16u);
 let fuse=s.effects.x;
 let light=0.76+0.44*max(0.,dot(s.normal,scene.sun.xyz))+0.17*s.normal.y;
 let p=vec3u(floor(s.local*32.)+vec3f(100.));
 let seed=(p.x*443u+p.y*7121u+p.z*1291u)*2246822519u;
 let h=(seed^(seed>>15u))*3266489917u;
 if f32(h>>22u)<s.haze.y*1024.{discard;}
 var c=0x508036u;
 var emit=0.;
 switch kind{
 case 2u:{c=0x86ae39u;}
 case 3u:{c=0xaac944u;}
 case 4u:{c=0x315d29u;}
 case 5u:{c=0x23231cu;}
 case 6u:{c=0xff7a14u;emit=0.63+fuse*2.6;}
 case 7u:{c=0x060e0bu;}
 case 8u:{c=0x16412au;emit=0.13;}
 case 9u:{c=0x7fd4ffu;emit=1.17+0.31*sin(s.haze.x*33.+s.local.z*6.);}
 case 10u:{c=0xff7a14u;emit=1.+fuse*2.;if fract(s.haze.x*0.67+s.local.x*7.+s.local.y*11.)>0.53+fuse*0.45{discard;}}
 case 11u:{c=0x2f9dffu;emit=1.4;}
 default:{
 let m=sin(s.local.x*21.+s.local.y*16.)+cos(s.local.z*21.+s.local.y*11.);
 if m>0.77{c=0x729930u;}else if m< -0.49{c=0x2d602du;}
 }}
 var rgb=dye(c)*(light*tint*tone+vec3f(emit));
 rgb=mix(rgb,vec3f(1.),s.effects.y);
 rgb=mix(rgb,vec3f(0.96,0.03,0.012),s.effects.z*0.73);
 return vec4f(mix(rgb,vec3f(0.22,0.72,1.),s.effects.w),1.);
}
