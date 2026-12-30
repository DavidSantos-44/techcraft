//! Test-only real OS events into App, observe native state after dry toss fix.
//! Never called or compiled by a normal executable.
use super::*;
use crate::{block::AIR,item::{ITEM_STONE,ITEM_TORCH},save::{PlayerSave,SaveExtras}};
use std::{fs,io::{self,Write},path::PathBuf,time::Duration};

const MARKER:&[u8]=b"TECHCRAFT ORDINARY Q WALL DISPOSABLE 1\n";
const NAME:&str="Ordinary Q wall";
const SEED:u64=197;
const START:Vec3=Vec3{x:5.34,y:241.,z:8.5};
const YAW:f32=-std::f32::consts::FRAC_PI_2;

fn say(s:&str){println!("{s}");io::stdout().flush().unwrap();}
fn write_new(path:&Path,bytes:&[u8]){
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
    f.write_all(bytes).unwrap();f.sync_all().unwrap();
}
fn check_marker(root:&Path){
    assert!(root.is_absolute());
    let m=root.join("q-wall-disposable.txt");
    assert!(m.symlink_metadata().unwrap().file_type().is_file());
    assert_eq!(fs::read(m).unwrap(),MARKER);
}
fn root()->PathBuf{
    let root=std::env::current_dir().unwrap().canonicalize().unwrap();
    let exe=std::env::current_exe().unwrap().canonicalize().unwrap();
    assert_eq!(exe.parent().unwrap(),root.as_path());
    check_marker(&root);
    assert_eq!(fs::read(root.join("atualizador.txt")).unwrap(),b"off\n");
    assert!(!std::env::vars_os().any(|(k,v)|k.to_string_lossy().starts_with("TECHCRAFT_QA_")&&!v.is_empty()));
    assert!(std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").is_none());
    assert!(std::env::var_os("TECHCRAFT_GERAL_LAUNCH_ROOT").is_none());
    for key in ["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT","TECHCRAFT_UPDATE_URL"]{
        assert_eq!(std::env::var(key).unwrap(),"off");
    }
    root
}
fn expected(count:u8)->SurvivalState{
    let r=ItemRegistry::new();let mut s=SurvivalState::new();
    s.mode=GameMode::Survival;
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_STONE,count));
    s.inventory.slots[5]=Some(ItemStack::new(&r,ITEM_TORCH,2));
    s
}
fn check_stock(s:&SurvivalState,count:u8){
    let e=expected(count);
    assert_eq!(s.mode,GameMode::Survival);
    assert_eq!(s.inventory.slots,e.inventory.slots);
    assert_eq!(s.inventory.selected,e.inventory.selected);
    assert_eq!(s.offhand(),e.offhand());assert_eq!(s.armor,e.armor);
}
fn wall(w:&World){
    for z in 6..=10{for y in 241..=244{
        assert_eq!(w.get_block(IVec3::new(6,y,z)),STONE);
    }}
    assert_eq!(w.get_block(IVec3::new(5,240,8)),STONE);
    assert_eq!(w.get_block(IVec3::new(5,242,8)),AIR);
}
fn entry(root:&Path)->crate::shell::WorldEntry{
    let list=crate::shell::list_worlds(&root.join("mundos"));
    assert_eq!(list.len(),1);
    let e=list.into_iter().next().unwrap();
    assert_eq!(e.name,NAME);assert_eq!(e.seed,Some(SEED));
    assert!(!e.slug.starts_with("qa-"));e
}
fn read_game(path:&Path)->save::SaveGame{
    let bytes=fs::read(path).unwrap();
    let g=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(fs::read(path).unwrap(),bytes);
    assert_eq!(g.base_seed,SEED);assert_eq!(g.dimension,Dimension::Overworld);
    wall(&g.world);g
}
fn check_drop(d:&DroppedItem){
    let registry=ItemRegistry::new();
    assert_eq!(d.stack,ItemStack::new(&registry,ITEM_STONE,1));
    assert!(crate::drops::ground_state_valid(d.pos,d.vel,d.age,d.pickup_delay));
}
fn receipt(d:&DroppedItem)->String{
    format!("item={} count={} pos={:08x},{:08x},{:08x} vel={:08x},{:08x},{:08x} age={:08x} delay={:08x}\n",
        d.stack.item.0,d.stack.count,d.pos.x.to_bits(),d.pos.y.to_bits(),d.pos.z.to_bits(),
        d.vel.x.to_bits(),d.vel.y.to_bits(),d.vel.z.to_bits(),d.age.to_bits(),d.pickup_delay.to_bits())
}
fn saved_row(g:&save::SaveGame)->DroppedItem{
    check_stock(&g.player.as_ref().unwrap().survival,2);
    assert!(g.others.iter().all(|d|d.world.drop_records().is_empty()));
    assert_eq!(g.world.drop_records().len(),1);
    let row=g.world.drop_records()[0];check_drop(&row);row
}

#[test]
fn ordinary_q_wall_author(){
    let root=root();
    assert!(!root.join("mundos").exists());
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),1);
    for x in -8..=12{for z in 3..=13{for y in 240..=249{
        let id=if y==240||(x==6&&(6..=10).contains(&z)&&(241..=244).contains(&y)){STONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    for cp in [ChunkPos::new(-1,0),ChunkPos::new(0,0)]{w.relight_chunk(cp);}
    wall(&w);assert!(w.drop_records().is_empty());
    let player=PlayerSave::new(START,YAW,0.,START,expected(3));
    let e=crate::shell::create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).unwrap();
    let(f,c,t,en,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extra=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&en,anvils:&a,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let raw=save::game_to_bytes_extras(&w,Some(&player),&extra);assert!(!raw.is_empty());
    write_new(&e.save_path,&raw);
    let g=read_game(&e.save_path);assert!(g.world.drop_records().is_empty());
    assert!(g.others.iter().all(|d|d.world.drop_records().is_empty()));
    let p=g.player.unwrap();assert_eq!(p.pos,START);assert_eq!(p.yaw,YAW);check_stock(&p.survival,3);
    let mut settings=crate::shell::Settings::default();
    settings.radius=2;settings.fullscreen=false;settings.muted=true;settings.difficulty=crate::shell::Difficulty::Peaceful;
    settings.save(&root.join(shell_ui::SETTINGS_PATH));
    assert!(root.join(shell_ui::SETTINGS_PATH).is_file());
    say("QW_AUTHOR_OK ordinary=1 dry_wall=1 stock=3 zero_drops=1");
}

// Positive depth against actual native wall shapes, not a fabricated volume.
fn depth(w:&World,d:&DroppedItem)->f32{
    let half=Vec3::new(0.15,0.15,0.15);
    let mn=d.pos-half;let mx=d.pos+half;let mut max_depth=0f32;
    for y in 241..=244{for z in 6..=10{
        let p=IVec3::new(6,y,z);
        for b in w.collision_boxes(p){
            let overlap=(mx.x.min(b.max.x)-mn.x.max(b.min.x))
                .min(mx.y.min(b.max.y)-mn.y.max(b.min.y))
                .min(mx.z.min(b.max.z)-mn.z.max(b.min.z));
            max_depth=max_depth.max(overlap);
        }
    }}
    max_depth
}

struct Observer{
    app:Box<App>,path:PathBuf,initial:Vec<u8>,cold:Option<DroppedItem>,
    title_seen:bool,worlds_seen:bool,ready:bool,q:u32,q_up:bool,s_down:bool,s_up:bool,
    previous:Option<DroppedItem>,wall_stopped:bool,crossed_center:bool,crossed_full:bool,
    backed:bool,rest:u32,landed:bool,saved:bool,finished:bool,frames:u32,start:Instant,
}
impl Observer{
    fn only_drop(&self)->DroppedItem{
        assert_eq!(self.app.drops.len(),1,"pickup, duplication or unrelated body");
        assert!(self.app.inactive.iter().all(|d|d.drops.is_empty()));
        check_stock(&self.app.survival,2);
        let d=self.app.drops[0];check_drop(&d);d
    }
    fn after_redraw(&mut self,event_loop:&ActiveEventLoop){
        if self.app.screen==ShellScreen::Title&&!self.title_seen{
            assert!(self.app.gfx.is_some());assert_eq!(self.app.worlds.len(),1);
            self.title_seen=true;say("QW_TITLE_READY");
        }
        if self.app.screen!=ShellScreen::Playing{return;}
        if !self.ready{
            if !self.app.grabbed{return;}
            self.ready=true;wall(&self.app.world);
            assert_eq!(self.app.survival.mode,GameMode::Survival);
            if let Some(row)=self.cold{
                assert_eq!(self.only_drop(),row,"cold first native callback");
                assert_eq!(depth(&self.app.world,&row),0.);assert!(row.pos.x+0.15<=6.);
                assert_eq!(fs::read(&self.path).unwrap(),self.initial);
                self.finished=true;say("QW_COLD_OK native_menu=1 exact_row=1 stock=2 unchanged_file=1");
                // End this disposable observer after the exact cold sample.
                // No native save command is fabricated or issued here.
                event_loop.exit();
                return;
            }
            assert!(self.app.drops.is_empty());check_stock(&self.app.survival,3);
            assert!((self.app.player.pos-START).length()<0.03);
            assert!(self.app.player.look_dir().x>0.999);
            say("QW_PLAY_READY native_menu=1 stock=3 zero_drops=1");
        }
        if self.q==0||self.saved{return;}
        let d=self.only_drop();
        assert_eq!(crate::fluid::water_contact_body(&self.app.world,d.pos-Vec3::new(0.,0.15,0.),0.125,0.25),Vec3::ZERO);
        self.frames+=1;
        assert_eq!(depth(&self.app.world,&d),0.,"native Q wall overlap on frame {}",self.frames);
        if !self.wall_stopped{
            let prev=self.previous.expect("native prior frame");
            let actual_dt=d.age-prev.age;
            assert!(actual_dt>=0.&&actual_dt<=0.050001);
            // Detached predicted horizontal candidate only; never applied
            // to App. Uses the actual completed drop age delta.
            let mut would=prev;would.pos.x=prev.pos.x+prev.vel.x*actual_dt;
            if prev.vel.x>0.&&depth(&self.app.world,&would)>0.{
                assert!(crate::drops::overlaps_solid(&self.app.world,would.pos,0.15));
                assert_eq!(d.pos.x.to_bits(),prev.pos.x.to_bits());
                assert_eq!(d.vel.x,0.);assert!(d.pos.x+0.15<=6.);
                self.wall_stopped=true;
                say(&format!("QW_FIRST_WALL_STOP frame={} previous={} would={} actual={} would_depth={} actual_depth=0 native_vx={} actual_drop_dt={}",
                    self.frames,prev.pos.x,would.pos.x,d.pos.x,depth(&self.app.world,&would),d.vel.x,actual_dt));
            }
        }
        self.crossed_center|=d.pos.x>6.;
        self.crossed_full|=d.pos.x-0.15>=7.;
        if !self.backed&&(self.app.player.pos-START).length()>=2.4{
            assert!(self.s_down);self.backed=true;
            say(&format!("QW_BACKED native_distance={}",(self.app.player.pos-START).length()));
        }
        if self.wall_stopped&&d.vel==Vec3::ZERO&&self.previous.is_some_and(|p|p.pos==d.pos){
            self.rest+=1;
        }else{self.rest=0;}
        if !self.landed&&self.rest>=3&&self.backed&&self.s_up{
            assert!(!self.crossed_center&&!self.crossed_full&&d.pos.x+0.15<=6.);
            self.landed=true;
            say(&format!("QW_LANDED frames={} pos={:?} center_crossed={} fully_crossed={} wall_depth={} stock=2 one_drop=1",
                self.frames,d.pos,self.crossed_center,self.crossed_full,depth(&self.app.world,&d)));
        }
        self.previous=Some(d);
    }
}
impl ApplicationHandler for Observer{
    fn resumed(&mut self,e:&ActiveEventLoop){self.app.resumed(e);}
    fn device_event(&mut self,e:&ActiveEventLoop,id:DeviceId,event:DeviceEvent){self.app.device_event(e,id,event);}
    fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        assert!(self.start.elapsed()<Duration::from_secs(240),"native UI watchdog");
        let before=self.app.screen;
        let before_menu=self.app.menu_nav.selected;
        let redraw=matches!(&event,WindowEvent::RedrawRequested);
        let key=if let WindowEvent::KeyboardInput{event,is_synthetic,..}=&event{
            if let PhysicalKey::Code(code)=event.physical_key{Some((code,event.state,event.repeat,*is_synthetic))}else{None}
        }else{None};
        let pre_save=before==ShellScreen::Paused&&self.landed&&key.is_some_and(|(c,s,repeat,synthetic)|c==KeyCode::Enter&&s==ElementState::Pressed&&!repeat&&!synthetic);
        if pre_save{assert_eq!(before_menu,2,"actual SaveTitle must be selected");}
        if before==ShellScreen::Title&&self.saved&&key.is_some_and(|(c,s,repeat,synthetic)|c==KeyCode::Enter&&s==ElementState::Pressed&&!repeat&&!synthetic){
            assert_eq!(before_menu,3,"actual title Quit must be selected");
        }
        let row=pre_save.then(||self.only_drop());
        // Delegate exactly once. This is the original native App handler.
        self.app.window_event(e,id,event);
        if let Some((code,state,repeat,synthetic))=key{
            // Observe actual native menu movement, not merely an OS queue.
            // Each next arrow/Enter is gated by its prior press and release.
            if code==KeyCode::ArrowDown&&(before==ShellScreen::Paused||(before==ShellScreen::Title&&self.saved)){
                assert!(!synthetic&&!repeat);
                let label=if before==ShellScreen::Paused{"QW_NAV_PAUSE"}else{"QW_NAV_TITLE"};
                let after=self.app.menu_nav.selected;
                if state==ElementState::Pressed{
                    assert_eq!(after,before_menu+1,"actual native menu Down");
                    say(&format!("{label}_PRESS from={before_menu} to={after}"));
                }else{
                    assert_eq!(after,before_menu);
                    say(&format!("{label}_RELEASE selected={after}"));
                }
            }
            if code==KeyCode::KeyQ&&before==ShellScreen::Playing{
                assert!(self.ready&&self.cold.is_none()&&!synthetic);
                if state==ElementState::Pressed{
                    assert!(!repeat&&self.q==0);self.q+=1;
                    let d=self.only_drop();
                    assert_eq!(d.age,0.);assert_eq!(d.pickup_delay,1.);
                    assert!((d.vel.x-4.).abs()<0.01&&d.vel.y==1.5);
                    assert!(d.pos.x<6.&&d.pos.x+0.15<6.);
                    assert_eq!(depth(&self.app.world,&d),0.);
                    assert!(!crate::drops::overlaps_solid(&self.app.world,d.pos,0.15));
                    self.previous=Some(d);say("QW_Q_RECEIPT physical=1 debit=1 native_body=1 initially_free=1");
                }else{self.q_up=true;}
            }
            if code==KeyCode::KeyS&&before==ShellScreen::Playing{
                assert!(!synthetic&&self.q==1);
                if state==ElementState::Pressed{self.s_down=true;}else{self.s_up=true;}
            }
        }
        if before==ShellScreen::Title&&self.app.screen==ShellScreen::Worlds&&!self.worlds_seen{
            self.worlds_seen=true;say("QW_WORLDS");
        }
        if before==ShellScreen::Playing&&self.app.screen==ShellScreen::Paused{
            assert!(self.landed&&self.q_up&&self.s_up);
            say("QW_PAUSED");
        }
        if pre_save&&self.app.screen==ShellScreen::Title{
            let old=row.unwrap();let g=read_game(&self.path);
            assert_eq!(saved_row(&g),old);assert_eq!(depth(&g.world,&old),0.);assert!(old.pos.x+0.15<=6.);
            assert_ne!(fs::read(&self.path).unwrap(),self.initial);
            write_new(&self.path.parent().unwrap().parent().unwrap().parent().unwrap().join("q-wall-landing.txt"),receipt(&old).as_bytes());
            self.saved=true;self.finished=true;
            say("QW_SAVE_TITLE_OK actual_menu=1 native_DRP1=1 exact_row=1 stock=2");
        }
        if redraw{self.after_redraw(e);}
    }
}
#[test]
fn ordinary_q_wall_native_gui(){
    let root=root();
    let binding=crate::launch_root::select_process().unwrap();
    assert_eq!(binding.mode(),"normal");assert_eq!(binding.root().canonicalize().unwrap(),root);
    crate::launch_root::install_process_binding(&binding).unwrap();
    let path=entry(&root).save_path;let initial=fs::read(&path).unwrap();
    let g=read_game(&path);
    let cold=match std::env::var("TC_QW_PHASE").unwrap().as_str(){
        "throw"=>{assert!(g.world.drop_records().is_empty());check_stock(&g.player.unwrap().survival,3);None},
        "cold"=>{let row=saved_row(&g);assert_eq!(fs::read_to_string(root.join("q-wall-landing.txt")).unwrap(),receipt(&row));Some(row)},
        _=>panic!("invalid test phase")
    };
    let mut builder=EventLoop::builder();
    #[cfg(target_os="windows")]
    {use winit::platform::windows::EventLoopBuilderExtWindows;builder.with_any_thread(true);}
    #[cfg(target_os="linux")]
    {use winit::platform::x11::EventLoopBuilderExtX11;builder.with_x11().with_any_thread(true);}
    let event_loop=builder.build().unwrap();event_loop.set_control_flow(ControlFlow::Poll);
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));app.init_shell();
    let mut o=Observer{app,path,initial,cold,title_seen:false,worlds_seen:false,ready:false,q:0,q_up:false,s_down:false,s_up:false,
        previous:None,wall_stopped:false,crossed_center:false,crossed_full:false,backed:false,rest:0,landed:false,saved:false,finished:false,frames:0,start:Instant::now()};
    event_loop.run_app(&mut o).unwrap();
    assert!(o.finished&&o.title_seen&&o.worlds_seen&&o.ready);
    assert!(o.app.startup_error.is_none());
    if o.cold.is_none(){assert!(o.saved&&o.wall_stopped&&o.landed&&o.q==1&&o.q_up&&o.s_up);}
    else{assert_eq!(fs::read(&o.path).unwrap(),o.initial);}
    say("QW_GUI_PROCESS_OK");
}

#[test]
fn ordinary_q_wall_prior_reader(){
    let root=PathBuf::from(std::env::var_os("TC_QW_WITNESS").expect("explicit detached witness"));
    check_marker(&root);
    let old=root.join("pristine.dvxl");let new=root.join("landed.dvxl");
    let before=(fs::read(&old).unwrap(),fs::read(&new).unwrap());
    let o=read_game(&old);assert!(o.world.drop_records().is_empty());check_stock(&o.player.unwrap().survival,3);
    let n=read_game(&new);let row=saved_row(&n);
    assert_eq!(depth(&n.world,&row),0.);assert!(row.pos.x+0.15<=6.);
    assert_eq!(fs::read_to_string(root.join("q-wall-landing.txt")).unwrap(),receipt(&row));
    assert_eq!((fs::read(old).unwrap(),fs::read(new).unwrap()),before);
    say("QW_PRIOR_READER_OK exact_native_row=1 pristine_stock=3 final_stock=2 no_writes=1");
}


// Differential native-motion controls only. These detached authored
// bodies are deliberately NOT the actual OS Q witness above.
#[test]
fn ordinary_q_wall_motion_controls(){
    use crate::{block::{fluid_block,FluidKind,WATER,LAVA,WATER_FALLING},chunk::Chunk,item::Inventory};
    let output=PathBuf::from(std::env::var_os("TC_QW_CONTROLS").expect("explicit controls output"));
    assert!(output.is_absolute());
    assert!(!output.exists());
    let r=ItemRegistry::new();
    // Bound actual native Q direction projection on the f32 yaw/pitch grid.
    let mut max_bits=0u32;
    for i in 0..4096{
        let mut p=Player::new(START);p.yaw=(i as f32)*std::f32::consts::TAU/4096.;
        for pitch in [-1.54,-1.0,-0.5,0.,0.5,1.0,1.54]{
            p.pitch=pitch;let dir=p.look_dir();
            let x=dir.x*4.;let z=dir.z*4.;let bits=(x*x+z*z).to_bits();
            max_bits=max_bits.max(bits);
        }
    }
    assert!(max_bits<=16.0f32.to_bits()+4,"native Q projection bound");
    let mut out=format!("native_q_projection_max_bits={max_bits:08x}\n");
    for name in ["open","stationary","embedded","fast","still_water","flowing_canal","vertical_water","lava","unknown_neighbor"]{
        let mut w=World::new(SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,80,z),STONE);}}
        let mut pos=Vec3::new(4.5,82.62,8.5);let mut vel=Vec3::new(4.,1.5,0.);
        let mut steps=20;
        if ["embedded","fast","still_water","vertical_water","lava"].contains(&name){
            for z in 5..=11{for y in 81..=84{w.set_block_quiet(IVec3::new(6,y,z),STONE);}}
        }
        match name{
            "open"=>{},
            "stationary"=>{pos.y=81.15;vel=Vec3::ZERO;},
            "embedded"=>{pos.x=6.10;assert!(crate::drops::overlaps_solid(&w,pos,0.15));steps=5;},
            "fast"=>{pos.x=5.84;vel.x=8.;steps=3;},
            "still_water"|"vertical_water"|"lava"=>{
                pos=Vec3::new(5.84,81.15,8.5);vel=Vec3::new(4.,0.,0.);steps=3;
                let material=match name{"still_water"=>WATER,"vertical_water"=>WATER_FALLING,_=>LAVA};
                for x in 2..=5{for z in 5..=11{w.set_block_quiet(IVec3::new(x,81,z),material);}}
            },
            "flowing_canal"=>{
                for x in 7..16{for z in [7,9]{for y in 81..=82{w.set_block_quiet(IVec3::new(x,y,z),STONE);}}}
                for y in 81..=82{w.set_block_quiet(IVec3::new(7,y,8),STONE);}
                w.set_block_quiet(IVec3::new(8,81,8),WATER);
                for i in 1..=7{w.set_block_quiet(IVec3::new(8+i,81,8),fluid_block(FluidKind::Water,i as u8,false));}
                pos=Vec3::new(10.5,81.15,8.5);vel=Vec3::ZERO;
            },
            "unknown_neighbor"=>{pos.x=15.84;steps=3;assert!(!w.is_resident(IVec3::new(16,82,8)));},
            _=>unreachable!()
        }
        let feet=pos-Vec3::new(0.,0.15,0.);
        let (wet,flow)=crate::fluid::water_contact(&w,crate::math::Aabb{
            min:feet-Vec3::new(0.125,0.,0.125),max:feet+Vec3::new(0.125,0.25,0.125)},true);
        assert_eq!(flow,crate::fluid::water_contact_body(&w,feet,0.125,0.25));
        match name{
            "still_water"=>assert!(wet&&flow==Vec3::ZERO),
            "flowing_canal"=>assert!(wet&&flow.x>0.),
            "vertical_water"=>assert!(wet&&flow.x==0.&&flow.z==0.&&flow.y<0.),
            "lava"=>assert!(!wet&&crate::block::is_lava(w.get_block(pos.block_pos()))),
            _=>assert!(!wet)
        }
        let mut inventory=Inventory::new();inventory.slots[5]=Some(ItemStack::new(&r,ITEM_TORCH,2));
        let initial_slots=inventory.slots;
        let mut drop=DroppedItem::new(ItemStack::new(&r,ITEM_STONE,1),pos,vel);
        drop.pickup_delay=1.;
        let far=Vec3::new(40.,81.,40.);let mut drops=vec![drop];
        for i in 0..steps{
            let dt=[0.05,0.016,0.033,0.05][i%4];
            assert_eq!(update_drops(&mut drops,&w,far,&mut inventory,&r,dt),0);
            assert_eq!(drops.len(),1);check_drop(&drops[0]);
            assert_eq!(inventory.slots,initial_slots);assert_eq!(inventory.selected,0);
            out.push_str(&format!("{name} frame={i} {}",receipt(&drops[0])));
            out.push_str(&format!("slots={:?} selected={}\n",inventory.slots,inventory.selected));
        }
    }
    write_new(&output,out.as_bytes());
    say("QW_MOTION_CONTROLS_OK free=1 stationary=1 embedded=1 fast=1 still=1 flowing=1 vertical=1 lava=1 unknown=1 q_grid=28672");
}
