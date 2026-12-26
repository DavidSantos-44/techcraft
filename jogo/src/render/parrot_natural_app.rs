//! Signed generated natural-Jungle App proof, not ordinary activation.
//! No hand-placed parrot; actual due sweep from completed world clock.
use super::*;
use crate::{native_world_clock::Clock,armadillo_natural::CreatureCadence,slime_population::{EngineOccupation,Persistence},
    parrot_natural::{self as natural,Receipt},parrot_contract::flight::Flight,biome::{self,Biome}};
const ROOT:&str="parrot-natural-bancada.cfg";const SCENE:&str="parrot-natural-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT PARROT NATURAL DISPOSABLE ROOT 1\n";
const SCENE_SIGN:&[u8]=b"TECHCRAFT PARROT NATURAL JUNGLE ROOM 1\n";
const NAME:&str="Papagaio - geracao natural";const SEED:u64=73;
pub(super) struct Runtime{path:std::path::PathBuf,cadence:CreatureCadence,pub receipt:Option<(u64,Receipt)>}
fn plain(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
pub(super) fn claims_natural(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())}
pub(super) fn signed_natural(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["parrot-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_natural_open(path:&Path)->Result<bool,String>{
    if !signed_natural(path){return Err("geração de papagaio fora da bancada assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||g.others.iter().any(|d|!d.world.parrot_records().is_empty()){return Err("estado natural incompatível".into());}
    Ok(true)
}
fn fixture_jungle_chunk()->Option<ChunkPos>{
    (-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(SEED,bx+8,bz+8)==Biome::Jungle).then_some(p)}))
}
fn obstacles(a:&App)->Vec<Aabb>{
    use crate::vehicle::body;
    let mut out=vec![a.player.aabb()];
    out.extend(a.horses.records().iter().filter(|h|h.health>0.).map(|h|a.horses.body_for(h)));
    out.extend(a.boats.records().map(|r|body(r.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT)));
    out.extend(a.carts.records().map(|r|body(r.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT)));
    out.extend(a.cod.records().filter(|r|r.health>0).map(|r|{let(h,y)=r.species.body_for(r.puff);body(r.pos,h,y)}));
    out.extend(a.world.armor_stands().iter().map(|r|r.aabb()));
    out.extend(a.world.bees.bees.iter().filter(|r|r.health>0.&&r.phase!=crate::bee::Phase::Inside).map(|r|body(r.pos,0.35,0.6)));
    out
}
impl App{
    pub(super) fn parrot_natural_active(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.parrot_natural.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|e.save_path==r.path))
    }
    pub(super) fn bind_parrot_natural(&mut self,path:&Path)->Result<(),String>{
        if !signed_natural(path)||self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld{return Err("bancada de geração inválida".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;
        self.parrot_room=Some(path.to_path_buf());self.parrot_flights.clear();self.parrot_click_nonce=0;
        for m in self.mobs.iter().filter(|m|m.kind==MobKind::Parrot){self.parrot_flights.insert(m.id,Flight::new(m.id,clock.simulated_ticks()));}
        self.parrot_natural=Some(Runtime{path:path.to_path_buf(),cadence:CreatureCadence::cold(clock),receipt:None});
        #[cfg(feature="qa-parrot-natural-user-stage")]
        if let Some(cp)=fixture_jungle_chunk(){
            let p=self.player.pos.block_pos();let here=ChunkPos::from_world(p.x,p.z);
            // Warm only genuine nearby chunks of the disposable scene,
            // not cached or distant chunks made artificially eligible.
            if (i64::from(cp.x)-i64::from(here.x)).abs()<=4&&(i64::from(cp.z)-i64::from(here.z)).abs()<=4{
                self.streamer.prime(&mut self.world,cp,3);
            }
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;self.parrot_last_hp=self.survival.health;
        Ok(())
    }
    pub(super) fn parrot_natural_due(&mut self,before:u64,clock:Clock)->Option<u64>{
        if !self.parrot_natural_active(){return None;}
        self.parrot_natural.as_mut()?.cadence.complete(before,clock).flatten()
    }
    pub(super) fn run_parrot_natural_due(&mut self,tick:u64,clock:Clock){
        if !self.parrot_natural_active()||self.survival.is_dead(){return;}
        let elapsed=clock.simulated_ticks().saturating_sub(tick);
        let day=if clock.daylight(){clock.day_ticks().saturating_sub(elapsed)}else{clock.day_ticks()};
        let rain=if matches!(self.weather.kind,crate::weather::WeatherKind::Rain|crate::weather::WeatherKind::Thunder){self.weather.intensity}else{0.};
        let thunder=if self.weather.kind==crate::weather::WeatherKind::Thunder{rain}else{0.};
        let Some(sky)=crate::phantom_attempt::java_overworld_sky_darken(day,rain,thunder)else{return;};
        let extra=obstacles(self);
        let before=self.mobs.len();
        let receipt=natural::due_sweep(&self.world,&self.streamer,self.player.pos,self.world_spawn.block_pos(),sky,tick,
            &mut self.mobs,&self.horses.records(),&extra,|_|Persistence::Unknown);
        if let Some(r)=receipt{
            if let Some(state)=self.parrot_natural.as_mut(){state.receipt=Some((tick,r));}
            #[cfg(feature="qa-parrot-natural-user-stage")]
            for m in self.mobs.iter().skip(before).filter(|m|m.kind==MobKind::Parrot){
                let p=m.pos.block_pos();crate::diag::info(&format!("Papagaio nasceu naturalmente: X={} Y={} Z={} (Y no F3={})",p.x,p.y,p.z,p.y-64));
            }
        }
    }
}
pub fn parrot_natural_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root required")?;
    if !marker(&root.join("qa-parrot-natural-proof.txt"),b"TECHCRAFT PARROT NATURAL DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("parrot-natural-audio.cfg"))));
    let mut a=build();if !a.create_world_with_proof(&worlds,NAME,SEED,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("entry absent")?;
    std::fs::write(root.join(ROOT),ROOT_SIGN).map_err(|e|e.to_string())?;
    std::fs::write(entry.dir.join(SCENE),SCENE_SIGN).map_err(|e|e.to_string())?;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
        (biome::biome_at(SEED,bx+8,bz+8)==Biome::Jungle).then_some(p)})).ok_or("Jungle absent")?;
    let(x,z)=cp.origin();a.world.generate_area(cp,3);
    let y=a.world.surface_height(x+40,z+8)+1;
    a.player=Player::new(Vec3::new(x as f32+40.5,y as f32,z as f32+8.5));a.player.on_ground=true;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.eco=None;a.eco_texto=None;
    a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,3);
    // Fresh fixture before any completed tick. No native parrot body is
    // placed into the actual world vector by the predictor.
    if !a.mobs.is_empty(){return Err("fresh fixture unexpectedly has live Mob bodies".into());}
    let extra=obstacles(&a);let horses=a.horses.records();let mut predicted=None;
    for n in 1..=1200u64{
        let t=n*400;let mut scratch=Vec::new();
        let Some(r)=natural::due_sweep(&a.world,&a.streamer,a.player.pos,a.world_spawn.block_pos(),0,t,&mut scratch,&horses,&extra,|_|Persistence::Unknown)else{continue;};
        if r.admitted>0{predicted=Some((t,r));break;}
    }
    let (due,predicted)=predicted.ok_or("actual generated Jungle due event absent")?;
    let clock=Clock::from_parts(6000,due-1,0,false).map_err(|_|"fixture clock")?;
    a.native_clock=Some(clock);clock.project(&mut a.day);
    a.world.engine_occupation=EngineOccupation::restore(clock,false,due-1,&[]);
    a.weather=crate::weather::Weather::from_save(crate::weather::WeatherKind::Clear,300.,131);
    a.bind_parrot_natural(&entry.save_path)?;
    assert!(a.save_game(),"{}",a.error_message);
    a.screen=ShellScreen::Paused;a.advance_native_world_clock(0.1);
    assert_eq!(a.native_clock,Some(clock));assert!(a.mobs.is_empty());
    a.screen=ShellScreen::Playing;a.grabbed=true;
    a.advance_native_world_clock(0.1);
    let actual=a.parrot_natural.as_ref().and_then(|r|r.receipt).ok_or("due receipt absent")?;
    assert_eq!(actual,(due,predicted));assert_eq!(a.mobs.len(),usize::from(actual.1.admitted));
    let rows=crate::parrot_archive::snapshot(&a.mobs);assert!(!rows.is_empty());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    assert_eq!(crate::parrot_archive::snapshot(&a.mobs),rows);
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),due+1);
    assert!(a.parrot_natural.as_ref().is_some_and(|r|r.receipt.is_none()));
    a.screen=ShellScreen::Playing;a.loading=None;a.advance_native_world_clock(0.05);
    assert!(a.parrot_natural.as_ref().is_some_and(|r|r.receipt.is_none()));
    println!("PARROT_NATURAL_APP_OK actual_clock_due={due} native_bodies={} cold_identity=1 no_due_replay=1 no_preplaced_bird=1 conservative_shared_cap=1",rows.len());Ok(())
}

// No user data or existing directory is ever modified by the builder.
#[cfg(feature="qa-parrot-natural-user-stage")]
pub fn prepare_parrot_natural_stage(root:&Path)->Result<(),String>{
    use std::io::Write;
    use crate::{save::PlayerSave,streaming::{ChunkStreamer,StreamConfig}};
    if !root.is_absolute(){return Err("raiz nova absoluta obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    fn put(path:&Path,bytes:&[u8])->Result<(),String>{
        if bytes.is_empty(){return Err("serialização vazia".into());}
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
        f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
    }
    put(&root.join(ROOT),ROOT_SIGN)?;
    let cp=fixture_jungle_chunk().ok_or("Jungle real ausente")?;let(x,z)=cp.origin();
    let mut w=World::new(SEED);let mut streamer=ChunkStreamer::new(StreamConfig{radius:5,unload_margin:1,load_budget:2});
    streamer.prime(&mut w,cp,3);
    let p=Vec3::new(x as f32+40.5,(w.surface_height(x+40,z+8)+1)as f32,z as f32+8.5);
    let here=ChunkPos::from_world(p.block_pos().x,p.block_pos().z);
    streamer.prime(&mut w,here,2);
    let(sx,sy,sz)=crate::generation::find_dry_spawn(SEED).ok_or("spawn original ausente")?;
    let shared=IVec3::new(sx,sy,sz);
    let extra=[crate::vehicle::body(p,0.3,1.8)];
    let mut due=None;
    for n in 1..=1200u64{
        let t=n*400;let mut only_prediction=Vec::new();
        let Some(r)=natural::due_sweep(&w,&streamer,p,shared,0,t,&mut only_prediction,&[],&extra,|_|Persistence::Unknown)else{continue;};
        if r.admitted>0{due=Some((t,only_prediction[0].pos.block_pos()));break;}
    }
    let(t,target)=due.ok_or("Jungle real sem evento selecionado")?;
    // Only the due tick is installed. The previous history is explicitly
    // unknown; no native parrot is written to the stage or injected into App.
    let clock=Clock::from_parts(6000,t-1,0,false).map_err(|_|"relógio fixture")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio recusado".into());}
    w.engine_occupation=EngineOccupation::restore(clock,false,t-1,&[]);
    let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_SEEDS,64));
    let d=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5)-p;
    let player=PlayerSave::new(p,(-d.x).atan2(-d.z),0.,Vec3::new(sx as f32+0.5,sy as f32,sz as f32+0.5),survival);
    let entry=crate::shell::create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    put(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;
    put(&entry.dir.join(SCENE),SCENE_SIGN)?;
    let guide=format!("Papagaio - geração natural\n\nComece parado. Um papagaio deve nascer na selva, longe do jogador, no próximo evento de geração. Use F3 para ir à coordenada registrada no jogo.log. A previsão inicial da bancada é X={} Y={} interno (F3={}) Z={}; a posição real pode mudar se você começar a andar. O jogo não coloca um papagaio antes da abertura. Salve e reabra para verificar que o mesmo animal persiste.\n",target.x,target.y,target.y-64,target.z);
    put(&root.join("PAPAGAIO-NATURAL.txt"),guide.as_bytes())?;
    println!("PARROT_NATURAL_STAGE_OK worlds=1 due={t} predicted={},{},{} native_bodies=0 actual_generated_jungle=1",target.x,target.y,target.z);
    Ok(())
}
#[cfg(feature="qa-parrot-natural-user-stage")]
pub fn parrot_natural_stage_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root required")?;
    if !marker(&root.join("qa-parrot-natural-stage-proof.txt"),b"TECHCRAFT PARROT NATURAL STAGE DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let entry=entries.into_iter().find(|e|e.name==NAME).ok_or("bancada natural ausente")?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("parrot-natural-stage-audio.cfg"))));
    let open=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;
        Ok(a)
    };
    let mut a=open()?;let initial=a.native_clock.ok_or("relógio ausente")?;
    assert_eq!(initial.simulated_ticks()%400,399);
    assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Parrot));
    a.screen=ShellScreen::Paused;a.update(0.1);assert_eq!(a.native_clock,Some(initial));
    a.screen=ShellScreen::Playing;a.grabbed=true;
    a.update(0.05);
    let (t,r)=a.parrot_natural.as_ref().and_then(|r|r.receipt).ok_or("evento realizado ausente")?;
    assert_eq!(t,initial.simulated_ticks()+1);
    let rows=crate::parrot_archive::snapshot(&a.mobs);
    assert!(!rows.is_empty(),"natural receipt {r:?}");assert_eq!(rows.len(),usize::from(r.admitted));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(crate::parrot_archive::snapshot(&a.mobs),rows);
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),t);
    a.update(0.05);assert!(a.parrot_natural.as_ref().is_some_and(|r|r.receipt.is_none()));
    assert_eq!(crate::parrot_archive::snapshot(&a.mobs).len(),rows.len());
    println!("PARROT_NATURAL_STAGE_OPEN_OK real_update=1 due={t} bodies={} pause=1 no_preplaced=1 cold_identity=1 no_replay=1",rows.len());
    Ok(())
}
