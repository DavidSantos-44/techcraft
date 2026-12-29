//! Source-owned native fixtures and actual App/Gfx rendering witness.
use super::*;
const PANDA_ID:u64=9199203;
const CAMEL_ID:u64=9199205; // Native Mob::new canonical odd ID.

#[test]
#[ignore = "cold exact feature-off reader for the candidate's genuine native save"]
fn approved_native_rigs_old_reader(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_NATIVE_RIG_SAVE").expect("candidate native save path"));
    let bytes=std::fs::read(&path).unwrap();
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    a.load_save_from(&path).unwrap();
    assert!(a.mobs.iter().any(|m|m.id==PANDA_ID&&m.kind==MobKind::Panda));
    assert!(a.mobs.iter().any(|m|m.id==CAMEL_ID&&m.kind==MobKind::Camel));
    assert_eq!(a.world.aldeia.lhamas.len(),1);
    assert!(a.world.aldeia.lhamas[0].domada&&a.world.aldeia.lhamas[0].bau);
    assert_eq!(std::fs::read(&path).unwrap(),bytes);
    println!("NATIVE_RIG_OLD_READER_OK panda=1 camel=1 llama=1 bytes_unchanged=1");
}

#[cfg(feature="visual-approved-native-rigs")]
mod new{
    use super::*;
    use wgpu::*;
    fn make_window()->(winit::event_loop::EventLoop<()>,Arc<Window>){
        let mut builder=winit::event_loop::EventLoop::builder();
        #[cfg(target_os="linux")] {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11().with_any_thread(true);
        }
        #[cfg(target_os="windows")] {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
        let event_loop=builder.build().unwrap();
        #[allow(deprecated)]
        let window=Arc::new(event_loop.create_window(Window::default_attributes()
            .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(800,600))).unwrap());
        (event_loop,window)
    }
    fn upload(a:&mut App)->[usize;4]{
        let g=a.gfx.as_mut().unwrap();
        [g.serra.upload(&g.queue,&a.serra.borrow()),g.felpa.upload(&g.queue,&a.felpa.borrow()),
            g.bambu.upload(&g.queue,&a.bambu.borrow()),g.duna.upload(&g.queue,&a.duna.borrow())]
    }
    // Draw the actual Gfx-owned pipelines/queue/bind group used by the
    // regular game render pass into a readable surface-format attachment.
    // This is not a swapchain presentation or an Acer FPS measurement.
    fn pixels(a:&App,eye:Vec3,target:Vec3)->usize{
        use crate::math::{mat_mul,perspective,view_matrix};
        let g=a.gfx.as_ref().unwrap();
        let mut u=Uniforms::zeroed();
        u.mvp=mat_mul(perspective(1.0,1.,0.1,320.),view_matrix(eye,(target-eye).normalized()));
        u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
        u.fog_color=[0.,0.,0.,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
        u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
        g.queue.write_buffer(&g.uniform_buffer,0,bytemuck::bytes_of(&u));
        let tex=g.device.create_texture(&TextureDescriptor{
            label:Some("actual Gfx native rig readback"),size:Extent3d{width:256,height:256,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:g.config.format,
            usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[],
        });
        let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&g.device,256,256);
        let read=g.device.create_buffer(&BufferDescriptor{label:Some("native rig read"),size:256*256*4,
            usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut e=g.device.create_command_encoder(&Default::default());
        {
            let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:Some("App native rig Gfx draws"),
                color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,
                    ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,
                    depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None});
            g.serra.draw(&mut pass,&g.bind_group);g.felpa.draw(&mut pass,&g.bind_group);
            g.bambu.draw(&mut pass,&g.bind_group);g.duna.draw(&mut pass,&g.bind_group);
        }
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
            ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(1024),rows_per_image:Some(256)}},
            Extent3d{width:256,height:256,depth_or_array_layers:1});
        g.queue.submit([e.finish()]);
        let (tx,rx)=std::sync::mpsc::channel();
        read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
        g.device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let mapped=read.slice(..).get_mapped_range();
        let colored=mapped.chunks_exact(4).filter(|px|px[..3].iter().any(|&c|c!=0)).count();
        drop(mapped);read.unmap();colored
    }
    fn body(kind:MobKind,p:Vec3,id:u64)->Mob{
        let mut m=Mob::new(kind,p,id);
        assert_eq!(m.id,id,"test fixture must use a canonical native Mob ID");
        m.farm_kept=matches!(kind,MobKind::Panda|MobKind::Camel);m
    }
    fn llama(p:Vec3)->crate::aldeia_zumbi::Lhama{
        let mut l=crate::aldeia_zumbi::Lhama::nova(p,3);l.domada=true;l.bau=true;
        l.cor=Some(crate::dye_palette::DyeColor::Red);l
    }
    #[test]
    fn approved_native_rigs_admission(){
        let p=Vec3::new(4.,70.,4.);
        let eye=p+Vec3::new(0.,1.,5.);let far=eye+Vec3::new(0.,0.,100.);
        let light=[1.,0.];
        let cat=body(MobKind::Cat,p,9199201);
        let panda=body(MobKind::Panda,p,PANDA_ID);
        let camel=body(MobKind::Camel,p,CAMEL_ID);
        let before=crate::farm_save::snapshot(&[panda.clone(),camel.clone()],0);
        let mut f=felpa::Frame::default();let mut b=bambu::Frame::default();let mut d=duna::Frame::default();
        assert!(!f.native_cat(&panda,eye,1.,light));assert!(!b.panda(&cat,eye,1.,light));assert!(!d.native_camel(&cat,eye,1.,light));
        assert!(!f.native_cat(&cat,far,1.,light));assert!(!b.panda(&panda,far,1.,light));assert!(!d.native_camel(&camel,far,1.,light));
        // Repeated admissions exercise complete rig cap; a false return
        // selects existing legacy renderer, never a partial rig.
        for i in 0..128u64{
            assert!(f.native_cat(&body(MobKind::Cat,p,9199201+i*(1u64<<32)),eye,1.,light));
            assert!(b.panda(&body(MobKind::Panda,p,PANDA_ID+i*2),eye,1.,light));
            assert!(d.native_camel(&body(MobKind::Camel,p,CAMEL_ID+i*2),eye,1.,light));
        }
        assert!(!f.native_cat(&cat,eye,1.1,light));assert!(!b.panda(&panda,eye,1.1,light));assert!(!d.native_camel(&camel,eye,1.1,light));
        f.clear();b.clear();d.clear();
        assert!(f.native_cat(&cat,eye,1.2,light));assert!(b.panda(&panda,eye,1.2,light));assert!(d.native_camel(&camel,eye,1.2,light));
        assert_eq!(crate::farm_save::snapshot(&[panda,camel],0),before);
        let mut s=serra::Frame::default();let l=llama(p);let copy=l.clone();
        s.begin_native(std::slice::from_ref(&l));assert!(s.add(0,&l,eye,1.,light,false));
        assert!(!s.add(usize::MAX,&l,eye,1.,light,false));assert_eq!(l,copy);
        println!("NATIVE_RIG_ADMISSION_OK bodies=4 whole_cap=3 far_fallback=3 wrong_kind=3 full_u64_identity=1 native_save_projection_exact=1");
    }
    #[test]
    #[ignore="actual App/Gfx native room and pixel readback; requires a graphics session"]
    fn approved_native_rigs_actual_gfx(){
        let (_event_loop,window)=make_window();
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        a.gfx=Some(Gfx::new(window).unwrap());
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-four-native-{}-{nonce}",std::process::id()));
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(root.clone());let worlds=root.join("mundos");std::fs::create_dir_all(&worlds).unwrap();
        assert!(a.create_world_with_proof(&worlds,"Native visual",73,GameMode::Survival,None).unwrap());
        a.goto(ShellScreen::Playing);
        a.eco=None;a.mobs.clear();a.world.aldeia.lhamas.clear();a.world.aldeia.visita=None;
        let p=a.player.pos+Vec3::new(0.,0.,-3.);
        if !a.world.is_resident(p.block_pos()){
            a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::from_world(p.block_pos().x,p.block_pos().z)));
        }
        let eye=p+Vec3::new(0.,1.1,6.);let target=p+Vec3::new(0.,0.9,0.);
        let empty=a.take_entity_frame_with_view(1.,None).len();assert_eq!(upload(&mut a),[0;4]);
        assert_eq!(pixels(&a,eye,target),0);
        let mut drawn=[0usize;4];
        for index in 0..4 {
            a.mobs.clear();a.world.aldeia.lhamas.clear();
            match index{
                0=>a.world.aldeia.lhamas.push(llama(p)),
                1=>a.mobs.push(body(MobKind::Cat,p,9199201)),
                2=>a.mobs.push(body(MobKind::Panda,p,PANDA_ID)),
                _=>a.mobs.push(body(MobKind::Camel,p,CAMEL_ID)),
            }
            let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);
            let l_before=a.world.aldeia.lhamas.clone();
            let generic=a.take_entity_frame_with_view(1.2,None).len();
            assert_eq!(generic,empty,"native rig must not also emit generic body {index}");
            let counts=upload(&mut a);assert!(counts[index]>0,"missing actual native geometry {counts:?}");
            assert_eq!(counts.iter().filter(|n|**n>0).count(),1);
            drawn[index]=pixels(&a,eye,target);assert!(drawn[index]>50,"native draw {index} = {}",drawn[index]);
            assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);
            assert_eq!(a.world.aldeia.lhamas,l_before);
            // Remove the Gfx only temporarily to prove the exact legacy
            // fallback remains for the native body on the same App path.
            let gfx=a.gfx.take();
            let fallback=a.take_entity_frame_with_view(1.2,None).len();
            assert!(fallback>empty,"missing legacy native fallback {index}");
            a.gfx=gfx;
        }
        a.mobs.clear();a.mobs.push(body(MobKind::Panda,p,PANDA_ID));a.mobs.push(body(MobKind::Camel,p+Vec3::new(2.,0.,0.),CAMEL_ID));
        a.world.aldeia.lhamas=vec![llama(p+Vec3::new(-2.,0.,0.))];
        let entry=a.current_world.clone().unwrap();
        let native_expected=crate::farm_save::snapshot(&a.mobs,a.farm_clock);
        assert_eq!(native_expected.len(),2);
        assert!(native_expected.iter().any(|m|m.id==PANDA_ID&&m.kind==MobKind::Panda));
        assert!(native_expected.iter().any(|m|m.id==CAMEL_ID&&m.kind==MobKind::Camel));
        assert!(a.save_game(),"{}",a.error_message);let bytes=std::fs::read(&entry.save_path).unwrap();
        // The actual save, not a synthetic ID alias, must hold both records.
        assert_eq!(crate::save::game_from_bytes(&bytes).unwrap().world.farm_records(),native_expected);
        let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let llamas=a.world.aldeia.lhamas.clone();
        let _=a.take_entity_frame_with_view(1.3,None);assert!(upload(&mut a).iter().enumerate().all(|(i,&n)|i==1||n>0));
        assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);assert_eq!(a.world.aldeia.lhamas,llamas);
        assert!(a.save_game(),"{}",a.error_message);assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
        if let Some(witness)=std::env::var_os("TECHCRAFT_NATIVE_RIG_SAVE"){std::fs::write(witness,&bytes).unwrap();}
        a.goto(ShellScreen::Paused);
        let button=crate::shell::pause_buttons(16./9.).into_iter().find(|b|b.id==crate::shell::ButtonId::SaveAndTitle).unwrap();
        a.mouse_ndc=((button.rect.x0+button.rect.x1)*0.5,(button.rect.y0+button.rect.y1)*0.5);
        assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Title);
        assert!(a.take_entity_frame_with_view(1.4,None).is_empty());assert_eq!(upload(&mut a),[0;4]);assert_eq!(pixels(&a,eye,target),0);
        let resets=a.visual_scene_resets;
        a.goto(ShellScreen::Worlds);assert!(a.take_entity_frame_with_view(1.5,None).is_empty());
        assert_eq!(a.visual_scene_resets,resets);assert_eq!(upload(&mut a),[0;4]);
        a.start_loading("Reabrindo mundo nativo",super::super::shell_ui::PendingAction::Open(entry.clone()));
        for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing);
        assert!(a.mobs.iter().any(|m|m.id==PANDA_ID&&m.kind==MobKind::Panda));
        assert!(a.mobs.iter().any(|m|m.id==CAMEL_ID&&m.kind==MobKind::Camel));
        assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),native_expected);
        assert_eq!(a.world.aldeia.lhamas,llamas);
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
        assert_eq!(upload(&mut a),[0;4],"no prior-room GPU instances");
        println!("NATIVE_RIG_ACTUAL_GFX_OK native_draws=4 readback_pixels={drawn:?} no_double_body=4 same_app_fallback=4 native_cold=3 title_zero=4 room_zero=4 exact_save_bytes=1");
    }
}
