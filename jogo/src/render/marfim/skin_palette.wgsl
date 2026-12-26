struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(0) var scales:texture_2d<f32>;
@group(1) @binding(1) var grainSampler:sampler;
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
 let kind=mat%32u;
 let time=origin.w;
 if kind==8u && x.w==12. {q+=vec3f(0.234,-0.345,0.105)*style.w*max(0.,1.-abs(p.z)/0.615);}
 if kind==12u {q.y+=0.062*max(0.,0.25-p.z)*sin(3.*time+p.x*5.+p.z*3.);}
 if kind==14u {q.x+=0.015*sin(time*3.+p.z*9.);}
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

@fragment fn skin(s:Surface)->@location(0) vec4f{
 let kind=s.mat%32u;
 let tint=textureSample(scales,grainSampler,s.uv).rgb;
 let part=u32(round(s.haze.x));
 let v=u32(s.effects.x);
 var palette=array<vec3f,20>(vec3f(8.912620544e-1,8.591735959e-1,7.667436004e-1),vec3f(7.742273211e-1,7.372047901e-1,6.387794614e-1),vec3f(6.320426464e-1,5.924380422e-1,4.877652228e-1),vec3f(4.590799212e-1,4.205079377e-1,3.250369728e-1),vec3f(2.801243961e-1,2.508402467e-1,1.801442802e-1),vec3f(8.919350803e-2,8.919350803e-2,1.061560661e-1),vec3f(5.112205446e-2,5.112205446e-2,6.190747768e-2),vec3f(2.775527909e-2,2.775527909e-2,3.561436757e-2),vec3f(1.266372018e-2,1.266372018e-2,1.698805206e-2),vec3f(4.116177093e-3,4.116177093e-3,5.521744490e-3),vec3f(8.591735959e-1,8.751375675e-1,8.277258277e-1),vec3f(7.299188972e-1,7.667436004e-1,7.082977891e-1),vec3f(5.542271137e-1,6.054843068e-1,5.604991913e-1),vec3f(3.786762655e-1,4.313402176e-1,3.889102638e-1),vec3f(2.120443881e-1,2.590273619e-1,2.271365523e-1),vec3f(8.199636936e-1,8.277258277e-1,6.940805316e-1),vec3f(6.730490923e-1,6.940805316e-1,4.995052814e-1),vec3f(4.936162233e-1,5.295232534e-1,3.157627583e-1),vec3f(2.976526618e-1,3.297290504e-1,1.701383740e-1),vec3f(1.541522592e-1,1.801442802e-1,8.690125495e-2));
 let index=min(4u,select(kind-1u,s.mat/32u,s.mat>=32u));
 var c=palette[5u*v+index];
 if v==3u && (part==0u||part==1u||part==2u||part==8u||part==10u){
 let p=floor(s.local*32.)/32.;
 if sin(22.*p.x+13.*p.y)+cos(19.*p.z+7.*p.y)>0.95{c=vec3f(9.626612067e-2,2.047101110e-1,3.287591413e-2);}
 }
 if v==2u && part==1u {c=vec3f(2.195197344e-1,3.392233551e-1,4.259053171e-1);}
 switch kind{
 case 6u:{c=vec3f(6.381827989e-4,4.925037501e-4,1.201739418e-3);}
 case 7u:{c=vec3f(2.195197344e-1,7.805658877e-2,1.891298220e-2);}
 case 8u:{c=vec3f(7.667436004e-1,6.940805316e-1,5.542271137e-1);}
 case 9u:{c=vec3f(6.003161147e-2,1.991783828e-2,6.040593144e-3);}
 case 10u:{c=vec3f(2.976526618e-1,2.932161689e-1,3.111805320e-1);}
 case 11u:{c=vec3f(6.575388461e-2,1.479980201e-1,2.233104259e-1);}
 case 12u:{c=vec3f(1.701383740e-1,2.932161689e-1,3.889102638e-1);}
 case 13u:{c=vec3f(5.112205446e-2,1.390224546e-1,1.891298220e-2);}
 case 14u:{c=vec3f(1.701383740e-1,2.844520807e-1,5.459228158e-2);}
 case 15u:{c=vec3f(7.011694908e-1,3.847274557e-2,1.266372018e-2);}
 case 16u,17u:{
 var metal=array<vec3f,6>(vec3f(0.000000000e+0,0.000000000e+0,0.000000000e+0),vec3f(2.844520807e-1,9.387587011e-2,2.537127584e-2),vec3f(5.859730244e-1,6.120656133e-1,6.800203323e-1),vec3f(9.239933491e-1,6.253447533e-1,8.690125495e-2),vec3f(9.626612067e-2,7.299188972e-1,7.226724625e-1),vec3f(1.801442802e-1,2.083596438e-1,2.508402467e-1));
 c=metal[u32(s.effects.y)];
 if s.effects.y==5. && (u32(floor(s.uv.x*21.+100.))+u32(floor(s.uv.y*21.+100.)))%2u==0u{c=vec3f(4.534564912e-1,4.819522500e-1,4.936162233e-1);}
 }
 default:{}
 }
 let light=(0.72+0.41*max(0.,dot(s.normal,scene.sun.xyz))+0.16*s.normal.y)*(0.18+0.82*s.haze.y);
 let shade=select(1.,1.-0.068*f32(s.mat/32u),kind>=7u);
 let rgb=c*light*shade*mix(vec3f(1.),tint,0.78);
 return vec4f(mix(rgb,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
