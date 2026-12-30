//! Private actual ordinary-menu proof for the seven-rig composite.
//! Fixture carriers are existing typed native records, authored BEFORE open.
//! The Cat is separately activated by the genuine natural witch-hut route.
use super::*;
const FIXTURE:&str="QA modelos nativos 199 204";
const HUT:&str="Cabana, trepadeiras e relogio";
const CONTROL:&str="QA controle sem marcador visual";
const PANDA_NORMAL:u64=9199203;
const PANDA_BROWN:u64=9199205;
const CAMEL_ID:u64=9199207;

fn bound_root()->std::path::PathBuf{
    let binding=crate::launch_root::select_process().unwrap();
    assert_eq!(binding.mode(),"normal");crate::launch_root::install_process_binding(&binding).unwrap();
    let root=crate::launch_root::ordinary_end_root().unwrap().to_path_buf();
    assert_eq!(std::fs::read(root.join("approved-composite-private-proof.cfg")).unwrap(),b"TECHCRAFT PRIVATE COMPOSITE PROOF 1\n");
    root
}
fn entry(root:&Path,name:&str)->crate::shell::WorldEntry{
    crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==name).unwrap()
}
fn fingerprint(a:&App)->String{
    format!("{:?} {:?} {:?} {:?}",
        crate::farm_save::snapshot(&a.mobs,a.farm_clock),a.world.aldeia.lhamas,
        crate::hut_cat_native::snapshot(&a.mobs),a.mobs.iter().filter(|m|m.kind==MobKind::Camel).map(|m|(m.id,m.mount_saddled())).collect::<Vec<_>>())
}
#[test]
#[ignore="actual previous reader of native fixture and hut saves"]
fn approved_composite_previous_reader(){
    let root=bound_root();
    for(name,key)in[(FIXTURE,"fixture"),(HUT,"hut")]{
        let e=entry(&root,name);let bytes=std::fs::read(&e.save_path).unwrap();
        assert_eq!(bytes,std::fs::read(root.join(format!("composite-{key}-save.dvxl"))).unwrap());
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        equine_egg_app::menu_open(&mut a,name,&e.save_path).unwrap();
        assert_eq!(fingerprint(&a),std::fs::read_to_string(root.join(format!("composite-{key}-state.txt"))).unwrap());
        assert_eq!(std::fs::read(&e.save_path).unwrap(),bytes);
    }
    println!("COMPOSITE_PREVIOUS_READER_OK native_fixture=1 natural_hut=1 exact_bytes=2 exact_state=2");
}

#[cfg(all(feature="visual-approved-native-rigs",feature="visual-approved-native-fallback"))]
mod on{
    use super::*;
    use super::super::approved_visual_composite_scope as scope;
    use crate::{block::{AIR,STONE},item::{ITEM_WHEAT,ItemStack},panda::Personalidade};
    use wgpu::*;
    #[test]
    fn approved_composite_no_pack_authority_is_explicit(){
        for setting in [None,Some(""),Some("   "),Some("\t"),Some("missing.zip"),Some("auto")]{
            assert_eq!(scope::no_pack_status(setting),[None;2]);
        }
        for setting in [Some("off"),Some("nenhum"),Some(" OFF ")]{
            assert_eq!(scope::no_pack_status(setting),[Some(false);2]);
        }
        println!("COMPOSITE_EXPLICIT_NO_PACK_OK unknown=6 explicit=3 empty_refused=1");
    }
    fn put(path:&Path,data:&[u8]){
        use std::io::Write;
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
        f.write_all(data).unwrap();f.sync_all().unwrap();
    }
    fn prepare(root:&Path,name:&str,sign:bool)->crate::shell::WorldEntry{
        let seed=73u64;let mut w=World::new(seed);
        // Disposable visual fixture floor; not a natural spawn claim.
        for z in 0..32{for x in 0..32{
            w.set_block_quiet(crate::math::IVec3::new(x,219,z),STONE);
            for y in 220..225{w.set_block_quiet(crate::math::IVec3::new(x,y,z),AIR);}
        }}
        let mut normal=Mob::new(MobKind::Panda,Vec3::new(6.5,220.,10.5),PANDA_NORMAL);
        let mut brown=Mob::new(MobKind::Panda,Vec3::new(12.5,220.,10.5),PANDA_BROWN);
        let mut camel=Mob::new(MobKind::Camel,Vec3::new(18.5,220.,10.5),CAMEL_ID);
        normal.set_panda_genes(Personalidade::Normal,Personalidade::Normal);
        brown.set_panda_genes(Personalidade::Marrom,Personalidade::Marrom);brown.make_juvenile();
        normal.farm_kept=true;brown.farm_kept=true;camel.farm_kept=true;assert!(camel.saddle_pig());
        assert_eq!((normal.id,brown.id,camel.id),(PANDA_NORMAL,PANDA_BROWN,CAMEL_ID));
        let bodies=[normal,brown,camel];
        let rows=crate::farm_save::snapshot(&bodies,0);
        assert_eq!(rows.len(),3);w.set_farm_records(&rows).unwrap();assert!(w.set_pig_saddle_ids(&[CAMEL_ID]));
        let mut l=crate::aldeia_zumbi::Lhama::nova(Vec3::new(9.5,220.,15.5),3);
        l.domada=true;l.bau=true;l.cor=Some(crate::dye_palette::DyeColor::Red);
        // Explicit preauthored legacy decoration/cargo; not a transaction
        // demonstration. Identity stays the actual native ALZ row.
        l.carga.push(ItemStack::new(&crate::item::ItemRegistry::new(),ITEM_WHEAT,3));
        w.aldeia.lhamas.push(l);
        let clock=crate::native_world_clock::Clock::from_parts(0,0,0,true).unwrap();
        assert!(crate::native_world_clock::prepare_ordinary_preview(&mut w,clock));
        let p=Vec3::new(9.5,220.,18.5);let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
        let player=crate::save::PlayerSave::new(p,0.,0.,p,survival);
        let e=crate::shell::create_world_entry(&root.join("mundos"),name,seed,GameMode::Survival.name()).unwrap();
        let bytes=crate::save::game_to_bytes(&w,Some(&player),&Default::default());
        put(&e.save_path,&bytes);
        let loaded=crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.world.farm_records(),rows);assert_eq!(loaded.world.aldeia.lhamas,w.aldeia.lhamas);
        if sign{put(&e.dir.join(scope::ROOM_MARKER),scope::FIXTURE_SIGN);}
        e
    }
    fn window()->(winit::event_loop::EventLoop<()>,Arc<Window>){
        let mut b=winit::event_loop::EventLoop::builder();
        #[cfg(target_os="linux")]{use winit::platform::x11::EventLoopBuilderExtX11;b.with_x11().with_any_thread(true);}
        #[cfg(target_os="windows")]{use winit::platform::windows::EventLoopBuilderExtWindows;b.with_any_thread(true);}
        let e=b.build().unwrap();#[allow(deprecated)] let w=Arc::new(e.create_window(Window::default_attributes()
            .with_visible(false).with_inner_size(winit::dpi::PhysicalSize::new(800,600))).unwrap());(e,w)
    }
    fn open_again(a:&mut App,e:&crate::shell::WorldEntry){
        assert_eq!(a.screen,ShellScreen::Title);
        a.refresh_worlds();let update=a.updater.button_label();
        let buttons=crate::shell::title_buttons_with_update(a.aspect(),!a.worlds.is_empty(),update.as_ref().map(|(l,v)|(l.as_str(),*v)));
        a.mouse_ndc=buttons.iter().find(|b|b.id==crate::shell::ButtonId::Play&&b.enabled).unwrap().rect.center();
        assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Worlds);
        let path=e.save_path.canonicalize().unwrap();
        let target=a.worlds.iter().position(|e|e.save_path.canonicalize().ok().as_ref()==Some(&path)).unwrap();
        for _ in 0..a.worlds.len(){if a.world_selected==target{break;}let key=if a.world_selected<target{KeyCode::ArrowDown}else{KeyCode::ArrowUp};assert!(!a.shell_key(key));}
        assert_eq!(a.world_selected,target);assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Loading);
        for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        assert_eq!(a.current_world.as_ref().unwrap().save_path.canonicalize().unwrap(),path);
    }
    fn upload(a:&mut App)->[usize;7]{
        let g=a.gfx.as_mut().unwrap();let mut n=[0;7];
        if let(Some(r),Some(f))=(g.serra.as_mut(),a.serra.borrow().as_ref()){n[0]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.felpa.as_mut(),a.felpa.borrow().as_ref()){n[1]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.bambu.as_mut(),a.bambu.borrow().as_ref()){n[2]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.duna.as_mut(),a.duna.borrow().as_ref()){n[3]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.cangalha.as_mut(),a.cangalha.borrow().as_ref()){n[4]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.roseta.as_mut(),a.roseta.borrow().as_ref()){n[5]=r.upload(&g.queue,f);}
        if let(Some(r),Some(f))=(g.vigilia.as_mut(),a.vigilia.borrow().as_ref()){n[6]=r.upload(&g.queue,f);}
        n
    }
    fn pixels(a:&App,index:usize,target:Vec3)->usize{
        use crate::math::{mat_mul,perspective,view_matrix};
        let g=a.gfx.as_ref().unwrap();let eye=target+Vec3::new(2.,1.5,5.);
        let mut u=Uniforms::zeroed();u.mvp=mat_mul(perspective(1.0,1.,0.1,320.),view_matrix(eye,(target-eye).normalized()));
        u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];u.fog_color=[0.,0.,0.,300.];
        u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
        g.queue.write_buffer(&g.uniform_buffer,0,bytemuck::bytes_of(&u));
        let tex=g.device.create_texture(&TextureDescriptor{label:Some("composite native readback"),size:Extent3d{width:256,height:256,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:g.config.format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
        let view=tex.create_view(&Default::default());let depth=Gfx::make_depth(&g.device,256,256);
        let read=g.device.create_buffer(&BufferDescriptor{label:None,size:256*256*4,usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut e=g.device.create_command_encoder(&Default::default());
        {
            let mut p=e.begin_render_pass(&RenderPassDescriptor{label:Some("composite real Gfx scopes"),color_attachments:&[Some(RenderPassColorAttachment{
                view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            match index{
                0=>if let Some(r)=g.serra.as_ref(){r.draw(&mut p,&g.bind_group);},
                1=>if let Some(r)=g.felpa.as_ref(){r.draw(&mut p,&g.bind_group);},
                2=>if let Some(r)=g.bambu.as_ref(){r.draw(&mut p,&g.bind_group);},
                3=>if let Some(r)=g.duna.as_ref(){r.draw(&mut p,&g.bind_group);},
                4=>if let Some(r)=g.cangalha.as_ref(){r.draw(&mut p,&g.bind_group);},
                _=>unreachable!(),
            }
        }
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
            ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(1024),rows_per_image:Some(256)}},Extent3d{width:256,height:256,depth_or_array_layers:1});
        g.queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
        g.device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();let m=read.slice(..).get_mapped_range();
        let n=m.chunks_exact(4).filter(|p|p[..3].iter().any(|&c|c!=0)).count();drop(m);read.unmap();n
    }
    // The native generic model's vertex positions include a wall-clock
    // idle animation. Compare exact native tile/UV bits and bounded
    // positions, not a fake frozen clock or a different synthetic mesh.
    fn contains_native(all:&[GpuVertex],expected:&[GpuVertex])->bool{
        !expected.is_empty()&&all.windows(expected.len()).any(|rows|rows.iter().zip(expected).all(|(a,b)|
            a.tile==b.tile&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&
            a.position.iter().zip(b.position).all(|(a,b)|(*a-b).abs()<0.05)))
    }
    fn aim(a:&mut App,feet:Vec3,target:Vec3){
        a.player.pos=feet;a.player.vel=Vec3::ZERO;a.player.on_ground=true;
        let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    }
    fn native_reference(a:&App,id:u64)->Vec<GpuVertex>{
        let mut out=Vec::new();
        a.mob_vertices(&mut out,a.mobs.iter().find(|m|m.id==id).unwrap());
        out
    }
    fn same_native_topology(a:&GpuVertex,b:&GpuVertex)->bool{
        a.tile==b.tile&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)
    }
    fn native_position_delta(a:&GpuVertex,b:&GpuVertex)->f32{
        let mut max=0.0f32;
        for (x,y) in a.position.iter().zip(b.position){
            if !x.is_finite()||!y.is_finite(){return f32::INFINITY;}
            max=max.max((*x-y).abs());
        }
        max
    }
    fn reference_pair(before:&[GpuVertex],after:&[GpuVertex],id:u64,label:&str,elapsed:std::time::Duration){
        let topology=!before.is_empty()&&before.len()==after.len()&&before.iter().zip(after).all(|(a,b)|same_native_topology(a,b));
        let drift=if topology{before.iter().zip(after).map(|(a,b)|native_position_delta(a,b)).fold(0.0f32,f32::max)}else{f32::INFINITY};
        println!("COMPOSITE_NATIVE_REFERENCE_PAIR id={id} phase={label} vertices={}/{} exact_tile_uv={topology} drift={drift:.6} cpu_ms={:.3}",before.len(),after.len(),elapsed.as_secs_f64()*1000.);
        assert!(topology&&drift<0.05,"native reference drift/topology {id} {label}: topology={topology} drift={drift}");
    }
    fn dual_native_window(all:&[GpuVertex],before:&[GpuVertex],after:&[GpuVertex],id:u64,label:&str)->bool{
        assert!(!before.is_empty()&&before.len()==after.len());
        let mut topology_windows=0usize;let mut best=f32::INFINITY;
        for rows in all.windows(before.len()){
            if !rows.iter().zip(before).zip(after).all(|((a,b),c)|same_native_topology(a,b)&&same_native_topology(a,c)){continue;}
            topology_windows+=1;
            let max=rows.iter().zip(before).zip(after).map(|((a,b),c)|native_position_delta(a,b).max(native_position_delta(a,c))).fold(0.0f32,f32::max);
            best=best.min(max);
        }
        println!("COMPOSITE_NATIVE_DUAL_WINDOW id={id} phase={label} exact_topology_windows={topology_windows} best_dual_position_delta={best:.6}");
        // Both live reference poses must match the SAME contiguous mesh
        // window at the unchanged <0.05 position tolerance.
        best<0.05
    }
    fn draw_mob(a:&mut App,id:u64,index:usize,expected_rig:bool){
        let pos=a.mobs.iter().find(|m|m.id==id).unwrap().pos;
        aim(a,pos+Vec3::new(0.,0.,4.),pos+Vec3::new(0.,0.7,0.));
        let before=fingerprint(a);assert!(a.world.is_resident(pos.block_pos()));
        // The generic native model uses the live wall clock. Bracket each
        // actual CPU frame with fresh native samples before any GPU work.
        let t=std::time::Instant::now();
        let original=native_reference(a,id);
        let all=a.take_entity_frame_with_view(1.25,None);
        let after=native_reference(a,id);
        reference_pair(&original,&after,id,"selected",t.elapsed());
        let selected_dual=dual_native_window(&all,&original,&after,id,"selected");
        let count=upload(a);
        if expected_rig{
            assert!(count[index]>0&&!contains_native(&all,&original)&&!contains_native(&all,&after)&&!selected_dual,"optional native draw or duplicate {id}");
            let gpu=std::time::Instant::now();
            let n=pixels(a,index,pos+Vec3::new(0.,0.6,0.));assert!(n>25,"native readback {id} {n}");
            println!("COMPOSITE_NATIVE_GPU_READBACK id={id} pixels={n} gpu_ms={:.3}",gpu.elapsed().as_secs_f64()*1000.);
            // Hide only this renderer, preserving actual native body.
            // Never compare a live fallback to a pre-readback idle pose.
            let g=a.gfx.as_mut().unwrap();
            let(mut cat,mut panda,mut camel)=(None,None,None);
            match index{1=>cat=g.felpa.take(),2=>panda=g.bambu.take(),3=>camel=g.duna.take(),_=>unreachable!()}
            let t=std::time::Instant::now();
            let legacy_before=native_reference(a,id);
            let legacy=a.take_entity_frame_with_view(1.25,None);
            let legacy_after=native_reference(a,id);
            let elapsed=t.elapsed();
            let g=a.gfx.as_mut().unwrap();
            match index{1=>g.felpa=cat,2=>g.bambu=panda,3=>g.duna=camel,_=>unreachable!()}
            reference_pair(&legacy_before,&legacy_after,id,"hidden",elapsed);
            assert!(dual_native_window(&legacy,&legacy_before,&legacy_after,id,"hidden"),"native fallback lost {id}");
            println!("COMPOSITE_NATIVE_DRAW_OK id={id} index={index} pixels={n} no_duplicate=1 native_fallback=1");
        }else{
            assert!(selected_dual,"existing mapped/unknown UV body changed");
            println!("COMPOSITE_PANDA_LEGACY_UV_OK id={id} vertices={} exact_tile_uv=1",original.len());
        }
        assert_eq!(fingerprint(a),before);
    }
    fn save_title(a:&mut App){
        equine_egg_app::menu_save_title(a).unwrap();
        assert!(!a.approved_native_room);assert!(a.take_entity_frame_with_view(1.3,None).is_empty());
        assert_eq!(upload(a),[0;7]);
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
        let panda=body(MobKind::Panda,p,PANDA_NORMAL);
        let camel=body(MobKind::Camel,p,CAMEL_ID);
        let before=crate::farm_save::snapshot(&[panda.clone(),camel.clone()],0);
        let mut f=felpa::Frame::default();let mut b=bambu::Frame::default();let mut d=duna::Frame::default();
        assert!(!f.native_cat(&panda,eye,1.,light));assert!(!b.panda(&cat,eye,1.,light));assert!(!d.native_camel(&cat,eye,1.,light));
        assert!(!f.native_cat(&cat,far,1.,light));assert!(!b.panda(&panda,far,1.,light));assert!(!d.native_camel(&camel,far,1.,light));
        // Repeated admissions exercise complete rig cap; a false return
        // selects existing legacy renderer, never a partial rig.
        for i in 0..128u64{
            assert!(f.native_cat(&body(MobKind::Cat,p,9199201+i*(1u64<<32)),eye,1.,light));
            assert!(b.panda(&body(MobKind::Panda,p,PANDA_NORMAL+i*2),eye,1.,light));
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
    #[ignore="actual signed disposable mixed native App/Gfx rooms"]
    fn approved_composite_actual_process(){
        let root=bound_root();assert!(scope::root_authenticated());
        let fixture=prepare(&root,FIXTURE,true);let control=prepare(&root,CONTROL,false);
        let hut=entry(&root,HUT);assert!(scope::signed_room(&fixture.save_path)&&scope::signed_room(&hut.save_path));
        assert!(!scope::signed_room(&control.save_path));
        let cargo=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.dir.join("equine-cargo-cena.cfg").is_file()).unwrap();
        let art=std::env::var("COMPOSITE_PANDA_ART").unwrap();
        let expect=match art.as_str(){"mapped"=>[Some(true),Some(true)],"partial"=>[Some(true),Some(false)],
            "invalid"=>[Some(true),None],"absent"=>[Some(false);2],"unknown"=>[None;2],_=>panic!("art case")};
        let(_event,w)=window();let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.gfx=Some(Gfx::new(w).unwrap());
        assert_eq!(a.gfx.as_ref().unwrap().panda_native_art,expect);
        assert_eq!(a.gfx.as_ref().unwrap().bambu.is_some(),expect.contains(&Some(false)));
        assert!(a.bambu.borrow().is_none());
        equine_egg_app::menu_open(&mut a,FIXTURE,&fixture.save_path).unwrap();
        assert!(a.approved_native_room);
        let normal=a.mobs.iter().find(|m|m.id==PANDA_NORMAL).unwrap();let brown=a.mobs.iter().find(|m|m.id==PANDA_BROWN).unwrap();
        let camel=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
        assert_eq!((normal.panda_personalidade(),brown.panda_personalidade()),(Personalidade::Normal,Personalidade::Marrom));
        assert!(!normal.is_juvenile()&&brown.is_juvenile()&&camel.mount_saddled());
        assert_eq!(a.world.aldeia.lhamas.len(),1);assert!(a.world.aldeia.lhamas[0].bau&&a.world.aldeia.lhamas[0].domada);
        draw_mob(&mut a,PANDA_NORMAL,2,expect[0]==Some(false));
        draw_mob(&mut a,PANDA_BROWN,2,expect[1]==Some(false));
        if !expect.contains(&Some(false)){assert!(a.bambu.borrow().is_none());}
        draw_mob(&mut a,CAMEL_ID,3,true);
        let llama=a.world.aldeia.lhamas[0].pos;
        aim(&mut a,llama+Vec3::new(0.,0.,3.),llama+Vec3::new(0.,0.25,0.));
        let before=fingerprint(&a);let mut legacy=Vec::new();
        a.boss_vertices(&mut legacy,&crate::mob_model::lhama(&a.world.aldeia.lhamas[0]),llama,a.world.aldeia.lhamas[0].yaw,[1.,0.94,0.85],a.light_at(llama));
        let verts=a.take_entity_frame_with_view(1.25,None);assert!(!contains_native(&verts,&legacy));assert!(upload(&mut a)[0]>0);
        assert!(pixels(&a,0,llama+Vec3::new(0.,0.8,0.))>25);assert_eq!(fingerprint(&a),before);
        let serra=a.gfx.as_mut().unwrap().serra.take();let fallback=a.take_entity_frame_with_view(1.25,None);assert!(contains_native(&fallback,&legacy));a.gfx.as_mut().unwrap().serra=serra;
        // Real player melee ray, native hit/contact/particles/audio remain
        // unchanged; the A visual receipt observes only this native hit.
        a.settings.difficulty=crate::shell::Difficulty::Normal;
        a.attack_cooldown=0.;a.mouse_left=true;a.grabbed=true;a.ui_open=false;
        let hp=a.world.aldeia.lhamas[0].vida;a.particles.clear();a.break_tick(0.05);a.mouse_left=false;
        assert!(a.world.aldeia.lhamas[0].vida<hp);assert_eq!(a.particles.len(),7);
        assert!(a.audio.drain_test_events().contains(&Sound::LlamaSpit));
        let _=a.take_entity_frame_with_view(1.3,None);assert!(upload(&mut a)[0]>0);
        // The actual restored Camel first chooses native sitting; four
        // seconds alone need not produce a gait. Witness idle, then the
        // existing normal mounted input route, never set mob motion.
        let old=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap().walk_phase;
        assert!(a.update_world_if_playing(0.05));
        let seated=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
        assert!(seated.camel_sitting(),"native first sit not observed: {:?}",seated.state);
        assert_eq!(seated.walk_phase,old);assert_eq!(seated.vel.x.hypot(seated.vel.z),0.);
        let idle_pos=seated.pos;let idle_time=seated.think_timer;
        for _ in 0..5{assert!(a.update_world_if_playing(0.05));}
        let seated=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
        assert!(seated.camel_sitting()&&seated.think_timer<idle_time);
        assert_eq!(seated.walk_phase,old);assert_eq!(seated.vel.x.hypot(seated.vel.z),0.);
        assert!((seated.pos.x-idle_pos.x).hypot(seated.pos.z-idle_pos.z)<0.001);
        println!("COMPOSITE_CAMEL_IDLE_OK id={CAMEL_ID} phase={old} initial_sit_secs={idle_time} native_ticks=6");
        draw_mob(&mut a,CAMEL_ID,3,true);
        let p=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap().pos;
        aim(&mut a,p+Vec3::new(0.,0.,2.5),p+Vec3::new(0.,1.2,0.));
        assert!(a.eco.is_none()&&!a.player.seated&&a.pig_mount.is_none()&&a.held_stack().is_none());
        assert!(a.grabbed&&!a.ui_open&&a.keys.is_empty());
        let (i,d)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).expect("native Camel aim missing");
        let m=&a.mobs[i];
        assert_eq!(m.id,CAMEL_ID);assert!(m.mount_saddled()&&m.eco_id.is_none()&&!m.is_juvenile());
        assert!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.).is_none_or(|hit|hit.distance>d));
        let seat=m.pos+Vec3::new(m.yaw.sin()*0.3,m.def().height,m.yaw.cos()*0.3);
        assert!(crate::vehicle::can_board(&a.world,seat,a.player.pos,4.),"native seat inaccessible: seat={seat:?} player={:?}",a.player.pos);
        a.use_right(true);assert_eq!(a.pig_mount,Some(CAMEL_ID));assert!(a.player.seated);
        assert!((a.player.pos-seat).length()<0.001);
        println!("COMPOSITE_CAMEL_BOARD_OK id={CAMEL_ID} ray_distance={d} exact_seat=1");
        a.keys.insert(KeyCode::KeyW);
        let mut distance=0.;let mut previous=p;
        for _ in 0..12{
            assert!(a.update_world_if_playing(0.05));assert_eq!(a.pig_mount,Some(CAMEL_ID));assert!(a.player.seated);
            let m=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
            assert!(!m.camel_sitting()&&m.mount_saddled());
            distance+=(m.pos.x-previous.x).hypot(m.pos.z-previous.z);previous=m.pos;
        }
        let moving=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
        let advance=moving.walk_phase-old;
        assert!(distance>0.5&&(moving.pos.x-p.x).hypot(moving.pos.z-p.z)>0.5&&moving.vel.x.hypot(moving.vel.z)>0.);
        assert!(advance>0.&&(advance-distance*2.2).abs()<0.002,"native gait mismatch distance={distance} phase={advance}");
        let moving_pos=moving.pos;let before=fingerprint(&a);
        let _=a.take_entity_frame_with_view(1.3,None);assert!(upload(&mut a)[3]>0);
        assert!(pixels(&a,3,moving_pos+Vec3::new(0.,0.6,0.))>25);assert_eq!(fingerprint(&a),before);
        a.keys.remove(&KeyCode::KeyW);a.keys.insert(KeyCode::ControlLeft);
        assert!(a.update_world_if_playing(0.05));a.keys.remove(&KeyCode::ControlLeft);
        assert!(a.pig_mount.is_none()&&!a.player.seated,"native Control dismount failed");
        let m=a.mobs.iter().find(|m|m.id==CAMEL_ID).unwrap();
        assert!(m.mount_saddled()&&m.farm_kept&&m.walk_phase>=old+advance);
        println!("COMPOSITE_CAMEL_MOTION_OK id={CAMEL_ID} travel={distance} phase_delta={advance} mounted_ticks=12 native_gpu=1 dismount=1 saddle_retained=1");
        draw_mob(&mut a,CAMEL_ID,3,true);
        let state=fingerprint(&a);assert!(a.save_game(),"{}",a.error_message);let bytes=std::fs::read(&fixture.save_path).unwrap();
        let _=a.take_entity_frame_with_view(1.3,None);assert_eq!(fingerprint(&a),state);assert!(a.save_game());assert_eq!(std::fs::read(&fixture.save_path).unwrap(),bytes);
        save_title(&mut a);
        let snapshot=std::fs::read(&fixture.save_path).unwrap();
        put(&root.join("composite-fixture-save.dvxl"),&snapshot);
        put(&root.join("composite-fixture-state.txt"),state.as_bytes());
        // Same App, B signed cargo room, then normal unmarked control.
        open_again(&mut a,&cargo);assert!(!a.approved_native_room);
        let old_b=a.gfx.as_ref().unwrap().equine_native_local_art;
        let h=a.horses.records().iter().find(|h|a.horses.equine(h.id).is_some_and(|v|v.species()==crate::equine_cargo::Species::Donkey)).unwrap().pos;
        aim(&mut a,h+Vec3::new(0.,0.,4.),h+Vec3::new(0.,0.7,0.));
        let _=a.take_entity_frame_with_view(1.3,None);let n=upload(&mut a);assert_eq!(&n[..4],&[0;4]);
        if old_b==Some(false){assert!(n[4]>0&&pixels(&a,4,h+Vec3::new(0.,0.7,0.))>25);}
        else{assert_eq!(n[4],0);}
        save_title(&mut a);
        open_again(&mut a,&control);assert!(!a.approved_native_room);
        let _=a.take_entity_frame_with_view(1.3,None);assert_eq!(upload(&mut a),[0;7]);save_title(&mut a);
        open_again(&mut a,&fixture);assert!(a.approved_native_room);
        assert_eq!(fingerprint(&a),state);assert_eq!(std::fs::read(&fixture.save_path).unwrap(),snapshot);
        assert_eq!(upload(&mut a),[0;7]);save_title(&mut a);
        // Real natural hut resident, not injected or aliased Cat.
        open_again(&mut a,&hut);assert!(a.approved_native_room);
        let seed=191;let plan=(-5..=5).flat_map(|z|(-5..=5).map(move|x|(x,z)))
            .find_map(|r|crate::estruturas_menores::minor_plan(seed,r,crate::estruturas_menores::MinorKind::WitchHut)).unwrap();
        let cat_at=plan.mobs.iter().find(|(k,_)|*k==MobKind::Cat).unwrap().1;
        a.world.generate_area(ChunkPos::from_world(plan.center.x,plan.center.z),2);
        let feet=Vec3::new(plan.center.x as f32+0.5,plan.center.y as f32+4.,plan.center.z as f32+0.5);
        a.player.pos=feet;a.eco=None;a.village_timer=0.;assert!(a.update_world_if_playing(0.05));
        let cat=a.mobs.iter().find(|m|m.kind==MobKind::Cat&&m.home_center==Some(plan.center)).unwrap();
        let id=cat.id;assert!(a.structures.delivered.contains(&cat_at));#[cfg(feature="qa-cat-arena")] assert!(a.cat_qa.is_none());
        draw_mob(&mut a,id,1,true);
        let hut_state=fingerprint(&a);save_title(&mut a);let hut_bytes=std::fs::read(&hut.save_path).unwrap();
        put(&root.join("composite-hut-save.dvxl"),&hut_bytes);put(&root.join("composite-hut-state.txt"),hut_state.as_bytes());
        open_again(&mut a,&hut);assert!(a.approved_native_room);assert_eq!(fingerprint(&a),hut_state);
        assert_eq!(upload(&mut a),[0;7]);
        println!("COMPOSITE_ACTUAL_OK art={art} native_fixture=1 natural_hut=1 same_app_boundaries=4 native_motion=1 native_receipt=1 exact_cold=2 no_normal_activation=1");
    }

    // Package-only author and actual all-sibling proof. These functions
    // exist only in the test lib; the release binary contains no author.
    #[test]
    #[ignore="fresh private package author, never the distributed executable"]
    fn approved_composite_package_author(){
        let root=std::path::PathBuf::from(std::env::var_os("COMPOSITE_PACKAGE_AUTHOR_ROOT").unwrap());
        assert!(root.is_absolute());std::fs::create_dir(&root).unwrap();
        put(&root.join(scope::ROOT_MARKER),scope::ROOT_SIGN);
        let e=prepare(&root,FIXTURE,true);
        assert_eq!(entry(&root,FIXTURE).save_path,e.save_path);
        assert_eq!(crate::shell::list_worlds(&root.join("mundos")).len(),1);
        println!("COMPOSITE_PACKAGE_AUTHOR_OK one_fresh_fixture=1 native_farm=3 native_alz=1 no_product_write=1");
    }
    fn package_b_draw(a:&mut App,kind:usize,hid:Option<u32>,mid:Option<u64>,local:bool){
        let (pos,expected)=if let Some(id)=hid{
            let h=*a.horses.records().iter().find(|h|h.id==id).unwrap();
            let v=a.horses.equine(id).unwrap();
            let mut out=Vec::new();let scale=a.horses.native_visual(id).unwrap().0;
            let(stride,amount)=a.horses.visual_stride(id);
            equine_visual::vertices(&mut out,&h,v.species(),v.slots().is_some(),scale,stride,amount,
                a.gfx.as_ref().unwrap().equine_atlas_start,a.light_at(h.pos+Vec3::new(0.,0.8,0.)));
            (h.pos,out)
        }else{
            let m=a.mobs.iter().find(|m|Some(m.id)==mid).unwrap();assert_eq!(m.kind,MobKind::Ocelot);
            let mut out=Vec::new();a.mob_vertices(&mut out,m);(m.pos,out)
        };
        assert!(!expected.is_empty()&&a.world.is_resident(pos.block_pos()));
        aim(a,pos+Vec3::new(0.,0.,3.),pos+Vec3::new(0.,0.5,0.));
        let before=package_state(a);
        let all=a.take_entity_frame_with_view(1.25,None);let counts=upload(a);
        let exact=|verts:&[GpuVertex]|verts.windows(expected.len()).any(|part|bytemuck::cast_slice::<_,u8>(part)==bytemuck::cast_slice::<_,u8>(&expected));
        assert_eq!(&counts[..4],&[0;4]);
        if local {
            assert_eq!(&counts[4..],&[0;3]);assert!(exact(&all));
            assert!(a.cangalha.borrow().is_none()&&a.roseta.borrow().is_none()&&a.vigilia.borrow().is_none());
        }else{
            assert!(counts[kind]>0&&!exact(&all));
            let g=a.gfx.as_mut().unwrap();
            let(mut c,mut r,mut v)=(g.cangalha.take(),g.roseta.take(),g.vigilia.take());
            let original=a.take_entity_frame_with_view(1.25,None);
            assert!(exact(&original));
            let g=a.gfx.as_mut().unwrap();g.cangalha=c.take();g.roseta=r.take();g.vigilia=v.take();
        }
        assert_eq!(package_state(a),before);
        println!("COMPOSITE_PACKAGE_B_DRAW_OK kind={kind} local={local} count={} exact_native_route=1",counts[kind]);
    }
    #[test]
    #[ignore="actual Gfx all six sibling roots on an extracted quarantine clone"]
    fn approved_composite_package_aggregate(){
        let root=bound_root();assert!(scope::root_authenticated());
        let names=PACKAGE_NAMES;
        assert_eq!(crate::shell::list_worlds(&root.join("mundos")).len(),names.len());
        let local=match std::env::var("COMPOSITE_PACKAGE_ART").unwrap().as_str(){"local"=>true,"absent"=>false,_=>panic!("art case")};
        let(_event,w)=window();let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.gfx=Some(Gfx::new(w).unwrap());
        let g=a.gfx.as_ref().unwrap();assert_eq!(g.panda_native_art,[Some(local);2]);
        assert_eq!(g.equine_native_local_art,Some(local));assert_eq!(g.ocelot_native_local_art,Some(local));
        let mut first=true;
        for (n,name) in names.into_iter().enumerate(){
            let e=entry(&root,name);
            if first{equine_egg_app::menu_open(&mut a,name,&e.save_path).unwrap();first=false;}
            else{open_again(&mut a,&e);}
            assert_eq!(a.approved_native_room,n==0||n==5);
            assert!(a.current_world.as_ref().unwrap().save_path.canonicalize().unwrap()==e.save_path.canonicalize().unwrap());
            package_carriers(&a,n);
            match n{
                0=>{
                    draw_mob(&mut a,PANDA_NORMAL,2,!local);draw_mob(&mut a,PANDA_BROWN,2,!local);
                    draw_mob(&mut a,CAMEL_ID,3,true);
                    let p=a.world.aldeia.lhamas[0].pos;aim(&mut a,p+Vec3::new(0.,0.,3.),p+Vec3::new(0.,0.6,0.));
                    let _=a.take_entity_frame_with_view(1.25,None);assert!(upload(&mut a)[0]>0);assert!(pixels(&a,0,p+Vec3::new(0.,0.8,0.))>25);
                }
                1|2=>{
                    let id=a.horses.records().iter().find(|h|a.horses.equine(h.id).is_some()).unwrap().id;
                    package_b_draw(&mut a,4,Some(id),None,local);
                }
                4=>{
                    // Identical native arm/approach from the accepted B4
                    // proof: no rider/equipment created by this harness.
                    assert_eq!(a.horses.records().len(),1);assert!(a.mobs.is_empty());
                    a.player.pos=Vec3::new(16.5,220.,25.5);a.player.on_ground=true;assert!(a.update_world_if_playing(0.05));
                    assert_eq!(a.horses.records().len(),4);
                    assert_eq!(a.mobs.iter().filter(|m|m.trap_rider&&m.trap_mount.is_some()).count(),4);
                    assert!(a.mobs.iter().all(|m|m.trap_equipment.as_ref().is_some_and(|g|g.bow().0.item==crate::item::ITEM_BOW&&g.helmet().is_some())));
                    let ids=a.horses.records().iter().map(|h|h.id).collect::<Vec<_>>();
                    for id in ids{package_b_draw(&mut a,6,Some(id),None,local);}
                }
                3=>{let id=a.mobs.iter().find(|m|m.kind==MobKind::Ocelot).unwrap().id;package_b_draw(&mut a,5,None,Some(id),local);}
                5=>{
                    let plan=(-5..=5).flat_map(|z|(-5..=5).map(move|x|(x,z)))
                        .find_map(|r|crate::estruturas_menores::minor_plan(191,r,crate::estruturas_menores::MinorKind::WitchHut)).unwrap();
                    let cat_at=plan.mobs.iter().find(|(k,_)|*k==MobKind::Cat).unwrap().1;
                    a.world.generate_area(ChunkPos::from_world(plan.center.x,plan.center.z),2);
                    a.player.pos=Vec3::new(plan.center.x as f32+0.5,plan.center.y as f32+4.,plan.center.z as f32+0.5);
                    a.eco=None;a.village_timer=0.;assert!(a.update_world_if_playing(0.05));
                    let id=a.mobs.iter().find(|m|m.kind==MobKind::Cat&&m.home_center==Some(plan.center)).unwrap().id;
                    assert!(a.structures.delivered.contains(&cat_at));
                    draw_mob(&mut a,id,1,true);
                }
                _=>unreachable!(),
            }
            let state=package_state(&a);save_title(&mut a);
            let bytes=std::fs::read(&e.save_path).unwrap();
            put(&root.join(format!("package-state-{n}.txt")),state.as_bytes());
            put(&root.join(format!("package-save-{n}.dvxl")),&bytes);
            open_again(&mut a,&e);assert_eq!(package_state(&a),state);
            assert_eq!(std::fs::read(&e.save_path).unwrap(),bytes);assert_eq!(upload(&mut a),[0;7]);
            save_title(&mut a);
            // Re-save may update native metadata, but the persistable
            // state must be exactly the witness after the cold open.
            assert_eq!(std::fs::read(&e.save_path).unwrap(),bytes);
            println!("COMPOSITE_PACKAGE_SIBLING_OK row={n} seed={} local={local} cold=1 title_zero=1",e.seed.unwrap());
        }
        let e=entry(&root,FIXTURE);open_again(&mut a,&e);assert!(a.approved_native_room);
        assert_eq!(package_state(&a),std::fs::read_to_string(root.join("package-state-0.txt")).unwrap());
        save_title(&mut a);
        // Negative is created only AFTER all six packaged siblings have
        // been observed, and only on this private aggregate copy.
        let c=prepare(&root,CONTROL,false);open_again(&mut a,&c);assert!(!a.approved_native_room);
        let _=a.take_entity_frame_with_view(1.25,None);assert_eq!(upload(&mut a),[0;7]);save_title(&mut a);
        println!("COMPOSITE_PACKAGE_AGGREGATE_OK six_native_siblings=6 cold=6 return_to_A=1 unmarked_zero=1 local={local}");
    }

    // Diagnostic only: no player/clock/body writes, no manual streaming
    // injection. The existing App receives real winit RedrawRequested.
    fn health_snapshot(a:&App)->String{
        let feet=a.player.pos.block_pos();let below=IVec3::new(feet.x,(a.player.pos.y-0.01).floor() as i32,feet.z);
        let eyes=a.player.eye().block_pos();
        format!("health={} hunger={} saturation={} absorption={} pos={:?} vel={:?} ground={} previous_ground={} fall_peak={} feet={feet:?}:{:?} below={below:?}:{:?} eyes={eyes:?}:{:?} resident={} active={} suffocating={} water={} head_water={} lava={} fire={} air={} plants={:?} effects={:?} day={} mobs={:?} llama={:?} projectiles={:?} signed={} screen={:?}",
            a.survival.health,a.survival.hunger,a.survival.saturation,a.survival.absorption(),a.player.pos,a.player.vel,a.player.on_ground,
            a.was_on_ground,a.fall_peak_y,a.world.get_block(feet),a.world.get_block(below),a.world.get_block(eyes),
            a.world.is_resident(feet),a.streamer.is_active(ChunkPos::from_world(feet.x,feet.z)),a.player.eyes_inside_wall(&a.world),
            a.player.in_water,a.player.head_in_water,a.player.in_lava,a.survival.fire_timer,a.survival.air_timer,
            a.player.plant_contacts(&a.world),a.survival.effects,a.day.time_of_day,
            a.mobs.iter().map(|m|(m.kind,m.id,m.pos)).collect::<Vec<_>>(),a.world.aldeia.lhamas,
            a.endgame.projectiles.iter().map(|p|(p.kind,p.pos)).collect::<Vec<_>>(),a.approved_native_room,a.screen)
    }
    struct HealthDiagnostic {
        a:Box<App>,save:std::path::PathBuf,signed:bool,started:Option<Instant>,
        frames:u32,done:bool,hit:bool,previous:String,menu_stage:u8,loading_redraws:u32,
    }
    impl ApplicationHandler for HealthDiagnostic {
        fn resumed(&mut self,e:&ActiveEventLoop){self.a.resumed(e);}
        fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
            if matches!(&event,WindowEvent::CloseRequested){e.exit();return;}
            // No game input is delivered. Focus and resize are ordinary OS
            // window events; render and timing are the existing production path.
            if !matches!(&event,WindowEvent::RedrawRequested|WindowEvent::Focused(_)|WindowEvent::Resized(_)){return;}
            let redraw=matches!(&event,WindowEvent::RedrawRequested);
            let before_hp=self.a.survival.health;
            let before_screen=self.a.screen;
            self.a.window_event(e,id,event);
            if !redraw{return;}
            if self.started.is_none(){
                if before_screen==ShellScreen::Loading{self.loading_redraws+=1;}
                match self.a.screen {
                    ShellScreen::Title=>{
                        assert_eq!(self.menu_stage,0);assert_eq!(before_screen,ShellScreen::Title);
                        assert!(self.a.gfx.is_some());assert_eq!(self.a.worlds.len(),1);
                        assert_eq!(self.a.worlds[0].save_path.canonicalize().unwrap(),self.save);
                        let update=self.a.updater.button_label();
                        let buttons=crate::shell::title_buttons_with_update(self.a.aspect(),!self.a.worlds.is_empty(),update.as_ref().map(|(label,enabled)|(label.as_str(),*enabled)));
                        let selected=buttons.get(self.a.menu_nav.selected).unwrap();
                        assert_eq!(selected.id,crate::shell::ButtonId::Play);assert!(selected.enabled);
                        println!("COMPOSITE_HEALTH_TITLE_OK native_init=1 play_enabled=1 exact_single_world=1 selected={}",self.a.menu_nav.selected);
                        self.menu_stage=1;
                        assert!(!self.a.shell_key(KeyCode::Enter));assert_eq!(self.a.screen,ShellScreen::Worlds);
                    }
                    ShellScreen::Worlds=>{
                        assert_eq!(self.menu_stage,1);assert_eq!(before_screen,ShellScreen::Worlds);
                        assert_eq!(self.a.worlds.len(),1);assert_eq!(self.a.world_selected,0);
                        assert_eq!(self.a.worlds[self.a.world_selected].save_path.canonicalize().unwrap(),self.save);
                        println!("COMPOSITE_HEALTH_WORLDS_OK native_selected=0 exact_path=1");
                        self.menu_stage=2;
                        assert!(!self.a.shell_key(KeyCode::Enter));assert_eq!(self.a.screen,ShellScreen::Loading);assert!(self.a.loading.is_some());
                    }
                    ShellScreen::Loading=>{
                        assert_eq!(self.menu_stage,2);assert_eq!(before_screen,ShellScreen::Loading);
                        assert!(self.a.loading.is_some());assert!(self.loading_redraws<=4);
                    }
                    ShellScreen::Playing=>{
                        assert_eq!(self.menu_stage,2);assert_eq!(before_screen,ShellScreen::Loading);
                        assert!(self.loading_redraws>=4);assert!(self.a.loading.is_none());
                        self.menu_stage=3;
                        println!("COMPOSITE_HEALTH_NATIVE_LOADING_OK actual_redraws={} one_play=1 one_open=1",self.loading_redraws);
                        assert_eq!(self.a.current_world.as_ref().unwrap().save_path.canonicalize().unwrap(),self.save);
                        assert_eq!(self.a.approved_native_room,self.signed);package_carriers(&self.a,0);
                        assert_eq!(self.a.survival.mode,GameMode::Survival);assert_eq!(self.a.survival.health,20.);
                        assert_eq!(self.a.player.pos,Vec3::new(9.5,220.,18.5));assert!(self.a.keys.is_empty());
                        self.previous=health_snapshot(&self.a);
                        println!("COMPOSITE_HEALTH_LOAD_OK signed={} native_menu=1 actual_redraw=1 exact_spawn=1 {}",self.signed,self.previous);
                        crate::survival::composite_health_trace_arm();self.started=Some(Instant::now());
                    }
                    other=>panic!("unexpected diagnostic screen: {other:?}"),
                }
                return;
            }
            let elapsed=self.started.unwrap().elapsed().as_secs_f64();
            self.frames+=1;
            let current=health_snapshot(&self.a);
            assert!(self.a.keys.is_empty(),"diagnostic gameplay input");
            if crate::survival::composite_health_trace_hit()||self.a.survival.health<before_hp{
                self.hit=true;self.done=true;
                println!("COMPOSITE_HEALTH_DAMAGE_FRAME signed={} elapsed={elapsed:.6} frames={} traced={} prior=[{}] current=[{current}]",self.signed,self.frames,crate::survival::composite_health_trace_hit(),self.previous);
                e.exit();return;
            }
            self.previous=current;
            if elapsed>=12.0{
                self.done=true;
                println!("COMPOSITE_HEALTH_NO_HIT signed={} elapsed={elapsed:.6} frames={} current=[{}]",self.signed,self.frames,self.previous);
                e.exit();
            }
        }
    }
    #[test]
    #[ignore="exact R6 private scratch-only native survival health diagnostic"]
    fn approved_composite_health_diagnostic(){
        let root=bound_root().canonicalize().unwrap();
        assert_eq!(root,std::path::PathBuf::from(std::env::var_os("COMPOSITE_HEALTH_DIAGNOSTIC_ROOT").unwrap()).canonicalize().unwrap());
        assert_eq!(root,std::env::current_dir().unwrap().canonicalize().unwrap());
        assert_eq!(root,std::env::current_exe().unwrap().parent().unwrap().canonicalize().unwrap());
        assert_eq!(std::fs::read(root.join("health-diagnostic-private.cfg")).unwrap(),b"TECHCRAFT PRIVATE HEALTH DIAGNOSTIC R6 1\n");
        assert!(scope::root_authenticated());
        let signed=match std::env::var("COMPOSITE_HEALTH_DIAGNOSTIC_CASE").unwrap().as_str(){"signed"=>true,"baseline"=>false,_=>panic!("case")};
        let en=entry(&root,FIXTURE);assert_eq!(crate::shell::list_worlds(&root.join("mundos")).len(),1);
        let save=en.save_path.canonicalize().unwrap();assert_eq!(scope::signed_room(&save),signed);
        let bytes=std::fs::read(&save).unwrap();
        let mut b=winit::event_loop::EventLoop::builder();
        #[cfg(target_os="windows")] {use winit::platform::windows::EventLoopBuilderExtWindows;b.with_any_thread(true);}
        #[cfg(target_os="linux")] {use winit::platform::x11::EventLoopBuilderExtX11;b.with_x11().with_any_thread(true);}
        let event=b.build().unwrap();event.set_control_flow(ControlFlow::Poll);
        // Production init_shell is essential: App::build alone intentionally
        // leaves the world list empty and Jogar disabled in test fixtures.
        let mut h=HealthDiagnostic{a:Box::new(App::new()),save:save.clone(),signed,started:None,frames:0,done:false,hit:false,previous:String::new(),menu_stage:0,loading_redraws:0};
        event.run_app(&mut h).unwrap();
        crate::survival::composite_health_trace_disarm();
        assert_eq!(std::fs::read(&save).unwrap(),bytes,"diagnostic must not save or modify native world");
        assert!(h.done&&h.started.is_some()&&h.frames>0&&h.menu_stage==3&&h.loading_redraws>=4,"diagnostic did not complete actual App redraw");
        assert!(!h.hit,"native health loss observed; inspect exact damage stack and frame");
    }
}

const PACKAGE_NAMES:[&str;6]=[FIXTURE,"Burro e mula - bau e inventario","Equinos - burro mula e cruzamento",
    "Jaguatiricas - filhote e crescimento","Cavalo esqueleto - armadilha e cavaleiros",HUT];
const PACKAGE_SEEDS:[u64;6]=[73,953,954,936,956,191];
fn package_carriers(a:&App,n:usize){
    use crate::equine_cargo::Species;
    assert_eq!(a.base_seed,PACKAGE_SEEDS[n]);assert_eq!(a.world.dimension,Dimension::Overworld);
    assert!(a.horses.records().iter().all(|h|a.horses.equine(h.id).is_none_or(|v|v.species()!=Species::Zombie)));
    match n{
        0=>{
            assert!(a.mobs.iter().any(|m|m.id==PANDA_NORMAL&&m.kind==MobKind::Panda));
            assert!(a.mobs.iter().any(|m|m.id==PANDA_BROWN&&m.kind==MobKind::Panda&&m.is_juvenile()));
            assert!(a.mobs.iter().any(|m|m.id==CAMEL_ID&&m.kind==MobKind::Camel&&m.mount_saddled()));
            assert_eq!(a.world.aldeia.lhamas.len(),1);assert!(a.world.aldeia.lhamas[0].bau);
        }
        1=>{assert_eq!(a.horses.records().len(),2);for(id,sp)in[(953101,Species::Donkey),(953103,Species::Mule)]{assert_eq!(a.horses.equine(id).unwrap().species(),sp);}}
        2=>{assert!((6..=8).contains(&a.horses.records().len()));for(id,sp)in[(954101,Species::Donkey),(954102,Species::Donkey),(954103,Species::Donkey),(954105,Species::Mule),(954106,Species::Mule)]{assert_eq!(a.horses.equine(id).unwrap().species(),sp);}}
        3=>{for id in [931101,931103]{assert!(a.mobs.iter().any(|m|m.id==id&&m.kind==MobKind::Ocelot&&!m.is_juvenile()));}}
        4=>{assert!((1..=4).contains(&a.horses.records().len()));assert!(a.horses.records().iter().all(|h|a.horses.equine(h.id).is_some_and(|v|v.species()==Species::Skeleton)));}
        5=>{assert!(a.mobs.iter().filter(|m|m.kind==MobKind::Cat).all(|m|m.home_center.is_some()));}
        _=>unreachable!(),
    }
}
fn package_state(a:&App)->String{
    format!("{} {:?} {:?} {:?} {:?} {:?} {:?}",fingerprint(a),a.horses.records(),a.horses.native_archive(),
        a.horses.equine_archive(&a.items).unwrap(),crate::ocelot_record::snapshot(&a.mobs),crate::ocelot_lifecycle::snapshot(&a.mobs),
        a.mobs.iter().filter(|m|m.trap_rider).map(|m|(m.id,m.trap_mount)).collect::<Vec<_>>())
}
#[test]
#[ignore="private native reader of actual aggregate or extracted release saves"]
fn approved_composite_package_reader(){
    let root=bound_root();
    let witness=match std::env::var("COMPOSITE_PACKAGE_READER").unwrap().as_str(){"aggregate"=>true,"release"=>false,_=>panic!("reader mode")};
    for(n,name)in PACKAGE_NAMES.into_iter().enumerate(){
        let e=entry(&root,name);let bytes=std::fs::read(&e.save_path).unwrap();
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        equine_egg_app::menu_open(&mut a,name,&e.save_path).unwrap();package_carriers(&a,n);
        if witness{
            assert_eq!(bytes,std::fs::read(root.join(format!("package-save-{n}.dvxl"))).unwrap());
            assert_eq!(package_state(&a),std::fs::read_to_string(root.join(format!("package-state-{n}.txt"))).unwrap());
        }
        assert_eq!(std::fs::read(&e.save_path).unwrap(),bytes);
        println!("COMPOSITE_PACKAGE_READER_ROOM_OK row={n} seed={} witness={witness} unchanged=1",PACKAGE_SEEDS[n]);
    }
    println!("COMPOSITE_PACKAGE_READER_OK six_native=6 bytes_unchanged=6 witness={witness}");
}

#[test]
#[ignore="read-only native menu ordering witness for actual extracted release GUI"]
fn approved_composite_package_menu_order(){
    // Pure native list_worlds: no App, no launch-root install, no open,
    // no world/save creation. The test executable runs outside this root.
    let root=std::path::PathBuf::from(std::env::var_os("COMPOSITE_PACKAGE_MENU_ROOT").unwrap());
    assert!(root.is_absolute());
    let plain=|p:&Path,dir:bool|{
        let m=p.symlink_metadata().unwrap();
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;assert_eq!(m.file_attributes()&0x400,0,"reparse {p:?}");}
        assert!(if dir{m.file_type().is_dir()}else{m.file_type().is_file()},"not regular {p:?}");
    };
    let absent=|p:&Path|assert!(p.symlink_metadata().is_err_and(|e|e.kind()==std::io::ErrorKind::NotFound),"unexpected ordering/scope marker {p:?}");
    plain(&root,true);plain(&root.join("mundos"),true);
    for name in ["manifesto-modelos.json","TechCraft-Modelos.exe","approved-rigs-visual-root.txt","atualizador.txt"]{plain(&root.join(name),false);}
    assert_eq!(std::fs::read(root.join("approved-rigs-visual-root.txt")).unwrap(),b"TECHCRAFT APPROVED NATIVE VISUAL ROOT 1\n");
    assert_eq!(std::fs::read(root.join("atualizador.txt")).unwrap(),b"off\n");
    // These are the only ordinary package priority roots in
    // refresh_worlds_at; the six-room package must never claim them.
    for name in ["feedback77-bancada.cfg","general80-pacote.cfg","general81-pacote.cfg","general82-pacote.cfg"]{absent(&root.join(name));}
    let worlds=root.join("mundos");
    let rows=crate::shell::list_worlds(&worlds);assert_eq!(rows.len(),PACKAGE_NAMES.len());
    let mut seen=std::collections::BTreeSet::new();
    for (rank,e) in rows.iter().enumerate(){
        let n=PACKAGE_NAMES.iter().position(|name|*name==e.name.as_str()).expect("unexpected native visible room");
        assert!(seen.insert(n));
        assert_eq!(e.slug,crate::shell::sanitize_world_name(PACKAGE_NAMES[n]));assert_eq!(e.seed,Some(PACKAGE_SEEDS[n]));
        assert_eq!(e.mode.as_deref(),Some(if n==5{"criativo"}else{"survival"}));
        plain(&e.dir,true);plain(&e.save_path,false);plain(&e.dir.join("meta.cfg"),false);
        absent(&e.dir.join("qa-recovery-world.txt"));
        assert_eq!(e.dir.canonicalize().unwrap(),worlds.canonicalize().unwrap().join(&e.slug));
        println!("COMPOSITE_PACKAGE_MENU_ROW rank={rank} slug={} seed={} mtime={} name={}",e.slug,PACKAGE_SEEDS[n],e.modified_unix.expect("native save mtime"),e.name);
    }
    assert_eq!(seen.len(),PACKAGE_NAMES.len());
    println!("COMPOSITE_PACKAGE_MENU_ORDER_OK exact_six_native=6 old_priority_absent=1 read_only=1");
}
