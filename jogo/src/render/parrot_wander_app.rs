//! Signed disposable wild-perch and jukebox response room. The same
//! selected wander hook also applies to native generated parrots.
//! Only actual world state and local authorized playback; no music assets.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,parrot_contract::flight::Flight,
    shell::create_world_entry,save::PlayerSave,jukebox::{JUKEBOX_BLOCK,disc_id}};
use std::io::Write;
const ROOT:&str="parrot-wander-bancada.cfg";const SCENE:&str="parrot-wander-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT PARROT WANDER DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT PARROT WANDER ROOM 1\n";
const NAME:&str="Papagaio - poleiros e festa";const SEED:u64=926;const ID:u64=912101;
const FEET:Vec3=Vec3::new(8.5,220.,5.5);const BIRD:Vec3=Vec3::new(8.5,220.,8.5);
const PERCH:IVec3=IVec3::new(11,222,8);const BOX:IVec3=IVec3::new(10,220,10);
fn plain(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn write_new(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into());}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
pub(super) fn claims_wander(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())}
pub(super) fn signed_wander(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["parrot-cena.cfg","parrot-natural-cena.cfg","ocelot-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_wander_open(path:&Path)->Result<bool,String>{
    if !signed_wander(path){return Err("poleiro fora da bancada descartável assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|format!("perch preflight codec: {e}"))?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.farm_records().is_empty()||g.world.parrot_records().len()>1||g.world.parrot_records().iter().any(|r|r.body.id!=ID)
        ||g.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.parrot_records().is_empty()){return Err("estado de poleiro incompatível".into());}
    if g.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().flatten().any(|r|r.body.id!=ID)){return Err("identidade de ombro inválida".into());}
    Ok(true)
}
impl App{
    pub(super) fn parrot_wander_active(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.parrot_room.as_ref().is_some_and(|p|self.current_world.as_ref().is_some_and(|e|e.save_path==*p))
    }
    pub(super) fn bind_parrot_wander(&mut self,path:&Path)->Result<(),String>{
        if !signed_wander(path)||self.world.dimension!=Dimension::Overworld||self.base_seed!=SEED||self.mobs.iter().any(|m|m.kind!=MobKind::Parrot||m.id!=ID){return Err("papagaio do poleiro não admitido".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;
        self.parrot_room=Some(path.to_path_buf());self.parrot_flights.clear();self.parrot_click_nonce=0;
        for m in &self.mobs{self.parrot_flights.insert(m.id,Flight::new(m.id,clock.simulated_ticks()));}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;self.parrot_last_hp=self.survival.health;
        if !self.parrot_shoulders.disjoint(&self.mobs){return Err("identidade duplicada de ombro".into());}Ok(())
    }
}
pub fn prepare_wander_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..230{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.set_block_quiet(PERCH+IVec3::new(0,-1,0),crate::block::JUNGLE_LOG);
    w.set_block_quiet(PERCH+IVec3::new(0,-2,0),crate::block::JUNGLE_LOG);
    w.set_block_quiet(IVec3::new(6,222,11),crate::block::JUNGLE_LEAVES);
    // Check each positive addition with the exact serializer before writing.
    w.set_block_quiet(BOX,JUKEBOX_BLOCK);
    w.relight_area(ChunkPos::new(0,0));let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let m=Mob::new_selected_parrot(BIRD,ID,|_|Some(2)).ok_or("body invalid")?;
    if !w.set_parrot_records(&crate::parrot_archive::snapshot(&[m])){return Err("arquivo de papagaio inválido".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;let items=crate::item::ItemRegistry::new();
    st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SEEDS,64));
    st.inventory.slots[1]=Some(ItemStack::new(&items,disc_id("cat").ok_or("disco ausente")?,1));
    let d=BIRD+Vec3::new(0.,0.45,0.)-(FEET+Vec3::new(0.,1.62,0.));
    let p=PlayerSave::new(FEET,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),FEET,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    // Use the same complete writer as the actual App. The legacy
    // convenience game_to_bytes omits JBX1 for an empty jukebox or disc
    // in inventory; a PRA1 stage cannot hide either without its envelope.
    let ex=save::SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
        enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
    let worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(SEED,d)).collect();
    let others:Vec<_>=worlds.iter().map(|w|(w,&ex)).collect();
    let bytes=save::game_to_bytes_with_discoveries(SEED,&w,&p,&ex,&others,&crate::weather::Weather::new(SEED),None,&Default::default()).map_err(|e|format!("perch complete writer: {e}"))?;
    let checked=save::game_from_bytes(&bytes).map_err(|e|format!("perch stage codec: {e}"))?;
    if checked.world.get_block(BOX)!=JUKEBOX_BLOCK||checked.player.as_ref().and_then(|p|p.survival.inventory.slots[1]).is_none_or(|s|Some(s.item)!=disc_id("cat")){return Err("jukebox fixture disappeared on roundtrip".into());}
    write_new(&e.save_path,&bytes)?;write_new(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("PARROT_WANDER_STAGE_OK worlds=1 tree=1 jukebox=1 no_media=1");Ok(())
}
pub fn parrot_wander_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-parrot-wander-proof.txt"),b"TECHCRAFT PARROT WANDER DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("parrot-wander-audio.cfg"))));
        #[cfg(all(feature="qa-irisara-native-visual",feature="qa-general80-equine-combined"))]
        {equine_egg_app::menu_open(&mut a,NAME,&e.save_path)?;return Ok(a);}
        #[cfg(not(all(feature="qa-irisara-native-visual",feature="qa-general80-equine-combined")))]
        {        a.current_world=Some(e.clone());a.load_save_from(&e.save_path).map_err(|e|format!("perch actual App load: {e}"))?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)}
    };
    let mut a=open()?;assert_eq!(a.mobs.len(),1);assert!(!a.mobs[0].parrot_tamed);
    let origin=a.mobs[0].pos;
    let destination=crate::parrot_perch::bottom_center(PERCH);
    let mut moved=false;let mut arrived=false;let mut elapsed=0;
    #[cfg(feature="qa-irisara-native-visual")] let mut flight_pose=false;
    for _ in 0..1800{
        let old=a.mobs[0].pos;a.update(0.05);elapsed+=1;
        assert!((a.mobs[0].pos-old).length()<=0.45);
        moved|=(a.mobs[0].pos-origin).length()>0.1;
        #[cfg(feature="qa-irisara-native-visual")] if moved&&!flight_pose&&a.mobs[0].vel.length()>0.03{let _=a.irisara_body_witness(ID,true,false);flight_pose=true;}
        if moved&&(a.mobs[0].pos-destination).length()<0.025{arrived=true;break;}
    }
    assert!(arrived,"actual selected wander failed elapsed={elapsed}, body={:?}, runtime={:?}",a.mobs[0].pos,a.mobs[0].parrot_wander);
    #[cfg(feature="qa-irisara-native-visual")] {assert!(flight_pose);let _=a.irisara_body_witness(ID,a.mobs[0].vel.length()>0.03,false);}
    // Real gameplay disc event; synthetic metadata is used ONLY by
    // this disposable process because CI contains no player audio.
    a.world.set_jukebox_catalog(&crate::jukebox::SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:state_only","description":"fixture","length_in_seconds":1,"comparator_output":6}"#.to_vec())]));
    a.player.pos=Vec3::new(9.5,220.,8.5);a.player.on_ground=true;a.survival.inventory.set_selected(1);
    let aim=|a:&mut App|{let target=Vec3::new(BOX.x as f32+0.5,BOX.y as f32+0.5,BOX.z as f32+0.5);let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    aim(&mut a);a.use_right(true);assert!(a.world.jukebox_record(BOX).is_some());assert!(a.mobs[0].parrot_party.dancing());
    for _ in 0..30{a.update(0.05);if !a.world.jukebox_record(BOX).unwrap().playing{break;}}
    assert!(!a.world.jukebox_record(BOX).unwrap().playing);assert!(!a.mobs[0].parrot_party.dancing());
    aim(&mut a);a.use_right(true);assert!(a.world.jukebox_record(BOX).is_none());
    let row=crate::parrot_archive::snapshot(&a.mobs);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open()?;assert_eq!(crate::parrot_archive::snapshot(&a.mobs),row);assert!(a.mobs[0].parrot_wander.is_none());assert!(!a.mobs[0].parrot_party.dancing());
    #[cfg(feature="qa-irisara-native-visual")] {let _=a.irisara_body_witness(ID,a.mobs[0].vel.length()>0.03,false);println!("IRISARA_NATIVE_PERCH_WITNESS_OK real_goal_motion=1 reached_native_perch=1 cold_PRA1=1 no_new_scheduler=1");}
    println!("PARROT_WANDER_OPEN_OK actual_goal_rng=1 actual_completed_motion=1 reached_perch=1 actual_ray_jukebox=1 stopped=1 cold_identity=1 transient_reset=1 elapsed={elapsed}");Ok(())
}
