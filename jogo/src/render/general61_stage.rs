//! Two signed isolated source-support worlds: single-ground plants and
//! delayed dry sand/gravel. Native carrier and local loot only.
use super::*;
use std::io::Write;
use crate::{block::{self as b,BlockId,AIR,STONE,DIRT,BEDROCK,OBSIDIAN,SAND,GRAVEL},
    creeper_game_block_commit::TerrainRule,creeper_game_effect::Power,
    creeper_game_block_effect as cells,creeper_game_loot::DropRule,
    native_world_clock::{self,Clock},slime_population::EngineOccupation,
    slime_spawn::{SchedulerRandom,NaturalDraws},vanilla_data::VanillaData,
    falling_blocks::FallRecord,shell::create_world_entry,save::{PlayerSave,SaveExtras,VillageSave}};
use super::{creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};
const ROOT_FILE:&str="geral61-bancada.cfg";
const WORLD_FILE:&str="geral61-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GENERAL61 DISPOSABLE ROOT 1\n";
const PLANT_SIGN:&[u8]=b"TECHCRAFT GENERAL61 PLANTS 1\n";
const FALL_SIGN:&[u8]=b"TECHCRAFT GENERAL61 FALLING 1\n";
const PLANT_NAME:&str="Creeper - flores e mudas";
const FALL_NAME:&str="Creeper - areia e cascalho";
const BODY:Vec3=Vec3::new(8.5,250.,8.5);
const PLAYER:Vec3=Vec3::new(6.5,250.,8.5);
const ID:u64=931;
const SEED:u64=201;
const PLANTS:[(i32,i32,BlockId);9]=[
    (7,7,b::FLOWER),(8,7,b::DANDELION),(9,7,b::SAPLING),
    (7,9,crate::betula::SAPLING),(8,9,b::TALL_GRASS),(9,9,b::FLOWER),
    (9,8,b::SAPLING),(8,6,crate::betula::SAPLING),(8,10,b::DANDELION),
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RoomKind{Plants,Falling}
impl RoomKind{
    fn name(self)->&'static str{match self{Self::Plants=>PLANT_NAME,Self::Falling=>FALL_NAME}}
    fn marker(self)->&'static [u8]{match self{Self::Plants=>PLANT_SIGN,Self::Falling=>FALL_SIGN}}
}
pub(super) struct PreparedRoom{kind:RoomKind,data:VanillaData}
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
    let Some(parent)=path.parent()else{return Ok(None);};let room_mark=parent.join(WORLD_FILE);
    if matches!(room_mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(None);}
    let root=crate::launch_root::ordinary_end_root().ok_or("Cena Geral 61 exige a raiz descartável normal.")?;
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||["geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg"].into_iter().any(|k|parent.join(k).symlink_metadata().is_ok()){
        return Err("Raiz/cena Geral 61 inválida.".into());
    }
    let slug=parent.file_name().and_then(|s|s.to_str()).ok_or("Slug inválido")?;
    let Some(kind)=[RoomKind::Plants,RoomKind::Falling].into_iter().find(|k|
        slug==crate::shell::sanitize_world_name(k.name())&&marker(&room_mark,k.marker()))else{return Err("Marcador ou nome da cena Geral 61 inválido.".into());};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok(){return Err("Save fora da bancada Geral 61.".into());}
    Ok(Some(kind))
}
fn local_data(kind:RoomKind)->Result<VanillaData,String>{
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return Err("Cena Geral 61 requer os dados Java 1.21.1 locais.".into());}
    let candidates=super::slime_schedule_app::local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots());
    for path in candidates{
        let verified=match kind{
            RoomKind::Plants=>crate::vanilla_data::verify_local_creeper_plant_loot(&path),
            RoomKind::Falling=>crate::vanilla_data::verify_local_creeper_falling_loot(&path),
        };
        if verified.is_err(){continue;}
        let data=match kind{
            RoomKind::Plants=>crate::vanilla_data::load_native_plant_support_from_path(&path),
            RoomKind::Falling=>crate::vanilla_data::load_from_path(&path),
        };
        let Ok(data)=data else{continue;};
        let required:&[BlockId]=match kind{
            RoomKind::Plants=>&[STONE,DIRT,b::FLOWER,b::DANDELION,b::SAPLING,crate::betula::SAPLING,b::TALL_GRASS],
            RoomKind::Falling=>&[STONE,DIRT,SAND,GRAVEL],
        };
        if required.iter().all(|&id|data.block_loot(id).is_some()){return Ok(data);}
    }
    Err("Minecraft Java 1.21.1 local com catálogo de loot exato não encontrado. Nenhum arquivo foi modificado.".into())
}
fn validate_bodies(mobs:&[Mob])->Result<(),String>{
    if mobs.len()>1||mobs.iter().any(|m|m.id!=ID||!m.health.is_finite()||m.health<=0.||!crate::creeper_native_archive::confirmed(m)){
        return Err("Entidade fora da cena Geral 61.".into());
    }
    Ok(())
}
pub(super) fn prepare_open(path:&Path)->Result<Option<PreparedRoom>,String>{
    let Some(kind)=scoped_room(path)?else{return Ok(None);};
    let data=local_data(kind)?;
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=SEED||loaded.world.seed!=SEED||loaded.world.dimension!=Dimension::Overworld||loaded.world.native_clock.is_none()
        ||!loaded.world.farm_records().is_empty()||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival){return Err("Seed/relógio da cena inválido.".into());}
    validate_bodies(&loaded.village_mobs)?;
    Ok(Some(PreparedRoom{kind,data}))
}
impl App{
    pub(super) fn bind_general61_room(&mut self,room:PreparedRoom)->Result<(),String>{
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival{return Err("Estado inválido para bancada Geral 61.".into());}
        validate_bodies(&self.mobs)?;
        if let Some(m)=self.mobs.iter_mut().find(|m|m.id==ID){
            if !m.begin_native_creeper_room(1){return Err("Identidade do Creeper inválida.".into());}
        }
        if room.data.plant_support_catalog()!=(room.kind==RoomKind::Plants){return Err("Catálogo incompatível com a cena.".into());}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        let mut effects=TerminalEffects::new(TerrainRule::Change);
        effects.torch_support=true;effects.loot=Some((room.data,DropRule::Decay(Power::Ordinary)));
        self.creeper_tick_probe=Some(Probe::for_room(ID,effects));Ok(())
    }
}
fn place_falling_edges(w:&mut World)->Result<Vec<(IVec3,BlockId)>,String>{
    // Author an edge fixture for the real source plan at the controlled
    // replay's 30th game tick. User play is still free and uses actual RNG.
    let select=|world:&World|{
        let mut rng=SchedulerRandom::for_chunk(world.seed^ID,30,ChunkPos::new(0,0));
        cells::select(Power::Ordinary,[8.5,250.,8.5],|p|cells::actual_cell(world,p),||rng.unit())
    };
    let mut chosen:Vec<(IVec3,BlockId)>=Vec::new();
    for id in [SAND,GRAVEL,SAND,GRAVEL]{
        let mut found=None;
        'search:for y in 252..=254{for x in 6..=10{for z in 6..=10{
            let pos=IVec3::new(x,y,z);let grain=pos+IVec3::new(0,1,0);
            if w.get_block(pos)!=AIR||w.get_block(grain)!=AIR||chosen.iter().any(|(p,_)|p.x==x&&p.z==z){continue;}
            w.set_block_quiet(pos,DIRT);w.set_block_quiet(grain,id);
            let eligible=select(w).is_some_and(|plan|
                plan.nonempty().any(|(p,_)|*p==pos)&&!plan.cells.iter().any(|(p,_)|*p==grain)
                &&chosen.iter().all(|(base,_)|plan.nonempty().any(|(p,_)|p==base)
                    &&!plan.cells.iter().any(|(p,_)|*p==*base+IVec3::new(0,1,0))));
            if eligible{found=Some(pos);break 'search;}
            w.set_block_quiet(pos,AIR);w.set_block_quiet(grain,AIR);
        }}}
        if let Some(pos)=found{chosen.push((pos,id));}else if chosen.len()<2{return Err("Não foi possível montar as duas colunas do teste.".into());}
    }
    assert!(chosen.len()>=2);Ok(chosen)
}
fn stage_room(root:&Path,kind:RoomKind)->Result<(),String>{
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    let mut touched=std::collections::BTreeSet::new();
    for x in -12..=30{for z in -12..=28{
        touched.insert(ChunkPos::from_world(x,z));
        for y in 243..=255{
            let block=if y==244{BEDROCK}else if y==249{STONE}else{AIR};w.set_block_quiet(IVec3::new(x,y,z),block);
        }
        if x==-12||x==30||z==-12||z==28{for y in 250..=253{w.set_block_quiet(IVec3::new(x,y,z),OBSIDIAN);}}
    }}
    if kind==RoomKind::Plants{
        for x in 6..=10{for z in 6..=10{w.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
        for(x,z,id)in PLANTS{w.set_block_quiet(IVec3::new(x,250,z),id);}
    }else{
        let chosen=place_falling_edges(&mut w)?;println!("GENERAL61_FALL_FIXTURE columns={}",chosen.len());
    }
    for cp in touched{w.relight_chunk(cp);}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut body=Mob::new(MobKind::Creeper,BODY,ID);
    let mut rng=SchedulerRandom::for_chunk(SEED,12,ChunkPos::new(0,0));
    if !crate::creeper_finalize::apply(&mut body,&mut rng){return Err("Creeper stage recusado".into());}
    body.positive_ordinary_spawn();let mobs=[body];validate_bodies(&mobs)?;
    let village=crate::village::VillageState::default();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&village,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let items=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SHIELD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_FLINT_AND_STEEL,1));
    st.inventory.slots[2]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,8));st.inventory.selected=1;
    let player=PlayerSave::new(PLAYER,-std::f32::consts::FRAC_PI_2,0.,PLAYER,st);
    let entry=create_world_entry(&root.join("mundos"),kind.name(),SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes_extras(&w,Some(&player),&extras))?;
    write_new(&entry.dir.join(WORLD_FILE),kind.marker())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    validate_bodies(&loaded.village_mobs)?;assert_eq!(loaded.village_mobs.len(),1);
    Ok(())
}
pub fn prepare_general61_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    stage_room(root,RoomKind::Plants)?;stage_room(root,RoomKind::Falling)?;
    println!("GENERAL61_STAGE_OK worlds=2 signed=1 native_body=1 no_assets=1");Ok(())
}

pub fn general61_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if !marker(&root.join("qa-general61-open-proof.txt"),b"TECHCRAFT GENERAL61 DISPOSABLE PROCESS 1\n")
        ||!marker(&root.join(ROOT_FILE),ROOT_SIGN){return Err("disposable stage proof required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let plants=worlds.iter().find(|e|e.name==PLANT_NAME).ok_or("plants absent")?.clone();
    let falling=worlds.iter().find(|e|e.name==FALL_NAME).ok_or("falling absent")?.clone();
    let fixture=root.join("ci-authored-loot");let dir=fixture.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for(name,item,n)in [("stone","cobblestone",1),("dirt","dirt",1),("poppy","poppy",16),("dandelion","dandelion",16),
        ("oak_sapling","oak_sapling",16),("birch_sapling","birch_sapling",16),("short_grass","short_grass",16),("sand","sand",1),("gravel","gravel",1)]{
        std::fs::write(dir.join(format!("{name}.json")),table(item,n)).map_err(|e|e.to_string())?;
    }
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g61-audio.cfg"))));
    fn play(a:&mut App){
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();
    }
    let open_plants=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(plants.clone());assert_eq!(scoped_room(&plants.save_path)?,Some(RoomKind::Plants));
        a.load_save_with_phantom_scope(&plants.save_path,None,None,None,false)?;
        a.bind_general61_room(PreparedRoom{kind:RoomKind::Plants,data:crate::vanilla_data::load_native_plant_support_from_path(&fixture)?})?;
        play(&mut a);Ok(a)
    };
    let open_falling=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(falling.clone());assert_eq!(scoped_room(&falling.save_path)?,Some(RoomKind::Falling));
        a.load_save_with_phantom_scope(&falling.save_path,None,None,None,false)?;
        a.bind_general61_room(PreparedRoom{kind:RoomKind::Falling,data:crate::vanilla_data::load_from_path(&fixture)?})?;
        play(&mut a);Ok(a)
    };
    fn terminal(a:&mut App){
        a.player=Player::new(PLAYER);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
        a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
        a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
        for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
        for _ in 0..29{a.advance_native_world_clock(0.05);}
        assert!(a.mobs.iter().any(|m|m.id==ID));assert!(a.drops.is_empty());
        a.advance_native_world_clock(0.05);
    }
    let mut a=open_plants()?;
    assert!(a.load_save_from(&falling.save_path).is_err());assert!(a.creeper_tick_probe.as_ref().unwrap().room_active());
    terminal(&mut a);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("plant terminal refused")?;
    let removals=result.support.as_ref().unwrap();
    let indirect=removals.iter().filter(|r|r.kind==crate::creeper_torch_support::RemovalKind::LostSupport
        &&PLANTS.iter().any(|&(_,_,id)|id==r.block)).count();
    assert!(indirect>0,"no indirect plant: {removals:?}");
    for(x,z,id)in PLANTS{if a.world.get_block(IVec3::new(x,250,z))==id{assert_eq!(a.world.get_block(IVec3::new(x,249,z)),DIRT);}}
    let removed=result.destroyed.clone();let drops=a.drops.clone();assert!(result.blocked&&a.mobs.iter().all(|m|m.id!=ID));
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_plants()?;assert_eq!(a.drops,drops);for(p,_)in removed{assert_eq!(a.world.get_block(p),AIR);}drop(a);

    let mut a=open_falling()?;
    let mut grains=Vec::new();
    for x in 6..=10{for z in 6..=10{for y in 253..=255{let p=IVec3::new(x,y,z);let id=a.world.get_block(p);if matches!(id,SAND|GRAVEL){grains.push((p,id));}}}}
    assert!(grains.len()>=2);
    terminal(&mut a);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("falling terminal refused")?;
    assert_eq!(result.falling_scheduled.iter().copied().collect::<std::collections::HashSet<_>>(),
        grains.iter().map(|(p,_)|*p).collect());
    assert!(result.blocked&&a.mobs.iter().all(|m|m.id!=ID));
    for(p,id)in &grains{assert_eq!(a.world.get_block(*p),*id);assert_eq!(a.world.get_block(*p+IVec3::new(0,-1,0)),AIR);}
    assert!(a.drops.iter().all(|d|!matches!(d.stack.item,crate::item::ITEM_SAND|crate::item::ITEM_GRAVEL)));
    let drops=a.drops.clone();
    assert!(a.falling.saved_records(&a.world).unwrap().iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:2,paused:false,..})));
    a.tick_falling(0.05);for(p,id)in &grains{assert_eq!(a.world.get_block(*p),*id);}
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open_falling()?;assert_eq!(a.drops,drops);
    let rows=a.falling.saved_records(&a.world).unwrap();assert_eq!(rows.len(),grains.len());
    assert!(rows.iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:1,paused:false,..})));
    a.tick_falling(0.05);assert_eq!(a.falling.active().len(),grains.len());
    for(p,_)in &grains{assert_eq!(a.world.get_block(*p),AIR);}
    let rows=a.falling.saved_records(&a.world).unwrap();assert!(rows.iter().all(|r|matches!(r,FallRecord::Flying{paused:false,..})));
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open_falling()?;
    assert_eq!(a.falling.saved_records(&a.world).unwrap(),rows);
    for _ in 0..120{a.tick_falling(0.05);}
    assert!(a.falling.saved_records(&a.world).unwrap().is_empty());
    assert_eq!(a.drops,drops);
    for(p,id)in &grains{assert_eq!((245..=255).filter(|y|a.world.get_block(IVec3::new(p.x,*y,p.z))==*id).count(),1);}
    println!("GENERAL61_OPEN_OK worlds=2 actual_input=1 indirect_plants={indirect} falling_columns={} pending_cold=1 flying_cold=1 settled_once=1 missing_local_refusal=1",grains.len());
    Ok(())
}
