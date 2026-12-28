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
 var cell=s.mat;
 let part=u32(s.haze.x);
 let coat=u32(s.effects.x);
 let p=floor(s.local*32.);
 let grain=fract(dot(p,vec3f(0.7549,0.5698,0.4382)));
 if coat>0u{
   let red=coat==1u;
   if part==13u||part==14u{
     if !red&&(cell==154u||cell==130u||cell==112u){cell=select(38u,68u,grain>0.52);}
   }else if part==2u||part==15u{
     if cell>150u{cell=select(182u,186u,red);}
   }else if part==0u||part==1u||part==3u||part==4u||part==8u||(part>=9u&&part<=12u){
     if cell!=1u&&cell!=216u&&cell!=170u{
       if cell<=24u&&part>=9u {cell=select(8u,6u,red);}
       else if cell>150u{cell=select(64u,138u,red);}
       else{cell=select(22u,80u,red);}
     }
   }
 }
 let pixel=vec2i(i32(cell%15u),i32(cell/15u))*17+vec2i(8);
 let color=textureLoad(scales,pixel,0).rgb;
 let light=(0.74+0.4*max(0.,dot(s.normal,scene.sun.xyz))+0.13*s.normal.y)*(0.18+0.82*s.haze.y);
 let speckle=select(1.,0.82,grain<0.11);
 return vec4f(mix(color*light*speckle,vec3f(1.,0.035,0.018),0.8*s.effects.z),1.);
}
