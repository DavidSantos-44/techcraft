//! Two signed disposable worlds: one mixed native terrain/farm transaction,
//! one persisted hostile contact encounter. Never promote generic mobs.
use super::*;
use std::io::Write;
use crate::{block::{self as b,AIR,STONE,DIRT,TORCH,BEDROCK,OBSIDIAN},
    creeper_game_block_commit::TerrainRule,creeper_game_effect::Power,creeper_game_loot::DropRule,
    creeper_farm_loot::Catalog,creeper_game_damage::FarmReceiver,vanilla_data::VanillaData,
    native_world_clock::{self,Clock},slime_population::EngineOccupation,
    shell::create_world_entry,save::{PlayerSave,SaveExtras,VillageSave}};
use super::{creeper_farm_app::FarmScope,creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe,
    player_contact_app::Scope};
const ROOT_FILE:&str="geral60-bancada.cfg";
const WORLD_FILE:&str="geral60-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GENERAL60 DISPOSABLE ROOT 1\n";
const MIXED_SIGN:&[u8]=b"TECHCRAFT GENERAL60 MIXED 1\n";
const CONTACT_SIGN:&[u8]=b"TECHCRAFT GENERAL60 CONTACT 1\n";
const MIXED_NAME:&str="Creeper - filhotes e escadas";
const CONTACT_NAME:&str="Combate - zumbi esqueleto e Creeper";
const BODY:Vec3=Vec3::new(8.5,250.,8.5);
const FARM:[(u64,MobKind,Vec3,bool);3]=[
    (101,MobKind::Cow,Vec3::new(11.5,250.,8.5),true),
    (103,MobKind::Sheep,Vec3::new(8.5,250.,11.5),false),
    (105,MobKind::Pig,Vec3::new(14.3,250.,8.5),true),
];
const POSTS:[IVec3;2]=[IVec3::new(8,250,7),IVec3::new(9,250,9)];
const LADDERS:[(IVec3,b::BlockId);6]=[
    (IVec3::new(7,250,7),b::LADDER_WEST),(IVec3::new(9,250,7),b::LADDER_EAST),
    (IVec3::new(8,250,6),b::LADDER_NORTH),(IVec3::new(8,250,9),b::LADDER_WEST),
    (IVec3::new(10,250,9),b::LADDER_EAST),(IVec3::new(9,250,10),b::LADDER_SOUTH),
];
const HOSTILES:[(u64,MobKind,Vec3);2]=[(111,MobKind::Zombie,Vec3::new(3.2,250.,8.5)),
    (113,MobKind::Skeleton,Vec3::new(14.5,250.,8.5))];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RoomKind{Mixed,Contact}
impl RoomKind{
    fn name(self)->&'static str{match self{Self::Mixed=>MIXED_NAME,Self::Contact=>CONTACT_NAME}}
    fn marker(self)->&'static [u8]{match self{Self::Mixed=>MIXED_SIGN,Self::Contact=>CONTACT_SIGN}}
    fn seed(self)->u64{match self{Self::Mixed=>201,Self::Contact=>219}}
    fn player(self)->Vec3{match self{Self::Mixed=>Vec3::new(9.5,250.,8.5),Self::Contact=>Vec3::new(4.5,250.,8.5)}}
}
enum RoomData{Mixed(Catalog,VanillaData),Contact}
pub(super) struct PreparedRoom{kind:RoomKind,data:RoomData}
fn plain(path:&Path,dir:bool)->bool{
    let Ok(meta)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
    if dir{meta.file_type().is_dir()}else{meta.file_type().is_file()}
}
fn marker(path:&Path,expected:&[u8])->bool{
    plain(path,false)&&path.metadata().is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(path).ok().as_deref()==Some(expected)
}
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serialização vazia".into());}
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn scoped_room(path:&Path)->Result<Option<RoomKind>,String>{
    let Some(parent)=path.parent()else{return Ok(None);};
    let room_mark=parent.join(WORLD_FILE);
    if matches!(room_mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(None);}
    let root=crate::launch_root::ordinary_end_root().ok_or("Cena Geral 60 exige a raiz descartável normal.")?;
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||parent.join("geral58-cena.cfg").symlink_metadata().is_ok()||parent.join("geral59-cena.cfg").symlink_metadata().is_ok(){return Err("Raiz/cena Geral 60 inválida.".into());}
    let slug=parent.file_name().and_then(|s|s.to_str()).ok_or("Slug inválido")?;
    let Some(kind)=[RoomKind::Mixed,RoomKind::Contact].into_iter().find(|k|
        slug==crate::shell::sanitize_world_name(k.name())&&marker(&room_mark,k.marker()))else{return Err("Marcador ou nome da cena Geral 60 inválido.".into());};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok(){return Err("Save fora da bancada Geral 60.".into());}
    Ok(Some(kind))
}
pub(super) fn signed_contact_path(path:&Path)->bool{scoped_room(path).ok()==Some(Some(RoomKind::Contact))}
fn local_data(kind:RoomKind)->Result<RoomData,String>{
    if kind==RoomKind::Contact{return Ok(RoomData::Contact);}
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return Err("Cena de filhotes e escadas requer os dados Java 1.21.1 locais.".into());}
    let candidates=super::slime_schedule_app::local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots());
    for path in candidates{
        let Ok(catalog)=Catalog::from_local_jar(&path)else{continue;};
        if crate::vanilla_data::verify_local_creeper_ladder_loot(&path).is_err(){continue;}
        let Ok(data)=crate::vanilla_data::load_from_path(&path)else{continue;};
        if [STONE,DIRT,TORCH,b::LADDER_NORTH,b::LADDER_SOUTH,b::LADDER_EAST,b::LADDER_WEST].into_iter().all(|id|data.block_loot(id).is_some()){
            return Ok(RoomData::Mixed(catalog,data));
        }
    }
    Err("Minecraft Java 1.21.1 local com catálogo de loot exato não encontrado. Nenhum arquivo foi modificado.".into())
}
fn validate_bodies(kind:RoomKind,mobs:&[Mob])->Result<bool,String>{
    let mut source=false;let mut ids=std::collections::BTreeSet::new();
    for m in mobs{
        if !ids.insert(m.id)||!m.health.is_finite()||m.health<=0.{return Err("Identidade ou vida inválida.".into());}
        if m.id==931&&crate::creeper_native_archive::confirmed(m){source=true;continue;}
        match kind{
            RoomKind::Mixed if FARM.iter().any(|(id,k,_,baby)|*id==m.id&&*k==m.kind&&(*baby||!m.is_juvenile()))
                &&m.eco_id.is_none()&&!m.pig_saddled()&&m.burn_timer==0.=>{},
            RoomKind::Contact if HOSTILES.iter().any(|(id,k,_)|*id==m.id&&*k==m.kind)
                &&m.contact_hostile_archive_marked()&&m.eligible_contact_hostile_archive()=>{},
            _=>return Err("Entidade fora da cena Geral 60.".into()),
        }
    }
    Ok(source)
}
fn loaded_bodies(loaded:&save::SaveGame)->Vec<Mob>{
    let mut mobs=loaded.village_mobs.clone();crate::farm_save::restore(&mut mobs,&loaded.world.farm_records(),0);mobs
}
pub(super) fn prepare_open(path:&Path)->Result<Option<PreparedRoom>,String>{
    let Some(kind)=scoped_room(path)?else{return Ok(None);};
    let data=local_data(kind)?;
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=kind.seed()||loaded.world.seed!=kind.seed()||loaded.world.dimension!=Dimension::Overworld||loaded.world.native_clock.is_none()
        ||!loaded.world.pig_saddle_ids().is_empty()||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival){return Err("Seed/relógio da cena inválido.".into());}
    validate_bodies(kind,&loaded_bodies(&loaded))?;
    Ok(Some(PreparedRoom{kind,data}))
}
impl App{
    pub(super) fn general60_save_check(&self)->Result<(),String>{
        let Some(entry)=self.current_world.as_ref()else{return Ok(());};
        let Some(kind)=scoped_room(&entry.save_path)?else{return Ok(());};
        validate_bodies(kind,&self.mobs)?;Ok(())
    }
    pub(super) fn bind_general60_room(&mut self,room:PreparedRoom)->Result<(),String>{
        let kind=room.kind;
        if self.base_seed!=kind.seed()||self.world.seed!=kind.seed()||self.world.dimension!=Dimension::Overworld
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival{return Err("Estado inválido para bancada Geral 60.".into());}
        let active=validate_bodies(kind,&self.mobs)?;
        for m in self.mobs.iter_mut(){
            if m.id==931{
                if !m.begin_native_creeper_room(1){return Err("Identidade do Creeper inválida.".into());}
            }else if kind==RoomKind::Mixed&&m.is_juvenile()&&!m.select_source_farm_dimensions(){return Err("Dimensões assinadas inválidas.".into());}
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        let mut effects=TerminalEffects::new(if kind==RoomKind::Mixed{TerrainRule::Change}else{TerrainRule::Keep});
        match room.data{
            RoomData::Mixed(catalog,data)=>{
                effects.torch_support=true;effects.loot=Some((data,DropRule::Decay(Power::Ordinary)));
                if active{
                    let bodies=self.mobs.iter().filter(|m|m.id!=931);
                    effects.farm=Some(FarmScope{receivers:bodies.clone().map(|m|(m.id,FarmReceiver::fresh_observed(m))).collect(),
                        catalog:Some(catalog),do_mob_loot:true,observed_fire:bodies.clone().map(|m|(m.id,false)).collect(),
                        health_witness:bodies.map(|m|(m.id,m.health.to_bits())).collect(),invalidated:false});
                }
            }
            RoomData::Contact=>{effects.contact=Some(Scope::new(111,113,&self.survival));}
        }
        self.creeper_tick_probe=Some(Probe::for_room(931,effects));
        Ok(())
    }
}
fn stage_room(root:&Path,kind:RoomKind)->Result<(),String>{
    let seed=kind.seed();let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    let mut touched=std::collections::BTreeSet::new();
    for x in -12..=30{for z in -12..=28{
        touched.insert(ChunkPos::from_world(x,z));
        // Match the previously verified actual mixed carrier's
        // single support floor. Lower stone layers would change the
        // selected cells and source shuffle; a safety floor is placed
        // well below the ordinary terminal reach instead.
        for y in 242..=255{
            let block=if kind==RoomKind::Mixed{
                if y==242{BEDROCK}else if y==249{STONE}else{AIR}
            }else if y==246{BEDROCK}else if y==249||y==247||y==248{STONE}else{AIR};
            w.set_block_quiet(IVec3::new(x,y,z),block);
        }
        if x==-12||x==30||z==-12||z==28{for y in 250..=253{w.set_block_quiet(IVec3::new(x,y,z),OBSIDIAN);}}
    }}
    if kind==RoomKind::Mixed{
        for x in 6..=10{for z in 6..=10{w.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
        for p in POSTS{w.set_block_quiet(p,DIRT);w.set_block_quiet(p+IVec3::new(0,1,0),TORCH);}
        for(p,id)in LADDERS{w.set_block_quiet(p,id);assert!(crate::building::ladder_supported(&w,p));}
        for(x,z)in [(7,9),(8,10),(9,8)]{w.set_block_quiet(IVec3::new(x,250,z),TORCH);}
    }
    for cp in touched{w.relight_chunk(cp);}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut body=Mob::new(MobKind::Creeper,BODY,931);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(seed,11,ChunkPos::new(0,0));
    if !crate::creeper_finalize::apply(&mut body,&mut rng){return Err("Creeper stage recusado".into());}
    body.positive_ordinary_spawn();
    let mut mobs=vec![body];
    match kind{
        RoomKind::Mixed=>for(id,k,pos,baby)in FARM{let mut m=Mob::new(k,pos,id);m.farm_kept=true;if baby{m.make_juvenile();}if k==MobKind::Sheep{m.restore_sheared(true);}mobs.push(m);},
        RoomKind::Contact=>for(id,k,pos)in HOSTILES{let mut m=Mob::new(k,pos,id);assert!(m.mark_contact_hostile_archive());mobs.push(m);},
    }
    assert!(validate_bodies(kind,&mobs)?);
    let farm=crate::farm_save::snapshot(&mobs,0);assert_eq!(farm.len(),if kind==RoomKind::Mixed{3}else{0});
    w.set_farm_records(&farm).map_err(|e|format!("farm archive: {e:?}"))?;
    let village=crate::village::VillageState::default();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&village,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let items=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SHIELD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_FLINT_AND_STEEL,1));
    st.inventory.slots[2]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,8));
    st.inventory.selected=if kind==RoomKind::Mixed{8}else{0};
    let pos=kind.player();let pitch=if kind==RoomKind::Mixed{-0.55}else{0.};
    let player=PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,pitch,pos,st);
    let entry=create_world_entry(&root.join("mundos"),kind.name(),seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes_extras(&w,Some(&player),&extras))?;
    write_new(&entry.dir.join(WORLD_FILE),kind.marker())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    let restored=loaded_bodies(&loaded);assert!(validate_bodies(kind,&restored)?);assert_eq!(restored.len(),if kind==RoomKind::Mixed{4}else{3});
    if kind==RoomKind::Contact{assert!(save::contact_hostile_header(&entry.save_path));}
    Ok(())
}
pub fn prepare_general60_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    stage_room(root,RoomKind::Mixed)?;stage_room(root,RoomKind::Contact)?;
    println!("GENERAL60_STAGE_OK worlds=2 signed=1 native_body=1 contact_archive=2 farm_archive=3 no_assets=1");Ok(())
}

pub fn general60_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if !marker(&root.join("qa-general60-open-proof.txt"),b"TECHCRAFT GENERAL60 DISPOSABLE PROCESS 1\n")
        ||!marker(&root.join(ROOT_FILE),ROOT_SIGN){return Err("disposable stage proof required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let mixed=worlds.iter().find(|e|e.name==MIXED_NAME).ok_or("mixed absent")?.clone();
    let contact=worlds.iter().find(|e|e.name==CONTACT_NAME).ok_or("contact absent")?.clone();
    let fixture=root.join("ci-authored-loot");let dir=fixture.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for(name,item,n)in [("stone","cobblestone",1),("dirt","dirt",1),("torch","torch",16),("ladder","ladder",16)]{
        std::fs::write(dir.join(format!("{name}.json")),table(item,n)).map_err(|e|e.to_string())?;
    }
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g60-audio.cfg"))));
    fn play(a:&mut App){
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();
    }
    let mut a=build();a.current_world=Some(contact.clone());a.load_save_from(&contact.save_path)?;play(&mut a);
    assert!(a.creeper_tick_probe.as_ref().unwrap().room_active());
    assert_eq!(a.mobs.iter().filter(|m|m.contact_hostile_archive_marked()).count(),2);
    let hp=a.survival.health;a.update(0.05);
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert_eq!(effects.contact.as_ref().unwrap().records.len(),1);assert_eq!(a.survival.health,hp-3.);
    let before=crate::contact_hostile_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap();
    let hp=a.survival.health;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(contact.clone());a.load_save_from(&contact.save_path)?;
    assert_eq!(crate::contact_hostile_archive::snapshot(Dimension::Overworld,&a.mobs),Some(before));
    assert_eq!(a.survival.health,hp);
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert_eq!(effects.window,crate::damage_window::DamageWindow::default());
    assert!(effects.contact.as_ref().unwrap().records.is_empty());
    assert!(a.load_save_from(&mixed.save_path).is_err());assert_eq!(a.world.seed,RoomKind::Contact.seed());assert!(a.creeper_tick_probe.as_ref().unwrap().room_active());drop(a);

    let open_mixed=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(mixed.clone());assert_eq!(scoped_room(&mixed.save_path)?,Some(RoomKind::Mixed));
        a.load_save_with_phantom_scope(&mixed.save_path,None,None,None,false)?;
        a.bind_general60_room(PreparedRoom{kind:RoomKind::Mixed,data:RoomData::Mixed(
            crate::creeper_farm_loot::signed_process_fixture()?,crate::vanilla_data::load_from_path(&fixture)?)})?;
        play(&mut a);Ok(a)
    };
    let mut a=open_mixed()?;
    let cow=*a.mobs.iter().find(|m|m.id==101).unwrap();
    assert!(cow.is_juvenile()&&cow.source_farm_dimensions_selected());
    let d=cow.pos+Vec3::new(0.,cow.def().height*0.5,0.)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
    a.survival.inventory.selected=8;assert!(a.attack_tick());assert_eq!(a.mobs.iter().find(|m|m.id==101).unwrap().health,cow.health-1.);
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert!(a.mobs.iter().any(|m|m.id==931));assert!(a.drops.is_empty()&&a.orbs.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("mixed staged terminal refused")?;
    let f=result.farm.as_ref().ok_or("farm receipt missing")?;assert_eq!(f.deaths,vec![101,103]);assert_eq!(f.drops,1);assert_eq!(f.xp_points,0);
    let indirect=result.support.as_ref().unwrap().iter().filter(|r|b::ladder_facing(r.block).is_some()&&r.kind==crate::creeper_torch_support::RemovalKind::LostSupport).count();
    assert!(indirect>0,"no indirect ladder from actual mixed stage: {:?}",result.support);
    assert!(a.orbs.is_empty());assert!(!a.mobs.iter().any(|m|m.id==931));
    for(p,id)in LADDERS{if a.world.get_block(p)==id{assert!(crate::building::ladder_supported(&a.world,p));}}
    let removed=result.destroyed.clone();let drops=a.drops.clone();let survivor=a.mobs.iter().find(|m|m.id==105).unwrap().health;
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_mixed()?;assert_eq!(a.drops,drops);assert!(a.orbs.is_empty());
    let pig=a.mobs.iter().find(|m|m.id==105).unwrap();assert!(pig.is_juvenile()&&pig.source_farm_dimensions_selected());assert_eq!(pig.health,survivor);
    for(p,_)in removed{assert_eq!(a.world.get_block(p),AIR);}
    println!("GENERAL60_OPEN_OK worlds=2 actual_zombie_ai=1 hostile_cold=2 contact_window_reset=1 missing_local_refusal=1 juvenile_no_xp=1 adult_drop_once=1 indirect_ladders={indirect} mixed_cold=1 signed_rebind=1");
    Ok(())
}
