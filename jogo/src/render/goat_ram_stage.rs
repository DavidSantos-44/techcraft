//! Signed selected goat player-contact room. No ordinary AI activation.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,shell::create_world_entry,save::PlayerSave,farm_save::FarmExtra};
use std::io::{Read,Write};
const ROOT_FILE:&str="goat-ram-bancada.cfg";
const WORLD_FILE:&str="goat-ram-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GOAT RAM DISPOSABLE ROOT 1\n";
const CONTACT_SIGN:&[u8]=b"TECHCRAFT GOAT RAM CONTACT ROOM 1\n";
const SHIELD_SIGN:&[u8]=b"TECHCRAFT GOAT RAM SHIELD ROOM 1\n";
const CONTACT:&str="Cabra - investida no jogador";
const SHIELD:&str="Cabra - bloqueio com escudo";
const ID:u64=21;
const GOAT:Vec3=Vec3::new(2.5,220.,10.5);
const FEET:Vec3=Vec3::new(8.5,220.,8.5);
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
fn header(p:&Path)->bool{
    let mut b=[0;8];std::fs::File::open(p).and_then(|mut f|f.read_exact(&mut b)).is_ok()
        &&save::save_version_of(&b)==Some(u32::from_le_bytes(*b"GRP1"))
}
fn signed(path:&Path)->Option<u64>{
    let parent=path.parent()?;let root=crate::launch_root::ordinary_end_root()?;
    let (name,seed)=if marker(&parent.join(WORLD_FILE),CONTACT_SIGN){(CONTACT,73)}else if marker(&parent.join(WORLD_FILE),SHIELD_SIGN){(SHIELD,74)}else{return None;};
    let slug=crate::shell::sanitize_world_name(name);
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)||!plain(parent,true)||!plain(path,false)
        ||!java_end_runtime::ordinary_path(path)||parent.file_name()?.to_str()!=Some(slug.as_str())
        ||path.file_name()?.to_str()!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok()
        ||["parrot-cena.cfg","parrot-natural-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok()){return None;}
    Some(seed)
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    let claimed=path.parent().is_some_and(|p|p.join(WORLD_FILE).symlink_metadata().is_ok())||header(path);
    if !claimed{return Ok(false);}
    let seed=signed(path).ok_or("GRP1 exige bancada descartável assinada")?;
    let loaded=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if loaded.base_seed!=seed||loaded.dimension!=Dimension::Overworld||loaded.world.seed!=seed||loaded.world.native_clock.is_none()
        ||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!loaded.village_mobs.is_empty()||loaded.others.iter().any(|o|o.world.chunk_count()!=0||!o.world.farm_records().is_empty()||!o.world.goat_cooldowns.is_empty()){
        return Err("estado de investida incompatível".into());
    }
    let rows=loaded.world.farm_records();let clock=loaded.world.native_clock.unwrap();
    if rows.len()!=1||rows[0].id!=ID||rows[0].kind!=MobKind::Goat||!matches!(rows[0].extra,Some(FarmExtra::Goat{..}))
        ||loaded.world.goat_cooldowns.len()>1||(!header(path)&&(clock.simulated_ticks()!=0||(rows[0].pos-GOAT).length()>0.001)){
        return Err("corpo/relógio de investida inválido".into());
    }
    Ok(true)
}
impl App{
    pub(super) fn bind_goat_ram_stage(&mut self)->Result<(),String>{
        if self.world.dimension!=Dimension::Overworld||self.mobs.len()!=1||self.mobs[0].id!=ID||self.mobs[0].kind!=MobKind::Goat{return Err("corpo de investida ausente".into());}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        let ok=if let Some(r)=self.world.goat_cooldowns.first().copied(){self.restore_goat_cooldown(r)}else{self.start_goat_native_app_proof(ID)};
        if !ok{return Err("investida selecionada recusada".into());}
        Ok(())
    }
    pub(super) fn archive_goat_ram_stage(&mut self,mixed:bool)->bool{
        let claims=!self.world.goat_cooldowns.is_empty()||self.inactive.iter().any(|d|!d.world.goat_cooldowns.is_empty());
        #[cfg(feature="qa-goat-repeat-app")] if self.goat_native_session.as_ref().is_some_and(|s|s.repeat){return !claims;}
        if self.goat_native_session.is_none(){return !claims;}
        if mixed||self.world.dimension!=Dimension::Overworld||self.city_profile.is_some()||self.shulker_session.is_some()
            ||self.phantom_timing.is_some()||self.advancement_session.is_some()||self.inactive.iter().any(|d|!d.world.goat_cooldowns.is_empty())
            ||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path)==Some(self.base_seed)){return false;}
        let Some(r)=self.goat_cooldown_record()else{return false;};
        self.world.goat_cooldowns=vec![r];true
    }
}
fn room(root:&Path,shield:bool)->Result<(),String>{
    let(name,seed,sign)=if shield{(SHIELD,74,SHIELD_SIGN)}else{(CONTACT,73,CONTACT_SIGN)};
    let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    for x in -6..=22{for z in -6..=22{for y in 219..224{
        w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::STONE}else{crate::block::AIR});
    }}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut goat=Mob::new(MobKind::Goat,GOAT,ID);goat.farm_kept=true;
    w.set_farm_records(&crate::farm_save::snapshot(&[goat],0)).map_err(|e|format!("{e:?}"))?;
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.hunger=17.;st.saturation=0.;
    if shield{st.inventory.slots[0]=Some(crate::item::ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_SHIELD,1));}
    let player=PlayerSave::new(FEET,std::f32::consts::FRAC_PI_2,-0.1,FEET,st);
    let entry=create_world_entry(&root.join("mundos"),name,seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;write_new(&entry.dir.join(WORLD_FILE),sign)?;
    Ok(())
}
pub fn prepare_goat_ram_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    room(root,false)?;room(root,true)?;
    println!("GOAT_RAM_STAGE_OK worlds=2 selected_native=1");Ok(())
}
pub fn goat_ram_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-goat-ram-open-proof.txt"),b"TECHCRAFT GOAT RAM DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    if worlds.iter().filter(|e|signed(&e.save_path).is_some()).count()!=2{return Err("two signed goat rooms missing".into());}
    let open=|entry:&crate::shell::WorldEntry|->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("goat-ram-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;
        a.reset_streaming_around_player();Ok(a)
    };
    // Use actual App update/held shield, not direct terminal injection.
    for(name,shield)in[(CONTACT,false),(SHIELD,true)]{
        let e=worlds.iter().find(|e|e.name==name).ok_or("room missing")?.clone();
        let mut a=open(&e)?;let before=std::fs::read(&e.save_path).map_err(|x|x.to_string())?;
        assert!(!a.save_game());assert_eq!(std::fs::read(&e.save_path).unwrap(),before);
        // The actual error screen releases the cursor. Resume exactly as
        // the player does before holding right click; otherwise update
        // correctly cancels the shield for an ungrabbed cursor.
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;
        if shield{a.mouse_right=true;a.use_right(true);assert!(a.shield.is_active_in_hands(&a.survival));}
        for _ in 0..200{a.update(0.05);if a.goat_native_session.as_ref().is_some_and(|s|s.terminal.is_some()){break;}}
        let hit=a.goat_native_session.as_ref().and_then(|s|s.hit).ok_or("native contact missing")?;
        assert_eq!(hit.blocked,shield);assert_eq!(a.survival.health,if shield{20.}else{18.});
        let record=a.goat_cooldown_record().ok_or("cooldown missing")?;
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let mut a=open(&e)?;assert_eq!(a.goat_cooldown_record(),Some(record));
        assert!(a.goat_native_session.as_ref().unwrap().hit.is_none());
        for _ in 0..20{a.update(0.05);}
        assert_eq!(a.survival.health,if shield{20.}else{18.});
        let after=a.goat_cooldown_record().ok_or("cold cooldown missing")?;
        assert_eq!(after.remaining,record.remaining.saturating_sub(20));assert_eq!(after.last,record.last+20);
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let a=open(&e)?;assert_eq!(a.goat_cooldown_record(),Some(after));
    }
    println!("GOAT_RAM_OPEN_OK actual_runup_contact=1 shield_zero_damage=1 real_completed_cooldown=1 two_cold_per_room=1 no_replay=1 active_save_refused=1");Ok(())
}
