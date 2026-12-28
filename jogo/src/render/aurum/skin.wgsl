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
}
@vertex fn body(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) mat:u32,
 @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
 @location(6) origin:vec4f)->Surface {
 let basis=mat3x3f(x.xyz,y.xyz,z.xyz);
 var q=p;
 let part=u32(x.w)%32u;
 if part==0u && abs(p.x)>0.29{
 let bend=(abs(p.x)-0.29)*sin(origin.w*4.5-abs(p.x)*5.);
 q.z+=bend*select(0.08,0.23,p.x>0.);
 }
 if part==1u && p.z<0.{q.y+=p.z*0.17*sin(6.*origin.w+floor(p.x*11.));}
 var world=origin.xyz+basis*q;
 var o:Surface;
 o.clip=scene.camera*vec4f(world,1.);
 o.clip.z-=min(1.,o.clip.w)*f32(part)*0.0000003;
 o.normal=normalize(basis*n);
 o.mat=mat;
 o.haze=vec2f(x.w,max(y.w,z.w));
 return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4f{
 let pixel=vec2i(i32(s.mat%10u),i32(s.mat/10u))*25+vec2i(15);
 var color=textureLoad(scales,pixel,0).rgb;
 let family=(u32(s.haze.x)/32u)%4u;
 let effect=u32(s.haze.x)/128u;
 let skin=s.mat==70u||s.mat==61u||s.mat==79u||s.mat==62u||s.mat==53u||s.mat==77u||s.mat==49u;
 let coat=s.mat==12u||s.mat==16u||s.mat==21u||s.mat==25u||s.mat==30u;
 if family==1u {
 if skin{color*=vec3f(0.96,0.62,0.59);}
 if coat{color*=vec3f(0.08,0.15,0.21);}
 }
 if family==2u{
 if skin{color=color.r*select(vec3f(0.52,0.63,0.43),vec3f(0.15,0.45,0.16),s.mat==61u||s.mat==53u);}
 if coat{color*=vec3f(0.56,0.70,0.54);}
 }
 if effect==1u{color*=vec3f(1.,0.35,0.35);}
 if effect==2u{color*=vec3f(2.,1.7,0.45);}
 if effect==3u{color*=1.45;}
 let light=(0.84+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 return vec4f(color*light,1.);
}
