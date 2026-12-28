use super::*;
use crate::render::{Uniforms,Gfx};
use crate::{math::{mat_mul,perspective,view_matrix},mobs::{Mob,MobKind}};
use wgpu::{self,util::DeviceExt};

#[test]
fn fenda_native_hurt_projection_keeps_identity_scope_and_resource(){
    let mut m=Mob::new(MobKind::Endermite,V(0.,0.,0.),771);
    let id=m.id;let eye=V(0.,0.4,-1.3);let mut f=Frame::default();
    assert!(f.add_ordinary(&m,eye,0.21,[1.,0.]));assert_eq!(f.witness_counts(),(18,0));
    assert!(!m.hurt(1.,V(0.,0.,0.)));assert!(m.hurt_timer>0.&&m.health>0.);
    f.clear();assert!(f.add_ordinary(&m,eye,0.21,[1.,0.]));assert_eq!(f.witness_counts(),(18,18));
    f.clear();assert!(f.add(&m,eye,0.21,[1.,0.]));assert_eq!(f.witness_counts(),(18,0));
    assert_eq!(m.id,id);assert!(m.hurt_timer>0.);
    f.clear();assert_eq!(f.witness_counts(),(0,0));
    let counts=[0,1,2].map(|l|sculpt::build(l).indices.len()/3);
    assert_eq!(counts,[6850,2266,1062]);
    println!("FENDA_NATIVE_HURT_PROJECTION_OK native_hurt=1 ordinary_parts=18 signed_parts=18 signed_tint=0 identity=1 empty=0 triangles={counts:?}");
}

#[test]
#[ignore="actual GPU; no Acer performance claim"]
fn fenda_native_hurt_actual_gpu_pixels(){
    // Fenda uses only scene-uniform binding 0, its own approved atlas
    // and exact custom pipeline. A minimal layout avoids legacy atlas
    // test ABI dependencies in the full main feature profile.
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
    let adapter=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("actual GPU adapter");
    let info=adapter.get_info();println!("FENDA_HURT_GPU_ADAPTER {info:?}");
    let (device,queue)=pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor{label:Some("Fenda ordinary native hurt GPU"),required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),memory_hints:wgpu::MemoryHints::default()},None)).unwrap();
    let mut u=Uniforms::zeroed();
    u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    let eye=V(0.55,0.5,-1.35);let target=V(0.,0.12,0.);
    u.mvp=mat_mul(perspective(0.9,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));u.light_mvp=u.mvp;
    u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let ub=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:None,contents:bytemuck::bytes_of(&u),usage:wgpu::BufferUsages::UNIFORM});
    let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:None,entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
    let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:ub.as_entire_binding()}]});
    let format=wgpu::TextureFormat::Rgba8UnormSrgb;let mut rig=Renderer::new(&device,&queue,format,&layout);
    let (width,height)=(256u32,256u32);
    let tex=device.create_texture(&wgpu::TextureDescriptor{label:None,size:wgpu::Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_SRC,view_formats:&[]});
    let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let mut hit=Mob::new(MobKind::Endermite,Vec3::ZERO,771);
    assert!(!hit.hurt(1.,Vec3::ZERO));assert!(hit.hurt_timer>0.);
    let mut calm=hit;calm.hurt_timer=0.; // pixel control keeps exact pose, native hit tested separately
    let mut f=Frame::default();let mut images=Vec::new();
    for i in 0..4{
        f.clear();
        match i{0=>assert!(f.add_ordinary(&calm,eye,0.21,[1.,0.])),1=>assert!(f.add_ordinary(&hit,eye,0.21,[1.,0.])),2=>assert!(f.add(&hit,eye,0.21,[1.,0.])),_=>{}}
        if i<3{assert!(rig.upload(&queue,&f)>0)}else{assert_eq!(rig.upload(&queue,&f),0);}
        let mut e=device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&wgpu::RenderPassDescriptor{label:None,color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&view,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            rig.draw(&mut pass,&bind);
        }
        let b=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:u64::from(width*height*4),usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(wgpu::ImageCopyTexture{texture:&tex,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},wgpu::ImageCopyBuffer{buffer:&b,layout:wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},wgpu::Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());device.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
        images.push(b.slice(..).get_mapped_range().to_vec());b.unmap();
    }
    assert_eq!(images[0],images[2],"signed hit appearance unchanged");
    let visible=images[0].chunks_exact(4).filter(|p|p[..3].iter().any(|v|*v!=0)).count();assert!(visible>100);
    let mut changed=0;
    for (a,b) in images[0].chunks_exact(4).zip(images[1].chunks_exact(4)){
        assert_eq!(a[0],b[0]);assert_eq!(a[3],b[3]);assert!(b[1]<=a[1]&&b[2]<=a[2]);
        changed+=usize::from(b[1]<a[1]||b[2]<a[2]);
    }
    assert!(changed>100);assert!(images[3].chunks_exact(4).all(|p|p[..3]==[0,0,0]));
    println!("FENDA_ORDINARY_HURT_GPU_OK visible={visible} changed={changed} red_exact=1 green_blue_reduced=1 signed_pixels_exact=1 empty_pixels=0 no_acer_claim=1");
}
