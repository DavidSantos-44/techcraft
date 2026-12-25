struct Camera {
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
};
@group(0) @binding(0) var<uniform> cam: Camera;
@group(0) @binding(1) var sky: texture_2d<f32>;
@group(0) @binding(2) var nearest: sampler;
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
};
@vertex
fn vs_main(@builtin(vertex_index) i:u32)->Vertex {
    let x=f32(i32(i & 1u)*4-1);
    let y=f32(i32(i>>1u)*4-1);
    var out:Vertex;
    out.clip=vec4<f32>(x,y,1.0,1.0);
    out.direction=cam.forward.xyz+cam.right.xyz*(x*cam.right.w*cam.up.w)+cam.up.xyz*(y*cam.up.w);
    return out;
}
fn cube_uv(d:vec3<f32>)->vec2<f32>{
    let a=abs(d);
    var face:vec2<f32>;
    var dominant:f32;
    if a.x>=a.y&&a.x>=a.z { face=vec2<f32>(select(d.z,-d.z,d.x>=0.0),-d.y);dominant=a.x; }
    else if a.y>=a.z { face=vec2<f32>(d.x,select(-d.z,d.z,d.y>=0.0));dominant=a.y; }
    else { face=vec2<f32>(select(-d.x,d.x,d.z>=0.0),-d.y);dominant=a.z; }
    return (face/dominant*0.5+vec2<f32>(0.5))*16.0;
}
@fragment
fn fs_main(in:Vertex)->@location(0) vec4<f32>{
    return vec4<f32>(textureSample(sky,nearest,cube_uv(in.direction)).rgb,1.0);
}
