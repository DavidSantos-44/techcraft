//! Disposable ordinary-world identities for the next two genuinely new
//! terminal transactions. Local catalog verification precedes load.
use super::*;
use std::io::Write;
use crate::{block::{AIR,STONE,DIRT,TORCH,BEDROCK,OBSIDIAN},creeper_game_block_commit::TerrainRule,
    creeper_game_effect::Power,creeper_game_loot::DropRule,creeper_farm_loot::Catalog,
    creeper_game_damage::FarmReceiver,vanilla_data::VanillaData,
    native_world_clock::{self,Clock},slime_population::EngineOccupation,
    shell::create_world_entry,save::{PlayerSave,SaveExtras,VillageSave}};
use super::{creeper_farm_app::FarmScope,creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};
const ROOT_FILE:&str="geral59-bancada.cfg";
const WORLD_FILE:&str="geral59-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GENERAL59 DISPOSABLE ROOT 1\n";
const FARM_SIGN:&[u8]=b"TECHCRAFT GENERAL59 FARM 1\n";
const TORCH_SIGN:&[u8]=b"TECHCRAFT GENERAL59 TORCH 1\n";
const FARM_NAME:&str="Creeper - animais e experiencia";
const TORCH_NAME:&str="Creeper - suporte das tochas";
const BODY:Vec3=Vec3::new(8.5,250.,8.5);
const TORCHES:[(i32,i32);9]=[(7,7),(8,7),(9,7),(7,9),(8,9),(9,9),(9,8),(8,6),(8,10)];
const FARM_BODIES:[(u64,MobKind,Vec3);3]=[(101,MobKind::Cow,Vec3::new(11.5,250.,8.5)),
    (103,MobKind::Sheep,Vec3::new(8.5,250.,11.5)),(105,MobKind::Pig,Vec3::new(14.3,250.,8.5))];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RoomKind{Farm,Torch}
impl RoomKind{
    fn name(self)->&'static str{match self{Self::Farm=>FARM_NAME,Self::Torch=>TORCH_NAME}}
    fn marker(self)->&'static [u8]{match self{Self::Farm=>FARM_SIGN,Self::Torch=>TORCH_SIGN}}
    fn seed(self)->u64{match self{Self::Farm=>201,Self::Torch=>203}}
    fn body(self)->u64{match self{Self::Farm=>931,Self::Torch=>933}}
    fn player(self)->Vec3{match self{Self::Farm=>Vec3::new(13.5,250.,8.5),Self::Torch=>Vec3::new(3.5,250.,8.5)}}
}
enum RoomData{Farm(Catalog),Torch(VanillaData)}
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
    let root=crate::launch_root::ordinary_end_root().ok_or("Cena Geral 59 exige a raiz descartável normal.")?;
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||parent.join("geral58-cena.cfg").symlink_metadata().is_ok(){return Err("Raiz/cena Geral 59 inválida.".into());}
    let slug=parent.file_name().and_then(|s|s.to_str()).ok_or("Slug inválido")?;
    let Some(kind)=[RoomKind::Farm,RoomKind::Torch].into_iter().find(|k|
        slug==crate::shell::sanitize_world_name(k.name())&&marker(&room_mark,k.marker()))else{return Err("Marcador ou nome da cena Geral 59 inválido.".into());};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok(){return Err("Save fora da bancada Geral 59.".into());}
    Ok(Some(kind))
}
fn local_data(kind:RoomKind)->Result<RoomData,String>{
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return Err("Geral 59 requer Minecraft Java 1.21.1 original local; dados desativados.".into());}
    let candidates=super::slime_schedule_app::local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots());
    for path in candidates{
        match kind{
            RoomKind::Farm=>{if let Ok(cat)=Catalog::from_local_jar(&path){return Ok(RoomData::Farm(cat));}},
            RoomKind::Torch=>{
                if crate::vanilla_data::verify_local_creeper_torch_loot(&path).is_err(){continue;}
                let Ok(data)=crate::vanilla_data::load_from_path(&path)else{continue;};
                if [STONE,DIRT,TORCH].into_iter().all(|id|data.block_loot(id).is_some()){return Ok(RoomData::Torch(data));}
            }
        }
    }
    Err("Minecraft Java 1.21.1 local com catálogo de loot exato não encontrado. Nenhum arquivo foi modificado.".into())
}
fn validate_bodies(kind:RoomKind,mobs:&[Mob])->Result<bool,String>{
    let mut source=false;
    for m in mobs{
        if m.id==kind.body()&&crate::creeper_native_archive::confirmed(m)&&!source{source=true;continue;}
        if kind!=RoomKind::Farm||!FARM_BODIES.iter().any(|(id,ty,_)|*id==m.id&&*ty==m.kind)
            ||m.is_juvenile()||m.eco_id.is_some()||m.pig_saddled()||m.burn_timer>0.||!m.health.is_finite()||m.health<=0.
            ||mobs.iter().filter(|x|x.id==m.id).count()!=1{return Err("Entidade fora da cena Geral 59.".into());}
    }
    // Java 1.21.1 cold entity NBT stores Health/HurtTime/
    // HurtByTimestamp/DeathTime/AbsorptionAmount, but not invulnerable
    // ticks, lastHurt, lastHurtByPlayerTime or the referenced player.
    // A restored living body therefore has a fresh admission window
    // and no recent-player credit. Missing bodies stay missing.
    Ok(source)
}
// Native Creeper persistence and retained farm records have separate
// archives. Mirror the actual ordinary App restore before validating
// identities; do not mistake the village/native vector for the farm.
fn loaded_bodies(loaded:&save::SaveGame)->Vec<Mob>{
    let mut mobs=loaded.village_mobs.clone();
    crate::farm_save::restore(&mut mobs,&loaded.world.farm_records(),0);
    mobs
}
pub(super) fn prepare_open(path:&Path)->Result<Option<PreparedRoom>,String>{
    let Some(kind)=scoped_room(path)?else{return Ok(None);};
    let data=local_data(kind)?;
    // Preflight identities before
    // replacing the currently loaded ordinary world.
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=kind.seed()||loaded.world.seed!=kind.seed()||loaded.world.dimension!=Dimension::Overworld||loaded.world.native_clock.is_none()
        ||!loaded.world.pig_saddle_ids().is_empty()||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival){return Err("Seed/relógio da cena inválido.".into());}
    validate_bodies(kind,&loaded_bodies(&loaded))?;
    Ok(Some(PreparedRoom{kind,data}))
}
impl App{
    pub(super) fn general59_save_check(&self)->Result<(),String>{
        let Some(entry)=self.current_world.as_ref()else{return Ok(());};
        if scoped_room(&entry.save_path)?!=Some(RoomKind::Farm){return Ok(());}
        // Current FAR archive does not carry the source Fire field.
        // Never silently turn a burning receiver into a dry one.
        if self.mobs.iter().any(|m|m.id!=RoomKind::Farm.body()&&m.burn_timer>0.){
            return Err("Animal ainda queimando: o estado de fogo desta cena não pode ser salvo. Arquivo anterior mantido.".into());
        }
        validate_bodies(RoomKind::Farm,&self.mobs)?;
        Ok(())
    }
    pub(super) fn bind_general59_room(&mut self,room:PreparedRoom)->Result<(),String>{
        let kind=room.kind;
        if self.world.dimension!=Dimension::Overworld||self.base_seed!=kind.seed()||self.world.seed!=kind.seed()
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival{return Err("Estado/seed da cena Geral 59 inválido.".into());}
        let active=validate_bodies(kind,&self.mobs)?;
        for m in self.mobs.iter_mut().filter(|m|m.id==kind.body()){
            if !m.begin_native_creeper_room(1){return Err("Identidade do Creeper descartável inválida.".into());}
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        let mut effects=TerminalEffects::new(if kind==RoomKind::Farm{TerrainRule::Keep}else{TerrainRule::Change});
        match room.data{
            RoomData::Farm(catalog)=>{
                if active{
                    let bodies=self.mobs.iter().filter(|m|m.id!=kind.body());
                    effects.farm=Some(FarmScope{receivers:bodies.clone().map(|m|(m.id,FarmReceiver::fresh_observed(m))).collect(),
                        catalog:Some(catalog),do_mob_loot:true,observed_fire:bodies.clone().map(|m|(m.id,false)).collect(),
                        health_witness:bodies.map(|m|(m.id,m.health.to_bits())).collect(),invalidated:false});
                }
            }
            RoomData::Torch(data)=>{effects.torch_support=true;effects.loot=Some((data,DropRule::Decay(Power::Ordinary)));}
        }
        self.creeper_tick_probe=Some(Probe::for_room(kind.body(),effects));
        crate::diag::info(match kind{RoomKind::Farm=>"G59 Creeper: animais adultos, terreno Keep.",RoomKind::Torch=>"G59 Creeper: Change, suporte de tochas e catálogo local exato."});
        Ok(())
    }
}
fn stage_room(root:&Path,kind:RoomKind)->Result<(),String>{
    let seed=kind.seed();let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    let mut touched=std::collections::BTreeSet::new();
    for x in -12..=30{for z in -12..=28{
        touched.insert(ChunkPos::from_world(x,z));
        for y in 243..=255{
            let block=if y==246{BEDROCK}else if y==249||y==247||y==248{STONE}else{AIR};
            w.set_block_quiet(IVec3::new(x,y,z),block);
        }
        if x==-12||x==30||z==-12||z==28{for y in 250..=253{w.set_block_quiet(IVec3::new(x,y,z),OBSIDIAN);}}
    }}
    if kind==RoomKind::Torch{
        for x in 6..=10{for z in 6..=10{w.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
        for (x,z) in TORCHES{w.set_block_quiet(IVec3::new(x,250,z),TORCH);}
    }
    for cp in touched{w.relight_chunk(cp);}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut body=Mob::new(MobKind::Creeper,BODY,kind.body());
    assert_eq!(body.id,kind.body());
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(seed,11,ChunkPos::new(0,0));
    if !crate::creeper_finalize::apply(&mut body,&mut rng){return Err("Creeper stage recusado".into());}
    body.positive_ordinary_spawn();if !crate::creeper_native_archive::confirmed(&body){return Err("Creeper stage sem proveniência".into());}
    let mut mobs=vec![body];
    if kind==RoomKind::Farm{for(id,ty,pos)in FARM_BODIES{let mut m=Mob::new(ty,pos,id);m.farm_kept=true;if ty==MobKind::Sheep{m.restore_sheared(true);}mobs.push(m);}}
    validate_bodies(kind,&mobs)?;
    let farm_records=crate::farm_save::snapshot(&mobs,0);
    assert_eq!(farm_records.len(),if kind==RoomKind::Farm{3}else{0});
    w.set_farm_records(&farm_records).map_err(|e|format!("farm archive: {e:?}"))?;
    let village=crate::village::VillageState::default();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&village,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let items=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SHIELD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_FLINT_AND_STEEL,1));
    st.inventory.slots[2]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,8));
    st.inventory.selected=if kind==RoomKind::Farm{8}else{0};
    let pos=kind.player();let yaw=if kind==RoomKind::Farm{std::f32::consts::FRAC_PI_2}else{-std::f32::consts::FRAC_PI_2};
    let player=PlayerSave::new(pos,yaw,0.,pos,st);
    let entry=create_world_entry(&root.join("mundos"),kind.name(),seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes_extras(&w,Some(&player),&extras))?;
    write_new(&entry.dir.join(WORLD_FILE),kind.marker())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.world.seed,seed);assert!(loaded.world.native_clock.is_some());
    let restored=loaded_bodies(&loaded);assert!(validate_bodies(kind,&restored)?);assert_eq!(restored.len(),if kind==RoomKind::Farm{4}else{1});
    Ok(())
}
pub fn prepare_general59_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    stage_room(root,RoomKind::Farm)?;stage_room(root,RoomKind::Torch)?;
    println!("GENERAL59_STAGE_OK worlds=2 signed=1 native_body=1 farm_archive=3 no_assets=1");Ok(())
}

// Process proof uses only its own disposable copy and authored synthetic
// data. The normal loader above cannot accept this fixture as Java.
pub fn general59_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if !marker(&root.join("qa-general59-open-proof.txt"),b"TECHCRAFT GENERAL59 DISPOSABLE PROCESS 1\n")
        ||!marker(&root.join(ROOT_FILE),ROOT_SIGN){return Err("disposable stage proof required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let farm=worlds.iter().find(|e|e.name==FARM_NAME).ok_or("Farm absent")?.clone();
    let torch=worlds.iter().find(|e|e.name==TORCH_NAME).ok_or("Torch absent")?.clone();
    let fixture=root.join("ci-authored-loot");
    let dir=fixture.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    std::fs::write(dir.join("stone.json"),table("cobblestone",1)).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("dirt.json"),table("dirt",1)).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("torch.json"),table("torch",16)).map_err(|e|e.to_string())?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g59-audio.cfg"))));
    let open_farm=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(farm.clone());
        assert_eq!(scoped_room(&farm.save_path)?,Some(RoomKind::Farm));
        a.load_save_with_phantom_scope(&farm.save_path,None,None,None,false)?;
        a.bind_general59_room(PreparedRoom{kind:RoomKind::Farm,data:RoomData::Farm(crate::creeper_farm_loot::signed_process_fixture()?)})?;
        play(&mut a);Ok(a)
    };
    let open_torch=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(torch.clone());
        assert_eq!(scoped_room(&torch.save_path)?,Some(RoomKind::Torch));
        a.load_save_with_phantom_scope(&torch.save_path,None,None,None,false)?;
        a.bind_general59_room(PreparedRoom{kind:RoomKind::Torch,data:RoomData::Torch(crate::vanilla_data::load_from_path(&fixture)?)})?;
        play(&mut a);Ok(a)
    };
    fn play(a:&mut App){
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();
    }
    fn ignite(a:&mut App,source:u64){
        a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
        a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
        a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
        for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
        for _ in 0..29{a.advance_native_world_clock(0.05);}
        assert!(a.mobs.iter().any(|m|m.id==source));assert!(a.drops.is_empty()&&a.orbs.is_empty());
        a.advance_native_world_clock(0.05);
    }
    let mut a=open_farm()?;
    assert!(a.creeper_tick_probe.as_ref().unwrap().room_active());
    assert!(a.load_save_from(&torch.save_path).is_err());assert_eq!(a.world.seed,RoomKind::Farm.seed());
    assert!(a.creeper_tick_probe.as_ref().unwrap().room_active(),"refused opening cannot clear current probe");
    let pristine=std::fs::read(&farm.save_path).map_err(|e|e.to_string())?;
    a.mobs.iter_mut().find(|m|m.id==101).unwrap().burn_timer=1.;
    assert!(!a.save_game());assert_eq!(std::fs::read(&farm.save_path).map_err(|e|e.to_string())?,pristine);
    a.mobs.iter_mut().find(|m|m.id==101).unwrap().burn_timer=0.;play(&mut a);
    fn wound(a:&mut App){
        a.player=Player::new(Vec3::new(9.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=-0.28;
        a.player.on_ground=true;a.survival.inventory.selected=8;assert!(a.attack_tick());
    }
    wound(&mut a);
    assert_eq!(a.mobs.iter().find(|m|m.id==101).unwrap().health,9.);
    let scope=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().farm.as_ref().unwrap();
    assert_eq!(scope.receivers[&101].recent.loot_player_credit(),Some(true));
    assert_eq!(scope.receivers[&101].window.last_hurt(),1.);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open_farm()?;
    assert_eq!(a.mobs.iter().find(|m|m.id==101).unwrap().health,9.);
    let scope=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().farm.as_ref().unwrap();
    assert_eq!(scope.receivers[&101].recent.loot_player_credit(),Some(false));
    assert_eq!(scope.receivers[&101].window,crate::damage_window::DamageWindow::default());
    wound(&mut a);assert_eq!(a.mobs.iter().find(|m|m.id==101).unwrap().health,8.);
    let hp=a.survival.health;ignite(&mut a,RoomKind::Farm.body());
    let receipt=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("Farm terminal refused")?;
    let f=receipt.farm.as_ref().ok_or("farm receipt missing")?;
    assert_eq!(f.deaths,vec![101,103]);assert_eq!(f.struck,vec![101,103,105]);assert_eq!(f.drops,2);
    assert!((1..=3).contains(&f.xp_points));assert!(receipt.blocked&&receipt.destroyed.is_empty());
    assert_eq!(a.survival.health,hp);assert_eq!(a.world.get_block(IVec3::new(8,249,8)),STONE);
    let drops=a.drops.clone();let orbs=a.orbs.clone();let pig_hp=a.mobs.iter().find(|m|m.id==105).unwrap().health;
    assert!(pig_hp>0.&&pig_hp<10.);assert_eq!(drops.len(),2);
    assert_eq!(orbs.iter().map(|o|o.amount).sum::<u32>(),f.xp_points);
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);assert_eq!(a.orbs,orbs);
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_farm()?;assert_eq!(a.drops,drops);assert_eq!(a.orbs,orbs);
    assert!(a.mobs.iter().all(|m|!matches!(m.id,101|103|931)));assert_eq!(a.mobs.iter().find(|m|m.id==105).unwrap().health,pig_hp);
    assert!(a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().farm.is_none());drop(a);

    let mut a=open_torch()?;assert!(a.load_save_from(&farm.save_path).is_err());assert_eq!(a.world.seed,RoomKind::Torch.seed());
    ignite(&mut a,RoomKind::Torch.body());
    let receipt=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("Torch terminal refused")?;
    let removals=receipt.support.as_ref().ok_or("support receipt missing")?;
    let indirect=removals.iter().filter(|r|r.kind==crate::creeper_torch_support::RemovalKind::LostSupport).count();
    assert!(indirect>0,"expected actual support closure: {removals:?}");
    assert_eq!(receipt.destroyed,removals.iter().map(|r|(r.pos,r.block)).collect::<Vec<_>>());
    for r in removals{assert_eq!(a.world.get_block(r.pos),AIR);}
    let count=a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_TORCH).map(|d|usize::from(d.stack.count)).sum::<usize>();
    assert!(count>=16*indirect);
    for(x,z)in TORCHES{if a.world.get_block(IVec3::new(x,250,z))==TORCH{assert_eq!(a.world.get_block(IVec3::new(x,249,z)),DIRT);}}
    let removed=receipt.destroyed.clone();let drops=a.drops.clone();
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_torch()?;assert_eq!(a.drops,drops);assert!(!a.mobs.iter().any(|m|m.id==RoomKind::Torch.body()));
    for(p,_)in removed{assert_eq!(a.world.get_block(p),AIR);}
    println!("GENERAL59_OPEN_OK worlds=2 real_input=1 farm_deaths=2 credited_xp=1 indirect_torches={indirect} cold_save=1 missing_local_refusal=1 cold_wounded_history_reset=1 active_fire_save_refused=1 no_replay=1");
    Ok(())
}
