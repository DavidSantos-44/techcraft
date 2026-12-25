struct Scene {
    camera: mat4x4<f32>, shadow: mat4x4<f32>, eye: vec4<f32>, fog: vec4<f32>,
    daylight: vec4<f32>, sun: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) rgb: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) haze: f32,
}
@vertex fn body(@location(0) p:vec3<f32>, @location(1) n:vec3<f32>, @location(2) mat:u32,
    @location(3) x:vec4<f32>, @location(4) y:vec4<f32>, @location(5) z:vec4<f32>,
    @location(6) origin:vec4<f32>, @location(7) style:vec4<f32>)->Surface {
    let basis=mat3x3<f32>(x.xyz,y.xyz,z.xyz);
    let flex=x.w*(1.-smoothstep(0.08,0.78,p.z));
    let fingertip=vec3<f32>((p.x-sign(p.x)*0.625)*flex,-0.24*flex,0.);
    let world=origin.xyz+basis*(p+fingertip);
    let normal=normalize(basis*n);
    let sun=0.64+0.36*max(dot(normal,scene.sun.xyz),0.);
    let lighting=max(vec3<f32>(0.26),max(scene.daylight.rgb*style.x,vec3<f32>(1.,0.8,0.6)*style.y));
    var color=(vec3<f32>(0.008,0.005,0.014)+f32(mat)*vec3<f32>(0.005,0.0035,0.007))*sun*lighting;
    switch mat {
      case 9u: {color=vec3<f32>(0.61,0.012,1.85)*(1.+style.z*1.2);}
      case 10u: {color=vec3<f32>(1.62,0.73,2.2)*(1.+style.z);}
      case 11u: {color=vec3<f32>(0.29,0.012,0.75);}
      case 12u: {color=vec3<f32>(0.075,0.002,0.12);}
      case 13u: {color=vec3<f32>(0.51,0.45,0.59)*lighting;}
      default: {}
    }
    var o:Surface;
    o.clip=scene.camera*vec4<f32>(world,1.);
    o.rgb=mix(color,vec3<f32>(0.65,0.025,0.06),style.w*0.43);
    o.local=p;
    o.haze=smoothstep(scene.eye.w,scene.fog.w,distance(scene.eye.xyz,world));
    return o;
}
@fragment fn skin(s:Surface)->@location(0) vec4<f32>{
    // Periodic, model-space grain follows the articulated surface.
    let q=vec3<u32>(floor(fract(s.local)*96.));
    let grain=(q.x*17u+q.y*47u+q.z*31u+q.x*q.z*3u)%23u;
    let rgb=mix(s.rgb*(0.93+f32(grain)*0.006),scene.fog.rgb,s.haze);
    return vec4<f32>(rgb/(1.+rgb*0.22),1.);
}
