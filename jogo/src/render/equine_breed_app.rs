//! Actual selected native horse/donkey breeding and mule sterility.
use super::*;
use crate::{equine_cargo::Species,horse::{HorseRecord,HorseFleet},horse_breeding::{Archive,Attributes,Life,Phenotype,Record},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const NAME:&str="Equinos - burro mula e cruzamento";const SEED:u64=954;
const ROOT:&str="equine-breed-bancada.cfg";const SCENE:&str="equine-breed-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT EQUINE BREED DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT EQUINE BREED ROOM 1\n";
const FIRST:u32=954101;const LAST:u32=954106;
const P:[Vec3;6]=[Vec3::new(6.5,220.,8.5),Vec3::new(8.5,220.,8.5),Vec3::new(16.5,220.,8.5),Vec3::new(18.5,220.,8.5),Vec3::new(26.5,220.,8.5),Vec3::new(28.5,220.,8.5)];
fn plain(p:&Path,dir:bool)->bool{p.symlink_metadata().is_ok_and(|m|if dir{m.file_type().is_dir()}else{m.file_type().is_file()})}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn put(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into())}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
#[cfg(feature="qa-equine-visual")]
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn claims(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !signed(path){return Err("Cruzamento equino fora da bancada assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let w=&g.world;
    if g.base_seed!=SEED||w.seed!=SEED||g.dimension!=Dimension::Overworld||w.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!g.village_mobs.is_empty()||!w.farm_records().is_empty()
        ||w.horse_records().len()<6||w.horse_records().len()>8||w.horse_records().iter().any(|b|b.id<FIRST||b.id>LAST+2)
        ||w.horse_records().iter().filter(|b|b.health>0.&&b.id!=FIRST+3).any(|b|!w.equine_archive().iter().any(|r|r.id==b.id))
        ||w.equine_archive().iter().any(|r|r.id==FIRST+3||!matches!(r.species,Species::Donkey|Species::Mule))
        ||g.others.iter().any(|d|!d.world.horse_records().is_empty()||!d.world.equine_archive().is_empty()){
        return Err("Estado de cruzamento incompatível".into())
    }
    Ok(true)
}
pub fn prepare_equine_breed_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(1,0),2);
    for x in 0..40{for z in 0..20{for y in 219..225{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(1,0));
    let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage".into())}
    #[cfg(feature="qa-slime-occupation-native")] {w.engine_occupation=crate::slime_population::EngineOccupation::new(clock);}
    let rows:Vec<_>=P.iter().enumerate().map(|(i,pos)|HorseRecord{id:FIRST+i as u32,pos:*pos,yaw:0.,temper:100,tamed:true,saddled:false,health:24.,armor:None}).collect();
    let mut fleet=HorseFleet::new(SEED);
    let life=Archive{records:rows.iter().map(|b|Record{id:b.id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:24.,jump_strength:0.5,movement_speed:0.17499999701976776}}).collect(),phase:0.};
    if !fleet.restore(&rows)||!fleet.restore_native(Some(life)){return Err("corpos iniciais inválidos".into())}
    for(i,sp)in[(0,Species::Donkey),(1,Species::Donkey),(2,Species::Donkey),(4,Species::Mule),(5,Species::Mule)]{fleet.bind_equine(FIRST+i,sp).map_err(|e|format!("{e:?}"))?;}
    let reg=crate::item::ItemRegistry::new();
    if !w.replace_equine_fleet_archives(fleet.records(),fleet.native_archive(),&fleet.equine_archive(&reg).map_err(|e|format!("{e:?}"))?,&reg){return Err("arquivo inválido".into())}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_GOLDEN_CARROT,12));
    let feet=P[0]+Vec3::new(0.,0.,2.5);let d=P[0]+Vec3::new(0.,0.75,0.)-(feet+Vec3::new(0.,1.62,0.));
    let p=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&p),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("EQUINE_BREED_STAGE_OK worlds=1 adults=6 donkey_pair=1 cross_pair=1 sterile_pair=1");Ok(())
}
pub fn equine_breed_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-equine-breed-proof.txt"),b"TECHCRAFT EQUINE BREED DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-breed-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open()?;assert_eq!(a.horses.records().len(),6);assert!(a.horses.equine_stage_active());
    for (i,p) in P.into_iter().enumerate(){
        a.player.pos=p+Vec3::new(0.,0.,2.5);a.player.on_ground=true;
        let d=p+Vec3::new(0.,0.75,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(FIRST+i as u32));
        a.use_right(true);
    }
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),6);
    assert!((FIRST..=LAST).all(|id|a.horses.native_record(id).unwrap().life.love==600));
    for _ in 0..59{assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.records().len(),6);}
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert_eq!(a.horses.records().len(),6);
    a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.records().len(),8);
    let donkey=a.horses.equine(LAST+1).ok_or("filhote burro ausente")?;assert_eq!(donkey.species(),Species::Donkey);assert!(donkey.slots().is_none());
    let mule=a.horses.equine(LAST+2).ok_or("filhote mula ausente")?;assert_eq!(mule.species(),Species::Mule);assert!(mule.slots().is_none());
    for id in [LAST+1,LAST+2]{assert_eq!(a.horses.native_record(id).unwrap().life,Life::baby());}
    assert_eq!(a.horses.native_record(LAST).unwrap().life.love,540);
    let xp=a.survival.experience.total+a.orbs.iter().map(|o|o.amount).sum::<u32>();assert!((2..=14).contains(&xp));
    let archive=a.horses.equine_archive(&a.items).unwrap();let life=a.horses.native_archive();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.horses.equine_archive(&a.items).unwrap(),archive);assert_eq!(a.horses.native_archive(),life);
    for _ in 0..80{assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.records().len(),8);}
    assert_eq!(a.survival.experience.total+a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp);
    println!("EQUINE_BREED_APP_OK actual_six_feeds=1 donkey_child=1 mule_child=1 sterile_pair=1 paused=1 cold_EQC1=1 no_duplicate=1 xp={xp}");Ok(())
}
