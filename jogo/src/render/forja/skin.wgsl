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
 var world=origin.xyz+basis*p;
 let kind=(mat&63u)%10u;
 if kind>=4u&&kind<=7u{world.x+=0.013*sin(origin.w*2.+world.y*4.);}
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000001;
 o.normal=normalize(basis*n);
 o.local=p-n*0.002;
 o.uv=select(select(p.xz,p.yz,abs(n.x)>0.5),p.xy,abs(n.z)>0.5)*2.2;
 o.mat=mat;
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
 let mat=s.mat&63u;
 let kind=mat%10u;
 let tone=0.82+0.066*f32(mat/10u);
 let minimum=s.mat>>6u;
 let stage=s.effects.x;
 let atlas=textureLoad(scales,vec2i(fract(s.uv)*512.),0).rgb;
 let p=vec3u(floor(s.local*32.)+vec3f(100.));
 let seed=(p.x*443u+p.y*7121u+p.z*1291u)*2246822519u;
 let h=(seed^(seed>>15u))*3266489917u;
 var c=0xd4cec0u;
 switch kind{
 case 2u:{c=0xaba99du;}
 case 3u:{c=0x555149u;}
 case 4u:{c=0x406031u;}
 case 5u:{c=0x719141u;}
 case 6u:{c=0xed3523u;}
 case 7u:{c=0xffc043u;}
 case 9u:{c=0xff190du;}
 default:{}
 }
 let light=0.74+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.18*s.normal.y;
 var rgb=dye(c)*tone*light;
 if kind<=3u{
 rgb*=atlas*1.13;
 if s.effects.w==2. {rgb=mix(rgb,dye(0x794631u),stage*0.15);}
 else{
 if f32(h>>22u)<stage*stage*17.{rgb=mix(rgb,dye(0x924626u),0.66);}
 if minimum!=0u&&stage>=f32(minimum){rgb=dye(0x412f25u)*tone*(1.3-stage*0.30);}
 }
 }
 if kind==9u{rgb=vec3f(0.88,0.012,0.004)+s.effects.z*vec3f(0.35,0.12,0.06);}
 return vec4f(mix(rgb,vec3f(1.,0.04,0.03),s.effects.y*0.62),1.);
}
