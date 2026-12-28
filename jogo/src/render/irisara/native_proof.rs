use super::*;
use crate::render::{self,Uniforms,Gfx};
use crate::{math::{mat_mul,perspective,view_matrix},mobs::Mob};
use wgpu::*;

#[test]
fn irisara_actual_native_palette_pose_identity_and_lod(){
    let pos=Vec3::new(9.5,220.,8.5);let id=912001;
    for n in 0..5 {
        // Same actual native identity, five source-selected variants.
        let mut m=Mob::new_selected_parrot(pos,id,|b|{assert_eq!(b,5);Some(n)}).unwrap();
        assert_eq!(m.parrot_variant as u32,n);assert_eq!(m.id,id);
        let mut f=Frame::default();let eye=pos+V(0.,1.,-3.);
        assert!(f.add_native(&m,eye,0.21,[1.,0.]));
        assert_eq!(f.items[0].origin[3],n as f32);
        let basis=f.items[0].basis;
        m.yaw=1.57;m.vel=V(0.,1.,1.);f.clear();
        let snapshot=crate::parrot_archive::snapshot(&[m]);
        assert!(f.add_native(&m,eye,0.21,[1.,0.]));
        assert_ne!(basis,f.items[0].basis);
        assert_eq!(native_motion(&m,0.21).flight,1.);
        assert_eq!(crate::parrot_archive::snapshot(&[m]),snapshot);
        m.parrot_sitting=true;assert_eq!(native_motion(&m,0.21).flight,0.);
        f.clear();assert!(f.add_native(&m,pos+V(0.,0.,20.),0.21,[1.,0.]));assert_eq!(f.counts[2][0],1);
        f.reset();assert!(f.counts.iter().flatten().all(|x|*x==0));assert!(f.tracks.iter().all(|x|x.id.is_none()));
    }
    let mut f=Frame::default();let pig=Mob::new(crate::mobs::MobKind::Pig,pos,912001);
    assert!(!f.add_native(&pig,pos,0.21,[1.,0.]));
    println!("IRISARA_NATIVE_PROJECTION_OK variants=5 same_identity=1 native_yaw=1 native_vel=1 sit=1 LOD=3 no_carrier_changes=1");
}

#[test]
#[ignore="real GPU renderer, no Acer performance claim"]
fn irisara_native_actual_gpu_variants(){
    let mut u=Uniforms::zeroed();
    u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=render::water_sprite_layers(0);
    let eye=V(0.8,0.9,-2.8);let target=V(0.,0.45,0.);
    u.mvp=mat_mul(perspective(0.72,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));
    u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let scene=render::rig_test::scene(&u);
    let mut rig=Renderer::new(&scene.device,&scene.queue,scene.format,&scene.layout);
    let (width,height)=(256u32,256u32);
    let tex=scene.device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:scene.format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&scene.device,width,height);
    let mut images=Vec::new();
    for i in 0..6{
        let mut m=Mob::new_selected_parrot(Vec3::ZERO,914001,|_|Some((i%5)as u32)).unwrap();
        if i==5{m.vel=V(1.,0.3,0.);}
        let mut frame=Frame::default();assert!(frame.add_native(&m,eye,0.21,[1.,0.]));
        assert!(rig.upload(&scene.queue,&frame)>0);
        let mut e=scene.device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            rig.draw(&mut pass,&scene.ib);
        }
        let b=scene.device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        scene.queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());scene.device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();
        let pixels=image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count();
        assert!(pixels>100,"actual Irisara native GPU variant {i} pixels {pixels}");images.push(image);
    }
    for i in 0..5{for j in i+1..5{assert_ne!(images[i],images[j]);}}
    assert_ne!(images[0],images[5]);
    println!("IRISARA_NATIVE_ACTUAL_GPU_OK exact_custom_pipeline=1 variants=5 flight_pose=1 same_native_identity=1 no_acer_claim=1");
}
