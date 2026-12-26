//! Disposable screaming-goat repeat behavior, source cooldown memory.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,shell::create_world_entry,save::PlayerSave,
    farm_save::FarmExtra,mobs_restantes::goat_ram_memory_archive::Record};
use std::io::{Read,Write};
const ROOT:&str="goat-repeat-bancada.cfg";const SCENE:&str="goat-repeat-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GOAT REPEAT DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT GOAT REPEAT SCREAMER ROOM 1\n";
const NAME:&str="Cabra - novo ciclo da investida";const SEED:u64=75;const ID:u64=21;
const GOAT:Vec3=Vec3::new(2.5,220.,10.5);const FEET:Vec3=Vec3::new(8.5,220.,8.5);
fn plain(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn put(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into());}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn header(p:&Path)->bool{
    let mut b=[0;8];std::fs::File::open(p).and_then(|mut f|f.read_exact(&mut b)).is_ok()&&save::save_version_of(&b)==Some(u32::from_le_bytes(*b"GRM1"))
}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["goat-horn-cena.cfg","goat-ram-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    let claim=path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||header(path);
    if !claim{return Ok(false);}if !signed(path){return Err("GRM1 exige bancada assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.goat_cooldowns.is_empty()||g.others.iter().any(|d|!d.world.goat_ram_memories.is_empty()||!d.world.goat_cooldowns.is_empty()){
        return Err("ciclo de cabra incompatível".into());
    }
    let rows=g.world.farm_records();
    if rows.len()!=1||rows[0].id!=ID||rows[0].kind!=MobKind::Goat||!matches!(rows[0].extra,Some(FarmExtra::Goat{screaming:true,..}))
        ||g.world.goat_ram_memories.len()>1||g.world.goat_ram_memories.iter().any(|r|r.id!=ID){return Err("cabra de ciclo inválida".into());}
    Ok(true)
}
impl App{
    pub(super) fn bind_goat_repeat_stage(&mut self)->Result<(),String>{
        if self.world.dimension!=Dimension::Overworld||self.mobs.len()!=1||self.mobs[0].id!=ID||self.mobs[0].kind!=MobKind::Goat{return Err("corpo ausente".into());}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        if !self.restore_goat_repeat(ID,self.world.goat_ram_memories.first().copied()){return Err("memória recusada".into());}
        Ok(())
    }
    pub(super) fn archive_goat_repeat_stage(&mut self,mixed:bool)->bool{
        let claims=!self.world.goat_ram_memories.is_empty()||self.inactive.iter().any(|d|!d.world.goat_ram_memories.is_empty());
        let repeat=self.goat_native_session.as_ref().is_some_and(|s|s.repeat);
        if !repeat{return !claims;}
        if mixed||self.world.dimension!=Dimension::Overworld||self.city_profile.is_some()||self.shulker_session.is_some()
            ||self.phantom_timing.is_some()||self.advancement_session.is_some()||!self.world.goat_cooldowns.is_empty()
            ||self.inactive.iter().any(|d|!d.world.goat_ram_memories.is_empty()||!d.world.goat_cooldowns.is_empty())
            ||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path)){return false;}
        let Some(r)=self.goat_repeat_record()else{return false;};
        self.world.goat_ram_memories=r.into_iter().collect();true
    }
}
pub fn prepare_goat_repeat_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in -6..=22{for z in -6..=22{for y in 219..224{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::STONE}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(0,0));
    // Start near expiry of the real minimum initial normal provider 600.
    // Not claiming an observed first 599 ticks of world occupation.
    let clock=Clock::from_parts(6000,599,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio recusado".into());}
    w.engine_occupation=EngineOccupation::restore(clock,false,599,&[]);
    let mut g=Mob::new(MobKind::Goat,GOAT,ID);g.restore_goat(2,true);g.farm_kept=true;
    w.set_farm_records(&crate::farm_save::snapshot(&[g],0)).map_err(|e|format!("{e:?}"))?;
    w.goat_ram_memories=vec![Record{id:ID,last:599,remaining:1}];
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.hunger=17.;st.saturation=0.;
    let p=PlayerSave::new(FEET,std::f32::consts::FRAC_PI_2,-0.1,FEET,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    put(&e.save_path,&save::game_to_bytes(&w,Some(&p),&HashMap::new()))?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("GOAT_REPEAT_STAGE_OK worlds=1 screaming=1 initial_near_expiry=1");
    Ok(())
}
pub fn goat_repeat_stage_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-goat-repeat-open-proof.txt"),b"TECHCRAFT GOAT REPEAT DISPOSABLE PROCESS 1\n"){return Err("marker missing".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("goat-repeat-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open()?;assert_eq!(a.goat_repeat_record(),Some(Some(Record{id:ID,last:599,remaining:1})));
    a.update(0.05);assert_eq!(a.goat_repeat_record(),Some(Some(Record{id:ID,last:600,remaining:0})));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.goat_repeat_record(),Some(Some(Record{id:ID,last:600,remaining:0})));
    a.update(0.05);assert_eq!(a.goat_repeat_record(),Some(None));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.goat_repeat_record(),Some(None));
    a.update(0.05);assert_eq!(a.goat_repeat_record(),Some(None)); // transient run-up starts
    // Source transient movement can be saved without inventing a target memory.
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.goat_repeat_record(),Some(None));
    for _ in 0..240{a.update(0.05);if a.goat_native_session.as_ref().is_some_and(|s|s.encounters>0){break;}}
    let first=a.goat_native_session.as_ref().and_then(|s|s.hit).ok_or("first real hit missing")?;
    assert!(!first.blocked&&a.survival.health==18.);
    let first_mem=a.goat_repeat_record().flatten().ok_or("first cooldown missing")?;
    assert!((100..=300).contains(&first_mem.remaining));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.goat_repeat_record(),Some(Some(first_mem)));
    // Actual player remains a valid visible non-goat target. If the
    // first knockback moved the player, return to the marked start point.
    a.player=Player::new(FEET);a.player.on_ground=true;a.player.yaw=std::f32::consts::FRAC_PI_2;
    for _ in 0..600{a.update(0.05);if a.goat_native_session.as_ref().is_some_and(|s|s.encounters>0){break;}}
    let second=a.goat_native_session.as_ref().and_then(|s|s.hit).ok_or("second real contact missing")?;
    assert!(second.tick>first.tick+u64::from(first_mem.remaining));
    assert_eq!(a.survival.health,16.);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open()?;assert_eq!(a.survival.health,16.);assert!(a.goat_repeat_record().flatten().is_some());
    println!("GOAT_REPEAT_OPEN_OK actual_two_attacks=1 zero_cold=1 absent_cold=1 transient_cold=1 exact_terminal_cooldown=1 no_replay=1");
    Ok(())
}
