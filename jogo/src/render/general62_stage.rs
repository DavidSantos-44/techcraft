//! Two new isolated scenes: native water wake and selected Armadillo
//! threat family. No ordinary scope or new saved marker inside bodies.
use super::*;
use std::io::Write;
use crate::{block::{self as b,AIR,DIRT,OBSIDIAN,GRASS,GLASS,WATER},
    creeper_game_block_commit::TerrainRule,creeper_game_effect::Power,creeper_game_loot::DropRule,
    native_world_clock::{self,Clock},slime_population::EngineOccupation,
    slime_spawn::{SchedulerRandom,NaturalDraws},vanilla_data::VanillaData,
    shell::create_world_entry,save::{PlayerSave,SaveExtras,VillageSave}};
use super::{creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};
const ROOT_FILE:&str="geral62-bancada.cfg";
const WORLD_FILE:&str="geral62-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GENERAL62 DISPOSABLE ROOT 1\n";
const BANK_SIGN:&[u8]=b"TECHCRAFT GENERAL62 BANK 1\n";
const ARM_SIGN:&[u8]=b"TECHCRAFT GENERAL62 ARMADILLO 1\n";
const BANK_NAME:&str="Creeper - margem de agua";
const ARM_NAME:&str="Tatu - ameacas e trela";
const BANK:IVec3=IVec3::new(9,250,8);
const SPRING:IVec3=IVec3::new(10,250,8);
const PLAYER:Vec3=Vec3::new(6.5,250.,8.5);
const BODY:Vec3=Vec3::new(8.5,250.,8.5);
const ARM:Vec3=Vec3::new(8.5,250.,8.5);
const HUSK:Vec3=Vec3::new(12.5,250.,8.5);
const ARM_ID:u64=901;const HUSK_ID:u64=903;const SOURCE_ID:u64=931;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RoomKind{Bank,Arm}
impl RoomKind{
    fn name(self)->&'static str{match self{Self::Bank=>BANK_NAME,Self::Arm=>ARM_NAME}}
    fn marker(self)->&'static [u8]{match self{Self::Bank=>BANK_SIGN,Self::Arm=>ARM_SIGN}}
    fn seed(self)->u64{match self{Self::Bank=>201,Self::Arm=>202}}
}
pub(super) enum PreparedRoom{Bank(VanillaData),Arm}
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
    let Some(parent)=path.parent()else{return Ok(None);};let mark=parent.join(WORLD_FILE);
    if matches!(mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(None);}
    let root=crate::launch_root::ordinary_end_root().ok_or("Cena Geral 62 exige a raiz descartável normal.")?;
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||["geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg"].into_iter().any(|s|parent.join(s).symlink_metadata().is_ok()){
        return Err("Raiz/cena Geral 62 inválida.".into());
    }
    let slug=parent.file_name().and_then(|s|s.to_str()).ok_or("Slug inválido")?;
    let Some(kind)=[RoomKind::Bank,RoomKind::Arm].into_iter().find(|k|
        slug==crate::shell::sanitize_world_name(k.name())&&marker(&mark,k.marker()))else{return Err("Marcador ou nome Geral 62 inválido.".into());};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok(){return Err("Save fora da bancada Geral 62.".into());}
    Ok(Some(kind))
}
fn local_bank()->Result<VanillaData,String>{
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|s|s.eq_ignore_ascii_case("off")){return Err("Margem requer dados Java 1.21.1 locais.".into());}
    for path in super::slime_schedule_app::local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots()){
        if crate::vanilla_data::verify_local_creeper_water_bank_loot(&path).is_err(){continue;}
        if let Ok(data)=crate::vanilla_data::load_from_path(&path){
            if data.block_loot(DIRT).is_some()&&!data.plant_support_catalog(){return Ok(data);}
        }
    }
    Err("Minecraft Java 1.21.1 local com loot de terra exato não encontrado. Arquivo mantido.".into())
}
fn validate_bodies(kind:RoomKind,mobs:&[Mob])->Result<(),String>{
    let mut ids=std::collections::BTreeSet::new();
    for m in mobs{
        if !ids.insert(m.id)||!m.health.is_finite()||m.health<=0.{return Err("Identidade ou vida inválida.".into());}
        let valid=match kind{
            RoomKind::Bank=>m.id==SOURCE_ID&&crate::creeper_native_archive::confirmed(m),
            RoomKind::Arm=>matches!((m.id,m.kind),(ARM_ID,MobKind::Armadillo)|(HUSK_ID,MobKind::Husk))&&m.eco_id.is_none(),
        };
        if !valid{return Err("Entidade fora da cena Geral 62.".into());}
    }
    Ok(())
}
pub(super) fn prepare_open(path:&Path)->Result<Option<PreparedRoom>,String>{
    let Some(kind)=scoped_room(path)?else{return Ok(None);};
    let data=match kind{RoomKind::Bank=>PreparedRoom::Bank(local_bank()?),RoomKind::Arm=>PreparedRoom::Arm};
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=kind.seed()||loaded.world.seed!=kind.seed()||loaded.world.dimension!=Dimension::Overworld
        ||loaded.world.native_clock.is_none()||!loaded.world.farm_records().is_empty()
        ||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival){return Err("Seed/relógio Geral 62 inválido.".into());}
    let mut bodies=loaded.village_mobs.clone();
    if !crate::armadillo::restore(&mut bodies,loaded.world.armadillo_records(),0)
        ||!crate::husk::restore(&mut bodies,loaded.world.husk_records()){return Err("Arquivo de entidades inválido.".into());}
    validate_bodies(kind,&bodies)?;
    Ok(Some(data))
}
impl App{
    pub(super) fn bind_general62_room(&mut self,room:PreparedRoom)->Result<(),String>{
        let kind=match &room{PreparedRoom::Bank(_)=>RoomKind::Bank,PreparedRoom::Arm=>RoomKind::Arm};
        if self.base_seed!=kind.seed()||self.world.seed!=kind.seed()||self.world.dimension!=Dimension::Overworld
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival{return Err("Estado Geral 62 inválido.".into());}
        validate_bodies(kind,&self.mobs)?;
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        match room{
            PreparedRoom::Bank(data)=>{
                if let Some(m)=self.mobs.iter_mut().find(|m|m.id==SOURCE_ID){
                    if !m.begin_native_creeper_room(1){return Err("Identidade Creeper inválida.".into());}
                }
                let mut effects=TerminalEffects::new(TerrainRule::Change);effects.torch_support=true;
                effects.loot=Some((data,DropRule::Decay(Power::Ordinary)));
                self.creeper_tick_probe=Some(Probe::for_room(SOURCE_ID,effects));
            }
            PreparedRoom::Arm=>{
                if let Some(m)=self.mobs.iter_mut().find(|m|m.id==ARM_ID){
                    if !m.select_armadillo_source_threat_qa(){return Err("Identidade tatu inválida.".into());}
                }
            }
        }
        Ok(())
    }
}
fn stage_room(root:&Path,kind:RoomKind)->Result<(),String>{
    let seed=kind.seed();let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    let mut touched=std::collections::BTreeSet::new();
    for x in -10..=28{for z in -10..=26{
        touched.insert(ChunkPos::from_world(x,z));
        for y in 244..=255{
            w.set_block_quiet(IVec3::new(x,y,z),if y==249{if kind==RoomKind::Bank{OBSIDIAN}else{GRASS}}else{AIR});
        }
        if x==-10||x==28||z==-10||z==26{for y in 250..=253{w.set_block_quiet(IVec3::new(x,y,z),OBSIDIAN);}}
    }}
    let mut bodies=Vec::new();
    let items=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    let (p,yaw,pitch)=match kind{
        RoomKind::Bank=>{
            for q in [IVec3::new(11,250,8),IVec3::new(10,250,7),IVec3::new(10,250,9)]{w.set_block_quiet(q,OBSIDIAN);}
            w.set_block_quiet(BANK,DIRT);w.set_block_quiet(SPRING,WATER);
            let mut m=Mob::new(MobKind::Creeper,BODY,SOURCE_ID);
            let mut rng=SchedulerRandom::for_chunk(seed,12,ChunkPos::new(0,0));
            if !crate::creeper_finalize::apply(&mut m,&mut rng){return Err("Creeper stage recusado.".into());}
            m.positive_ordinary_spawn();bodies.push(m);
            st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SHIELD,1));
            st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_FLINT_AND_STEEL,1));
            st.inventory.slots[2]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,8));st.inventory.selected=1;
            (PLAYER,-std::f32::consts::FRAC_PI_2,0.)
        }
        RoomKind::Arm=>{
            // Transparent enclosure keeps the example threat contained.
            // Existing threat range is unchanged; no new visual-LOS claim.
            for x in 11..=14{for z in 7..=10{if x==11||x==14||z==7||z==10{
                for y in 250..=252{w.set_block_quiet(IVec3::new(x,y,z),GLASS);}
            }}}
            let arm=Mob::new(MobKind::Armadillo,ARM,ARM_ID);let husk=Mob::new(MobKind::Husk,HUSK,HUSK_ID);
            validate_bodies(kind,&[arm,husk])?;
            if !w.set_armadillo_records(&crate::armadillo::snapshot(&[arm],0))||
                !w.set_husk_records(&crate::husk::snapshot(&[husk])){return Err("Arquivo de tatu/husk recusado.".into());}
            st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_LEAD,1));
            st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_SPIDER_EYE,2));
            (ARM+Vec3::new(0.,0.,2.5),0.,-0.47)
        }
    };
    for cp in touched{w.relight_chunk(cp);}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let village=crate::village::VillageState::default();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&village,mobs:&bodies}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let player=PlayerSave::new(p,yaw,pitch,p,st);
    let entry=create_world_entry(&root.join("mundos"),kind.name(),seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes_extras(&w,Some(&player),&extras))?;
    write_new(&entry.dir.join(WORLD_FILE),kind.marker())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    let mut restored=loaded.village_mobs;
    assert!(crate::armadillo::restore(&mut restored,loaded.world.armadillo_records(),0));
    assert!(crate::husk::restore(&mut restored,loaded.world.husk_records()));
    validate_bodies(kind,&restored)?;assert_eq!(restored.len(),if kind==RoomKind::Bank{1}else{2});
    Ok(())
}
pub fn prepare_general62_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    stage_room(root,RoomKind::Bank)?;stage_room(root,RoomKind::Arm)?;
    println!("GENERAL62_STAGE_OK worlds=2 signed=1 water_bank=1 armadillo=1 husk=1 no_assets=1");Ok(())
}

pub fn general62_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-general62-open-proof.txt"),b"TECHCRAFT GENERAL62 DISPOSABLE PROCESS 1\n")
        ||!marker(&root.join(ROOT_FILE),ROOT_SIGN){return Err("disposable stage proof required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let bank=worlds.iter().find(|e|e.name==BANK_NAME).ok_or("bank absent")?.clone();
    let arm=worlds.iter().find(|e|e.name==ARM_NAME).ok_or("arm absent")?.clone();
    let fixture=root.join("ci-bank-proof");let dir=fixture.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("dirt.json"),r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:dirt"}]}]}"#).map_err(|e|e.to_string())?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g62-audio.cfg"))));
    fn play(a:&mut App){
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();
    }
    let open_bank=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(bank.clone());assert_eq!(scoped_room(&bank.save_path)?,Some(RoomKind::Bank));
        a.load_save_with_phantom_scope(&bank.save_path,None,None,None,false)?;
        a.bind_general62_room(PreparedRoom::Bank(crate::vanilla_data::load_from_path(&fixture)?))?;
        play(&mut a);Ok(a)
    };
    let open_arm=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(arm.clone());a.load_save_from(&arm.save_path)?;play(&mut a);Ok(a)
    };
    let idx=|a:&App|a.mobs.iter().position(|m|m.id==ARM_ID).unwrap();
    let aim=|a:&mut App|{
        let p=a.mobs[idx(a)].pos;a.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        a.player.on_ground=true;
    };
    let mut a=open_arm()?;
    let before=std::fs::read(&bank.save_path).map_err(|e|e.to_string())?;
    assert!(a.load_save_from(&bank.save_path).is_err());
    assert_eq!(std::fs::read(&bank.save_path).unwrap(),before);
    assert!(a.mobs[idx(&a)].armadillo_source_threat_selected());
    assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Husk&&m.id==HUSK_ID).count(),1);
    aim(&mut a);a.update(0.05);assert!(a.mobs[idx(&a)].armadillo_rolled());
    aim(&mut a);a.survival.inventory.selected=0;a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_LEAD),0);
    assert_eq!(a.mobs[idx(&a)].leash,Some(crate::vela_corda::LeashAnchor::Player));
    a.update(0.05);assert!(!a.mobs[idx(&a)].armadillo_rolled());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open_arm()?;
    assert!(a.mobs[idx(&a)].armadillo_source_threat_selected());
    assert_eq!(a.mobs.iter().filter(|m|m.id==ARM_ID).count(),1);
    assert_eq!(a.mobs.iter().filter(|m|m.id==HUSK_ID&&m.kind==MobKind::Husk).count(),1);
    assert_eq!(a.mobs[idx(&a)].leash,Some(crate::vela_corda::LeashAnchor::Player));
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_LEAD),0);
    aim(&mut a);a.update(0.05);assert!(!a.mobs[idx(&a)].armadillo_rolled());
    aim(&mut a);a.survival.inventory.selected=8;a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_LEAD),1);assert!(a.mobs[idx(&a)].leash.is_none());
    a.update(0.05);assert!(a.mobs[idx(&a)].armadillo_rolled());drop(a);

    let mut a=open_bank()?;
    a.fluids=FluidSystem::new();
    assert_eq!(a.world.get_block(BANK),DIRT);assert_eq!(a.world.get_block(SPRING),WATER);
    a.player=Player::new(PLAYER);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.survival.inventory.selected=1;a.use_right(true);
    assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert!(a.mobs.iter().any(|m|m.id==SOURCE_ID));assert!(a.drops.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("bank terminal refused")?;
    assert_eq!(result.destroyed,vec![(BANK,DIRT)]);assert!(result.blocked&&result.falling_scheduled.is_empty());
    assert_eq!(a.world.get_block(BANK),AIR);assert_eq!(a.world.get_block(SPRING),WATER);
    assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_DIRT);
    a.mouse_right=false;a.player=Player::new(Vec3::new(4.5,250.,11.5));a.player.on_ground=true;
    a.keys.clear();
    for _ in 0..5{a.update(0.05);assert_eq!(a.world.get_block(BANK),AIR);}
    let mut fill=None;
    for n in 6..=25{a.update(0.05);if b::is_water(a.world.get_block(BANK)){fill=Some(n);break;}}
    let fill=fill.ok_or("stage native water wake absent")?;
    assert_eq!(a.world.get_block(SPRING),WATER);assert_eq!(a.drops.len(),1);
    let drops=a.drops.clone();let grade=a.world.get_block(BANK);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_bank()?;
    assert_eq!(a.drops,drops);assert_eq!(a.world.get_block(BANK),grade);assert_eq!(a.world.get_block(SPRING),WATER);
    assert!(a.mobs.iter().all(|m|m.id!=SOURCE_ID));
    println!("GENERAL62_OPEN_OK worlds=2 actual_lead=1 cold_armadillo=1 cold_husk=1 signed_rebind=1 detach_once=1 bank_fill_tick={fill} bank_cold=1 source_preserved=1 missing_catalog_refused=1");
    Ok(())
}
