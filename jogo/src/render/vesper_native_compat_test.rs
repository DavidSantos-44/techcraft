//! Native state/codec compatibility gate for the separately enabled Vesper visuals.
//! A proof fixture exercises the existing native step; it never introduces a spawn path.
use super::*;
use crate::{bat_native as bat, block::STONE, chunk::{Chunk,ChunkPos}, math::IVec3};
use std::collections::HashMap;

fn samples()->(crate::world::World,Vec<Mob>){
    let mut w=crate::world::World::new(bat::SEED);
    w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let roof=IVec3::new(6,70,6);
    w.set_block(roof,STONE);
    let mut m=bat::roost(&w,roof).expect("actual native roost");
    // Nonzero prior yaw distinguishes the approved draft's altered release yaw.
    m.yaw=0.73;
    let start=m;
    let far=Vec3::new(90.,50.,90.);
    m.age+=0.05;
    bat::step(&mut m,&w,far,true,0.05);
    assert!(m.bat_roosting);
    assert_eq!(m.pos,start.pos);
    assert_eq!(m.yaw.to_bits(),start.yaw.to_bits());
    let sleeping=m;
    m.age+=0.05;
    bat::step(&mut m,&w,start.pos-Vec3::new(0.,2.,0.),true,0.05);
    assert!(!m.bat_roosting&&m.pos.y<sleeping.pos.y);
    let waking=m;
    let mut states=vec![start,sleeping,waking];
    for _ in 0..20{
        m.age+=0.05;
        bat::step(&mut m,&w,start.pos-Vec3::new(0.,2.,0.),true,0.05);
        assert!(!m.bat_roosting);
        assert!(!crate::vehicle::blocked(&w,m.aabb(),true));
        states.push(m);
    }
    assert_ne!(states[2].pos,m.pos);
    // Explicit fixture placement under the roof; the native step (not a
    // manufactured roost flag) must actually enter the supported roost.
    m=bat::roost(&w,roof).unwrap();
    m.bat_roosting=false;
    m.age=2.;
    bat::step(&mut m,&w,far,false,0.05);
    assert!(m.bat_roosting);
    assert_eq!(m.pos,start.pos);
    states.push(m);
    (w,states)
}

fn seal_pose(w:&crate::world::World,m:Mob)->Vec<u8>{
    let feet=Vec3::new(2.5,65.,2.5);
    let p=save::PlayerSave::new(feet,0.,0.,feet,crate::survival::SurvivalState::new());
    let base=save::game_to_bytes(w,Some(&p),&HashMap::new());
    let bytes=bat::seal(&base,Some(&m)).unwrap();
    assert!(save::game_from_bytes(&bytes).is_err());
    assert!(save::game_from_bytes(&base).is_ok());
    let (_,cold)=bat::open(&bytes).unwrap();
    let cold=cold.unwrap();
    assert_eq!(cold.id,m.id);
    assert_eq!(cold.pos,m.pos);
    assert_eq!(cold.yaw.to_bits(),m.yaw.to_bits());
    assert_eq!(cold.bat_roosting,m.bat_roosting);
    assert_eq!(cold.age.to_bits(),m.age.to_bits());
    assert_eq!(cold.health.to_bits(),m.health.to_bits());
    assert_eq!(bat::seal(&base,Some(&cold)).unwrap(),bytes);
    bytes
}

#[test]
fn vesper_native_trace_and_cold(){
    let (mut w,mut states)=samples();
    let mut last=*states.last().unwrap();
    w.set_block(IVec3::new(6,70,6),crate::block::AIR);
    last.age+=0.05;
    let previous=last;
    bat::step(&mut last,&w,Vec3::new(90.,50.,90.),false,0.05);
    assert!(!last.bat_roosting&&last.pos.y<previous.pos.y);
    let before=last;
    bat::step(&mut last,&w,Vec3::new(0.,0.,0.),false,f32::NAN);
    assert_eq!(before.pos,last.pos);
    assert_eq!(before.yaw.to_bits(),last.yaw.to_bits());
    states.push(last);
    let mut trace=Vec::<u8>::new();
    for m in states.iter().copied(){
        let bytes=seal_pose(&w,m);
        trace.extend_from_slice(&(bytes.len()as u32).to_le_bytes());
        trace.extend_from_slice(&bytes);
    }
    if let Some(path)=std::env::var_os("VESPER_NATIVE_TRACE_OUTPUT"){
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(path).unwrap();
        std::io::Write::write_all(&mut f,&trace).unwrap();
    }
    if let Some(path)=std::env::var_os("VESPER_NATIVE_TRACE_INPUT"){
        assert_eq!(std::fs::read(path).unwrap(),trace,"Exact prior native pose and BTQ1 bytes");
    }
    println!("VESPER_NATIVE_TRACE_OK poses={} roost=1 wake=1 flight=20 reacquire=1 support_loss=1 invalid_dt_refused=1 BTQ1_cold_each=1 ordinary_reader_refused=1 sha={}",states.len(),crate::updater::sha256_hex(&trace));
}

#[cfg(all(feature="visual-morcego-astra",not(feature="qa-wolf-entity-atlas")))]
#[test]
#[ignore="actual software/host GPU native state render proof"]
fn vesper_native_state_gpu(){
    use wgpu::*;
    use crate::math::{mat_mul,perspective,view_matrix};
    let (w,states)=samples();
    let mut u=Uniforms::zeroed();
    u.light_color=[1.;4];
    u.sun_dir=[-0.5,0.77,0.39,0.];
    u.fog_color=[0.09,0.055,0.15,300.];
    u.anim_params=[0.,1.,0.,0.];
    u.water_sprite_layers=water_sprite_layers(0);
    let rig_test::Scene{device,queue,format,layout,ib,ub,..}=rig_test::scene(&u);
    let mut rig=vesper::Renderer::new(&device,&queue,format,&layout);
    let mut frame=vesper::Frame::default();
    let side=256u32;
    let tex=device.create_texture(&TextureDescriptor{label:Some("Native Vesper proof"),size:Extent3d{width:side,height:side,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=tex.create_view(&Default::default());
    let depth=Gfx::make_depth(&device,side,side);
    let read=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(side*side*4),usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false});
    fn pixels(device:&Device,queue:&Queue,rig:&vesper::Renderer,ib:&BindGroup,tex:&Texture,view:&TextureView,depth:&TextureView,read:&Buffer,side:u32,draw:bool)->Vec<u8>{
        let mut e=device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&RenderPassDescriptor{
                label:None,color_attachments:&[Some(RenderPassColorAttachment{view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color{r:0.01,g:0.02,b:0.09,a:1.}),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None
            });
            if draw{rig.draw(&mut pass,ib);}
        }
        e.copy_texture_to_buffer(ImageCopyTexture{texture:tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(side*4),rows_per_image:Some(side)}},Extent3d{width:side,height:side,depth_or_array_layers:1});
        queue.submit([e.finish()]);
        let (tx,rx)=std::sync::mpsc::channel();
        read.slice(..).map_async(MapMode::Read,move|r|{tx.send(r).unwrap();});
        device.poll(Maintain::Wait);
        rx.recv().unwrap().unwrap();
        let image=read.slice(..).get_mapped_range().to_vec();
        read.unmap();image
    }
    let clear=pixels(&device,&queue,&rig,&ib,&tex,&view,&depth,&read,side,false);
    let mut hashes=vec![];
    let mut shown=0;
    for (i,m) in states.iter().enumerate(){
        let target=m.pos+Vec3::new(0.,0.45,0.);
        let eye=target+Vec3::new(2.6,0.35,2.8);
        u.mvp=mat_mul(perspective(0.90,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));
        u.light_mvp=u.mvp;
        u.camera_pos=[eye.x,eye.y,eye.z,40.];
        queue.write_buffer(&ub,0,bytemuck::bytes_of(&u));
        frame.clear();
        assert!(frame.add(m,&w,eye,i as f32*0.05,[1.,0.]));
        // Exact approved geometry path uses all eight near-LOD parts.
        assert_eq!(rig.upload(&queue,&frame),11894*3);
        let image=pixels(&device,&queue,&rig,&ib,&tex,&view,&depth,&read,side,true);
        assert!(image.chunks_exact(4).zip(clear.chunks_exact(4)).filter(|(a,b)|a!=b).count()>25,"native pose {i} drew no meaningful pixels");
        if [0,2,7,states.len()-1].contains(&i){
            hashes.push(crate::updater::sha256_hex(&image));
            shown+=1;
        }
    }
    assert_eq!(shown,4);
    assert_ne!(hashes[0],hashes[2]);
    assert_ne!(hashes[1],hashes[2]);
    frame.clear();
    assert_eq!(rig.upload(&queue,&frame),0);
    assert_eq!(pixels(&device,&queue,&rig,&ib,&tex,&view,&depth,&read,side,true),clear);
    println!("VESPER_NATIVE_STATE_GPU_OK states={} captures=4 native_roost_wake_flight_reacquire=1 empty_clear=1 rig_triangles=11894 no_acer_claim=1",states.len());
}
