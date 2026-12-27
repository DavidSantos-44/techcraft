//! Native Ocelot body mesh; local sheet selection is independent.
use super::*;
pub(super) fn vertices(out:&mut Vec<GpuVertex>,mob:&Mob,tile:u32,light:[f32;2]){
    let mesh=crate::cat_qa::visual::ocelot_mesh(mob,true);
    for index in mesh.indices{
        let v=mesh.vertices[usize::from(index)];let shade=0.8+0.2*v.normal.y.max(0.);
        out.push(GpuVertex{position:[v.position.x,v.position.y,v.position.z],normal:[v.normal.x,v.normal.y,v.normal.z],
            color:[shade,shade,shade,1.],uv:v.uv,tile,light});
    }
}
#[cfg(test)]
#[test]
fn ocelot_actual_model_body_gait_uv_no_cat_alias(){
    let mut m=Mob::new_selected_ocelot(Vec3::ZERO,931001).unwrap();let original=m.aabb();
    let mut still=Vec::new();vertices(&mut still,&m,1317,[1.,0.]);
    m.vel=Vec3::new(2.,0.,0.);m.walk_phase=0.6;m.age=0.25;
    let mut walk=Vec::new();vertices(&mut walk,&m,1317,[1.,0.]);
    assert_eq!((still.len(),walk.len()),(396,396));assert!(still.iter().zip(&walk).any(|(a,b)|a.position!=b.position));
    assert!(still.iter().zip(&walk).all(|(a,b)|a.uv==b.uv&&a.tile==b.tile&&b.tile==1317&&b.uv.iter().all(|x|x.is_finite()&&*x>0.&&*x<1.)));
    assert_eq!(original.min,m.aabb().min);assert_eq!(original.max,m.aabb().max);
    let mut none=Vec::new();vertices(&mut none,&Mob::new(MobKind::Cat,Vec3::ZERO,931003),1317,[1.,0.]);assert!(none.is_empty());
    println!("OCELOT_MODEL_OK native_body=1 396_vertices=1 gait=1 unchanged_uv=1 bounds_unchanged=1 no_cat_alias=1");
}
#[cfg(test)]
#[test]
#[ignore="actual software GPU render, not Acer performance or user screen"]
fn ocelot_actual_gpu_original_fallback_and_pose(){
    use wgpu::*;
    use crate::math::{mat_mul,perspective,view_matrix};
    let mut u=Uniforms::zeroed();
    u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let eye=Vec3::new(1.7,0.85,-2.1);let target=Vec3::new(0.,0.35,0.);
    u.mvp=mat_mul(perspective(0.72,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));
    u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let sheets=[crate::texpack::fallback_ocelot_sheet()];let start=crate::texture::atlas_layers();
    let rig_test::Scene{device,queue,format,opaque,ib,..}=rig_test::scene_with_extra(&u,&sheets);
    let width=256u32;let height=256u32;
    let texture=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=texture.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let vb=device.create_buffer(&BufferDescriptor{label:None,size:65536,usage:BufferUsages::VERTEX|BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut images=Vec::new();
    for i in 0..2{
        let mut m=Mob::new_selected_ocelot(Vec3::ZERO,931001).unwrap();
        if i==1{m.vel=Vec3::new(2.,0.,0.);m.walk_phase=0.6;m.age=0.3;}
        let mut verts=Vec::new();vertices(&mut verts,&m,start,[1.,0.]);
        assert_eq!(verts.len(),396);assert!(verts.iter().all(|v|v.tile==start));
        queue.write_buffer(&vb,0,bytemuck::cast_slice(&verts));let mut e=device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&opaque);pass.set_bind_group(0,&ib,&[]);pass.set_vertex_buffer(0,vb.slice(..));pass.draw(0..verts.len()as u32,0..1);
        }
        let b=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&texture,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();let pixels=image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count();assert!(pixels>100);
        images.push(image);
    }
    assert_ne!(images[0],images[1]);println!("OCELOT_GPU_OK native_vertices=396 pose_diff=1 actual_world_shader=1 original_fallback=1 no_acer_claim=1");
}

pub(super) fn fallback_vertices(out:&mut Vec<GpuVertex>,mob:&Mob,light:[f32;2]){
    let start=out.len();vertices(out,mob,crate::texture::TILE_WOOL as u32,light);
    for v in &mut out[start..]{v.color[0]*=0.9;v.color[1]*=0.66;v.color[2]*=0.32;}
}
