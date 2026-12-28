//! Actual live body -> exact rig admission, independent of a GPU or save.
//! The separate original offscreen benchmarks exercise the real GPU draws.
use super::*;

#[test]
fn approved_visual_186_198_real_body_admission(){
    let mut w=World::new(73);
    let cp=ChunkPos::new(0,0);
    w.insert_chunk(crate::chunk::Chunk::new(cp));
    let p=Vec3::new(5.5,70.,5.5);let eye=p+Vec3::new(0.,1.,3.);
    w.set_block_quiet(p.block_pos(),crate::block::WATER);
    let light=[1.,0.];let t=0.25;
    let mut bodies=vec![];
    for (i,kind) in [MobKind::Turtle,MobKind::Allay,MobKind::Axolotl,MobKind::Squid,
        MobKind::GlowSquid,MobKind::Dolphin,MobKind::Fox,MobKind::PolarBear,MobKind::Rabbit].into_iter().enumerate(){
        let mut body=Mob::new(kind,p,901+i as u64*2);
        body.farm_kept=true;bodies.push(body);
    }
    let before=crate::farm_save::snapshot(&bodies,0);
    assert!(coral::Frame::default().add(&bodies[0],&w,eye,t,light));
    assert!(lume::Frame::default().add(&bodies[1],eye,t,light).is_some());
    assert!(iris::Frame::default().add(&bodies[2],&w,eye,t,light));
    let mut squid=mare::Frame::default();
    assert!(squid.add(&bodies[3],&w,eye,t,light));assert!(squid.add(&bodies[4],&w,eye,t,light));
    assert!(esteira::Frame::default().add(&bodies[5],&w,eye,t,light));
    assert!(rubra::Frame::default().add(&bodies[6],&w,eye,t,light));
    assert!(boreal::Frame::default().add(&bodies[7],&w,eye,t,light));
    assert!(lebre::Frame::default().add(&bodies[8],&w,eye,t,light));
    let bee=crate::bee::Bee{id:991,pos:p,hive:None,flower:None,phase:crate::bee::Phase::Pollinate,
        nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0};
    let copy=bee;
    let mut frame=ambar::Frame::default();
    assert!(frame.add(&bee,eye,t,light,1.));
    assert!(frame.add(&bee,eye,t+0.05,light,0.5));
    assert_eq!(bee,copy);
    // Brejo is an explicitly opt-in visual-only scene, not a seventh
    // new animal registry. Keep ordinary default world bytes unchanged.
    let mut frog=brejo::Frame::default();frog.scene(&w,eye,t);
    assert_eq!(crate::farm_save::snapshot(&bodies,0),before);
    assert!(w.bees.bees.is_empty());assert_eq!(w.get_block(p.block_pos()),crate::block::WATER);
    println!("ASTRA_10_REAL_BODY_ADMISSION_OK ordinary_mob_bodies=9 bee_bodies=2 frog_scene_no_registry=1 farm_snapshot_exact=1");
}

#[cfg(all(not(feature="qa-wolf-entity-atlas"),feature="visual-endermite-astra",feature="visual-silverfish-astra",feature="visual-piglin-astra"))]
mod boundary_gpu {
    use super::*;
    use wgpu::*;
    struct Rigs{
        fenda:fenda::Renderer,
        argento:argento::Renderer,
        aurum:aurum::Renderer,
        coral:coral::Renderer,
        lume:lume::Renderer,
        iris:iris::Renderer,
        mare:mare::Renderer,
        brejo:brejo::Renderer,
        esteira:esteira::Renderer,
        ambar:ambar::Renderer,
        rubra:rubra::Renderer,
        boreal:boreal::Renderer,
        lebre:lebre::Renderer,
    }
    impl Rigs{
        fn new(s:&rig_test::Scene)->Self{Self{
            fenda:fenda::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            argento:argento::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            aurum:aurum::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            coral:coral::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            lume:lume::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            iris:iris::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            mare:mare::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            brejo:brejo::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            esteira:esteira::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            ambar:ambar::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            rubra:rubra::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            boreal:boreal::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
            lebre:lebre::Renderer::new(&s.device,&s.queue,s.format,&s.layout),
        }}
        fn upload(&mut self,s:&rig_test::Scene,a:&App)->[usize;13]{[
            self.fenda.upload(&s.queue,&a.fenda.borrow()),
            self.argento.upload(&s.queue,&a.argento.borrow()),
            self.aurum.upload(&s.queue,&a.aurum.borrow()),
            self.coral.upload(&s.queue,&a.coral.borrow()),
            self.lume.upload(&s.queue,&a.lume.borrow()),
            self.iris.upload(&s.queue,&a.iris.borrow()),
            self.mare.upload(&s.queue,&a.mare.borrow()),
            self.brejo.upload(&s.queue,&a.brejo.borrow()),
            self.esteira.upload(&s.queue,&a.esteira.borrow()),
            self.ambar.upload(&s.queue,&a.ambar.borrow()),
            self.rubra.upload(&s.queue,&a.rubra.borrow()),
            self.boreal.upload(&s.queue,&a.boreal.borrow()),
            self.lebre.upload(&s.queue,&a.lebre.borrow()),
        ]}
        fn draw_pixels(&self,s:&rig_test::Scene,eye:Vec3,target:Vec3,only_frog:bool)->Vec<u8>{
            use crate::math::{mat_mul,perspective,view_matrix};
            let mut u=Uniforms::zeroed();
            u.mvp=mat_mul(perspective(1.0,1.,0.1,320.),view_matrix(eye,(target-eye).normalized()));
            u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
            u.fog_color=[0.,0.,0.,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
            u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
            s.queue.write_buffer(&s.ub,0,bytemuck::bytes_of(&u));
            let tex=s.device.create_texture(&TextureDescriptor{
                label:Some("boundary QA color"),size:Extent3d{width:256,height:256,depth_or_array_layers:1},
                mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:s.format,
                usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[],
            });
            let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&s.device,256,256);
            let read=s.device.create_buffer(&BufferDescriptor{label:Some("boundary QA read"),size:256*256*4,
                usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
            let mut e=s.device.create_command_encoder(&Default::default());
            {
                let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:Some("boundary QA actual rig draws"),
                    color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,
                        ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                    depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,
                        depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),
                    timestamp_writes:None,occlusion_query_set:None});
                if only_frog{self.brejo.draw(&mut pass,&s.ib);}else{
                    self.fenda.draw(&mut pass,&s.ib);
                    self.argento.draw(&mut pass,&s.ib);
                    self.aurum.draw(&mut pass,&s.ib);
                    self.coral.draw(&mut pass,&s.ib);
                    self.lume.draw(&mut pass,&s.ib);
                    self.iris.draw(&mut pass,&s.ib);
                    self.mare.draw(&mut pass,&s.ib);
                    self.brejo.draw(&mut pass,&s.ib);
                    self.esteira.draw(&mut pass,&s.ib);
                    self.ambar.draw(&mut pass,&s.ib);
                    self.rubra.draw(&mut pass,&s.ib);
                    self.boreal.draw(&mut pass,&s.ib);
                    self.lebre.draw(&mut pass,&s.ib);
                    self.lume.wings(&mut pass,&s.ib);
                    self.iris.fins(&mut pass,&s.ib);
                    self.ambar.wings(&mut pass,&s.ib);
                }
            }
            e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
                ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(1024),rows_per_image:Some(256)}},
                Extent3d{width:256,height:256,depth_or_array_layers:1});
            s.queue.submit([e.finish()]);
            let (tx,rx)=std::sync::mpsc::channel();
            read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
            s.device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
            let pixels=read.slice(..).get_mapped_range().to_vec();read.unmap();pixels
        }
    }
    fn colored(p:&[u8])->usize{p.chunks_exact(4).filter(|px|px[..3].iter().any(|&c|c!=0)).count()}
    fn populate(a:&mut App,p:Vec3,eye:Vec3,t:f32){
        let light=[1.,0.];
        let body=|k,id|Mob::new(k,p,id);
        let turtle=body(MobKind::Turtle,901);
        let allay=body(MobKind::Allay,903);
        assert!(a.fenda.get_mut().add(&body(MobKind::Endermite,905),eye,t,light));
        a.argento.get_mut().render(0,p,eye,t,0.,light);
        assert!(a.aurum.get_mut().add(&body(MobKind::Piglin,907),eye,t,light));
        assert!(a.coral.get_mut().add(&turtle,&a.world,eye,t,light));
        assert!(a.lume.get_mut().add(&allay,eye,t,light).is_some());
        assert!(a.iris.get_mut().add(&body(MobKind::Axolotl,909),&a.world,eye,t,light));
        assert!(a.mare.get_mut().add(&body(MobKind::Squid,911),&a.world,eye,t,light));
        a.brejo.get_mut().scene(&a.world,eye,t);
        assert!(a.esteira.get_mut().add(&body(MobKind::Dolphin,913),&a.world,eye,t,light));
        let bee=crate::bee::Bee{id:991,pos:p,hive:None,flower:None,phase:crate::bee::Phase::Pollinate,
            nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0};
        assert!(a.ambar.get_mut().add(&bee,eye,t,light,1.));
        assert!(a.rubra.get_mut().add(&body(MobKind::Fox,915),&a.world,eye,t,light));
        assert!(a.boreal.get_mut().add(&body(MobKind::PolarBear,917),&a.world,eye,t,light));
        assert!(a.lebre.get_mut().add(&body(MobKind::Rabbit,919),&a.world,eye,t,light));
        // Keep authentic visual death receipts pending in the old scene.
        a.coral.get_mut().die(p,Some(&turtle),t);
        a.lume.get_mut().die(p,Some(&allay),t);
        let mut dead=bee;dead.health=0.;a.ambar.get_mut().hit(dead,t);
    }

    #[test]
    #[ignore = "actual isolated GPU scene boundary and draw-count proof"]
    fn approved_visual_186_198_actual_gpu_scene_transition(){
        assert!(std::env::var_os("TECHCRAFT_BREJO").is_some(),"explicit visual gallery fixture only");
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-visual-scene-{}-{nonce}",std::process::id()));
        std::fs::create_dir_all(root.join("mundos")).unwrap();
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){std::fs::remove_dir_all(&self.0).unwrap();}}
        let _cleanup=Cleanup(root.clone());
        let worlds=root.join("mundos");
        let s=rig_test::scene(&Uniforms::zeroed());
        let mut rigs=Rigs::new(&s);
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        assert!(a.in_title_background());
        assert!(a.create_world_with_proof(&worlds,"Boundary one",73,GameMode::Survival,None).unwrap());
        a.goto(ShellScreen::Playing);
        let first=a.current_world.clone().unwrap();
        let p=a.player.pos;let eye=p+Vec3::new(0.,2.,8.);let t=1.;
        let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);
        populate(&mut a,p,eye,t);
        assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);
        let counts=rigs.upload(&s,&a);assert!(counts.iter().all(|&n|n>0),"{counts:?}");
        let live=colored(&rigs.draw_pixels(&s,eye,p,false));assert!(live>100,"live rig draw {live}");
        let resets=a.visual_scene_resets;
        a.goto(ShellScreen::Paused);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
        assert_eq!(a.visual_scene_resets,resets+1);
        assert!(a.take_entity_frame_with_view(t+0.01,None).is_empty());
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        assert_eq!(colored(&rigs.draw_pixels(&s,eye,p,false)),0);
        let title_resets=a.visual_scene_resets;
        for _ in 0..3{assert!(a.take_entity_frame_with_view(t+0.02,None).is_empty());}
        a.goto(ShellScreen::Worlds);assert!(a.take_entity_frame_with_view(t+0.03,None).is_empty());
        assert_eq!(a.visual_scene_resets,title_resets,"no repeated title/worlds allocation");
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        let first_bytes=std::fs::read(&first.save_path).unwrap();
        assert!(a.create_world_with_proof(&worlds,"Boundary two",97,GameMode::Survival,None).unwrap());
        a.goto(ShellScreen::Playing);
        assert_ne!(a.current_world.as_ref().unwrap().save_path,first.save_path);
        assert_eq!(std::fs::read(&first.save_path).unwrap(),first_bytes);
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        // A fresh live frame would normally replay recent corpse history;
        // prove old receipts cannot materialize again inside their lifetime.
        a.coral.get_mut().fallen(eye,t+0.05);
        a.lume.get_mut().fallen(eye,t+0.05);
        a.ambar.get_mut().begin(eye,t+0.05);
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        let p2=a.player.pos;let eye2=p2+Vec3::new(0.,2.,8.);
        populate(&mut a,p2,eye2,t+0.06);
        let second=rigs.upload(&s,&a);assert!(second.iter().all(|&n|n>0),"{second:?}");
        assert!(colored(&rigs.draw_pixels(&s,eye2,p2,false))>100);
        // Gallery origin must be fresh too, not merely a zeroed count.
        let app_frog=rigs.draw_pixels(&s,eye2,p2,true);
        assert!(colored(&app_frog)>0,"fresh gallery must actually render");
        let mut fresh=brejo::Frame::default();fresh.scene(&a.world,eye2,t+0.06);
        assert!(rigs.brejo.upload(&s.queue,&fresh)>0);
        assert_eq!(rigs.draw_pixels(&s,eye2,p2,true),app_frog);
        // Defensive first title draw even if some caller sets the screen
        // directly instead of the normal goto() transition.
        let direct_resets=a.visual_scene_resets;
        a.screen=ShellScreen::Title;
        assert!(a.take_entity_frame_with_view(t+0.07,None).is_empty());
        assert_eq!(a.visual_scene_resets,direct_resets+1);
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        assert_eq!(colored(&rigs.draw_pixels(&s,eye2,p2,false)),0);
        a.goto(ShellScreen::Playing);
        populate(&mut a,p2,eye2,t+0.08);
        assert!(rigs.upload(&s,&a).iter().all(|&n|n>0));
        let resets=a.visual_scene_resets;
        a.swap_to_dimension(Dimension::Infernal);
        assert_eq!(a.world.dimension,Dimension::Infernal);
        assert_eq!(rigs.upload(&s,&a),[0;13]);
        assert_eq!(colored(&rigs.draw_pixels(&s,eye2,p2,false)),0);
        assert_eq!(a.visual_scene_resets,resets+1);
        // The portal normally follows this with streaming reset; already
        // clean scene must not allocate all private frames a second time.
        a.reset_streaming_around_player();
        assert_eq!(a.visual_scene_resets,resets+1);
        println!("ASTRA_13_SCENE_BOUNDARY_GPU_OK live_uploads=13 title_zero_uploads=13 title_black_pixels=1 direct_title_fallback=1 worlds_zero=1 no_per_frame_reset=1 fresh_world_zero=13 death_history_refused=3 frog_origin_fresh=1 dimension_zero=13 no_double_reset=1 old_save_exact=1 live_pixels={live}");
    }
}
