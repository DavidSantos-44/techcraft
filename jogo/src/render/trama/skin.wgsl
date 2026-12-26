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
 if kind==10u && y.w==0. {q.z-=fract(time*1.45+select(0.,0.5,p.x>0.))*0.095;}
 if kind==8u && y.w==0. {q.z+=0.029*sin(style.w*5.+p.x*8.);}
 var world=origin.xyz+basis*q;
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
 if kind==10u && y.w==0. {q.z-=fract(time*1.45+select(0.,0.5,p.x>0.))*0.095;}
 if kind==8u && y.w==0. {q.z+=0.029*sin(style.w*5.+p.x*8.);}
 var world=origin.xyz+basis*q;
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

 let light=0.76+0.44*max(0.,dot(s.normal,scene.sun.xyz))+0.17*s.normal.y;
 let p=vec3u(floor(s.local*32.)+vec3f(100.));
 let seed=(p.x*443u+p.y*7121u+p.z*1291u)*2246822519u;
 let h=(seed^(seed>>15u))*3266489917u;
 if f32(h>>22u)<s.haze.y*1024.{discard;}
 let cave=s.effects.x>0.5;
 var c=select(0x422b20u,0x345370u,cave);
 var emit=0.;
 switch kind{
 case 2u:{c=select(0x543d2cu,0x527493u,cave);}
 case 3u:{c=select(0x926443u,0x94c8e7u,cave);}
 case 4u:{c=select(0x6e5037u,0x7d9db8u,cave);}
 case 5u:{c=select(0x180f0au,0x22374cu,cave);}
 case 6u:{c=0xe0111fu;emit=1.23+0.5*s.effects.y;}
 case 7u:{c=0xfff4dbu;emit=0.19;}
 case 8u:{c=select(0x654332u,0x7d9db8u,cave);}
 case 9u,10u:{c=0x57e33cu;emit=1.28;}
 default:{}
 }
 let rgb=dye(c)*(light*tint*tone+vec3f(emit));
 return vec4f(mix(rgb,vec3f(0.96,0.03,0.012),s.effects.z*0.73),1.);
}
