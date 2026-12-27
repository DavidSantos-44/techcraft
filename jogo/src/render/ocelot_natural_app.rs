//! Signed actual generated Jungle Ocelot fixture, no preplaced body.
//! Selected MONSTER list but actual CREATURE accounting. Do not run in
//! ordinary worlds or alongside another selected monster scheduler.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::{self,EngineOccupation,Counts,Persistence},slime_spawn::{NaturalDraws,SchedulerRandom},
    ocelot_ground,ocelot_natural::{self,Cadence,Receipt},ocelot_contract::UseResult,shell::create_world_entry,save::PlayerSave,biome::{self,Biome}};
use std::io::Write;
const ROOT:&str="ocelot-natural-bancada.cfg";const SCENE:&str="ocelot-natural-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT OCELOT NATURAL DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT OCELOT NATURAL ROOM 1\n";
const NAME:&str="Jaguatirica - geracao natural";const SEED:u64=73;
pub(super) struct Session{path:std::path::PathBuf,cadence:Cadence,moves:HashMap<u64,ocelot_ground::Session>,nonce:u64,receipt:Option<(u64,Receipt)>}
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
fn jungle_chunk()->Option<ChunkPos>{(-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();
    (biome::biome_at(SEED,bx+8,bz+8)==Biome::Jungle).then_some(p)}))}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn claims_natural(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())}
pub(super) fn signed_natural(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_natural_open(path:&Path)->Result<bool,String>{
    if !signed_natural(path){return Err("jaguatirica natural fora da bancada assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|format!("nascimento codec: {e}"))?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.farm_records().is_empty()||g.world.ocelot_records().len()>256
        ||{#[cfg(feature="qa-ocelot-breed-profile")] { !g.world.ocelot_lifecycles().is_empty() } #[cfg(not(feature="qa-ocelot-breed-profile"))] { false }}
        ||g.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.ocelot_records().is_empty()){return Err("estado da geração de jaguatirica incompatível".into());}
    Ok(true)
}
impl App{
    pub(super) fn ocelot_natural_active(&self)->bool{
        #[cfg(feature="qa-ocelot-egg-native")] if self.spawn_egg_active()&&self.ocelot_natural_session.as_ref().is_some_and(|s|self.current_world.as_ref().is_some_and(|e|e.save_path==s.path)){return true;}
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.ocelot_natural_session.as_ref().is_some_and(|s|self.current_world.as_ref().is_some_and(|e|e.save_path==s.path))
    }
    #[cfg(feature="qa-ocelot-egg-native")]
    pub(super) fn bind_ocelot_egg(&mut self,path:&Path)->Result<(),String>{
        // Authentication during ordinary world loading precedes publishing
        // current_world. bind_spawn_egg_room has already installed this
        // exact signed path; only after open_world commits the entry do
        // later ticks/use/save rely on spawn_egg_active().
        let seed=crate::save::spawn_egg_profile::SEED;
        if !spawn_egg_app::signed(path)||self.spawn_egg_room.as_deref()!=Some(path)
            ||self.base_seed!=seed||self.world.seed!=seed||self.world.dimension!=Dimension::Overworld
            ||self.mobs.iter().any(|m|m.kind==MobKind::Ocelot&&!crate::save::spawn_egg_profile::ocelot_id(m.id,self.survival.use_counter)){
            return Err("jaguatirica de ovo não admitida".into());
        }
        let clock=self.native_clock.ok_or("relógio dos ovos ausente")?;let last=clock.simulated_ticks();let moves=self.mobs.iter().filter(|m|m.kind==MobKind::Ocelot).map(|m|(m.id,ocelot_ground::Session::new(m.id,last,(m.id&1)as i32+12))).collect();
        self.ocelot_natural_session=Some(Session{path:path.to_path_buf(),cadence:Cadence::cold(clock),moves,nonce:0,receipt:None});Ok(())
    }
    pub(super) fn bind_ocelot_natural(&mut self,path:&Path)->Result<(),String>{
        if !signed_natural(path)||self.world.dimension!=Dimension::Overworld||self.base_seed!=SEED||self.mobs.iter().any(|m|m.kind!=MobKind::Ocelot){return Err("bancada natural de jaguatirica inválida".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;let last=clock.simulated_ticks();
        let moves=self.mobs.iter().map(|m|(m.id,ocelot_ground::Session::new(m.id,last,(m.id&1)as i32+12))).collect();
        self.ocelot_natural_session=Some(Session{path:path.to_path_buf(),cadence:Cadence::cold(clock),moves,nonce:0,receipt:None});
        if let Some(cp)=jungle_chunk(){let here=ChunkPos::from_world(self.player.pos.block_pos().x,self.player.pos.block_pos().z);
            if (i64::from(cp.x)-i64::from(here.x)).abs()<=4&&(i64::from(cp.z)-i64::from(here.z)).abs()<=4{self.streamer.prime(&mut self.world,cp,3);}}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
    fn selected_ocelot_census(&self)->Option<(Counts,Counts)>{
        // Selected fixture has no other creature/monster carriers. If
        // another live carrier appears, refuse this isolated sweep rather
        // than pretend it is absent in a shared production census.
        if self.mobs.iter().any(|m|m.kind!=MobKind::Ocelot)||!self.horses.records().is_empty()
            ||self.world.bees.bees.iter().any(|b|b.health>0.&&b.phase!=crate::bee::Phase::Inside)
            ||self.phantom_qa.is_some()||self.phantom_timing.is_some()||self.wither.is_some()||self.endgame.boss.is_some()||self.endgame.shulkers.records().len()!=0{return None;}
        #[cfg(feature="qa-aldeia")] if !self.world.aldeia.lhamas.is_empty()||self.world.aldeia.visita.is_some(){return None;}
        let eligible=slime_population::engine_eligible(&self.world,&self.streamer,self.player.pos)?;
        let monster=slime_population::engine_mob_counts(&self.world,&self.streamer,&eligible,&self.mobs,|_|Persistence::Unknown)?;
        let mut creature=Counts{global:0,local:0};let mut ids=std::collections::HashSet::new();
        for m in &self.mobs{
            if !m.health.is_finite()||!crate::vehicle::finite(m.pos)||!ids.insert(m.id){return None;}
            if m.health<=0.{continue;}
            let at=m.pos.block_pos();let cp=ChunkPos::from_world(at.x,at.z);
            if !self.streamer.is_active(cp){continue;}if !self.world.is_resident(at){return None;}
            creature.global+=1;if eligible.contains(cp){creature.local+=1;}
        }
        Some((monster,creature))
    }
    fn run_ocelot_natural_due(&mut self,tick:u64){
        #[cfg(feature="qa-ocelot-egg-native")] if self.spawn_egg_active(){return;}
        if !self.ocelot_natural_active()||self.survival.is_dead()||self.mobs.len()>=240{return;}
        let Some((monster,creature))=self.selected_ocelot_census()else{return;};
        let mut extra=vec![self.player.aabb()];
        extra.extend(self.boats.records().map(|r|crate::vehicle::body(r.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT)));
        extra.extend(self.carts.records().map(|r|crate::vehicle::body(r.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT)));
        extra.extend(self.cod.records().filter(|r|r.health>0).map(|r|{let(h,y)=r.species.body_for(r.puff);crate::vehicle::body(r.pos,h,y)}));
        extra.extend(self.world.armor_stands().iter().map(|r|r.aabb()));
        let before=self.mobs.len();
        let Some(r)=ocelot_natural::due_sweep(&self.world,&self.streamer,self.player.pos,self.world_spawn.block_pos(),tick,&mut self.mobs,&extra,monster,creature)else{return;};
        // Bounded signed fixture archive budget, not a source CREATURE
        // cap. All selected additions in an oversized fixture are refused.
        if self.mobs.len()>256{self.mobs.truncate(before);return;}
        if let Some(state)=self.ocelot_natural_session.as_mut(){
            state.receipt=Some((tick,r));
            for m in self.mobs.iter().skip(before){state.moves.insert(m.id,ocelot_ground::Session::new(m.id,tick,(m.id&1)as i32+12));
                let p=m.pos.block_pos();crate::diag::info(&format!("Jaguatirica nasceu naturalmente: X={} Y={} (F3={}) Z={}",p.x,p.y,p.y-64,p.z));}
        }
    }
    pub(super) fn complete_ocelot_natural_ticks(&mut self,before:u64,advanced:Clock){
        if !self.ocelot_natural_active(){return;}
        let Some(ticks)=self.ocelot_natural_session.as_mut().and_then(|s|s.cadence.complete(before,advanced))else{return;};
        let target=self.ocelot_target();
        for tick in ticks{
            self.run_ocelot_natural_due(tick);
            let Some(s)=self.ocelot_natural_session.as_mut()else{return;};let streamer=&self.streamer;
            for m in self.mobs.iter_mut().filter(|m|m.kind==MobKind::Ocelot&&m.health>0.){
                let state=s.moves.entry(m.id).or_insert_with(||ocelot_ground::Session::new(m.id,tick-1,(m.id&1)as i32+12));
                if state.last==tick{continue;} // newborn receives its first body tick next completed tick
                let _=m.tick_selected_ocelot_ground(&self.world,state,tick,Some(target),|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));
            }
        }
    }
    pub(super) fn use_natural_ocelot(&mut self,index:usize)->bool{
        if self.mobs.get(index).is_none_or(|m|m.kind!=MobKind::Ocelot){return false;}
        if !self.ocelot_natural_active(){return true;}
        let target=self.ocelot_target();let s=self.ocelot_natural_session.as_mut().unwrap();let m=&mut self.mobs[index];
        let Some(goal)=s.moves.get(&m.id)else{return true;};let Some(ctx)=goal.click_context(m,target,self.survival.mode.is_creative())else{return true;};
        s.nonce=s.nonce.wrapping_add(1);let at=m.pos.block_pos();let mut rng=SchedulerRandom::for_chunk(self.world.seed^m.id,self.native_clock.map_or(0,|c|c.simulated_ticks())^s.nonce,ChunkPos::from_world(at.x,at.z));
        if let UseResult::TrustAttempt{success:true,..}=m.ocelot_held_interact(&mut self.survival.inventory,&self.items,ctx,|n|rng.bounded(n)){crate::diag::info("Jaguatirica natural ganhou confiança");}
        true
    }
    pub(super) fn archive_ocelot_natural(&mut self,mixed:bool)->bool{
        #[cfg(feature="qa-ocelot-egg-native")] if self.spawn_egg_active(){
            if mixed||!self.current_world.as_ref().is_some_and(|e|spawn_egg_app::signed(&e.save_path))||self.city_profile.is_some()||self.shulker_session.is_some()||self.phantom_timing.is_some()||self.advancement_session.is_some()||self.inactive.iter().any(|d|!d.world.ocelot_records().is_empty()||d.mobs.iter().any(|m|m.kind==MobKind::Ocelot))||self.mobs.iter().any(|m|m.kind==MobKind::Ocelot&&!crate::save::spawn_egg_profile::ocelot_id(m.id,self.survival.use_counter))||!crate::ocelot_record::can_snapshot(self.world.dimension,&self.mobs){return false;}
            return self.world.set_ocelot_records(&crate::ocelot_record::snapshot(&self.mobs));
        }
        if mixed||!self.ocelot_natural_active()||!self.current_world.as_ref().is_some_and(|e|signed_natural(&e.save_path))
            ||self.city_profile.is_some()||self.shulker_session.is_some()||self.phantom_timing.is_some()||self.advancement_session.is_some()
            ||self.inactive.iter().any(|d|!d.world.ocelot_records().is_empty()||d.mobs.iter().any(|m|m.kind==MobKind::Ocelot))
            ||self.mobs.iter().any(|m|m.kind!=MobKind::Ocelot)||!crate::ocelot_record::can_snapshot(self.world.dimension,&self.mobs){return false;}
        self.world.set_ocelot_records(&crate::ocelot_record::snapshot(&self.mobs))
    }
}
pub fn prepare_ocelot_natural_stage(root:&Path)->Result<(),String>{
    use crate::streaming::{ChunkStreamer,StreamConfig};
    if !root.is_absolute(){return Err("raiz nova absoluta obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let cp=jungle_chunk().ok_or("Jungle real ausente")?;let(x,z)=cp.origin();
    let mut w=World::new(SEED);let mut streamer=ChunkStreamer::new(StreamConfig{radius:5,unload_margin:1,load_budget:2});
    streamer.prime(&mut w,cp,3);let p=Vec3::new(x as f32+40.5,(w.surface_height(x+40,z+8)+1)as f32,z as f32+8.5);
    streamer.prime(&mut w,ChunkPos::from_world(p.block_pos().x,p.block_pos().z),2);
    let(sx,sy,sz)=crate::generation::find_dry_spawn(SEED).ok_or("spawn original ausente")?;let shared=IVec3::new(sx,sy,sz);
    let extra=[crate::vehicle::body(p,0.3,1.8)];let zero=Counts{global:0,local:0};let mut due=None;
    for tick in 1..=1600u64{
        let mut prediction=Vec::new();let Some(r)=ocelot_natural::due_sweep(&w,&streamer,p,shared,tick,&mut prediction,&extra,zero,zero)else{continue;};
        if r.admitted>0{due=Some((tick,prediction[0].pos.block_pos()));break;}
    }
    let(t,target)=due.ok_or("Jungle real sem evento selecionado")?;
    let clock=Clock::from_parts(6000,t-1,0,false).map_err(|_|"relógio fixture")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio recusado".into());}
    w.engine_occupation=EngineOccupation::restore(clock,false,t-1,&[]);
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_COD,64));
    let d=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5)-p;
    let player=PlayerSave::new(p,(-d.x).atan2(-d.z),0.,Vec3::new(sx as f32+0.5,sy as f32,sz as f32+0.5),st);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    put(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;put(&entry.dir.join(SCENE),SCENE_SIGN)?;
    let guide=format!("Jaguatirica - geração natural\n\nComece parado. Não há jaguatirica colocada antes da abertura. Um evento real seleciona na lista MONSTER da selva, mas a entidade conta como CREATURE. Coordenadas previstas: X={} Y={} interno (F3={}) Z={}; confira jogo.log. Salve e reabra. Esta bancada não ativa o agendador normal.\n",target.x,target.y,target.y-64,target.z);
    put(&root.join("JAGUATIRICA-NATURAL.txt"),guide.as_bytes())?;
    println!("OCELOT_NATURAL_STAGE_OK worlds=1 due={t} predicted={},{},{} bodies=0 actual_jungle=1",target.x,target.y,target.z);Ok(())
}
pub fn ocelot_natural_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-ocelot-natural-proof.txt"),b"TECHCRAFT OCELOT NATURAL DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("ocelot-natural-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;Ok(a)
    };
    let mut a=open()?;let initial=a.native_clock.ok_or("relógio ausente")?;assert!(a.mobs.is_empty());
    a.screen=ShellScreen::Paused;a.update(0.1);assert_eq!(a.native_clock,Some(initial));
    a.screen=ShellScreen::Playing;a.grabbed=true;a.update(0.05);
    let(t,r)=a.ocelot_natural_session.as_ref().and_then(|s|s.receipt).ok_or("evento real ausente")?;
    assert_eq!(t,initial.simulated_ticks()+1);assert!(r.admitted>0,"actual receipt {r:?}");
    assert_eq!(r.monster_before,r.monster_after);assert_eq!(r.creature_after.global,r.creature_before.global+u32::from(r.admitted));
    let rows=crate::ocelot_record::snapshot(&a.mobs);assert_eq!(rows.len(),usize::from(r.admitted));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(crate::ocelot_record::snapshot(&a.mobs),rows);assert_eq!(a.native_clock.unwrap().simulated_ticks(),t);
    a.update(0.05);let(t2,_)=a.ocelot_natural_session.as_ref().and_then(|s|s.receipt).ok_or("new completed receipt missing")?;
    assert_eq!(t2,t+1);let mut ids=std::collections::HashSet::new();assert!(a.mobs.iter().all(|m|ids.insert(m.id)));assert!(rows.iter().all(|r|ids.contains(&r.body.id)));
    println!("OCELOT_NATURAL_OPEN_OK real_due={t} actual_bodies={} no_preplaced=1 source_category_update=1 pause=1 cold_identity=1 next_tick_no_replay=1",rows.len());Ok(())
}
