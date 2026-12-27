//! Exact vertex producer shared by the native render path and its
//! ignored actual GPU test. Original model and runtime sheet choice.
use super::*;
pub(super) fn vertices(out:&mut Vec<GpuVertex>,mob:&Mob,start:u32,light:[f32;2]){
    let tile=start+mob.parrot_variant as u32;
    let (sin,cos)=mob.yaw.sin_cos();let rot=|v:Vec3|Vec3::new(v.x*cos+v.z*sin,v.y,-v.x*sin+v.z*cos);
    // Original visual feedback for the verified dance state, not a
    // claim that the client model's exact animation curves were audited.
    #[cfg(feature="qa-parrot-party-app")]
    let (dance_sin,dance_cos,dance_bob)=if mob.parrot_party.dancing(){
        let p=mob.age*10.;let(s,c)=(0.18*p.cos()).sin_cos();(s,c,0.025*(1.+p.sin()))
    }else{(0.,1.,0.)};
    #[cfg(feature="qa-parrot-party-app")] let dance_rot=|v:Vec3|Vec3::new(v.x*dance_cos-v.y*dance_sin,v.x*dance_sin+v.y*dance_cos,v.z);
    let flying=!mob.parrot_sitting&&mob.vel.length()>0.03;
    for part in crate::mob_model::parrot_local_parts(flying,mob.parrot_sitting,mob.age){
        for face in crate::mob_model::part_faces(&part){
            #[cfg(not(feature="qa-parrot-party-app"))] let n=rot(face.normal);
            #[cfg(feature="qa-parrot-party-app")] let n=if mob.parrot_party.dancing(){rot(dance_rot(face.normal))}else{rot(face.normal)};
            for &i in &[0usize,1,2,0,2,3]{
                #[cfg(not(feature="qa-parrot-party-app"))] let p=mob.pos+rot(face.corners[i]);
                #[cfg(feature="qa-parrot-party-app")] let p=if mob.parrot_party.dancing(){mob.pos+Vec3::new(0.,dance_bob,0.)+rot(dance_rot(face.corners[i]))}else{mob.pos+rot(face.corners[i])};
                out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[n.x,n.y,n.z],color:[face.shade,face.shade,face.shade,1.],uv:face.uvs[i],tile,light});
            }
        }
    }
}
#[cfg(test)]
#[test]
#[ignore="actual software GPU render, not Acer perception"]
fn parrot_actual_gpu_variants_and_pose(){
    use wgpu::*;
    use crate::math::{mat_mul,perspective,view_matrix};
    let mut u=Uniforms::zeroed();
    u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let eye=Vec3::new(0.8,0.9,-2.8);let target=Vec3::new(0.,0.45,0.);
    u.mvp=mat_mul(perspective(0.72,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));
    u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let sheets=crate::texpack::fallback_parrot_sheets();let start=crate::texture::atlas_layers();
    let rig_test::Scene{device,queue,format,opaque,ib,..}=rig_test::scene_with_extra(&u,&sheets);
    let width=256u32;let height=256u32;
    let texture=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=texture.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let vb=device.create_buffer(&BufferDescriptor{label:None,size:32768,usage:BufferUsages::VERTEX|BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut images=Vec::new();
    for i in 0..6{
        let mut m=Mob::new_selected_parrot(Vec3::ZERO,914001,|_|Some((i%5)as u32)).unwrap();
        m.parrot_sitting=i<5;m.age=0.1;
        if i==5{m.vel=Vec3::new(1.,0.3,0.);}
        let mut verts=Vec::new();vertices(&mut verts,&m,start,[1.,0.]);
        assert!(verts.len()>100);assert!(verts.iter().all(|v|v.tile==start+(i%5)as u32));
        queue.write_buffer(&vb,0,bytemuck::cast_slice(&verts));
        let mut e=device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&opaque);pass.set_bind_group(0,&ib,&[]);pass.set_vertex_buffer(0,vb.slice(..));pass.draw(0..verts.len()as u32,0..1);
        }
        let b=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&texture,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();
        let pixels=image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count();assert!(pixels>100,"visible parrot variant {i}");
        images.push(image);
    }
    for i in 0..5{for j in i+1..5{assert!(images[i]!=images[j],"distinct variant {i},{j}");}}
    assert!(images[0]!=images[5],"actual pose difference");
    println!("PARROT_ACTUAL_GPU_OK variants=5 flight_pose=1 actual_world_shader=1 original_fallback=1 no_acer_claim=1");
}

pub(super) fn fallback_vertices(out:&mut Vec<GpuVertex>,mob:&Mob,light:[f32;2]){
    let start=out.len();vertices(out,mob,0,light);
    let colors=[[0.90,0.18,0.14],[0.20,0.46,0.90],[0.22,0.72,0.28],[0.23,0.75,0.77],[0.63,0.67,0.70]];
    let color=colors[(mob.parrot_variant as usize).min(4)];
    for (i,v) in out[start..].iter_mut().enumerate(){v.tile=crate::texture::TILE_WOOL as u32;v.uv=[[0.,0.],[1.,0.],[1.,1.],[0.,0.],[1.,1.],[0.,1.]][i%6];for j in 0..3{v.color[j]*=color[j];}}
}
