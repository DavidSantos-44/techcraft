struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
@group(1) @binding(1) var grainSampler:sampler;
struct Surface {
 @builtin(position) clip:vec4f,
 @location(1) normal:vec3f,
 @location(3) @interpolate(flat) mat:u32,
 @location(5) haze:vec2f,
 @location(6) local:vec3f,
 @location(7) @interpolate(flat) part:u32,
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var o:Surface;
 o.clip=scene.camera*vec4f(origin.xyz+basis*p,1.);
 o.clip.z-=min(1.,o.clip.w)*x.w*0.000002;
 o.normal=normalize(basis*n);
 o.mat=mat;
 o.part=u32(x.w);
 o.local=p*32.;
 o.haze=vec2f(origin.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let code=u32(round(s.haze.x));
 let coat=code%16u;
 let p=floor(s.local-s.normal*0.001);
 let m=s.mat%16u;
 var index=coat*4u;
 if m==2u {index+=1u;}
 if m==3u {index+=2u;}
 if m<=4u {
 if coat==3u {
 let blotch=sin(p.x*0.43+p.y*0.26)+cos(p.z*0.47-p.y*0.35);
 if blotch>0.59 {index=0u;}else if blotch< -0.6 {index=4u;}
 }
 if (coat==4u||coat==9u)&&(m==4u||s.part>=4u) {index=select(48u,49u,coat==9u);}
 }else if m<=7u{
 index=select(select(coat*4u+3u,45u,m==6u),46u,m==7u);
 if code>=256u {index=select(coat*4u,45u,p.z==0.);}
 }else if m==8u {index=44u;}
 else if m==9u {index=51u+((code/16u)%16u);}
 else if m==10u {index=47u;}
 else {index=50u;}
 var color=textureLoad(scales,vec2i(i32(index),0),0).rgb;
 if m<=4u{color*=0.91+0.12*fract(sin(dot(p,vec3f(17.3,29.1,5.2)))*317.)+0.05*(f32(s.mat/16u)-0.5);}
 let light=(0.72+0.33*max(0.,dot(s.normal,scene.sun.xyz))+0.14*s.normal.y)*(0.14+0.86*s.haze.y);
 return vec4f(color*select(light,1.15,m==10u),1.);
}
