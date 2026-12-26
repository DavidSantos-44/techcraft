//! Signed selected Ocelot breeding scene with actual fish interaction,
//! completed source goal evaluations, child, XP and cold OCB1. Parents
//! start trusting to isolate the new test. Courtship pathfinding outside
//! this close-contact selected room is not yet claimed.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,slime_spawn::{NaturalDraws,SchedulerRandom},
    ocelot_ground,ocelot_court::{self,Court},ocelot_breed::{FoodResult,Feed},ocelot_contract::UseResult,
    shell::create_world_entry,save::PlayerSave};
use std::io::Write;
const ROOT:&str="ocelot-breed-bancada.cfg";const SCENE:&str="ocelot-breed-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT OCELOT BREED DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT OCELOT BREED ROOM 1\n";
const NAME:&str="Jaguatiricas - filhote e crescimento";const SEED:u64=936;
const A:u64=931101;const B:u64=931103;const CHILD:u64=931105;
const FEET:Vec3=Vec3::new(8.75,220.,5.5);const PA:Vec3=Vec3::new(7.5,220.,7.5);const PB:Vec3=Vec3::new(10.,220.,7.5);
pub(super) struct Session{path:std::path::PathBuf,moves:HashMap<u64,ocelot_ground::Session>,court:Option<Court>,nonce:u64,last:u64}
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
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn claims_breed(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::ocelot_breed_profile_header(path)}
fn known_id(id:u64)->bool{matches!(id,A|B|CHILD)}
pub(super) fn signed_breed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","ocelot-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg" ,"ocelot-natural-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_breed_open(path:&Path)->Result<bool,String>{
    if !signed_breed(path){return Err("OCB1 fora da bancada descartável assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|format!("ciclo codec: {e}"))?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.farm_records().is_empty()||g.world.ocelot_records().len()>3
        ||g.world.ocelot_records().iter().any(|r|!known_id(r.body.id))
        ||g.world.ocelot_lifecycles().iter().any(|r|!known_id(r.id))
        ||g.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.ocelot_records().is_empty()||!d.world.ocelot_lifecycles().is_empty()){
        return Err("estado do ciclo de jaguatirica incompatível".into());
    }
    Ok(true)
}
impl App{
    pub(super) fn ocelot_breed_active(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED&&self.ocelot_breed_session.as_ref().is_some_and(|s|self.current_world.as_ref().is_some_and(|e|e.save_path==s.path))
    }
    pub(super) fn bind_ocelot_breed(&mut self,path:&Path)->Result<(),String>{
        if !signed_breed(path)||self.world.dimension!=Dimension::Overworld||self.base_seed!=SEED||self.mobs.iter().any(|m|m.kind!=MobKind::Ocelot||!known_id(m.id)){return Err("ciclo de jaguatirica não admitido".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;let last=clock.simulated_ticks();
        let moves=self.mobs.iter().map(|m|(m.id,ocelot_ground::Session::new(m.id,last,if m.id==B{13}else{12}))).collect();
        self.ocelot_breed_session=Some(Session{path:path.to_path_buf(),moves,court:None,nonce:0,last});
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
    pub(super) fn use_breeding_ocelot(&mut self,index:usize)->bool{
        if self.mobs.get(index).is_none_or(|m|m.kind!=MobKind::Ocelot){return false;}
        if !self.ocelot_breed_active()||!known_id(self.mobs[index].id){return true;}
        let target=self.ocelot_target();let s=self.ocelot_breed_session.as_mut().unwrap();let m=&mut self.mobs[index];
        let Some(goal)=s.moves.get(&m.id)else{return true;};
        let Some(ctx)=goal.click_context(m,target,self.survival.mode.is_creative())else{return true;};
        s.nonce=s.nonce.wrapping_add(1);let at=m.pos.block_pos();
        let mut rng=SchedulerRandom::for_chunk(self.world.seed^m.id,self.native_clock.map_or(0,|c|c.simulated_ticks())^s.nonce,ChunkPos::from_world(at.x,at.z));
        let result=m.ocelot_full_food_interact(&mut self.survival.inventory,&self.items,ctx,1,|n|rng.bounded(n));
        match result{
            FoodResult::Trust(UseResult::TrustAttempt{success,..})=>{if success{crate::diag::info("Jaguatirica ganhou confiança (não domesticada)");}}
            FoodResult::Animal(Feed::Love{..})=>{
                self.particles.burst_hearts(m.pos+Vec3::new(0.,m.def().height+0.16,0.),crate::anim::HeartBurst::Fed);
            }
            FoodResult::Animal(Feed::Growth{grown_ticks,..})=>{crate::diag::info(&format!("Filhote de jaguatirica cresceu {grown_ticks} ticks"));}
            _=>{}
        }
        true
    }
    pub(super) fn complete_ocelot_breed_ticks(&mut self,before:u64,advanced:Clock){
        if !self.ocelot_breed_active(){return;}
        let target=self.ocelot_target();let Some(s)=self.ocelot_breed_session.as_mut()else{return;};
        if before!=s.last||advanced.simulated_ticks()<before{return;}
        for tick in before+1..=advanced.simulated_ticks(){
            s.last=tick;let streamer=&self.streamer;
            let both=self.mobs.iter().any(|m|m.id==A&&m.ocelot_reproduction.in_love()&&m.health>0.)
                &&self.mobs.iter().any(|m|m.id==B&&m.ocelot_reproduction.in_love()&&m.health>0.)
                &&!self.mobs.iter().any(|m|m.id==CHILD);
            let partner_a=self.mobs.iter().find(|m|m.id==A&&m.health>0.).map(|m|m.pos);
            let partner_b=self.mobs.iter().find(|m|m.id==B&&m.health>0.).map(|m|m.pos);
            let mating=both&&partner_a.zip(partner_b).is_some_and(|(a,b)|(a-b).length()<=8.);
            let mut a_eval=false;
            for m in self.mobs.iter_mut().filter(|m|m.kind==MobKind::Ocelot&&known_id(m.id)&&m.health>0.){
                if !streamer.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z)){continue;}
                let _=m.ocelot_reproduction.tick();
                let state=s.moves.entry(m.id).or_insert_with(||ocelot_ground::Session::new(m.id,tick-1,if m.id==B{13}else{12}));
                // In this selected close-contact room the pair is
                // already within source partner range. BreedGoal owns
                // their movement instead of the held-food temptation.
                if mating&&(m.id==A||m.id==B){
                    let previous=state.evaluations;let _=state.tick_goal(m,tick,None);
                    let partner=if m.id==A{partner_b}else{partner_a};
                    if let Some(partner)=partner{let _=m.tick_selected_ocelot_court_motion(&self.world,partner,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));}
                    if m.id==A&&state.evaluations!=previous{a_eval=true;}
                }else{let _=m.tick_selected_ocelot_ground(&self.world,state,tick,Some(target),|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));}
            }
            if !mating{s.court=None;continue;}
            if !a_eval{continue;}
            let eval=s.moves.get(&A).unwrap().evaluations;
            let (Some(a),Some(b))=(self.mobs.iter().find(|m|m.id==A),self.mobs.iter().find(|m|m.id==B))else{continue;};
            if s.court.is_none(){s.court=Court::begin(a,b,eval);continue;}
            let pos=a.pos;let contact=crate::breeding::accessible(&self.world,a,b);
            let at=pos.block_pos();let mut rng=SchedulerRandom::for_chunk(self.world.seed^A,tick,ChunkPos::from_world(at.x,at.z));
            let event=s.court.as_mut().unwrap().evaluate(&mut self.mobs,&self.world,eval,CHILD,true,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)),contact,|n|rng.bounded(n));
            match event{
                ocelot_court::Event::Birth(receipt)=>{
                    s.moves.insert(receipt.child,ocelot_ground::Session::new(receipt.child,tick,14));
                    self.orbs.extend(split_xp_orbs(u32::from(receipt.xp),pos+Vec3::new(0.,0.5,0.)));
                    self.particles.burst_hearts(pos+Vec3::new(0.,0.5,0.),crate::anim::HeartBurst::Birth);
                    crate::diag::info(&format!("Filhote de jaguatirica nasceu: id={}, XP={}",receipt.child,receipt.xp));s.court=None;
                }
                ocelot_court::Event::Ended=>s.court=None,
                _=>{}
            }
        }
    }
    pub(super) fn archive_ocelot_breed(&mut self,mixed:bool)->bool{
        if mixed||!self.ocelot_breed_active()||!self.current_world.as_ref().is_some_and(|e|signed_breed(&e.save_path))
            ||self.city_profile.is_some()||self.shulker_session.is_some()||self.phantom_timing.is_some()||self.advancement_session.is_some()
            ||self.inactive.iter().any(|d|!d.world.ocelot_records().is_empty()||!d.world.ocelot_lifecycles().is_empty()||d.mobs.iter().any(|m|m.kind==MobKind::Ocelot))
            ||self.mobs.iter().any(|m|m.kind==MobKind::Ocelot&&!known_id(m.id))
            ||!crate::ocelot_record::can_snapshot_lifecycle(self.world.dimension,&self.mobs){return false;}
        let body=crate::ocelot_record::snapshot(&self.mobs);let life=crate::ocelot_lifecycle::snapshot(&self.mobs);
        self.world.set_ocelot_records(&body)&&self.world.set_ocelot_lifecycles(&life)
    }
}
pub fn prepare_ocelot_breed_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..225{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(0,0));let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut a=Mob::new_selected_ocelot(PA,A).ok_or("body A invalid")?;let mut b=Mob::new_selected_ocelot(PB,B).ok_or("body B invalid")?;
    a.ocelot_trusting=true;b.ocelot_trusting=true;
    if !w.set_ocelot_records(&crate::ocelot_record::snapshot(&[a,b])){return Err("arquivo do casal inválido".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_COD,64));
    let d=PA+Vec3::new(0.,0.35,0.)-(FEET+Vec3::new(0.,1.62,0.));let p=PlayerSave::new(FEET,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),FEET,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&p),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    write_new(&e.save_path,&bytes)?;write_new(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("OCELOT_BREED_STAGE_OK worlds=1 parents=2 trusted=1");Ok(())
}
pub fn ocelot_breed_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-ocelot-breed-proof.txt"),b"TECHCRAFT OCELOT BREED DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("ocelot-breed-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let aim=|a:&mut App,id:u64|{let m=a.mobs.iter().find(|m|m.id==id).unwrap();let d=m.pos+Vec3::new(0.,m.def().height*0.5,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let mut a=open()?;assert_eq!(a.mobs.len(),2);assert!(a.mobs.iter().all(|m|m.ocelot_trusting));
    aim(&mut a,A);a.use_right(true);aim(&mut a,B);a.use_right(true);
    assert!(a.mobs.iter().all(|m|m.ocelot_reproduction.in_love()));assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_COD),62);
    for _ in 0..125{a.update(0.05);if a.mobs.iter().any(|m|m.id==CHILD){break;}}
    assert_eq!(a.mobs.len(),3,"signed court bodies: {:?}",a.mobs.iter().map(|m|(m.kind,m.id)).collect::<Vec<_>>());let child=a.mobs.iter().find(|m|m.id==CHILD).unwrap();
    assert!(!child.ocelot_trusting&&child.is_juvenile());assert_eq!(child.def().half_width,0.15);
    assert!(a.mobs.iter().filter(|m|m.id!=CHILD).all(|m|m.ocelot_reproduction.age>0&&m.ocelot_reproduction.love==0));
    let xp=a.survival.experience.total+a.orbs.iter().map(|o|o.amount).sum::<u32>();assert!((1..=7).contains(&xp));
    // Let the real untrusting child move away from the parents with no
    // held fish. Then click before the next temptation evaluation.
    a.survival.inventory.set_selected(8);
    for _ in 0..60{
        a.update(0.05);let child=a.mobs.iter().find(|m|m.id==CHILD).unwrap();
        if a.mobs.iter().filter(|m|m.id!=CHILD).all(|m|(m.pos-child.pos).length()>1.3){break;}
    }
    let child=a.mobs.iter().find(|m|m.id==CHILD).unwrap();let childpos=child.pos;let before_age=child.ocelot_reproduction.age;
    assert!(a.mobs.iter().filter(|m|m.id!=CHILD).all(|m|(m.pos-childpos).length()>1.3));
    // Place the disposable proof player's camera beside the visible
    // child; no Mob position or age is edited by the test.
    a.player.pos=childpos+Vec3::new(0.,0.,2.);a.player.on_ground=true;a.survival.inventory.set_selected(0);aim(&mut a,CHILD);a.use_right(true);
    let child=a.mobs.iter().find(|m|m.id==CHILD).unwrap();assert!(child.ocelot_reproduction.age>before_age);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_COD),61);
    let life=crate::ocelot_lifecycle::snapshot(&a.mobs);let body=crate::ocelot_record::snapshot(&a.mobs);let inv=a.survival.inventory.clone();
    assert!(a.save_game(),"{}",a.error_message);assert!(save::ocelot_breed_profile_header(&e.save_path));drop(a);
    let a=open()?;assert_eq!(crate::ocelot_lifecycle::snapshot(&a.mobs),life);assert_eq!(crate::ocelot_record::snapshot(&a.mobs),body);assert_eq!(a.survival.inventory,inv);
    assert_eq!(a.survival.experience.total+a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp);
    assert_eq!(a.mobs.iter().filter(|m|m.id==CHILD).count(),1);
    println!("OCELOT_BREED_APP_OK actual_two_ray_feeds=1 real_goal_birth=1 native_baby_half=1 actual_xp={xp} child_growth_click=1 no_duplicate=1 cold_OCB1=1");Ok(())
}
