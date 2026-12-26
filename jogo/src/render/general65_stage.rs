//! Two signed disposable goat ram lanes, source-tagged stone and
//! an untagged wall. The initial directed ram is an authored setup;
//! real collision, terminal debit/ground item and cold save are used.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,
    shell::create_world_entry,save::PlayerSave,farm_save::FarmExtra};
use std::io::Write;
const ROOT_FILE:&str="goat-horn-bancada.cfg";
const WORLD_FILE:&str="goat-horn-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GOAT HORN DISPOSABLE ROOT 1\n";
const STONE_SIGN:&[u8]=b"TECHCRAFT GOAT HORN STONE DISPOSABLE ROOM 1\n";
const DIRT_SIGN:&[u8]=b"TECHCRAFT GOAT HORN UNTAGGED DISPOSABLE ROOM 1\n";
const STONE_NAME:&str="Cabra - chifre na pedra";
const DIRT_NAME:&str="Cabra - parede de terra";
const ID:u64=901;
const AT:Vec3=Vec3::new(5.5,250.,8.5);
const FEET:Vec3=Vec3::new(7.5,250.,12.5);
fn plain(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(path:&Path,bytes:&[u8])->bool{
    plain(path,false)&&path.metadata().is_ok_and(|m|m.len()==bytes.len() as u64)&&std::fs::read(path).ok().as_deref()==Some(bytes)
}
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serialização vazia".into());}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
pub(super) fn prepare_open(path:&Path)->Result<Option<u64>,String>{
    let Some(parent)=path.parent()else{return Ok(None);};
    let mark=parent.join(WORLD_FILE);
    if matches!(mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(None);}
    let root=crate::launch_root::ordinary_end_root().ok_or("raiz descartável requerida")?;
    let (name,seed)=if marker(&mark,STONE_SIGN){(STONE_NAME,209)}else if marker(&mark,DIRT_SIGN){(DIRT_NAME,210)}else{return Err("marcador de cabra inválido".into());};
    let slug=crate::shell::sanitize_world_name(name);
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||parent.file_name().and_then(|n|n.to_str())!=Some(slug.as_str())
        ||path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok()
        ||["geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok()){
        return Err("bancada de cabras inválida".into());
    }
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=seed||loaded.world.seed!=seed||loaded.world.dimension!=Dimension::Overworld
        ||loaded.others.iter().any(|o|o.world.chunk_count()!=0||!o.world.farm_records().is_empty())
        ||loaded.world.native_clock.is_none()||!loaded.world.armadillo_records().is_empty()
        ||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!loaded.village_mobs.is_empty(){
        return Err("estado de cabra inválido".into());
    }
    let rows=loaded.world.farm_records();
    if rows.len()>1||rows.iter().any(|r|r.id!=ID||r.kind!=MobKind::Goat||!matches!(r.extra,Some(FarmExtra::Goat{..}))){
        return Err("corpo de cabra inválido".into());
    }
    Ok(Some(seed))
}
impl App{
    pub(super) fn bind_goat_horn_room(&mut self,seed:u64)->Result<(),String>{
        if self.base_seed!=seed||self.world.seed!=seed||self.world.dimension!=Dimension::Overworld
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival||self.mobs.len()>1{
            return Err("bancada de cabras inválida".into());
        }
        for m in self.mobs.iter_mut(){
            if m.id!=ID||!m.select_goat_source_horn_qa(){return Err("cabra não admitida".into());}
            // Only the untouched initial lane is armed. A cold save at
            // a moved position or after the debit won't repeat that ram.
            if m.goat_horns()==2&&(m.pos-AT).length()<0.001&&!m.is_juvenile(){
                if !m.arm_goat_horn_stage_ram(Vec3::new(1.,0.,0.)){return Err("investida de cena recusada".into());}
            }
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
}
fn room(root:&Path,stone:bool)->Result<(),String>{
    let(name,seed,sign,wall)=if stone{(STONE_NAME,209,STONE_SIGN,crate::block::STONE)}else{(DIRT_NAME,210,DIRT_SIGN,crate::block::DIRT)};
    let mut w=World::new(seed);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        let b=if y==249{crate::block::GRASS}else if (250..=252).contains(&y)&&x==9&&(6..=10).contains(&z){wall}else{crate::block::AIR};
        w.set_block_quiet(IVec3::new(x,y,z),b);
    }}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut goat=Mob::new(MobKind::Goat,AT,ID);goat.farm_kept=true;
    assert_eq!(goat.id,ID);assert_eq!(goat.goat_horns(),2);
    w.set_farm_records(&crate::farm_save::snapshot(&[goat],0)).map_err(|e|format!("{e:?}"))?;
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    let d=AT-FEET;let yaw=(-d.x).atan2(-d.z);
    let player=PlayerSave::new(FEET,yaw,-0.2,FEET,st);
    let entry=create_world_entry(&root.join("mundos"),name,seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;
    write_new(&entry.dir.join(WORLD_FILE),sign)?;
    Ok(())
}
pub fn prepare_general65_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    room(root,true)?;room(root,false)?;
    println!("GENERAL65_STAGE_OK worlds=2 actual_goat_ram_lanes=1 stone_vs_dirt=1 no_assets=1");Ok(())
}
pub fn general65_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-general65-open-proof.txt"),b"TECHCRAFT GENERAL65 DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    let combined=cfg!(feature="qa-general66-stage")&&worlds.len()==3&&worlds.iter().any(|w|w.name=="Slimes naturais");
    if worlds.len()!=2&&!combined{return Err("unexpected worlds".into());}
    let open=|entry:&crate::shell::WorldEntry|->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g65-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.reset_streaming_around_player();Ok(a)
    };
    let horns=|a:&App|a.mobs.iter().find(|m|m.kind==MobKind::Goat&&m.id==ID).expect("fixture goat").goat_horns();
    let count=|a:&App|a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_GOAT_HORN).count();
    for (name,expected) in [(STONE_NAME,1),(DIRT_NAME,2)]{
        let entry=worlds.iter().find(|e|e.name==name).ok_or("goat lane absent")?.clone();
        let mut a=open(&entry)?;assert_eq!(horns(&a),2);assert_eq!(count(&a),0);
        for _ in 0..32{a.update(0.05);}
        assert_eq!(horns(&a),expected);assert_eq!(count(&a),usize::from(2-expected));
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let mut a=open(&entry)?;assert_eq!(horns(&a),expected);assert_eq!(count(&a),usize::from(2-expected));
        a.update(0.05);assert_eq!(horns(&a),expected);assert_eq!(count(&a),usize::from(2-expected));drop(a);
    }
    println!("GENERAL65_OPEN_OK worlds=2 actual_stone_ram_horn1=1 dirt_no_horn=1 exact_ground_item=1 two_cold=1 no_replay=1 signed_scope=1");Ok(())
}
