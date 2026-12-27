//! Signed actual donkey/mule riding controls with source passenger height.
use super::*;
use crate::{equine_cargo::Species,horse::{HorseFleet,HorseRecord},horse_breeding::{Archive,Attributes,Life,Phenotype,Record},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const NAME:&str="Burro e mula - montaria e passagem baixa";const SEED:u64=955;
const ROOT:&str="equine-ride-bancada.cfg";const SCENE:&str="equine-ride-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT EQUINE RIDE DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT EQUINE RIDE ROOM 1\n";
const D:u32=955101;const M:u32=955103;
const PA:Vec3=Vec3::new(8.5,220.,18.5);const PB:Vec3=Vec3::new(15.5,220.,18.5);
fn plain(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn put(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into())}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
pub(super) fn claims(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","donkey-natural-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
#[cfg(feature="qa-equine-visual")]
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !signed(path){return Err("Montaria equina fora da bancada assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let w=&g.world;
    if g.base_seed!=SEED||w.seed!=SEED||g.dimension!=Dimension::Overworld||w.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!g.village_mobs.is_empty()||!w.farm_records().is_empty()||w.horse_records().len()!=2
        ||w.horse_records().iter().any(|b|!matches!(b.id,D|M))
        ||w.horse_records().iter().filter(|b|b.health>0.).any(|b|!w.equine_archive().iter().any(|v|v.id==b.id))
        ||w.equine_archive().iter().any(|v|!matches!((v.id,v.species),(D,Species::Donkey)|(M,Species::Mule)))
        ||g.others.iter().any(|d|!d.world.horse_records().is_empty()||!d.world.equine_archive().is_empty()){
        return Err("Estado incompatível com a bancada de montaria".into())
    }
    Ok(true)
}
pub fn prepare_equine_ride_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..227{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    for x in 6..=10{for z in 2..=20{w.set_block_quiet(IVec3::new(x,223,z),crate::block::STONE);}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into())}
    #[cfg(feature="qa-slime-occupation-native")] {w.engine_occupation=crate::slime_population::EngineOccupation::new(clock);}
    let reg=crate::item::ItemRegistry::new();let mut fleet=HorseFleet::new(SEED);
    let body=|id,pos|HorseRecord{id,pos,yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let row=|id,jump_strength,movement_speed|Record{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength,movement_speed}};
    if !fleet.restore(&[body(D,PA),body(M,PB)])||!fleet.restore_native(Some(Archive{records:vec![row(D,0.5,0.17499999701976776),row(M,0.7,0.24)],phase:0.})){return Err("corpos inválidos".into())}
    fleet.bind_equine(D,Species::Donkey).map_err(|e|format!("{e:?}"))?;fleet.bind_equine(M,Species::Mule).map_err(|e|format!("{e:?}"))?;
    if !w.replace_equine_fleet_archives(fleet.records(),fleet.native_archive(),&fleet.equine_archive(&reg).map_err(|e|format!("{e:?}"))?,&reg){return Err("arquivo inválido".into())}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_SADDLE,1));st.inventory.slots[1]=st.inventory.slots[0];
    let feet=PA+Vec3::new(0.,0.,2.5);let d=PA+Vec3::new(0.,0.75,0.)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("EQUINE_RIDE_STAGE_OK worlds=1 two_adults=1 low_ceiling=1");Ok(())
}
pub fn equine_ride_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-equine-ride-proof.txt"),b"TECHCRAFT EQUINE RIDE DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-ride-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)};
    let aim=|a:&mut App,p:Vec3|{a.player.pos=p+Vec3::new(0.,0.,2.5);a.player.on_ground=true;
        let d=p+Vec3::new(0.,0.75,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let mut a=open()?;assert_eq!(a.horses.records().len(),2);
    aim(&mut a,PA);a.survival.inventory.set_selected(0);assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(D));a.use_right(true);
    assert!(a.survival.inventory.slots[0].is_none());a.survival.inventory.set_selected(8);a.use_right(true);
    assert_eq!(a.horses.ridden(),Some(D));assert!((a.horses.rider_position().unwrap().y-221.1125).abs()<1e-5);
    a.keys.insert(KeyCode::KeyW);
    for _ in 0..20{assert!(a.update_world_if_playing(0.05));}
    a.keys.remove(&KeyCode::KeyW);
    let d=a.horses.records().iter().find(|h|h.id==D).unwrap().pos;
    assert!(d.z<PA.z-3.);assert!((d.y-PA.y).abs()<0.02);assert_eq!(a.player.pos,a.horses.rider_position().unwrap());
    a.keys.insert(KeyCode::ControlLeft);assert!(a.update_world_if_playing(0.05));a.keys.remove(&KeyCode::ControlLeft);assert!(a.horses.ridden().is_none());
    aim(&mut a,PB);a.survival.inventory.set_selected(1);a.use_right(true);assert!(a.survival.inventory.slots[1].is_none());
    a.survival.inventory.set_selected(8);a.use_right(true);assert_eq!(a.horses.ridden(),Some(M));assert!((a.horses.rider_position().unwrap().y-221.2125).abs()<1e-5);
    a.keys.insert(KeyCode::Space);for _ in 0..10{assert!(a.update_world_if_playing(0.05));}a.keys.remove(&KeyCode::Space);
    let mut peak=PB.y;
    for _ in 0..45{assert!(a.update_world_if_playing(0.05));peak=peak.max(a.horses.records().iter().find(|h|h.id==M).unwrap().pos.y);}
    assert!(peak>PB.y+1.0,"mule jump peak {peak}");
    a.keys.insert(KeyCode::ControlLeft);assert!(a.update_world_if_playing(0.05));a.keys.remove(&KeyCode::ControlLeft);assert!(a.horses.ridden().is_none());
    let bodies=a.horses.records().to_vec();let life=a.horses.native_archive();let kinds=a.horses.equine_archive(&a.items).unwrap();
    assert!(bodies.iter().all(|b|b.saddled));assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open()?;assert_eq!(a.horses.records(),&bodies);assert_eq!(a.horses.native_archive(),life);assert_eq!(a.horses.equine_archive(&a.items).unwrap(),kinds);
    println!("EQUINE_RIDE_APP_OK actual_saddle_debit=2 source_seats=2 donkey_low_passage=1 native_mule_jump=1 dismount=2 cold_EQC1=1");Ok(())
}
