//! Signed natural Plains/Savanna donor; no preplaced animal and no
//! ordinary-world scheduler activation. Actual completed CREATURE clock.
use super::*;
use crate::{donkey_natural::{self as natural,Receipt},horse::HorseFleet,equine_cargo::Species,native_world_clock::Clock,
    armadillo_natural::CreatureCadence,slime_population::{EngineOccupation,Persistence},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const ROOT:&str="donkey-natural-bancada.cfg";const SCENE:&str="donkey-natural-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT DONKEY NATURAL DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT DONKEY NATURAL ROOM 1\n";
const NAME:&str="Burro - geracao natural";const SEED:u64=7;
pub(super) struct Runtime{path:std::path::PathBuf,cadence:CreatureCadence,pub receipt:Option<(u64,Receipt)>}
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
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg","equine-ride-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !signed(path){return Err("geração de burro fora da bancada assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let w=&g.world;
    if g.base_seed!=SEED||w.seed!=SEED||g.dimension!=Dimension::Overworld||w.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!g.village_mobs.is_empty()||!w.farm_records().is_empty()
        ||w.horse_records().iter().filter(|h|h.health>0.).any(|h|!w.equine_archive().iter().any(|v|v.id==h.id))
        ||w.equine_archive().iter().any(|v|v.species!=Species::Donkey)
        ||g.others.iter().any(|d|!d.world.horse_records().is_empty()||!d.world.equine_archive().is_empty()){
        return Err("estado de burro natural incompatível".into())
    }
    Ok(true)
}
fn obstacles(a:&App)->Vec<Aabb>{
    use crate::vehicle::body;
    let mut out=vec![a.player.aabb()];
    out.extend(a.boats.records().map(|r|body(r.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT)));
    out.extend(a.carts.records().map(|r|body(r.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT)));
    out.extend(a.cod.records().filter(|r|r.health>0).map(|r|{let(h,y)=r.species.body_for(r.puff);body(r.pos,h,y)}));
    out.extend(a.world.armor_stands().iter().map(|r|r.aabb()));
    out.extend(a.world.bees.bees.iter().filter(|r|r.health>0.&&r.phase!=crate::bee::Phase::Inside).map(|r|body(r.pos,0.35,0.6)));
    out
}
impl App{
    fn donkey_natural_active(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.horses.equine_stage_active()
            &&self.donkey_natural.as_ref().is_some_and(|s|self.current_world.as_ref().is_some_and(|e|e.save_path==s.path))
    }
    pub(super) fn bind_donkey_natural(&mut self,path:&Path)->Result<(),String>{
        if !signed(path)||self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld||!self.horses.equine_stage_active(){return Err("bancada de burro inválida".into())}
        let clock=self.native_clock.ok_or("relógio ausente")?;
        self.donkey_natural=Some(Runtime{path:path.to_path_buf(),cadence:CreatureCadence::cold(clock),receipt:None});
        if let Some(cp)=natural::fixture_plains_chunk(SEED){
            let p=self.player.pos.block_pos();let here=ChunkPos::from_world(p.x,p.z);
            if (i64::from(cp.x)-i64::from(here.x)).abs()<=4&&(i64::from(cp.z)-i64::from(here.z)).abs()<=4{
                self.streamer.prime(&mut self.world,cp,3);self.world.relight_area(cp);
            }
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
    pub(super) fn complete_donkey_natural_ticks(&mut self,before:u64,clock:Clock){
        if !self.donkey_natural_active()||self.survival.is_dead(){return}
        let Some(tick)=self.donkey_natural.as_mut().and_then(|r|r.cadence.complete(before,clock)).flatten()else{return};
        let elapsed=clock.simulated_ticks().saturating_sub(tick);
        let day=if clock.daylight(){clock.day_ticks().saturating_sub(elapsed)}else{clock.day_ticks()};
        let rain=if matches!(self.weather.kind,crate::weather::WeatherKind::Rain|crate::weather::WeatherKind::Thunder){self.weather.intensity}else{0.};
        let thunder=if self.weather.kind==crate::weather::WeatherKind::Thunder{rain}else{0.};
        let Some(sky)=crate::phantom_attempt::java_overworld_sky_darken(day,rain,thunder)else{return};
        let extra=obstacles(self);let before=self.horses.records().len();
        if let Some(r)=natural::due_sweep(&self.world,&self.streamer,self.player.pos,self.world_spawn.block_pos(),sky,tick,&self.mobs,&mut self.horses,&extra,|_|Persistence::Unknown){
            if let Some(state)=self.donkey_natural.as_mut(){state.receipt=Some((tick,r));}
            for horse in self.horses.records().iter().skip(before){
                let p=horse.pos.block_pos();crate::diag::info(&format!("Burro nasceu naturalmente: X={} Y={} Z={} (Y no F3={})",p.x,p.y,p.z,p.y-64));
            }
        }
    }
}
pub fn prepare_donkey_natural_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz nova absoluta".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let cp=natural::fixture_plains_chunk(SEED).ok_or("planície real ausente")?;let(x,z)=cp.origin();
    let mut w=World::new(SEED);let mut streamer=crate::streaming::ChunkStreamer::new(crate::streaming::StreamConfig{radius:5,unload_margin:1,load_budget:2});
    streamer.prime(&mut w,cp,3);w.relight_area(cp);
    let p=Vec3::new(x as f32+40.5,(w.surface_height(x+40,z+8)+1)as f32,z as f32+8.5);
    let here=ChunkPos::from_world(p.block_pos().x,p.block_pos().z);streamer.prime(&mut w,here,2);
    let(sx,sy,sz)=crate::generation::find_dry_spawn(SEED).ok_or("spawn original ausente")?;let spawn=IVec3::new(sx,sy,sz);
    let extra=[crate::vehicle::body(p,0.3,1.8)];let mut due=None;
    for n in 1..=12000u64{
        let t=n*400;let mut prediction=HorseFleet::new(SEED);
        let Some(r)=natural::due_sweep(&w,&streamer,p,spawn,0,t,&[],&mut prediction,&extra,|_|Persistence::Unknown)else{continue};
        if r.admitted>0{due=Some((t,prediction.records()[0].pos.block_pos()));break}
    }
    let(t,target)=due.ok_or("planície real sem evento selecionado")?;
    let clock=Clock::from_parts(6000,t-1,0,false).map_err(|_|"relógio fixture")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio recusado".into())}
    w.engine_occupation=EngineOccupation::restore(clock,false,t-1,&[]);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_WHEAT,32));
    let d=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5)-p;
    let player=PlayerSave::new(p,(-d.x).atan2(-d.z),0.,Vec3::new(sx as f32+0.5,sy as f32,sz as f32+0.5),survival);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&entry.save_path,&bytes)?;put(&entry.dir.join(SCENE),SCENE_SIGN)?;
    let guide=format!("Burro - geração natural\n\nComece parado. Burros devem nascer na planície em um evento real da categoria CREATURE. Use F3 e jogo.log: previsão X={} Y={} interno (F3={}) Z={}. Nenhum burro foi pré-colocado. Salve e reabra para conferir identidade e ausência de duplicação.\n",target.x,target.y,target.y-64,target.z);
    put(&root.join("BURRO-NATURAL.txt"),guide.as_bytes())?;
    println!("DONKEY_NATURAL_STAGE_OK worlds=1 due={t} predicted={},{},{} native_bodies=0 actual_generated_plains=1",target.x,target.y,target.z);Ok(())
}
pub fn donkey_natural_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root required")?;
    if !marker(&root.join("qa-donkey-natural-proof.txt"),b"TECHCRAFT DONKEY NATURAL DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("bancada ausente")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("donkey-natural-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;Ok(a)
    };
    let mut a=open()?;let initial=a.native_clock.ok_or("relógio ausente")?;assert_eq!(initial.simulated_ticks()%400,399);
    assert!(a.horses.records().is_empty());assert!(a.donkey_natural_active());
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert_eq!(a.native_clock,Some(initial));assert!(a.horses.records().is_empty());
    a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));
    let(t,r)=a.donkey_natural.as_ref().and_then(|s|s.receipt).ok_or("evento realizado ausente")?;assert_eq!(t,initial.simulated_ticks()+1);
    let rows=a.horses.equine_archive(&a.items).map_err(|e|format!("{e:?}"))?;
    assert!(!rows.is_empty(),"natural receipt {r:?}");
    assert_eq!(rows.len(),usize::from(r.admitted));assert_eq!(a.horses.records().len(),rows.len());assert_eq!(r.after,r.before+u32::from(r.admitted));
    assert!(rows.iter().all(|x|x.species==Species::Donkey));
    let bodies=a.horses.records().to_vec();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(a.horses.equine_archive(&a.items).unwrap(),rows);assert_eq!(a.horses.records(),&bodies);
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),t);assert!(a.update_world_if_playing(0.05));
    assert!(a.donkey_natural.as_ref().is_some_and(|s|s.receipt.is_none()));assert_eq!(a.horses.records().len(),rows.len());
    println!("DONKEY_NATURAL_APP_OK real_due={t} actual_bodies={} shared_creature=1 paused=1 no_preplaced=1 cold_EQC1=1 next_tick_no_replay=1",rows.len());Ok(())
}
