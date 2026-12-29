//! Disposable native B proof. Normal process authority and actual native
//! carriers, never donor gallery/alias or owner/data changes.
use super::*;
use crate::equine_cargo::Species;

fn root()->std::path::PathBuf{
    let binding=crate::launch_root::select_process().unwrap();
    assert_eq!(binding.mode(),"normal");crate::launch_root::install_process_binding(&binding).unwrap();
    let root=crate::launch_root::ordinary_end_root().unwrap().to_path_buf();
    assert!(root.join("native-visual-b-proof.cfg").is_file(),"disposable proof marker required");
    root
}
fn room(scene:&str)->&str{match scene{
    "cargo"=>"Equinos - carga e baú",
    "equine-breed"=>"Equinos - burro mula e cruzamento",
    "ocelot-egg"=>"Ovos de geração - animais",
    "ocelot-breed"=>"Jaguatiricas - filhote e crescimento",
    "skeleton-egg"=>"Ovos de geração - cavalo-esqueleto",
    "trap"=>"Cavalo esqueleto - armadilha e cavaleiros",
    _=>panic!("unexpected native proof scene"),
}}
fn entry(root:&Path,scene:&str)->crate::shell::WorldEntry{
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    if scene=="cargo"{
        // Cargo stage name may vary in translation. Exact native marker is
        // the authority for this one prepared fixture, not the display label.
        return entries.into_iter().find(|e|e.dir.join("equine-cargo-cena.cfg").is_file()).unwrap();
    }
    entries.into_iter().find(|e|e.name==room(scene)).unwrap()
}
fn open(a:&mut App,entry:&crate::shell::WorldEntry){
    equine_egg_app::menu_open(a,&entry.name,&entry.save_path).unwrap();
}
fn fingerprint(a:&App)->String{
    let typed:Vec<_>=a.horses.records().iter().filter_map(|h|a.horses.equine(h.id).map(|v|
        (h.id,v.species(),v.slots().is_some(),a.horses.native_visual(h.id),h.saddled))).collect();
    let cat=crate::ocelot_record::snapshot(&a.mobs);
    let life=crate::ocelot_lifecycle::snapshot(&a.mobs);
    let riders:Vec<_>=a.mobs.iter().filter(|m|m.trap_rider).map(|m|(m.id,m.trap_mount)).collect();
    format!("{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",typed,a.horses.records(),a.horses.native_archive(),
        a.horses.equine_archive(&a.items).unwrap(),cat,life,riders,a.survival.use_counter)
}
#[test]
#[ignore="exact feature-off native reader of disposable candidate save, actual normal process binding"]
fn native_fallback_old_reader(){
    let root=root();
    let scene=std::env::var("NATIVE_FALLBACK_SCENE").unwrap();
    let entry=entry(&root,&scene);
    let before=std::fs::read(&entry.save_path).unwrap();
    assert_eq!(before,std::fs::read(root.join("native-fallback-witness.dvxl")).unwrap());
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));open(&mut a,&entry);
    assert_eq!(fingerprint(&a),std::fs::read_to_string(root.join("native-fallback-fingerprint.txt")).unwrap());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),before);
    println!("NATIVE_FALLBACK_PREVIOUS_READER_OK scope={scene} exact_bytes=1 exact_state=1");
}

#[cfg(feature="visual-approved-native-fallback")]
mod on {
    use super::*; use wgpu::*;
    fn window()->(winit::event_loop::EventLoop<()>,Arc<Window>){
        let mut builder=winit::event_loop::EventLoop::builder();
        #[cfg(target_os="linux")]{use winit::platform::x11::EventLoopBuilderExtX11;builder.with_x11().with_any_thread(true);}
        #[cfg(target_os="windows")]{use winit::platform::windows::EventLoopBuilderExtWindows;builder.with_any_thread(true);}
        let el=builder.build().unwrap();
        #[allow(deprecated)] let w=Arc::new(el.create_window(Window::default_attributes().with_visible(false)
            .with_inner_size(winit::dpi::PhysicalSize::new(800,600))).unwrap());
        (el,w)
    }
    fn upload(a:&mut App)->[usize;3]{
        let g=a.gfx.as_mut().unwrap();
        let mut n=[0;3];
        if let (Some(r),Some(f))=(g.cangalha.as_mut(),a.cangalha.borrow().as_ref()){n[0]=r.upload(&g.queue,f);}
        if let (Some(r),Some(f))=(g.roseta.as_mut(),a.roseta.borrow().as_ref()){n[1]=r.upload(&g.queue,f);}
        if let (Some(r),Some(f))=(g.vigilia.as_mut(),a.vigilia.borrow().as_ref()){n[2]=r.upload(&g.queue,f);}
        n
    }
    fn pixels(a:&App,target:Vec3)->usize{
        use crate::math::{mat_mul,perspective,view_matrix};
        let g=a.gfx.as_ref().unwrap();let eye=target+Vec3::new(2.,1.5,4.);
        let mut u=Uniforms::zeroed();
        u.mvp=mat_mul(perspective(1.0,1.,0.1,320.),view_matrix(eye,(target-eye).normalized()));
        u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
        u.fog_color=[0.,0.,0.,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
        u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
        g.queue.write_buffer(&g.uniform_buffer,0,bytemuck::bytes_of(&u));
        let tex=g.device.create_texture(&TextureDescriptor{label:Some("actual native fallback readback"),
            size:Extent3d{width:256,height:256,depth_or_array_layers:1},mip_level_count:1,sample_count:1,
            dimension:TextureDimension::D2,format:g.config.format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
        let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&g.device,256,256);
        let read=g.device.create_buffer(&BufferDescriptor{label:None,size:256*256*4,usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut encoder=g.device.create_command_encoder(&Default::default());
        {
            let mut pass=encoder.begin_render_pass(&RenderPassDescriptor{label:Some("actual Gfx native rig passes"),
                color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None});
            if let Some(r)=g.cangalha.as_ref(){r.draw(&mut pass,&g.bind_group);}
            if let Some(r)=g.roseta.as_ref(){r.draw(&mut pass,&g.bind_group);}
            if let Some(r)=g.vigilia.as_ref(){r.draw(&mut pass,&g.bind_group);}
        }
        encoder.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
            ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(1024),rows_per_image:Some(256)}},Extent3d{width:256,height:256,depth_or_array_layers:1});
        g.queue.submit([encoder.finish()]);
        let(tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
        g.device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();let data=read.slice(..).get_mapped_range();
        let n=data.chunks_exact(4).filter(|p|p[..3].iter().any(|c|*c!=0)).count();drop(data);read.unmap();n
    }
    fn open_again(a:&mut App,entry:&crate::shell::WorldEntry){
        // Exact ordinary Play -> Worlds -> selected user's menu -> Enter.
        // Unlike the fresh-app helper, current_world may still name the
        // previously saved scene while title is shown.
        assert_eq!(a.screen,ShellScreen::Title);
        a.refresh_worlds();let update=a.updater.button_label();
        let buttons=crate::shell::title_buttons_with_update(a.aspect(),!a.worlds.is_empty(),update.as_ref().map(|(label,enabled)|(label.as_str(),*enabled)));
        let play=buttons.iter().find(|b|b.id==crate::shell::ButtonId::Play&&b.enabled).unwrap();
        a.mouse_ndc=play.rect.center();assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Worlds);
        let expected=entry.save_path.canonicalize().unwrap();
        let target=a.worlds.iter().position(|e|e.save_path.canonicalize().ok().as_ref()==Some(&expected)).unwrap();
        for _ in 0..a.worlds.len(){if a.world_selected==target{break;}let key=if a.world_selected<target{KeyCode::ArrowDown}else{KeyCode::ArrowUp};assert!(!a.shell_key(key));}
        assert_eq!(a.world_selected,target);assert!(!a.shell_key(KeyCode::Enter));
        assert_eq!(a.screen,ShellScreen::Loading);
        for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing);assert_eq!(a.current_world.as_ref().unwrap().save_path.canonicalize().unwrap(),expected);
    }
    fn art_capability(a:&App)->(Option<bool>,Option<bool>,bool,bool,bool){
        let g=a.gfx.as_ref().unwrap();(g.equine_native_local_art,g.ocelot_native_local_art,
            g.cangalha.is_some(),g.roseta.is_some(),g.vigilia.is_some())
    }
    fn synthetic_optional_validation(a:&App){
        let g=a.gfx.as_ref().unwrap();let d=&g.device;
        // Deliberately invalid allocation usage, tiny and disposable; no
        // unsafe resource exhaustion or device loss injection.
        let invalid=native_fallback_optional(d,"test-only invalid usage",||d.create_buffer(&BufferDescriptor{
            label:Some("optional test invalid buffer"),size:4,usage:BufferUsages::empty(),mapped_at_creation:false}));
        assert!(invalid.is_none(),"optional validation must preserve legacy GPU instead of rejecting backend");
        let good=native_fallback_optional(d,"test-only healthy allocation",||d.create_buffer(&BufferDescriptor{
            label:Some("optional test valid buffer"),size:4,usage:BufferUsages::COPY_DST|BufferUsages::COPY_SRC,mapped_at_creation:false})).expect("same real GPU remains usable");
        g.queue.write_buffer(&good,0,&[1,2,3,4]);
        let read=d.create_buffer(&BufferDescriptor{label:None,size:4,usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut encoder=d.create_command_encoder(&Default::default());encoder.copy_buffer_to_buffer(&good,0,&read,0,4);
        g.queue.submit([encoder.finish()]);
        let(tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
        d.poll(Maintain::Wait);rx.recv().unwrap().unwrap();let view=read.slice(..).get_mapped_range();assert_eq!(&view[..],&[1,2,3,4]);drop(view);read.unmap();
        #[cfg(feature="experimental-mesh-sections-app")]
        assert!(!g.mesh_device_lost.load(std::sync::atomic::Ordering::Acquire));
        println!("NATIVE_FALLBACK_OPTIONAL_VALIDATION_OK validation_refused=1 same_device_readback=1 oom_not_injected=1");
    }
    fn aim(a:&mut App,feet:Vec3,target:Vec3){
        a.player.pos=feet;a.player.on_ground=true;let d=target-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    }
    fn contains_mesh(all:&[GpuVertex],expected:&[GpuVertex])->bool{
        if expected.is_empty(){return false;}
        let bytes=bytemuck::cast_slice::<_,u8>(expected);
        all.windows(expected.len()).any(|part|bytemuck::cast_slice::<_,u8>(part)==bytes)
    }
    fn actual_draw(a:&mut App,kind:usize,local:bool,hid:Option<u32>,mid:Option<u64>){
        let before=fingerprint(a);let (pos,expected)=if let Some(id)=hid{
            let h=*a.horses.records().iter().find(|h|h.id==id).unwrap();
            let v=a.horses.equine(id).unwrap();assert!(matches!(v.species(),Species::Donkey|Species::Mule|Species::Skeleton));
            let mut out=Vec::new();let scale=a.horses.native_visual(id).unwrap().0;
            let(stride,amount)=a.horses.visual_stride(id);
            equine_visual::vertices(&mut out,&h,v.species(),v.slots().is_some(),scale,stride,amount,
                a.gfx.as_ref().unwrap().equine_atlas_start,a.light_at(h.pos+Vec3::new(0.,0.8,0.)));
            (h.pos,out)
        }else{
            let m=a.mobs.iter().find(|m|Some(m.id)==mid).unwrap();assert_eq!(m.kind,MobKind::Ocelot);
            let mut out=Vec::new();a.mob_vertices(&mut out,m);(m.pos,out)
        };
        assert!(!expected.is_empty());assert!(a.world.is_resident(pos.block_pos()));
        aim(a,pos+Vec3::new(0.,0.,3.),pos+Vec3::new(0.,0.5,0.));
        let all=a.take_entity_frame_with_view(1.25,None);
        let counts=upload(a);
        if local{
            assert_eq!(counts,[0;3]);assert!(contains_mesh(&all,&expected),"actual local UV route lost");
            assert!(a.cangalha.borrow().is_none()&&a.roseta.borrow().is_none()&&a.vigilia.borrow().is_none());
            assert!(expected.iter().all(|v|v.uv.iter().all(|x|x.is_finite())));
            let g=a.gfx.as_ref().unwrap();
            if kind==1{assert_eq!(g.ocelot_native_local_art,Some(true));assert!(g.roseta.is_none());}
            else{assert_eq!(g.equine_native_local_art,Some(true));assert!(g.cangalha.is_none()&&g.vigilia.is_none());}
            println!("NATIVE_FALLBACK_LOCAL_UV_EXACT_OK kind={kind} vertices={} new_gpu_alloc=0 new_cpu_alloc=0",expected.len());
        }else{
            assert!(counts[kind]>0,"typed native rig not drawn {counts:?}");
            assert!(!contains_mesh(&all,&expected),"duplicate generic native body");
            let colored=pixels(a,pos+Vec3::new(0.,if kind==1{0.35}else{0.85},0.));
            assert!(colored>35,"missing actual GPU pixels {kind} {colored}");
            // Deny only the optional render object temporarily; exact native
            // GPU atlas + generic renderer must be available immediately.
            let g=a.gfx.as_mut().unwrap();
            let mut c=g.cangalha.take();let mut r=g.roseta.take();let mut v=g.vigilia.take();
            let fallback=a.take_entity_frame_with_view(1.25,None);
            assert!(contains_mesh(&fallback,&expected),"native original fallback lost");
            let g=a.gfx.as_mut().unwrap();g.cangalha=c.take();g.roseta=r.take();g.vigilia=v.take();
            println!("NATIVE_FALLBACK_GPU_NATIVE_OK kind={kind} pixels={colored} count={} native_fallback=1 duplicate=0",counts[kind]);
        }
        assert_eq!(fingerprint(a),before);
    }
    #[test]
    fn native_fallback_guard_contract(){
        assert!(!native_fallback_art_allowed(None));assert!(!native_fallback_art_allowed(Some(true)));
        assert!(native_fallback_art_allowed(Some(false)));
        let h=crate::horse::HorseRecord{id:19901,pos:Vec3::ZERO,yaw:0.,temper:0,tamed:true,saddled:false,health:15.,armor:None};
        let mut c=cangalha::Frame::default();let mut v=vigilia::Frame::default();
        assert!(!c.native(0,&h,Species::Zombie,false,1.,(0.,0.),false,1.,5.,[1.,0.]));
        assert!(!v.native(0,&h,Species::Zombie,1.,(0.,0.),false,5.,1.,[1.,0.]));
        assert!(!v.native(0,&h,Species::Mule,1.,(0.,0.),false,5.,1.,[1.,0.]));
        assert!(!c.native(0,&h,Species::Donkey,false,0.55,(0.,0.),false,1.,5.,[1.,0.]));
        assert!(!v.native(0,&h,Species::Skeleton,0.55,(0.,0.),false,5.,1.,[1.,0.]));
        let mut r=roseta::Frame::default();
        assert!(!r.native(&Mob::new(MobKind::Cat,Vec3::ZERO,123),Vec3::new(0.,0.,5.),1.,[1.,0.]));
        println!("NATIVE_FALLBACK_GUARD_OK local_true_refused=1 unknown_refused=1 zombie_refused=2 wrong_kind=2 unknown_age=2");
    }
    #[test]
    #[ignore="actual ordinary bound Gfx + native prepared room; separate process per scene/art"]
    fn native_fallback_actual_process(){
        let root=root();let scene=std::env::var("NATIVE_FALLBACK_SCENE").unwrap();
        let local=std::env::var("NATIVE_FALLBACK_ART").unwrap()=="local";
        let (_el,w)=window();let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        a.gfx=Some(Gfx::new(w.clone()).unwrap());
        if scene=="unknown"{
            let g=a.gfx.as_ref().unwrap();assert_eq!(g.equine_native_local_art,None);assert_eq!(g.ocelot_native_local_art,None);
            assert!(g.cangalha.is_none()&&g.vigilia.is_none()&&g.roseta.is_none());
            assert!(a.cangalha.borrow().is_none()&&a.vigilia.borrow().is_none()&&a.roseta.borrow().is_none());
            synthetic_optional_validation(&a);
            println!("NATIVE_FALLBACK_UNKNOWN_SCOPE_OK allocations=0");return;
        }
        let entry=entry(&root,&scene);open(&mut a,&entry);
        let mut probes=vec![];
        match scene.as_str(){
            "cargo"=>{
                let rows=a.horses.records().to_vec();assert_eq!(rows.len(),2);
                for h in rows{
                    let v=a.horses.equine(h.id).unwrap();
                    assert!(matches!(v.species(),Species::Donkey|Species::Mule));assert!(!v.slots().is_some());
                    actual_draw(&mut a,0,local,Some(h.id),None);
                    let count=a.survival.inventory.count_item(crate::item::ITEM_CHEST);
                    aim(&mut a,h.pos+Vec3::new(-3.,0.,0.),h.pos+Vec3::new(0.,0.75,0.));
                    a.survival.inventory.set_selected(0);assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(h.id));
                    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_CHEST),count-1);
                    assert!(a.horses.equine(h.id).unwrap().slots().is_some());
                    if a.survival.inventory.count_item(crate::item::ITEM_SADDLE)>0{
                        a.survival.inventory.set_selected(3);a.use_right(true);
                        assert!(a.horses.records().iter().find(|r|r.id==h.id).unwrap().saddled);
                        assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_SADDLE),0);
                    }
                    probes.push((0,Some(h.id),None));
                }
            }
            "equine-breed"=>{
                let rows=a.horses.records().to_vec();assert_eq!(rows.len(),6);
                for h in rows {aim(&mut a,h.pos+Vec3::new(0.,0.,2.5),h.pos+Vec3::new(0.,0.75,0.));a.use_right(true);}
                assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),6);
                for _ in 0..60{assert!(a.update_world_if_playing(0.05));}
                assert_eq!(a.horses.records().len(),8);
                for (id,sp) in [(954107,Species::Donkey),(954108,Species::Mule)]{
                    assert_eq!(a.horses.native_visual(id).unwrap().0,0.5);assert_eq!(a.horses.equine(id).unwrap().species(),sp);
                    assert!(a.horses.equine(id).unwrap().slots().is_none());probes.push((0,Some(id),None));
                }
            }
            "ocelot-egg"=>{
                use crate::spawn_egg_farm::{self,Site};
                assert!(a.spawn_egg_active()&&spawn_egg_app::signed(&entry.save_path));
                assert_eq!(a.survival.mode,GameMode::Survival);
                assert!(a.mobs.is_empty(),"fresh native egg stage has no pre-existing body");
                // prepare_spawn_egg_stage stores p(8.5,220,10.5), where p
                // adds the biome-selected room origin. The later fixture
                // preserves that real player record and adds two cages.
                let anchor=a.player.pos;let origin=anchor-Vec3::new(8.5,220.,10.5);
                let ox=origin.x as i32;
                assert_eq!(origin,Vec3::new(ox as f32,0.,0.),"loaded native room anchor {anchor:?}");
                assert!((0..=63*64).contains(&ox)&&ox%64==0,"translated room origin {ox}");
                assert_eq!(a.world.egg_spawner_clocks.len(),2);
                for z in [8,32]{
                    let cage=IVec3::new(ox+32,220,z);
                    assert_eq!(a.world.get_block(cage),crate::block::EGG_CONFIGURED_SPAWNER);
                    assert!(a.world.egg_spawner_clocks.contains_key(&World::egg_spawner_key(cage)),"actual native cage {cage:?}");
                }
                let clicked=IVec3::new(ox+16,219,30);
                assert!(a.world.is_resident(clicked));
                assert_eq!(a.world.get_block(clicked),crate::block::GRASS);
                assert_eq!(a.survival.inventory.slots[14].unwrap().item,crate::spawn_egg::OCELOT);
                a.survival.inventory.slots.swap(5,14);a.survival.inventory.set_selected(5);
                let c=a.survival.use_counter;let held=a.survival.inventory.held().unwrap();
                assert_eq!(held.item,crate::spawn_egg::OCELOT);assert!(held.count>0);
                let count=held.count;let n=a.mobs.len();
                let feet=origin+Vec3::new(16.5,220.,32.5);
                aim(&mut a,feet,origin+Vec3::new(16.5,219.99,30.5));a.player.vel=Vec3::ZERO;
                let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir());
                assert_eq!(site,Ok(Site::Block{clicked,face:IVec3::new(0,1,0)}),"real ray must hit exact translated grass top");
                println!("NATIVE_FALLBACK_OCELOT_ACTUAL_SITE_OK origin={ox} anchor={anchor:?} clicked={clicked:?} actual_slot=5 actual_count={count} counter={c}");
                a.use_right(true);
                assert_eq!(a.mobs.len(),n+1,"actual signed top ray produced no native Ocelot: origin={ox} site={site:?} counter={} held={:?}",a.survival.use_counter,a.survival.inventory.held());
                let m=*a.mobs.last().unwrap();
                assert_eq!(m.kind,MobKind::Ocelot);assert!(!m.farm_kept&&!m.is_juvenile()&&!m.ocelot_trusting);
                assert!(crate::save::spawn_egg_profile::parrot_id(m.id,c+1));
                assert_eq!(m.pos,origin+Vec3::new(16.5,220.,30.5));
                assert_eq!(a.survival.use_counter,c+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                aim(&mut a,feet,m.pos+Vec3::new(0.,0.35,0.));a.player.vel=Vec3::ZERO;
                let replay=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir());
                assert_eq!(replay,Ok(Site::Offspring{parent:m.id}),"real second ray hits actual wild Ocelot");
                a.use_right(true);
                assert_eq!(a.mobs.len(),n+1);assert_eq!(a.mobs.last().unwrap().id,m.id);
                assert_eq!(a.survival.use_counter,c+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                assert_eq!(m.visual_scale(),1.);probes.push((1,None,Some(m.id)));
                println!("NATIVE_FALLBACK_OCELOT_ACTUAL_RAY_OK native_id={} debit=1 replay=0 translated_origin={ox}",m.id);
            }
            "ocelot-breed"=>{
                for id in [931101,931103]{
                    let m=a.mobs.iter().find(|m|m.id==id).unwrap();let feet=a.player.pos;let p=m.pos+Vec3::new(0.,m.def().height*0.5,0.);
                    aim(&mut a,feet,p);a.use_right(true);
                }
                assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_COD),62);
                for _ in 0..125{a.update(0.05);if a.mobs.iter().any(|m|m.id==931105){break;}}
                let child=a.mobs.iter().find(|m|m.id==931105).unwrap();assert_eq!(child.visual_scale(),0.5);assert!(!child.ocelot_trusting);
                probes.push((1,None,Some(child.id)));
            }
            "skeleton-egg"=>{
                let c=a.survival.use_counter;let count=a.survival.inventory.held().unwrap().count;
                aim(&mut a,Vec3::new(8.5,220.,12.5),Vec3::new(8.5,219.99,10.5));a.use_right(true);
                let h=a.horses.records()[0];assert_eq!(a.horses.equine(h.id).unwrap().species(),Species::Skeleton);
                assert_eq!(a.horses.native_visual(h.id).unwrap().0,1.);assert_eq!(a.survival.use_counter,c+1);
                assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                aim(&mut a,Vec3::new(8.5,220.,12.5),h.pos+Vec3::new(0.,0.8,0.));a.use_right(true);
                assert_eq!(a.horses.records().len(),1);assert_eq!(a.survival.use_counter,c+1);probes.push((2,Some(h.id),None));
            }
            "trap"=>{
                assert_eq!(a.horses.records().len(),1);assert!(a.mobs.is_empty());
                a.player.pos=Vec3::new(16.5,220.,25.5);a.player.on_ground=true;assert!(a.update_world_if_playing(0.05));
                assert_eq!(a.horses.records().len(),4);
                assert_eq!(a.mobs.iter().filter(|m|m.trap_rider&&m.trap_mount.is_some()).count(),4);
                assert!(a.mobs.iter().all(|m|m.trap_equipment.as_ref().is_some_and(|g|g.bow().0.item==crate::item::ITEM_BOW&&g.helmet().is_some())));
                for h in a.horses.records(){assert_eq!(a.horses.equine(h.id).unwrap().species(),Species::Skeleton);probes.push((2,Some(h.id),None));}
            }
            _=>panic!("unexpected proof room"),
        }
        for &(kind,hid,mid) in &probes{actual_draw(&mut a,kind,local,hid,mid);}
        assert!(a.horses.records().iter().all(|h|a.horses.equine(h.id).is_none_or(|v|v.species()!=Species::Zombie)));
        let before_save=fingerprint(&a);
        let gear=if scene=="trap"{a.horses.skeleton_trap_and_gear_archive(&[],&a.mobs,&a.items)}else{None};
        equine_egg_app::menu_save_title(&mut a).unwrap();
        let bytes=std::fs::read(&entry.save_path).unwrap();
        assert!(a.take_entity_frame_with_view(1.4,None).is_empty());assert_eq!(upload(&mut a),[0;3]);
        assert_eq!(pixels(&a,Vec3::ZERO),0);
        // Same App, different ordinary room within the immutable bound
        // root. Capability reports are root/art observations, not authority
        // to draw or create typed bodies in this ordinary control.
        let capability=art_capability(&a);
        let control=crate::shell::create_world_entry(&root.join("mundos"),"Native fallback empty control",9199300,GameMode::Creative.name()).unwrap();
        let mut st=crate::survival::SurvivalState::new();st.mode=GameMode::Creative;
        let feet=Vec3::new(8.5,220.,12.5);let player=crate::save::PlayerSave::new(feet,0.,0.,feet,st);
        std::fs::write(&control.save_path,save::game_to_bytes(&World::new(9199300),Some(&player),&HashMap::new())).unwrap();
        open_again(&mut a,&control);
        assert_eq!(art_capability(&a),capability);assert!(a.horses.records().iter().all(|h|a.horses.equine(h.id).is_none()));
        assert!(!a.mobs.iter().any(|m|m.kind==MobKind::Ocelot));
        let _=a.take_entity_frame_with_view(1.5,None);assert_eq!(upload(&mut a),[0;3]);assert_eq!(pixels(&a,Vec3::ZERO),0);
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
        println!("NATIVE_FALLBACK_SAME_APP_ROOM_BOUNDARY_OK old_counts_zero=1 native_capability_stable=1 no_ordinary_activation=1");
        drop(a);let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.gfx=Some(Gfx::new(w).unwrap());
        open(&mut a,&entry);assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);
        assert_eq!(fingerprint(&a),before_save);
        if let Some(gear)=gear{assert_eq!(a.horses.skeleton_trap_and_gear_archive(&[],&a.mobs,&a.items),Some(gear));}
        assert_eq!(upload(&mut a),[0;3]);
        for &(kind,hid,mid) in &probes{actual_draw(&mut a,kind,local,hid,mid);}
        std::fs::write(root.join("native-fallback-witness.dvxl"),&bytes).unwrap();
        std::fs::write(root.join("native-fallback-fingerprint.txt"),fingerprint(&a)).unwrap();
        println!("NATIVE_FALLBACK_ACTUAL_SCOPE_OK scene={scene} local={local} carriers={} cold=1 no_zombie=1",probes.len());
    }
}
