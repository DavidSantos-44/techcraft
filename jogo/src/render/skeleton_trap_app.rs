//! Signed preview: one actual armed skeleton horse, native tick trigger,
//! mounted skeleton objects, source impulse movement, visual-only flash,
//! and exact cold STG1 equipment ownership. The ordinary storm scheduler
//! and full gear effects remain separate; never enable in a personal world.
use super::*;
use crate::{horse::{HorseFleet,TrapClock,TrapTick,PlayerObservation,TrapReceipt},equine_cargo::Species,
    horse_breeding::{Attributes,Life,Phenotype,Record},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const ROOT:&str="skeleton-trap-bancada.cfg";const SCENE:&str="skeleton-trap-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT SKELETON TRAP DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT SKELETON TRAP ROOM 1\n";
const NAME:&str="Cavalo esqueleto - armadilha e cavaleiros";const SEED:u64=956;
#[cfg(feature="qa-skeleton-trap-embedded-app")] const ARROW_NAME:&str="Flechas - parede e recuperação";
#[cfg(feature="qa-skeleton-trap-embedded-app")] const ARROW_SIGN:&[u8]=b"TECHCRAFT EMBEDDED ARROW ROOM 1\n";
#[cfg(feature="qa-skeleton-trap-storm-app")] const STORM_NAME:&str="Cavalo esqueleto - tempestade natural";
#[cfg(feature="qa-skeleton-trap-storm-app")] const STORM_SIGN:&[u8]=b"TECHCRAFT SKELETON TRAP STORM ROOM 1\n";
const HORSE:u32=956101;
const P:Vec3=Vec3::new(16.5,220.,16.5);
pub(super) struct Runtime{path:std::path::PathBuf,clocks:Vec<TrapClock>,receipt:Option<TrapReceipt>,lightning_count:u32,
    #[cfg(feature="qa-skeleton-trap-storm-app")] storm:bool,
    #[cfg(feature="qa-skeleton-trap-storm-app")] storm_strikes:u32}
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
pub(super) fn claims(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::skeleton_trap_header(path)}
#[cfg(feature="qa-skeleton-trap-storm-app")]
fn storm_path(path:&Path)->bool{
    path.parent().is_some_and(|p|p.file_name().and_then(|v|v.to_str())==Some(crate::shell::sanitize_world_name(STORM_NAME).as_str())&&marker(&p.join(SCENE),STORM_SIGN))
}
#[cfg(feature="qa-skeleton-trap-embedded-app")]
fn arrow_path(path:&Path)->bool{path.parent().is_some_and(|p|p.file_name().and_then(|v|v.to_str())==Some(crate::shell::sanitize_world_name(ARROW_NAME).as_str())&&marker(&p.join(SCENE),ARROW_SIGN))}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};
    #[cfg(feature="qa-skeleton-trap-storm-app")] let storm=storm_path(path);
    #[cfg(not(feature="qa-skeleton-trap-storm-app"))] let storm=false;
    #[cfg(feature="qa-skeleton-trap-storm-app")] let (name,sign)=if storm{(STORM_NAME,STORM_SIGN)}else{(NAME,SCENE_SIGN)};
    #[cfg(not(feature="qa-skeleton-trap-storm-app"))] let (name,sign)=(NAME,SCENE_SIGN);
    #[cfg(feature="qa-skeleton-trap-embedded-app")] let(name,sign)=if arrow_path(path){(ARROW_NAME,ARROW_SIGN)}else{(name,sign)};
    let _=storm;let slug=crate::shell::sanitize_world_name(name);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),sign)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["equine-cargo-cena.cfg","equine-breed-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !signed(path){return Err("STQ1 fora da bancada descartável assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let w=&g.world;let a=w.skeleton_trap_archive();let clock=w.native_clock.ok_or("relógio ausente")?;
    if !a.riders.is_empty()&&w.skeleton_gear_archive().len()!=a.riders.len(){return Err("Cavaleiros sem equipamento nativo".into());}
    #[cfg(feature="qa-skeleton-trap-storm-app")] let storm=storm_path(path);
    #[cfg(not(feature="qa-skeleton-trap-storm-app"))] let storm=false;
    #[cfg(feature="qa-skeleton-trap-embedded-app")] let arrow=arrow_path(path);
    #[cfg(not(feature="qa-skeleton-trap-embedded-app"))] let arrow=false;
    if arrow&&(!w.horse_records().is_empty()||!w.equine_archive().is_empty()||!a.armed.is_empty()||!a.riders.is_empty()||!a.motion.is_empty()){return Err("Parede não aceita armadilha ou cavalos".into());}
    if g.base_seed!=SEED||w.seed!=SEED||g.dimension!=Dimension::Overworld
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!g.village_mobs.is_empty()||!w.farm_records().is_empty()
        ||!(matches!(w.horse_records().len(),1|4)||(storm||arrow)&&w.horse_records().is_empty())
        ||w.horse_records().iter().any(|b|!(HORSE..=HORSE+3).contains(&b.id))
        ||w.horse_records().iter().filter(|b|b.health>0.).any(|b|!w.equine_archive().iter().any(|v|v.id==b.id&&v.species==Species::Skeleton))
        ||w.equine_archive().iter().any(|v|v.species!=Species::Skeleton)
        ||a.armed.len()>1||a.riders.len()>4||a.motion.len()>3
        ||a.armed.iter().any(|r|r.horse!=HORSE||r.last!=clock.simulated_ticks())
        ||w.horse_records().iter().any(|b|b.health>0.&&!b.tamed&&!a.armed.iter().any(|r|r.horse==b.id))
        ||g.others.iter().any(|d|!d.world.skeleton_gear_archive().is_empty()||!d.world.skeleton_trap_archive().is_empty()||!d.world.horse_records().is_empty()||!d.world.equine_archive().is_empty()){
        return Err("Estado incompatível com a bancada do cavalo-esqueleto".into())
    }
    Ok(true)
}
fn next_unit(state:&mut u64)->f64{
    // Stable runtime stream per completed trigger, not original Java seed
    // parity. Each native triangle receives two unbiased 53-bit draws.
    *state=state.wrapping_add(0x9e3779b97f4a7c15);
    let mut x=*state;x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);
    ((x^(x>>31))>>11)as f64*(1./9007199254740992.)
}
impl App{
    fn skeleton_trap_active(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.horses.equine_stage_active()
            &&self.skeleton_trap.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|e.save_path==r.path))
    }
    pub(super) fn bind_skeleton_trap(&mut self,path:&Path)->Result<(),String>{
        if !signed(path)||self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld||!self.horses.equine_stage_active(){return Err("bancada de armadilha inválida".into())}
        let gear=self.world.take_skeleton_gear_archive();let a=self.world.take_skeleton_trap_archive();
        let clocks=self.horses.restore_skeleton_trap_archive(&mut self.mobs,&a,&self.items).ok_or("vínculo nativo inválido")?;
        if !crate::horse::skeleton_equipment::restore_gear_records(&mut self.mobs,&gear,&self.items){return Err("Equipamento sem proprietário nativo".into());}
        self.skeleton_trap=Some(Runtime{path:path.to_path_buf(),clocks,receipt:None,lightning_count:0,
            #[cfg(feature="qa-skeleton-trap-storm-app")] storm:storm_path(path),
            #[cfg(feature="qa-skeleton-trap-storm-app")] storm_strikes:0});
        self.eco=None;self.eco_texto=None;
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
        Ok(())
    }
    #[cfg(feature="qa-skeleton-trap-storm-app")]
    pub(super) fn skeleton_storm_active(&self)->bool{
        self.skeleton_trap_active()&&self.skeleton_trap.as_ref().is_some_and(|r|r.storm)
    }
    pub(super) fn complete_skeleton_trap_ticks(&mut self,before:u64,clock:crate::native_world_clock::Clock){
        if !self.skeleton_trap_active(){return}
        let Some(mut state)=self.skeleton_trap.take()else{return};
        let player=PlayerObservation{pos:self.player.pos,alive:!self.survival.is_dead(),spectator:false};
        for tick in before.saturating_add(1)..=clock.simulated_ticks(){
            let active=|p:Vec3|{let b=p.block_pos();self.streamer.is_active(ChunkPos::from_world(b.x,b.z))};
            #[cfg(feature="qa-skeleton-trap-sun")] {
                let day=if clock.daylight(){clock.day_ticks().saturating_sub(clock.simulated_ticks()-tick)}else{clock.day_ticks()};
                let rain=if matches!(self.weather.kind,crate::weather::WeatherKind::Rain|crate::weather::WeatherKind::Thunder){self.weather.intensity}else{0.};
                let thunder=if self.weather.kind==crate::weather::WeatherKind::Thunder{rain}else{0.};
                let full_day=crate::phantom_attempt::java_overworld_sky_darken(day,rain,thunder)==Some(0);
                for m in self.mobs.iter_mut().filter(|m|m.trap_rider&&m.trap_equipment.is_some()&&m.health>0.){
                    if !active(m.pos)||!self.world.is_resident(m.pos.block_pos()){continue;}
                    let head=(m.pos+Vec3::new(0.,m.def().height,0.)).block_pos();
                    let open=self.world.is_resident(head)&&self.world.get_light(head).0==15&&self.world.surface_height(head.x,head.z)<head.y;
                    let local_precip=crate::weather::precipitation_at(self.weather.kind,crate::biome::biome_at(self.world.seed,head.x,head.z))==crate::weather::Precipitation::Rain;
                    let wet=crate::fluid::water_contains_point(&self.world,m.pos)||crate::fluid::water_contains_point(&self.world,m.pos+Vec3::new(0.,1.5,0.))||(rain>0.&&open&&local_precip);
                    let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^m.id,tick,ChunkPos::from_world(head.x,head.z));
                    let _=m.complete_selected_trap_sun(crate::horse::skeleton_equipment::SunObservation{day:full_day,sky_visible:open,wet,brightness:if open{1.}else{0.}},&mut draw);
                }
            }
            #[cfg(feature="qa-skeleton-trap-credit")]
            for m in self.mobs.iter_mut().filter(|m|m.trap_rider&&active(m.pos)&&self.world.is_resident(m.pos.block_pos())){m.selected_trap_credit_tick();}
            self.horses.advance_skeleton_damage_windows(&self.world,&mut self.mobs,&active);
            self.horses.sync_selected_skeleton_mounts(&mut self.mobs);
            self.horses.advance_skeleton_impulses(&self.world,&active);
            self.horses.sync_selected_skeleton_mounts(&mut self.mobs);
            for c in &mut state.clocks{
                if !c.armed(){continue}
                let id=c.horse;
                let Some(body)=self.horses.records().iter().find(|h|h.id==id&&h.health>0.).copied()else{continue};
                let resident=active(body.pos)&&self.world.is_resident(body.pos.block_pos());
                let nearby=player.near(body.pos);let mut receipt=None;
                let mut seed=self.base_seed^tick.rotate_left(17)^u64::from(id);
                let b=body.pos.block_pos();let cp=ChunkPos::from_world(b.x,b.z);
                let day=if clock.daylight(){clock.day_ticks().saturating_sub(clock.simulated_ticks()-tick)}else{clock.day_ticks()};
                let inhabited=self.world.engine_occupation.as_ref().and_then(|l|l.at(cp,&self.world,&self.streamer)).and_then(|n|{
                    let missing=crate::phantom_attempt::java_chunk_occupation_delta(clock.simulated_ticks()-tick,cp,true,true,[[self.player.pos.x as f64,self.player.pos.z as f64]]);
                    n.checked_sub(missing)
                });
                let effective=inhabited.map(|n|crate::phantom_attempt::java_regional_difficulty_at(self.settings.difficulty,day,Some(n)));
                let result=c.complete(tick,resident,nearby,||{
                    let Some(effective)=effective else{return false};
                    let mut draws=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^u64::from(id),tick,cp);
                    receipt=self.horses.commit_selected_equipped_skeleton_trap(id,&self.world,&mut self.mobs,256,||next_unit(&mut seed),&self.items,effective,&mut draws);receipt.is_some()
                });
                if result==TrapTick::Triggered{
                    if let Some(r)=receipt{
                        self.lightning_pos=Some(body.pos);self.weather.flash=1.;
                        self.audio.play(Sound::Thunder,0.9);state.lightning_count+=1;state.receipt=Some(r);
                    }
                }else if result==TrapTick::Expired{let _=self.horses.discard_expired_skeleton_trap(id,&self.items);}
            }
            state.clocks.retain(|c|c.armed()&&self.horses.records().iter().any(|h|h.id==c.horse&&h.health>0.));
            #[cfg(feature="qa-skeleton-trap-storm-app")] if state.storm&&self.horses.records().is_empty()&&self.weather.kind==WeatherKind::Thunder{
                use crate::horse::skeleton_weather::{self,Decision};
                let mut chunks:Vec<_>=self.streamer.active_positions().into_iter().collect();chunks.sort_by_key(|c|(c.x,c.z));
                if let Some(ledger)=&self.world.engine_occupation{
                    for cp in chunks{
                        let decision=skeleton_weather::completed_chunk_candidate(&self.world,&self.streamer,ledger,clock,tick,self.settings.difficulty,
                            self.weather.kind,cp,player,&self.mobs,self.horses.records(),self.settings.difficulty!=crate::shell::Difficulty::Peaceful);
                        if let Decision::Trap(at)=decision{
                            let mut seed=self.base_seed^tick.rotate_left(17)^u64::from(HORSE);
                            if let Some(trap)=skeleton_weather::admit_selected(&self.world,&mut self.horses,decision,tick,HORSE,
                                ||next_unit(&mut seed),|p|self.streamer.is_active(ChunkPos::from_world(p.x,p.z))){
                                state.clocks.push(trap);state.storm_strikes+=1;
                                self.lightning_pos=Some(Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5));self.weather.flash=1.;
                                self.audio.play(Sound::Thunder,0.9);break
                            }
                        }
                    }
                }
            }
        }
        self.skeleton_trap=Some(state);
    }
    pub(super) fn sync_skeleton_trap_after_mobs(&mut self){
        if self.skeleton_trap_active(){self.horses.sync_selected_skeleton_mounts(&mut self.mobs);}
    }
    pub(super) fn archive_skeleton_trap(&mut self)->bool{
        if self.skeleton_trap.is_none(){
            return self.world.skeleton_gear_archive().is_empty()&&self.world.skeleton_trap_archive().is_empty()&&!self.mobs.iter().any(|m|m.trap_rider||m.trap_equipment.is_some())
                &&self.inactive.iter().all(|d|d.world.skeleton_gear_archive().is_empty()&&d.world.skeleton_trap_archive().is_empty()&&!d.mobs.iter().any(|m|m.trap_rider||m.trap_equipment.is_some()));
        }
        if !self.skeleton_trap_active()||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path)){return false}
        self.horses.sync_selected_skeleton_mounts(&mut self.mobs);
        let state=self.skeleton_trap.as_mut().unwrap();
        state.clocks.retain(|c|c.armed()&&self.horses.records().iter().any(|h|h.id==c.horse&&h.health>0.));
        let Some((a,gear))=self.horses.skeleton_trap_and_gear_archive(&state.clocks,&self.mobs,&self.items)else{return false};
        let Ok(v)=self.horses.equine_archive(&self.items)else{return false};
        self.world.replace_skeleton_trap_and_gear_archives(self.horses.records(),self.horses.native_archive(),&v,a,&gear,&self.items)
    }
}
#[cfg(feature="qa-skeleton-trap-storm-app")]
fn prepare_storm_room(root:&Path)->Result<(),String>{
    use crate::{horse::skeleton_weather::{self,Decision},streaming::{ChunkStreamer,StreamConfig},slime_population::EngineOccupation,shell::Difficulty};
    let initial=crate::native_world_clock::Clock::from_parts(18000,0,0,false).map_err(|_|"clock")?;
    let mut chosen=None;
    for &(tick,cx,cz) in skeleton_weather::STAGE_WITNESSES{
        let cp=ChunkPos::new(cx,cz);let (x,z)=skeleton_weather::selected_column(SEED,tick,cp).ok_or("column")?;
        if crate::weather::precipitation_at(WeatherKind::Thunder,crate::biome::biome_at(SEED,x,z))!=crate::weather::Precipitation::Rain{continue}
        let mut w=World::new(SEED);let mut streamer=ChunkStreamer::new(StreamConfig{radius:3,unload_margin:0,load_budget:2});
        streamer.prime(&mut w,cp,2);w.relight_area(cp);
        let at=IVec3::new(x,w.surface_height(x,z)+1,z);
        let feet=Vec3::new(x as f32+14.5,(w.surface_height(x+14,z)+1)as f32,z as f32+0.5);
        if feet.y<1.||w.get_block(feet.block_pos())!=crate::block::AIR||w.get_block(feet.block_pos()+IVec3::new(0,1,0))!=crate::block::AIR{continue}
        let player=PlayerObservation{pos:feet,alive:true,spectator:false};
        let mut clock=initial;let mut ledger=EngineOccupation::new(clock).ok_or("known initial occupation")?;
        let mut ok=true;for _ in 0..tick{
            clock.advance_completed_frame(0.05).map_err(|_|"tick")?;ok&=ledger.completed(&w,&streamer,feet,clock);
        }
        if !ok{continue}
        if skeleton_weather::completed_chunk_candidate(&w,&streamer,&ledger,clock,tick,Difficulty::Normal,WeatherKind::Thunder,cp,player,&[],&[],true)!=Decision::Trap(at){continue}
        // The saved history is genuinely empty at tick zero; the witness
        // above only verified the future generated dry candidate.
        if !crate::native_world_clock::prepare_ordinary_preview(&mut w,initial){continue}
        w.engine_occupation=EngineOccupation::new(initial);
        chosen=Some((w,at,feet));break
    }
    let (w,at,feet)=chosen.ok_or("nenhum local natural válido da tempestade")?;
    assert!(w.horse_records().is_empty());
    let reg=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_DIAMOND_SWORD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&reg,crate::item::ITEM_SADDLE,3));
    #[cfg(feature="qa-skeleton-trap-player-bow")] {st.inventory.slots[2]=Some(ItemStack::new(&reg,crate::item::ITEM_ARROW,16));st.inventory.slots[3]=Some(ItemStack::new(&reg,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,8));}
    let v=Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,st);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions_weather(SEED,&w,Some(&player),&extras,&[],&Weather::from_save(WeatherKind::Thunder,120.,SEED));
    let e=create_world_entry(&root.join("mundos"),STORM_NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),STORM_SIGN)?;
    println!("SKELETON_TRAP_STORM_STAGE_OK no_preplaced=1 seed=956 tick=0 target={at:?}");Ok(())
}
#[cfg(feature="qa-skeleton-trap-storm-app")]
fn storm_open_proof(root:&Path)->Result<(),String>{
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==STORM_NAME).ok_or("storm room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("skeleton-trap-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open()?;assert!(a.skeleton_storm_active());assert!(a.horses.records().is_empty());assert!(a.mobs.is_empty());
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),0);assert_eq!(a.weather.kind,WeatherKind::Thunder);
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert!(a.horses.records().is_empty());
    a.screen=ShellScreen::Playing;assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert!(a.horses.records().is_empty());for _ in 0..24{
        assert!(a.update_world_if_playing(0.05));if !a.horses.records().is_empty(){break;}
    }
    assert_eq!(a.horses.records().len(),1,"actual unmodified chunk tick did not admit the trap");assert!(a.mobs.is_empty());
    let state=a.skeleton_trap.as_ref().unwrap();assert_eq!(state.storm_strikes,1);assert_eq!(state.clocks.len(),1);assert_eq!(state.clocks[0].elapsed(),0);
    let body=a.horses.records()[0];assert!(!body.tamed);assert_eq!(a.horses.equine(body.id).unwrap().species(),Species::Skeleton);
    let born_tick=a.native_clock.unwrap().simulated_ticks();assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(a.horses.records(),&[body]);assert_eq!(a.skeleton_trap.as_ref().unwrap().storm_strikes,0);assert_eq!(a.native_clock.unwrap().simulated_ticks(),born_tick);
    a.player.pos=body.pos+Vec3::new(0.,0.,8.);a.player.on_ground=true;
    assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.records().len(),4);assert_eq!(a.mobs.iter().filter(|m|m.trap_rider).count(),4);
    assert_eq!(a.skeleton_trap.as_ref().unwrap().lightning_count,1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
    assert_eq!(a.horses.records().len(),4);assert_eq!(a.mobs.iter().filter(|m|m.trap_rider).count(),4);assert_eq!(a.skeleton_trap.as_ref().unwrap().storm_strikes,0);
    println!("SKELETON_TRAP_STORM_APP_OK no_preplaced=1 genuine_draw=1 completed_clock=1 cold_armed=1 group=4 no_replay=1 old_ambience_isolated=1");Ok(())
}

#[cfg(feature="qa-skeleton-trap-item-app")]
impl App{
    fn skeleton_item_rows(&self)->Option<save::skeleton_item_profile::Rows>{
        use save::skeleton_item_profile::{Key,Rows,core};
        use crate::item::{ArmorSlot,ItemComponents};
        if !self.skeleton_trap_active()||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))
            ||self.ui_open||self.cursor_stack.is_some()||self.craft_grid.cells.iter().any(Option::is_some)
            ||self.cpu_grid.iter().any(Option::is_some)||self.trade_session.inputs.iter().any(Option::is_some)
            ||[self.smithing.template,self.smithing.base,self.smithing.addition].into_iter().any(|s|s.is_some())
            ||self.shulker_session.is_some()||self.city_profile.is_some()||self.phantom_timing.is_some()
            ||self.advancement_session.is_some()||self.eco.is_some()||self.eco_texto.is_some(){return None;}
        let mut rows=Rows::new();let mut push=|key:Key,s:ItemStack|->Option<()>{
            if s.components.is_empty(){return Some(())}
            if ItemComponents::restore_skeleton_gear(core(s),s.components.bytes(),&self.items)!=Some(s){return None}
            if rows.insert(key,s).is_some(){return None}Some(())
        };
        for (i,s) in self.survival.inventory.slots.iter().enumerate(){if let Some(s)=s{push(Key::Inventory(i as u16),*s)?;}}
        for (i,s) in self.survival.armor.iter().enumerate(){if let Some(s)=s{
            if !s.components.is_empty()&&(i!=ArmorSlot::Helmet as usize||s.item!=crate::item::ITEM_IRON_HELMET){return None}
            if i==ArmorSlot::Helmet as usize{push(Key::Equipment(i as u8),*s)?;}
        }}
        if let Some(s)=self.survival.offhand(){push(Key::Offhand,s)?;}
        if let Some(c)=self.survival.ender_storage(){for(i,s)in c.slots.iter().enumerate(){if let Some(s)=s{push(Key::Ender(i as u8),*s)?;}}}
        for (&p,c) in &self.chests{for (i,s) in c.slots.iter().enumerate(){if let Some(s)=s{
            if !s.components.is_empty()&&(!self.world.is_resident(p)||!(crate::block::is_chest(self.world.get_block(p))||crate::barrel::is_barrel(self.world.get_block(p)))){return None}
            push(Key::Chest{pos:[p.x,p.y,p.z],slot:i as u8},*s)?;
        }}}
        for(i,d)in self.drops.iter().enumerate(){if !d.stack.components.is_empty(){push(Key::Drop(u16::try_from(i).ok()?),d.stack)?;}}
        if rows.len()>1024{return None}
        let mut claims=Vec::new();save::collect_typed_survival(&self.survival,&mut claims);
        let extras=save::SaveExtras{furnaces:&self.furnaces,chests:&self.chests,button_timers:self.redstone.button_timers(),enchanting:&self.enchanting,
            anvils:&self.anvils,tech:Some(&self.tech),village:Some(save::VillageSave{state:&self.village,mobs:&self.mobs}),endgame:Some(&self.endgame),
            structures:Some(&self.structures),brewing:Some(&self.brewing),wither:self.wither.as_ref(),beacons:Some(&self.beacons)};
        save::collect_typed_dim(&self.world,&extras,Some(&self.drops),&mut claims);
        if self.world.drop_records().iter().any(|d|!d.stack.components.is_empty())
            ||self.campfires.records().any(|r|r.slots.iter().flatten().any(|s|!s.input.components.is_empty())){return None}
        for d in &self.inactive{
            let extras=save::SaveExtras{furnaces:&d.furnaces,chests:&d.chests,button_timers:d.redstone.button_timers(),enchanting:&d.enchanting,
                anvils:&d.anvils,tech:Some(&d.tech),village:Some(save::VillageSave{state:&d.village,mobs:&d.mobs}),endgame:Some(&d.endgame),
                structures:Some(&d.structures),brewing:Some(&d.brewing),wither:d.wither.as_ref(),beacons:Some(&d.beacons)};
            save::collect_typed_dim(&d.world,&extras,Some(&d.drops),&mut claims);
            if d.world.drop_records().iter().any(|r|!r.stack.components.is_empty())||d.campfires.records().any(|r|r.slots.iter().flatten().any(|s|!s.input.components.is_empty())){return None;}
        }
        for s in rows.values(){let i=claims.iter().position(|v|v==s)?;claims.swap_remove(i);}
        if !claims.is_empty(){return None}Some(rows)
    }
    fn skeleton_item_live_slot(&mut self,key:save::skeleton_item_profile::Key)->Option<&mut ItemStack>{
        use save::skeleton_item_profile::Key;match key{
            Key::Inventory(i)=>self.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
            Key::Equipment(i) if i==crate::item::ArmorSlot::Helmet as u8=>self.survival.armor.get_mut(i as usize)?.as_mut(),
            Key::Offhand=>self.survival.offhand_slot_mut().as_mut(),
            Key::Ender(i)=>self.survival.skeleton_item_ender_mut()?.slots.get_mut(i as usize)?.as_mut(),
            Key::Chest{pos:[x,y,z],slot}=>self.chests.get_mut(&IVec3::new(x,y,z))?.slots.get_mut(slot as usize)?.as_mut(),
            Key::Drop(i)=>Some(&mut self.drops.get_mut(i as usize)?.stack),_=>None,
        }
    }
    pub(super) fn save_skeleton_trap_items(&mut self)->bool{
        use save::skeleton_item_profile::core;
        let Some(path)=self.current_world.as_ref().map(|e|e.save_path.clone())else{return false;};
        if !signed(&path){return false}
        let Ok(old)=std::fs::read(&path)else{return false;};let hash=crate::updater::sha256_hex(&old);
        self.close_ui();
        let Some(rows)=self.skeleton_item_rows()else{
            self.show_error("NÃO DEU PARA SALVAR","Item do cavaleiro em recipiente ainda não certificado. Retire-o e tente novamente; arquivo anterior preservado.".into(),ShellScreen::Paused);return false;
        };
        for (&key,&s) in &rows{if self.skeleton_item_live_slot(key).copied()!=Some(s){return false;}}
        for (&key,&s) in &rows{*self.skeleton_item_live_slot(key).expect("validated slot")=core(s);}
        let result=self.save_game_native(None,#[cfg(feature="qa-feather-runtime-room")] None,Some((&hash,&rows)));
        for (&key,&s) in &rows{let slot=self.skeleton_item_live_slot(key).expect("stable save slot");
            assert_eq!(*slot,core(s));*slot=s;}
        result
    }
}


pub fn prepare_skeleton_trap_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),3);
    for x in 0..40{for z in 0..40{for y in 219..227{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(1,1));
    let clock=crate::native_world_clock::Clock::from_parts(18000,0,0,false).map_err(|_|"relógio")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into())}
    #[cfg(feature="qa-slime-occupation-native")] {w.engine_occupation=crate::slime_population::EngineOccupation::new(clock);}
    let reg=crate::item::ItemRegistry::new();let mut fleet=HorseFleet::new(SEED);
    let record=Record{id:HORSE,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.20000000298023224}};
    let arm=fleet.arm_selected_skeleton_trap(HORSE,P,record,0).ok_or("armadilha inválida")?;
    let a=fleet.skeleton_trap_archive(&[arm],&[],&reg).ok_or("arquivo inicial")?;
    if !w.replace_skeleton_trap_archives(fleet.records(),fleet.native_archive(),&fleet.equine_archive(&reg).map_err(|e|format!("{e:?}"))?,a,&reg){return Err("arquivo inválido".into())}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_DIAMOND_SWORD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&reg,crate::item::ITEM_SADDLE,3));
    #[cfg(feature="qa-skeleton-trap-player-bow")] {st.inventory.slots[2]=Some(ItemStack::new(&reg,crate::item::ITEM_ARROW,16));st.inventory.slots[3]=Some(ItemStack::new(&reg,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,8));}
    let feet=P+Vec3::new(0.,0.,14.);let d=P+Vec3::new(0.,0.75,0.)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    #[cfg(feature="qa-skeleton-trap-storm-app")] prepare_storm_room(root)?;
    #[cfg(feature="qa-skeleton-trap-embedded-app")] prepare_arrow_room(root)?;
    println!("SKELETON_TRAP_STAGE_OK worlds=1 armed=1 no_preplaced_riders=1");Ok(())
}
pub fn skeleton_trap_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-skeleton-trap-proof.txt"),b"TECHCRAFT SKELETON TRAP DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("skeleton-trap-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)};
    let mut a=open()?;assert_eq!(a.horses.records().len(),1);assert!(a.mobs.is_empty());assert_eq!(a.skeleton_trap.as_ref().unwrap().clocks.len(),1);
    assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.records().len(),1);
    let ticks=a.native_clock.unwrap().simulated_ticks();assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),ticks);assert_eq!(a.skeleton_trap.as_ref().unwrap().clocks[0].elapsed(),1);
    a.screen=ShellScreen::Paused;a.player.pos=P+Vec3::new(0.,0.,9.);assert!(!a.update_world_if_playing(0.1));assert_eq!(a.horses.records().len(),1);
    a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));
    assert_eq!(a.horses.records().len(),4);assert_eq!(a.mobs.iter().filter(|m|m.trap_rider&&m.trap_mount.is_some()).count(),4);
    let runtime=a.skeleton_trap.as_ref().unwrap();assert_eq!(runtime.lightning_count,1);assert!(runtime.clocks.is_empty());assert!(runtime.receipt.as_ref().unwrap().lightning_visual_only);
    assert_eq!(a.lightning_pos,Some(P));assert!(a.weather.flash>0.);
    let triggered=a.horses.skeleton_trap_and_gear_archive(&[],&a.mobs,&a.items).unwrap();assert_eq!(triggered.0.motion.len(),3);assert_eq!(triggered.1.len(),4);
    assert!(a.mobs.iter().all(|m|m.trap_equipment.as_ref().is_some_and(|g|g.bow().0.item==crate::item::ITEM_BOW&&g.helmet().is_some_and(|h|h.0.item==crate::item::ITEM_IRON_HELMET))));
    assert!(a.mobs.iter().all(|m|m.trap_damage.is_some_and(|d|d.ticks()==60)));
    a.player.pos=P+Vec3::new(0.,0.,13.);a.player.on_ground=true;
    #[cfg(feature="qa-skeleton-trap-arrows")]{
        for _ in 0..45{if a.endgame.projectiles.iter().any(|p|p.trap_arrow.is_some()){break}assert!(a.update_world_if_playing(0.05));}
        assert!(a.endgame.projectiles.iter().any(|p|p.trap_arrow.is_some()),"equipped native volley absent");
    }
    let before=a.horses.skeleton_trap_and_gear_archive(&[],&a.mobs,&a.items).unwrap();
    let flight=a.endgame.projectiles.clone();let bodies=a.horses.records().to_vec();assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(a.endgame.projectiles,flight);
    assert_eq!(a.horses.records(),&bodies);assert_eq!(a.horses.skeleton_trap_and_gear_archive(&[],&a.mobs,&a.items),Some(before));
    assert!(a.mobs.iter().all(|m|m.trap_damage.is_some_and(|d|d.ticks()==0)));
    for _ in 0..18{assert!(a.update_world_if_playing(0.05));}
    assert_eq!(a.horses.records().len(),4);assert_eq!(a.skeleton_trap.as_ref().unwrap().lightning_count,0);
    assert!(a.horses.records().iter().skip(1).any(|h|(h.pos-P).length()>0.2));
    #[cfg(feature="qa-skeleton-trap-item-app")]{
        use crate::endgame::{Projectile,ProjectileKind,ProjectileOrigin};
        let index={let ar=&mut *a;let items=&ar.items;ar.mobs.iter_mut().position(|m|m.qa_select_credited_gear_kind(items,crate::horse::skeleton_equipment::Gear::Bow)).ok_or("no actual typed bow loot witness")?};
        let pos=a.mobs[index].pos;let id=a.mobs[index].id;
        let mut shot=Projectile::skeleton_arrow(pos-Vec3::new(1.,0.,0.),pos);
        shot.kind=ProjectileKind::PlayerArrow;shot.origin=ProjectileOrigin::Player;
        a.hit_causal_arrow_mob(index,1000.,&shot,None);
        assert!(!a.mobs.iter().any(|m|m.id==id),"native death absent");
        let ground:Vec<_>=a.drops.iter().filter(|d|!d.stack.components.is_empty()).map(|d|d.stack).collect();
        assert!(!ground.is_empty(),"typed equipment must drop through actual mob death");
        assert!(a.save_game(),"{}",a.error_message);drop(a);let mut reopened=open()?;
        let restored:Vec<_>=reopened.drops.iter().filter(|d|!d.stack.components.is_empty()).map(|d|d.stack).collect();
        assert_eq!(ground,restored);
        for d in &mut reopened.drops{d.pickup_delay=0.;}
        // Native collection uses actual inventory and resident world.
        let near=reopened.drops.iter().find(|d|!d.stack.components.is_empty()).unwrap().pos;
        {let ar=&mut *reopened;crate::drops::update_drops(&mut ar.drops,&ar.world,near,&mut ar.survival.inventory,&ar.items,0.05);}
        let collected:Vec<_>=reopened.survival.inventory.slots.iter().flatten().filter(|s|!s.components.is_empty()).copied().collect();
        assert!(!collected.is_empty());for c in &collected{assert!(ground.contains(c));}
        assert!(reopened.save_game(),"{}",reopened.error_message);drop(reopened);a=open()?;
        let cold:Vec<_>=a.survival.inventory.slots.iter().flatten().filter(|s|!s.components.is_empty()).copied().collect();
        assert_eq!(cold,collected);
        for &item in &cold{let view=a.slot_view(Some(item));let levels=item.components.skeleton_gear().unwrap().1;
            assert_eq!(view.typed_gear,Some(levels));assert_eq!(view.enchanted,levels.iter().next().is_some());}
        println!("SKELETON_TRAP_GEAR_TOOLTIP_APP_OK actual_inventory_view=1 source_levels_exact=1");
        let left:Vec<_>=a.drops.iter().filter(|d|!d.stack.components.is_empty()).map(|d|d.stack).collect();
        let mut all=cold.clone();all.extend(left);assert_eq!(all.len(),ground.len());
        for s in &ground{let n=all.iter().position(|v|v==s).expect("no loss or duplicate");all.remove(n);}assert!(all.is_empty());
        println!("SKELETON_TRAP_ITEM_APP_OK native_player_arrow_kill=1 typed_ground_cold=1 native_pickup=1 inventory_cold=1 exact_multiset=1");
        #[cfg(feature="qa-skeleton-trap-credit")]{
            let index={let ar=&mut *a;let items=&ar.items;ar.mobs.iter_mut().position(|m|m.qa_select_credited_gear_kind(items,crate::horse::skeleton_equipment::Gear::IronHelmet)).ok_or("recent player credit helmet witness")?};
            let p=a.mobs[index].pos;let id=a.mobs[index].id;
            let mut shot=Projectile::skeleton_arrow(p-Vec3::new(1.,0.,0.),p);shot.kind=ProjectileKind::PlayerArrow;shot.origin=ProjectileOrigin::Player;
            a.hit_causal_arrow_mob(index,1.,&shot,None);
            assert_eq!(a.mobs[index].trap_player_credit,100);assert!(a.mobs[index].selected_recent_credit());
            let prior=a.drops.iter().filter(|d|!d.stack.components.is_empty()).count();
            assert!(a.mobs[index].hurt(1000.,Vec3::ZERO));
            assert!(a.update_world_if_playing(0.05));
            assert!(!a.mobs.iter().any(|m|m.id==id));
            let after=a.drops.iter().filter(|d|!d.stack.components.is_empty()).count();
            assert!(after>prior,"actual environmental death must retain typed gear/player credit");
            assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
            assert_eq!(a.drops.iter().filter(|d|!d.stack.components.is_empty()).count(),after);
            assert!(a.mobs.iter().all(|m|m.trap_player_credit==0));
            println!("SKELETON_TRAP_CREDIT_APP_OK actual_arrow_credit100=1 actual_ambient_death=1 cold_ground=1 cold_credit_zero=1");
        }
        #[cfg(feature="qa-skeleton-trap-player-bow")]{
            use crate::horse::skeleton_equipment::Gear;
            let index=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.components.skeleton_gear().is_some_and(|(g,_)|g==Gear::Bow))).ok_or("actual dropped bow absent after cold")?;
            a.survival.inventory.slots.swap(0,index);a.survival.inventory.set_selected(0);
            // The stage includes ordinary and spectral arrows; use the
            // native offhand transaction, not a fabricated projectile.
            if let Some(i)=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL)){
                a.survival.inventory.slots.swap(1,i);a.survival.inventory.set_selected(1);
                {let ar=&mut *a;assert!(ar.survival.swap_offhand(&ar.items));}a.survival.inventory.set_selected(0);
            }else{return Err("spectral QA ammo missing".into());}
            let actual=a.survival.inventory.slots[0].unwrap();let levels=actual.components.skeleton_gear().unwrap().1;
            {let ar=&mut *a;assert!(ar.bow_draw.begin_with_offhand(&ar.survival.inventory,ar.survival.mode,ar.survival.offhand()));
                ar.bow_draw.advance(1.,&ar.survival.inventory,ar.survival.mode);}
            let before_ammo=a.survival.offhand().unwrap().count;
            let shot=a.release_player_bow().ok_or("actual selected bow release")?;
            let meta=shot.player_gear_arrow.unwrap();assert_eq!(meta.ammo.item,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL);
            assert_eq!(meta.power,levels.level(crate::horse::skeleton_equipment::Kind::Power));
            assert_eq!(meta.punch,levels.level(crate::horse::skeleton_equipment::Kind::Punch));
            assert!(meta.critical);assert!(shot.recoverable);
            assert_eq!(a.survival.offhand().map_or(0,|s|s.count),before_ammo-1);
            a.endgame.projectiles.push(shot);
            assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
            assert!(a.endgame.projectiles.iter().any(|p|*p==shot),"cold player SPB1 metadata exact");
            println!("SKELETON_TRAP_PLAYER_GEAR_APP_OK real_drop_bow=1 actual_draw_release=1 offhand_spectral=1 cold_SPB1=1");
            #[cfg(feature="qa-skeleton-trap-embedded-app")]{
                let wall=IVec3::new(11,221,8);a.world.set_block_quiet(wall,crate::block::STONE);
                a.player.pos=Vec3::new(8.5,220.,8.5);a.player.vel=Vec3::ZERO;a.player.on_ground=true;
                a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.survival.inventory.set_selected(0);
                {let ar=&mut *a;assert!(ar.bow_draw.begin_with_offhand(&ar.survival.inventory,ar.survival.mode,ar.survival.offhand()));
                    ar.bow_draw.advance(1.,&ar.survival.inventory,ar.survival.mode);}
                let fired=a.release_player_bow().ok_or("second physical bow release")?;
                assert!(fired.player_gear_arrow.is_some_and(|m|m.ammo.item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL));
                a.endgame.projectiles.push(fired);
                for _ in 0..3{assert!(a.update_world_if_playing(0.05));if a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)){break}}
                let embedded=*a.endgame.projectiles.iter().find(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)).ok_or("real wall embed absent")?;
                assert_eq!(embedded.player_gear_ground.unwrap().shake,7);assert!(embedded.recoverable);
                let before=a.survival.inventory.count_item(crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL);
                assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
                assert!(a.endgame.projectiles.iter().any(|p|*p==embedded),"PGE1 cold state altered");
                a.player.pos=Vec3::new(10.5,220.,8.5);a.player.vel=Vec3::ZERO;a.player.on_ground=true;
                for _ in 0..10{assert!(a.update_world_if_playing(0.05));if !a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)){break}}
                assert!(!a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)),"actual player pickup absent");
                assert_eq!(a.survival.inventory.count_item(crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL),before+1);
                assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
                assert!(!a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)));
                assert_eq!(a.survival.inventory.count_item(crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL),before+1);
                println!("SKELETON_TRAP_EMBEDDED_APP_OK actual_held_arrow=1 real_wall=1 cold_PGE1=1 actual_player_pickup=1 no_replay=1");
            }

        }
        #[cfg(feature="qa-skeleton-trap-player-helmet")]{
            use crate::horse::skeleton_equipment::Gear;
            if !a.survival.inventory.slots.iter().flatten().any(|s|s.components.skeleton_gear().is_some_and(|(g,_)|g==Gear::IronHelmet)){
                let near=a.drops.iter().find(|d|d.stack.components.skeleton_gear().is_some_and(|(g,_)|g==Gear::IronHelmet)).ok_or("actual typed helmet ground absent")?.pos;
                for d in &mut a.drops{d.pickup_delay=0.;}
                {let ar=&mut *a;crate::drops::update_drops(&mut ar.drops,&ar.world,near,&mut ar.survival.inventory,&ar.items,0.05);}
            }
            let index=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.components.skeleton_gear().is_some_and(|(g,_)|g==Gear::IronHelmet))).ok_or("actual helmet pickup absent")?;
            a.survival.inventory.slots.swap(1,index);a.survival.inventory.set_selected(1);
            let helmet=a.survival.inventory.slots[1].unwrap();
            {let ar=&mut *a;assert!(ar.survival.equip_held_armor(&ar.items));}
            assert_eq!(a.survival.armor[crate::item::ArmorSlot::Helmet as usize],Some(helmet));
            assert_eq!(a.survival.typed_helmet_levels(),Some(helmet.components.skeleton_gear().unwrap().1));
            a.survival.health=20.;{let ar=&mut *a;let(d,_)=ar.survival.damage_reduced_direct_arrow(4.,&ar.items);assert!(d>0.&&d<=4.);}
            let equipped=a.survival.armor[crate::item::ArmorSlot::Helmet as usize];
            assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
            assert_eq!(a.survival.armor[crate::item::ArmorSlot::Helmet as usize],equipped);
            println!("SKELETON_TRAP_PLAYER_HELMET_APP_OK actual_drop_pickup=1 actual_equip=1 source_arrow_damage=1 cold_armor=1");
        }
    }
    let b=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;let foreign=root.join("foreign-skeleton-proof.dvxl");put(&foreign,&b)?;
    assert!(prepare_open(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,b);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-skeleton-trap-storm-app")] {drop(a);storm_open_proof(root)?;}
    #[cfg(feature="qa-skeleton-trap-embedded-app")] arrow_room_proof(root)?;
    println!("SKELETON_TRAP_ARROW_APP_OK actual_clock=1 native_group=4 cold_STG1_STA1=1 equipped4=1 actual_native_volley=1 cold_flight_exact=1 source_window60_cold0=1 no_replay=1 foreign_refused=1");Ok(())
}

#[cfg(feature="qa-skeleton-trap-embedded-app")]
fn prepare_arrow_room(root:&Path)->Result<(),String>{
    use crate::horse::skeleton_equipment::{Gear,Kind,Levels,typed_gear_stack};
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),3);
    for x in 0..28{for z in 0..28{for y in 219..226{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    for z in 5..12{for y in 220..225{w.set_block_quiet(IVec3::new(11,y,z),crate::block::STONE);}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio da parede inválido".into())}
    #[cfg(feature="qa-slime-occupation-native")] {w.engine_occupation=crate::slime_population::EngineOccupation::new(clock);}
    let reg=ItemRegistry::new();let mut raw=[0;11];raw[Kind::Power as usize]=2;let levels=Levels::from_bytes(Gear::Bow,raw).ok_or("níveis")?;
    let bow=typed_gear_stack(ItemStack::new(&reg,crate::item::ITEM_BOW,1),Gear::Bow,levels,&reg).ok_or("arco")?;
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(save::skeleton_item_profile::core(bow));
    st.inventory.slots[1]=Some(ItemStack::new(&reg,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,8));
    st.inventory.slots[2]=Some(ItemStack::new(&reg,crate::tipped_arrow::item_for_key("slowness").ok_or("flecha lentidão")?,8));
    st.inventory.slots[3]=Some(ItemStack::new(&reg,crate::item::ITEM_ARROW,8));
    let pos=Vec3::new(8.5,220.,8.5);let player=PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,0.,pos,st);
    let e=create_world_entry(&root.join("mundos"),ARROW_NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let base=save::game_to_bytes(&w,Some(&player),&HashMap::new());
    let rows=save::skeleton_item_profile::Rows::from([(save::skeleton_item_profile::Key::Inventory(0),bow)]);
    let bytes=save::skeleton_item_profile::wrap(base,&rows,&reg).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),ARROW_SIGN)?;
    println!("ARROW_WALL_STAGE_OK actual_typed_bow=1 spectral_tipped_ordinary=3 real_wall=1");Ok(())
}
#[cfg(feature="qa-skeleton-trap-embedded-app")]
fn arrow_room_proof(root:&Path)->Result<(),String>{
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==ARROW_NAME).ok_or("parede ausente")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arrow-room-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)};
    let mut a=open()?;assert!(a.skeleton_trap_active());assert!(a.horses.records().is_empty());assert!(a.mobs.is_empty());
    let shoot=|a:&mut App|->Result<(),String>{
        a.player.pos=Vec3::new(8.5,220.,8.5);a.player.vel=Vec3::ZERO;a.player.on_ground=true;a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.survival.inventory.set_selected(0);
        a.use_right(true);assert!(a.bow_draw.is_drawing());a.bow_draw.advance(1.,&a.survival.inventory,a.survival.mode);
        let shot=a.release_player_bow().ok_or("release native bow")?;a.endgame.projectiles.push(shot);Ok(())
    };
    let wall=IVec3::new(11,221,8);let spectral=crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL;
    shoot(&mut a)?;for _ in 0..3{assert!(a.update_world_if_playing(0.05));if a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)){break}}
    let ground=*a.endgame.projectiles.iter().find(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)).ok_or("wall embed")?;
    assert_eq!(ground.player_gear_arrow.unwrap().ammo.item,spectral);assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert!(a.endgame.projectiles.contains(&ground));let before=a.survival.inventory.count_item(spectral);a.player.pos=Vec3::new(10.5,220.,8.5);a.player.vel=Vec3::ZERO;a.player.on_ground=true;
    for _ in 0..10{assert!(a.update_world_if_playing(0.05));if a.endgame.projectiles.is_empty(){break}}
    assert!(a.endgame.projectiles.is_empty());assert_eq!(a.survival.inventory.count_item(spectral),before+1);
    a.survival.inventory.set_selected(2);{let ar=&mut *a;assert!(ar.survival.swap_offhand(&ar.items));}
    let tipped=a.survival.offhand().unwrap().item;assert_eq!(tipped,crate::tipped_arrow::item_for_key("slowness").unwrap());
    shoot(&mut a)?;for _ in 0..3{assert!(a.update_world_if_playing(0.05));if a.endgame.projectiles.iter().any(|p|p.player_gear_ground.is_some()){break}}
    let found=|a:&App|a.endgame.projectiles.iter().find(|p|p.player_gear_ground.is_some_and(|g|g.block==wall)).copied();
    assert_eq!(found(&a).ok_or("tipped embed")?.player_gear_arrow.unwrap().ammo.item,tipped);
    for _ in 0..599{assert!(a.update_world_if_playing(0.05));}
    let pre=found(&a).ok_or("tipped 599")?;assert_eq!(pre.player_gear_ground.unwrap().potion_ticks,599);assert!(pre.arrow_effect.is_some());
    assert!(a.update_world_if_playing(0.05));let post=found(&a).ok_or("tipped 600")?;assert!(post.arrow_effect.is_none());assert_eq!(post.player_gear_arrow.unwrap().ammo.item,crate::item::ITEM_ARROW);
    let before=a.survival.inventory.count_item(crate::item::ITEM_ARROW);assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(found(&a).ok_or("cold plain")?.player_gear_arrow.unwrap().ammo.item,crate::item::ITEM_ARROW);
    a.player.pos=Vec3::new(10.5,220.,8.5);a.player.vel=Vec3::ZERO;a.player.on_ground=true;
    for _ in 0..3{assert!(a.update_world_if_playing(0.05));if found(&a).is_none(){break}}
    assert!(found(&a).is_none());assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_ARROW),before+1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;assert!(a.endgame.projectiles.is_empty());assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_ARROW),before+1);
    println!("ARROW_WALL_APP_OK actual_user_route=1 spectral_cold_pickup=1 active600_tipped_to_plain=1 cold_plain_pickup=1 no_replay=1");Ok(())
}

#[cfg(all(test,feature="qa-ordinary-skeleton-bow-preflight"))]
#[path="ordinary_skeleton_bow_preflight.rs"] mod ordinary_skeleton_bow_preflight;
