//! Single executable with two disposable ordinary worlds. The End arrival
//! keeps the approved engine platform; the viewing cavern uses natural
//! slime chunk seeds. No local Java catalog, texture or sound is bundled.
use super::*;
use crate::{block::{AIR,STONE,GLASS,FINAL_PORTAL,OBSIDIAN,VOID_STONE},native_world_clock::{self,Clock},
    slime_population::EngineOccupation,slime_biome_projection::{Kind,ProjectionChunk},slime_spawn,
    shell::create_world_entry,save::{PlayerSave,SaveExtras}};
use std::io::Write;
const SEED:u64=73;
const END_EXIT:IVec3=IVec3{x:51,y:161,z:0};
const SOURCE_PORTAL:IVec3=IVec3{x:5,y:250,z:5};
const END_WALL:IVec3=IVec3{x:49,y:162,z:0};
const SOURCE_STAND:Vec3=Vec3{x:3.8,y:249.,z:5.5};
const END_START:Vec3=Vec3{x:50.5,y:161.,z:0.5};
const PEARL_NAME:&str="Perola do End";
const SLIME_NAME:&str="Slimes naturais";
#[cfg(feature="qa-general66-stage")]
const SLIME_MARKER:&[u8]=b"TECHCRAFT SLIME NATURAL DISPOSABLE 2\n";
#[cfg(feature="qa-general66-stage")]
pub(super) fn feedback_slime_room(path:&Path,seed:u64)->bool{
    if seed!=SEED||!java_end_runtime::ordinary_path(path){return false;}
    let Some(parent)=path.parent()else{return false};
    if parent.file_name().and_then(|n|n.to_str())!=Some(crate::shell::sanitize_world_name(SLIME_NAME).as_str()){return false}
    let marker=parent.join("slime-natural-cena.cfg");
    let Ok(meta)=marker.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false}}
    meta.file_type().is_file()&&meta.len()==SLIME_MARKER.len() as u64&&std::fs::read(marker).ok().as_deref()==Some(SLIME_MARKER)
}

fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serializacao do mundo vazia".into());}
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn known_clock(w:&mut World,clock:Clock){
    assert!(native_world_clock::prepare_ordinary_preview(w,clock));w.engine_occupation=EngineOccupation::new(clock);
}
/// Select an adjacent pair of actual seeded slime chunks in known terrain;
/// not a hard-coded Java table. Keep dimensions and the actual local biome
/// projection for normal scheduler selection when Java data are available.
fn slime_site(w:&mut World)->Result<ChunkPos,String>{
    let(spawn_x,_,spawn_z)=crate::generation::find_dry_spawn(SEED).ok_or("spawn seco")?;
    let center=ChunkPos::from_world(spawn_x,spawn_z);
    let mut pairs=Vec::new();
    for dz in -8..=8{for dx in -8..=7{
        let p=center.offset(dx,dz);let q=p.offset(1,0);
        if slime_spawn::slime_chunk(SEED,p.x,p.z)&&slime_spawn::slime_chunk(SEED,q.x,q.z){pairs.push((dx*dx+dz*dz,p));}
    }}
    pairs.sort_by_key(|&(d,p)|(d,p.z,p.x));
    for (_,p) in pairs{
        let mut good=true;
        for cp in [p,p.offset(1,0)]{
            w.ensure_chunk(cp);let (x,z)=cp.origin();
            let proj=ProjectionChunk::capture(w,cp).map_err(|e|format!("projecao: {e:?}"))?;
            // Positive actual geometry projection, no deferred structure.
            if !matches!(proj.at(w,IVec3::new(x+8,88,z+8)),Ok(Kind::Plains|Kind::Forest|Kind::Desert|Kind::SnowyTaiga|Kind::Jungle|Kind::Savanna|Kind::Beach|Kind::River|Kind::DarkForest|Kind::Swamp|Kind::LushCaves|Kind::DripstoneCaves)){good=false;break;}
        }
        if good{return Ok(p);}
    }
    Err("par de chunks de slime conhecido ausente".into())
}
fn prepare_pearl(root:&Path)->Result<(),String>{
    let mut ow=World::new(SEED);ow.generate_area(ChunkPos::new(0,0),2);
    // Ordinary player stand at eye height 250.62, portal blade at
    // 250+6/16..12/16. All paths visible, actual collision blocks.
    for x in -6..=14{for z in 0..=12{
        for y in 248..=255{ow.set_block_quiet(IVec3::new(x,y,z),if y==248{STONE}else{AIR});}
        if x==-6||x==14||z==0||z==12{ow.set_block_quiet(IVec3::new(x,249,z),GLASS);}
    }}
    // A full 3x3 opening like a playable portal, not one isolated block.
    for dx in 0..3{for dz in -1..=1{
        ow.set_block_quiet(SOURCE_PORTAL+IVec3::new(dx,0,dz),FINAL_PORTAL);
    }}
    for cp in [ChunkPos::new(-1,0),ChunkPos::new(0,0)]{ow.relight_chunk(cp);}
    known_clock(&mut ow,Clock::fresh());
    let mut end=World::new_dimension(SEED,Dimension::Final);end.generate_area(ChunkPos::new(3,0),2);
    assert_eq!(end.get_block(IVec3::new(48,160,0)),VOID_STONE);
    assert_eq!(end.get_block(IVec3::new(52,160,0)),OBSIDIAN);
    assert_eq!(end.get_block(FINAL_ARRIVAL.block_pos()),AIR);
    end.set_block_quiet(END_EXIT,FINAL_PORTAL);
    end.set_block_quiet(END_WALL,STONE);end.set_block_quiet(END_WALL+IVec3::new(0,-1,0),STONE);
    end.relight_chunk(ChunkPos::new(3,0));
    let mut endgame=EndgameState::default();endgame.boss_defeated=true;endgame.exit_portal_built=true;endgame.crystal_mask=0;
    let registry=ItemRegistry::new();let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_ENDER_PEARL,8));
    let player=PlayerSave::new(END_START,-std::f32::consts::FRAC_PI_2,-0.07,SOURCE_STAND,survival);
    let entry=create_world_entry(&root.join("mundos"),PEARL_NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let active=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(&endgame),structures:None,brewing:None,wither:None,beacons:None};
    let other=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(SEED,&end,Some(&player),&active,&[(&ow,&other)]);
    write_new(&entry.save_path,&bytes)?;let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.dimension,Dimension::Final);assert!(loaded.endgame.boss_defeated);assert_eq!(loaded.world.get_block(END_EXIT),FINAL_PORTAL);assert_eq!(loaded.world.get_block(END_WALL),STONE);
    assert_eq!(loaded.others.iter().find(|d|d.world.dimension==Dimension::Overworld).unwrap().world.get_block(SOURCE_PORTAL),FINAL_PORTAL);
    assert_eq!(loaded.player.as_ref().unwrap().spawn,SOURCE_STAND);
    Ok(())
}
fn prepare_slime(root:&Path)->Result<ChunkPos,String>{
    let mut w=World::new(SEED);let cp=slime_site(&mut w)?;let (x,z)=cp.origin();
    w.generate_area(cp,4);let mut touched=std::collections::BTreeSet::new();
    // Two authentic adjacent slime chunks, four elevated floors and
    // uncovered space on the viewing side. The real scheduler still
    // needs its user's 1.21.1 local catalogue, occupancy and random draws.
    for dx in -36..=32{for dz in -10..=25{
        touched.insert(ChunkPos::from_world(x+dx,z+dz));
        for y in 71..=104{
            let border=dx==-36||dx==32||dz==-10||dz==25;
            let floor=y==71||(0..32).contains(&dx)&&(0..16).contains(&dz)&&matches!(y,79|87|95);
            let shelf=(-35..=-28).contains(&dx)&&(5..=10).contains(&dz)&&y==95;
            w.set_block_quiet(IVec3::new(x+dx,y,z+dz),if floor||shelf||y==104{STONE}else if border{GLASS}else{AIR});
        }
    }}
    for p in touched{w.relight_chunk(p);}
    let pos=Vec3::new(x as f32-31.5,96.,z as f32+8.5);
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relogio")?;known_clock(&mut w,clock);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();survival.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_TORCH,64));
    let entry=create_world_entry(&root.join("mundos"),SLIME_NAME,SEED,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    let player=PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,0.,pos,survival);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extra=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extra);write_new(&entry.save_path,&bytes)?;
    #[cfg(feature="qa-general66-stage")] write_new(&entry.dir.join("slime-natural-cena.cfg"),SLIME_MARKER)?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.world.engine_occupation.as_ref().unwrap().records(),vec![]);assert!(loaded.world.engine_occupation.as_ref().unwrap().known());
    assert!(loaded.world.slime_records().is_empty());assert_eq!(loaded.world.get_block(IVec3::new(x+8,95,z+8)),STONE);
    std::fs::write(root.join("COORDENADAS.txt"),format!("Slimes: plataforma de observacao x={} y=96 z={} (Y interno; F3 mostra -64).\nChunks positivos x={}..{} z={}; pisos internos 71,79,87,95.\nPerola: inicie no End, caminhe W para o portal a leste. Na superficie, mire em frente no portal e lance.\n",x-32,z+8,cp.x,cp.x+1,cp.z)).map_err(|e|e.to_string())?;
    Ok(cp)
}
pub fn prepare_general57_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("nova raiz absoluta obrigatoria".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    prepare_pearl(root)?;let cp=prepare_slime(root)?;
    println!("GENERAL57_STAGE_OK worlds=2 ordinary=1 end_exit=1 pearl_wall=1 slime_chunks=2 seeded_pair={},{} empty_slimes=1 no_assets=1",cp.x,cp.z);Ok(())
}

pub fn general57_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if std::fs::read(root.join("qa-general57-open-proof.txt")).ok().as_deref()!=Some(b"TECHCRAFT GENERAL57 DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let open=|name:&str|->Result<Box<App>,String>{
        let entry=worlds.iter().find(|w|w.name==name).ok_or("world absent")?.clone();
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g57-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;Ok(a)
    };
    let mut a=open(PEARL_NAME)?;assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.player.pos,END_START);assert!(a.endgame.boss_defeated);
    // Real player movement through the actual exit, not a forced swap.
    a.mobs.clear();a.player.on_ground=true;a.keys.insert(KeyCode::KeyW);
    for _ in 0..30{a.update(0.05);if a.world.dimension==Dimension::Overworld{break;}}
    a.keys.remove(&KeyCode::KeyW);assert_eq!(a.world.dimension,Dimension::Overworld);assert_eq!(a.player.pos,SOURCE_STAND);
    // Real movement opens the dimension-loading screen. In the actual
    // event loop, input and ordinary projectile ticks only resume after
    // five drawn loading frames. The R1/R2 headless probe invoked input
    // while still loading; the native archive correctly remained idle.
    assert_eq!(a.screen,ShellScreen::Loading);
    for _ in 0..4{a.shell_after_draw();assert_eq!(a.screen,ShellScreen::Loading);}
    a.shell_after_draw();assert_eq!(a.screen,ShellScreen::Playing);assert!(a.loading.is_none());
    assert_eq!(a.player.pos,SOURCE_STAND);
    println!("G57_REAL_LOADING_OK frames=5 playing=1");
    let hp=a.survival.health;assert_eq!(hp,20.);a.player.on_ground=true;
    assert!(a.ordinary_pearl_scope(),"staged world must use native ordinary input");
    assert_eq!(a.world.get_block(SOURCE_PORTAL),FINAL_PORTAL);
    println!("G57_SOURCE eye={:?} dir={:?} vel={:?} yaw={} pitch={}",a.player.eye(),a.player.look_dir(),a.player.vel,a.player.yaw,a.player.pitch);
    a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),7);
    let initial=a.world.native_pearl_archive().expect("native pearl archive after actual input").flights.rows()[0];
    println!("G57_LAUNCH {:?}",initial.flight);
    let mut contact=false;let mut remote=false;
    for i in 0..10{
        for row in a.world.native_pearl_archive().into_iter().flat_map(|s|s.flights.rows()){
            let overlap=crate::pearl_kinematics::end_portal_contact(&a.world,row.flight);
            println!("G57_TICK {i} active={:?} flight={:?} overlap={overlap}",a.world.dimension,row.flight);
            contact|=overlap;
        }
        if let Some(d)=a.inactive.iter().find(|d|d.dimension==Dimension::Final){
            if let Some(s)=d.world.native_pearl_archive(){
                for row in s.flights.rows(){
                    println!("G57_TICK {i} inactive={:?} flight={:?} wall={:?}",d.dimension,row.flight,d.world.get_block(END_WALL));
                    assert_eq!(row.id,initial.id);
                    assert!(matches!(crate::pearl_kinematics::resident_contact(&d.world,row.flight,&d.mobs),crate::pearl_kinematics::SegmentContact::Block(_)),"actual staged wall must intersect preserved flight");
                    remote=true;
                }
            }
        }
        a.tick_projectiles(0.05,false);if a.world.dimension==Dimension::Final{break;}
    }
    assert!(contact,"actual projectile body never overlapped the source portal");
    assert!(remote,"actual projectile never reached the inactive End");
    assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.survival.health,hp-5.);
    assert_eq!(a.player.pos,FINAL_ARRIVAL+Vec3::new(0.,1.,0.));assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open(PEARL_NAME)?;
    assert_eq!(a.survival.health,15.);assert_eq!(a.world.dimension,Dimension::Final);assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    drop(a);let mut a=open(SLIME_NAME)?;assert!(a.world.engine_occupation.as_ref().unwrap().known());assert!(a.world.slime_records().is_empty());
    assert!(a.slime_scheduler.is_none()); // staged proof explicitly DADOS_MINECRAFT=off
    // Authored catalogue only in this signed process, never the package's
    // ordinary open path. Prove the exact shipped viewing room permits a
    // real scheduled spawn, then cold-save the positive provenance.
    a.general57_slime_room_proof()?;
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open(SLIME_NAME)?;
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::Slime&&m.slime_origin_known()));
    println!("GENERAL57_OPEN_OK actual_end_exit=1 actual_hot_pearl=1 raw5=1 debit1=1 pearl_cold=1 authored_test_catalog_only=1 actual_room_natural_slime=1 slime_cold=1");Ok(())
}

#[cfg(feature="qa-general66-stage")]
pub fn prepare_general66_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("nova raiz absoluta obrigatoria".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    let cp=prepare_slime(root)?;
    println!("GENERAL66_STAGE_OK worlds=1 seeded_pair={},{} no_preexisting_slime=1 assets=0",cp.x,cp.z);Ok(())
}
#[cfg(feature="qa-general66-stage")]
pub fn general66_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if std::fs::read(root.join("qa-general66-open-proof.txt")).ok().as_deref()!=Some(b"TECHCRAFT GENERAL66 DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    let combined=worlds.len()==3&&worlds.iter().any(|w|w.name=="Cabra - chifre na pedra")&&worlds.iter().any(|w|w.name=="Cabra - parede de terra");
    if worlds.len()!=1&&!combined{return Err("unexpected worlds".into());}
    let entry=worlds.iter().find(|w|w.name==SLIME_NAME).ok_or("slime world absent")?.clone();
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g66-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open()?;
    assert!(a.feedback_slime_room,"new disposable slime room scope missing");
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){
        assert!(a.slime_scheduler.is_none());assert!(a.world.slime_records().is_empty());
        println!("GENERAL66_EXPLICIT_OFF_OK");return Ok(());
    }
    assert!(a.world.engine_occupation.as_ref().unwrap().known());
    assert!(a.world.slime_records().is_empty());
    let ticks=a.general66_factual_room_proof()?;
    assert!(a.mobs.iter().all(|m|m.kind==MobKind::Slime),"unrelated mobs polluted slime room");
    let mut positive:Vec<_>=a.mobs.iter().filter(|m|m.kind==MobKind::Slime&&m.slime_origin_known()).map(|m|m.id).collect();positive.sort_unstable();
    assert!(!positive.is_empty());assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open()?;let mut reopened:Vec<_>=a.mobs.iter().filter(|m|m.kind==MobKind::Slime&&m.slime_origin_known()).map(|m|m.id).collect();reopened.sort_unstable();
    assert_eq!(positive,reopened);assert!(a.slime_scheduler.is_some());
    println!("GENERAL66_OPEN_OK natural_slime={} ticks={ticks} cold_same_ids=1 actual_app=1 no_assets=1",positive.len());Ok(())
}

#[cfg(feature="qa-general66-stage")]
pub fn prepare_general66_combined_stage(root:&Path)->Result<(),String>{
    super::general65_stage::prepare_general65_stage(root)?;
    let cp=prepare_slime(root)?;
    let guide=root.join("COORDENADAS.txt");
    let old=std::fs::read_to_string(&guide).map_err(|e|e.to_string())?;
    let only_slime=old.lines().take(2).collect::<Vec<_>>().join("\n")+"\n";
    std::fs::write(guide,only_slime).map_err(|e|e.to_string())?;
    println!("GENERAL66_COMBINED_STAGE_OK worlds=3 natural_slime_room=1 goat_lanes=2 seeded_pair={},{} no_assets=1",cp.x,cp.z);Ok(())
}
