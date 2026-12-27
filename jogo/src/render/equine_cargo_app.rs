//! Signed selected equine cargo session. Uses the ordinary HorseFleet,
//! player inventory and save path, but never enables the new variants
//! in an existing personal world.
use super::*;
use crate::{save::PlayerSave,shell::create_world_entry};
use crate::{equine_cargo::Species,horse::{HorseFleet,HorseRecord},horse_breeding::{Archive,Attributes,Life,Phenotype,Record}};
use std::io::Write;
const NAME:&str="Burro e mula - bau e inventario";const SEED:u64=953;
const ROOT:&str="equine-cargo-bancada.cfg";const SCENE:&str="equine-cargo-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT EQUINE CARGO DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT EQUINE CARGO ROOM 1\n";
const DONKEY:u32=953101;const MULE:u32=953103;
const PA:Vec3=Vec3::new(8.5,220.,8.5);const PB:Vec3=Vec3::new(8.5,220.,13.5);
fn plain(p:&Path,dir:bool)->bool{p.symlink_metadata().is_ok_and(|m|if dir{m.file_type().is_dir()}else{m.file_type().is_file()})}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn put(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into())}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
#[cfg(feature="qa-equine-visual")]
pub(super) fn visual_root_authenticated()->bool{
    #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-skeleton-trap-app")] if super::skeleton_trap_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-equine-breed-app")] if super::equine_breed_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-donkey-natural-app")] if super::donkey_natural_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-equine-ride-app")] if super::equine_ride_app::visual_root_authenticated(){return true;}
    crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))
}
fn signed_cargo(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg","equine-breed-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn signed(path:&Path)->bool{
    #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::claims(path){return equine_egg_app::signed(path);}
    #[cfg(feature="qa-skeleton-trap-app")] if super::skeleton_trap_app::claims(path){return super::skeleton_trap_app::signed(path);}
    #[cfg(feature="qa-equine-breed-app")] if super::equine_breed_app::signed(path){return true;}
    #[cfg(feature="qa-donkey-natural-app")] if super::donkey_natural_app::signed(path){return true;}
    #[cfg(feature="qa-equine-ride-app")] if super::equine_ride_app::signed(path){return true;}
    signed_cargo(path)
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::claims(path){return equine_egg_app::prepare_open(path);}
    #[cfg(feature="qa-skeleton-trap-app")] if super::skeleton_trap_app::claims(path){return super::skeleton_trap_app::prepare_open(path);}
    #[cfg(feature="qa-equine-breed-app")] if super::equine_breed_app::claims(path){return super::equine_breed_app::prepare_open(path);}
    #[cfg(feature="qa-donkey-natural-app")] if super::donkey_natural_app::claims(path){return super::donkey_natural_app::prepare_open(path);}
    #[cfg(feature="qa-equine-ride-app")] if super::equine_ride_app::claims(path){return super::equine_ride_app::prepare_open(path);}

    let claimed=path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::equine_cargo_header(path);
    if !claimed{return Ok(false)}
    if !signed_cargo(path){return Err("EQC1 fora da bancada descartável assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|format!("EQC1: {e}"))?;
    let w=&g.world;
    if g.base_seed!=SEED||w.seed!=SEED||g.dimension!=Dimension::Overworld||w.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!g.village_mobs.is_empty()||!w.farm_records().is_empty()
        ||w.horse_records().len()!=2||w.horse_records().iter().any(|b|!matches!(b.id,DONKEY|MULE))
        ||w.horse_records().iter().filter(|b|b.health>0.).any(|b|!w.equine_archive().iter().any(|v|v.id==b.id))
        ||w.equine_archive().iter().any(|v|!matches!((v.id,v.species),(DONKEY,Species::Donkey)|(MULE,Species::Mule)))
        ||g.others.iter().any(|d|!d.world.equine_archive().is_empty()||!d.world.horse_records().is_empty()){
        return Err("Estado do baú de equino incompatível com a bancada".into())
    }
    Ok(true)
}
pub fn prepare_equine_cargo_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..225{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into())}
    #[cfg(feature="qa-slime-occupation-native")] {w.engine_occupation=crate::slime_population::EngineOccupation::new(clock);}
    let body=|id,pos|HorseRecord{id,pos,yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let mut fleet=HorseFleet::new(SEED);
    let row=|id|Record{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.17499999701976776}};
    if !fleet.restore(&[body(DONKEY,PA),body(MULE,PB)])||!fleet.restore_native(Some(Archive{records:vec![row(DONKEY),row(MULE)],phase:0.})){return Err("corpos inválidos".into())}
    fleet.bind_equine(DONKEY,Species::Donkey).map_err(|e|format!("{e:?}"))?;
    fleet.bind_equine(MULE,Species::Mule).map_err(|e|format!("{e:?}"))?;
    let reg=crate::item::ItemRegistry::new();let variants=fleet.equine_archive(&reg).map_err(|e|format!("{e:?}"))?;
    if !w.replace_equine_fleet_archives(fleet.records(),fleet.native_archive(),&variants,&reg){return Err("arquivo de equinos inválido".into())}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_CHEST,2));
    st.inventory.slots[1]=Some(ItemStack::new(&reg,crate::item::ITEM_DIAMOND,13));
    let mut tool=ItemStack::new(&reg,crate::item::ITEM_IRON_PICKAXE,1);tool.durability=Some(11);tool.name=crate::item::ItemName::new("Carga");
    st.inventory.slots[2]=Some(tool);
    st.inventory.slots[3]=Some(ItemStack::new(&reg,crate::item::ITEM_SADDLE,1));
    st.inventory.slots[4]=Some(ItemStack::new(&reg,crate::item::ITEM_DIAMOND_SWORD,1));
    let feet=PA+Vec3::new(-3.,0.,0.);let d=PA+Vec3::new(0.,0.75,0.)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("EQUINE_CARGO_STAGE_OK worlds=1 native_bodies=2 cargo_initially_absent=1");Ok(())
}
pub fn equine_cargo_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-equine-cargo-proof.txt"),b"TECHCRAFT EQUINE CARGO DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-cargo-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let aim=|a:&mut App,p:Vec3|{
        a.player.pos=p+Vec3::new(-3.,0.,0.);a.player.on_ground=true;
        let d=p+Vec3::new(0.,0.75,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    let click=|a:&mut App,t:(f32,f32,f32,f32),right|{a.mouse_ndc=((t.0+t.2)*0.5,(t.1+t.3)*0.5);a.ui_click(right);};
    let mut a=open()?;assert!(a.horses.equine_stage_active());assert_eq!(a.horses.records().len(),2);
    aim(&mut a,PA);a.survival.inventory.set_selected(0);
    assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(DONKEY));
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_CHEST),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_CHEST),1);
    a.keys.insert(KeyCode::ControlLeft);a.use_right(true);a.keys.remove(&KeyCode::ControlLeft);
    assert_eq!(a.horse_equipment_open,Some(DONKEY));assert!(!a.horse_equipment_vertices().is_empty());
    let layout=crate::hud::equine_equipment_layout(1280,720,true);assert_eq!(layout.chest_len,16);
    a.keys.insert(KeyCode::ShiftLeft);click(&mut a,layout.inventory[1],false);a.keys.remove(&KeyCode::ShiftLeft);
    assert!(a.survival.inventory.slots[1].is_none());
    assert_eq!(a.horses.equine(DONKEY).unwrap().slots().unwrap()[0].unwrap().count,13);
    let tool=a.survival.inventory.slots[2].unwrap();click(&mut a,layout.inventory[2],false);assert_eq!(a.cursor_stack,Some(tool));
    click(&mut a,layout.chest[15],false);assert!(a.cursor_stack.is_none());assert_eq!(a.horses.equine(DONKEY).unwrap().slots().unwrap()[14],Some(tool));
    a.keys.insert(KeyCode::ShiftLeft);click(&mut a,layout.chest[1],false);assert_eq!(a.survival.inventory.slots[8].unwrap().count,13);
    click(&mut a,layout.inventory[8],false);a.keys.remove(&KeyCode::ShiftLeft);
    assert!(a.survival.inventory.slots[8].is_none());assert_eq!(a.horses.equine(DONKEY).unwrap().slots().unwrap()[0].unwrap().count,13);
    assert!(a.close_ui_key(KeyCode::Escape));aim(&mut a,PB);a.survival.inventory.set_selected(0);a.use_right(true);
    assert!(a.survival.inventory.slots[0].is_none());assert!(a.horses.equine(MULE).unwrap().slots().is_some());
    let expected=a.horses.equine_archive(&a.items).unwrap();assert!(a.save_game(),"{}",a.error_message);assert!(save::equine_cargo_header(&e.save_path));drop(a);
    let mut a=open()?;assert_eq!(a.horses.equine_archive(&a.items).unwrap(),expected);assert_eq!(a.horses.records().len(),2);
    aim(&mut a,PA);a.survival.inventory.set_selected(4);
    for _ in 0..20{if a.horses.records().iter().find(|b|b.id==DONKEY).unwrap().health==0.{break;}a.break_cooldown=0.;assert!(a.attack_horse(a.player.eye(),a.player.look_dir()));}
    assert_eq!(a.horses.records().iter().find(|b|b.id==DONKEY).unwrap().health,0.);
    assert_eq!(a.horses.equine_archive(&a.items).unwrap().len(),1);
    let dropped:Vec<_>=a.drops.iter().map(|d|d.stack).collect();
    assert_eq!(dropped,vec![ItemStack::new(&a.items,crate::item::ITEM_CHEST,1),ItemStack::new(&a.items,crate::item::ITEM_DIAMOND,13),tool]);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
    assert_eq!(a.drops.iter().map(|d|d.stack).collect::<Vec<_>>(),dropped);assert!(a.horses.equine(DONKEY).is_none());assert!(a.horses.equine(MULE).unwrap().slots().is_some());
    let original=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
    let foreign=root.join("foreign-equine-proof.dvxl");put(&foreign,&original)?;
    assert!(prepare_open(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,original);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    println!("EQUINE_CARGO_APP_OK ray_attach=2 no_duplicate_debit=1 actual_menu=1 shift_reverse=1 named_tool=1 cold_EQC1=1 actual_death_drop=3 cold_drop=1 foreign_refused=1");Ok(())
}
