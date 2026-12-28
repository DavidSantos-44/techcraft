//! Selected native parrot in a signed disposable room: actual App
//! input, inventory, completed world ticks, movement and native save.
//! Shoulder and natural population scheduler remain independent gates.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,slime_spawn::{NaturalDraws,SchedulerRandom},
    parrot_contract::{UseContext,UseResult,flight::Flight},shell::create_world_entry,save::PlayerSave};
use std::io::{Read,Write};
const ROOT:&str="parrot-bancada.cfg";const SCENE:&str="parrot-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT PARROT DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT PARROT BODY ROOM 1\n";
const NAME:&str="Papagaio - domar e seguir";const SEED:u64=925;const ID:u64=912001;
const FEET:Vec3=Vec3::new(6.5,220.,5.5);const BIRD:Vec3=Vec3::new(6.5,220.,8.5);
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
fn header(p:&Path)->bool{let mut b=[0;8];std::fs::File::open(p).and_then(|mut f|f.read_exact(&mut b)).is_ok()&&matches!(save::save_version_of(&b),Some(v) if v==u32::from_le_bytes(*b"PRA1")||v==u32::from_le_bytes(*b"PSH1"))}
pub(super) fn signed(path:&Path)->bool{
    #[cfg(feature="qa-parrot-egg-native")] if spawn_egg_app::signed(path){return true;}
    #[cfg(feature="qa-parrot-wander-app")] if parrot_wander_app::signed_wander(path){return true;}
    #[cfg(feature="qa-parrot-natural-app")] if parrot_natural_app::signed_natural(path){return true;}
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["goat-ram-cena.cfg","goat-repeat-cena.cfg","parrot-natural-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    // The egg room validates the separate native parrot carrier itself.
    #[cfg(feature="qa-parrot-egg-native")] if spawn_egg_app::signed(path){return Ok(false);}
    #[cfg(feature="qa-parrot-wander-app")] if parrot_wander_app::claims_wander(path){return parrot_wander_app::prepare_wander_open(path);}
    #[cfg(feature="qa-parrot-natural-app")] if parrot_natural_app::claims_natural(path){return parrot_natural_app::prepare_natural_open(path);}
    let claimed=path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||header(path);
    if !claimed{return Ok(false);}if !signed(path){return Err("PRA1 fora da bancada descartável assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.farm_records().is_empty()||g.world.parrot_records().len()>1
        ||g.world.parrot_records().iter().any(|r|r.body.id!=ID)
        ||g.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.parrot_records().is_empty()){
        return Err("estado de papagaio incompatível".into());
    }
    #[cfg(feature="qa-parrot-shoulder-app")]
    if g.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().flatten().any(|r|r.body.id!=ID)){
        return Err("identidade de ombro inválida".into());
    }
    Ok(true)
}
impl App{
    pub(super) fn selected_parrot_scope(&self)->bool{
        #[cfg(feature="qa-parrot-egg-native")] if self.spawn_egg_active(){return self.native_clock.is_some();}
        let seed_match=self.base_seed==SEED;
        #[cfg(feature="qa-parrot-natural-app")] let seed_match=seed_match||self.parrot_natural_active();
        #[cfg(feature="qa-parrot-wander-app")] let seed_match=seed_match||self.parrot_wander_active();
        self.world.dimension==Dimension::Overworld&&seed_match
            &&self.parrot_room.as_ref().is_some_and(|p|self.current_world.as_ref().is_some_and(|e|&e.save_path==p))
    }
    pub(super) fn bind_parrot_room(&mut self,path:&Path)->Result<(),String>{
        #[cfg(feature="qa-parrot-wander-app")] if parrot_wander_app::signed_wander(path){return self.bind_parrot_wander(path);}
        #[cfg(feature="qa-parrot-natural-app")] if parrot_natural_app::signed_natural(path){return self.bind_parrot_natural(path);}
        if !signed(path)||self.world.dimension!=Dimension::Overworld||self.base_seed!=SEED||self.mobs.iter().any(|m|m.kind!=MobKind::Parrot||m.id!=ID){return Err("papagaio não admitido".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;
        self.parrot_room=Some(path.to_path_buf());self.parrot_flights.clear();self.parrot_click_nonce=0;
        for m in &self.mobs{self.parrot_flights.insert(m.id,Flight::new(m.id,clock.simulated_ticks()));}
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        #[cfg(feature="qa-parrot-shoulder-app")] {self.parrot_last_hp=self.survival.health;if !self.parrot_shoulders.disjoint(&self.mobs){return Err("identidade duplicada de ombro".into());}}
        Ok(())
    }
    pub(super) fn use_selected_parrot(&mut self,index:usize)->bool{
        let natural=false;
        #[cfg(feature="qa-parrot-egg-native")] let natural=natural||self.spawn_egg_active();
        #[cfg(feature="qa-parrot-natural-app")] let natural=natural||self.parrot_natural_active();
        #[cfg(feature="qa-parrot-wander-app")] let natural=natural||self.parrot_wander_active();
        if !self.selected_parrot_scope()||self.mobs.get(index).is_none_or(|m|m.kind!=MobKind::Parrot||(!natural&&m.id!=ID)){return false;}
        let m=&mut self.mobs[index];
        if m.health<=0.{return true;}
        let at=m.pos.block_pos();let body=crate::vehicle::body(m.pos-Vec3::new(0.,0.035,0.),m.def().half_width,m.def().height);
        let grounded=self.world.is_resident(at)&&crate::vehicle::blocked(&self.world,body,true);
        let now=self.native_clock.map_or(0,|c|c.simulated_ticks());
        self.parrot_click_nonce=self.parrot_click_nonce.wrapping_add(1);
        let mut rng=SchedulerRandom::for_chunk(self.world.seed^m.id,now^self.parrot_click_nonce,ChunkPos::from_world(at.x,at.z));
        let ctx=UseContext{creative:self.survival.mode.is_creative(),owned_by_actor:m.parrot_tamed,grounded,invulnerable:false};
        let result=m.parrot_held_interact(&mut self.survival.inventory,&self.items,ctx,|n|rng.bounded(n));
        if let UseResult::TameAttempt{success,..}=result{
            self.audio.play(Sound::UiClick,0.35);if success{crate::diag::info("Papagaio domesticado");}
        }
        if let UseResult::Sit{ordered}=result{crate::diag::info(if ordered{"Papagaio sentado"}else{"Papagaio seguindo"});}
        if self.mobs[index].health<=0.{
            let mob=self.mobs.remove(index);self.parrot_flights.remove(&mob.id);
            self.mob_loot_attributed(mob.kind,mob.pos,Some(mob),false,false,false);
        }
        !matches!(result,UseResult::Pass|UseResult::Refused)
    }
    pub(super) fn complete_parrot_ticks(&mut self,before:u64,advanced:Clock){
        if !self.selected_parrot_scope(){return;}
        let owner=self.player.pos;let owner_valid=!self.survival.is_dead();
        let natural=false;
        #[cfg(feature="qa-parrot-egg-native")] let natural=natural||self.spawn_egg_active();
        #[cfg(feature="qa-parrot-natural-app")] let natural=natural||self.parrot_natural_active();
        #[cfg(feature="qa-parrot-wander-app")] let natural=natural||self.parrot_wander_active();
        #[cfg(feature="qa-parrot-natural-app")] let due=self.parrot_natural_due(before,advanced);
        for tick in before+1..=advanced.simulated_ticks(){
            #[cfg(feature="qa-parrot-natural-app")] if due==Some(tick){self.run_parrot_natural_due(tick,advanced); }
            let streamer=&self.streamer;
            for m in &mut self.mobs{
                if m.kind!=MobKind::Parrot||(!natural&&m.id!=ID)||m.health<=0.{continue;}
                let state=self.parrot_flights.entry(m.id).or_insert_with(||Flight::new(m.id,tick-1));
                let _=m.tick_selected_parrot_follow(&self.world,state,tick,owner,owner_valid,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));
                #[cfg(feature="qa-parrot-wander-app")] if natural {
                    if m.parrot_tamed||m.parrot_sitting{m.parrot_wander=None;}else{
                        // Selected near-player source no-action subset.
                        // Outside the known reset radius, do not invent
                        // a noActionTime value or choose another target.
                        let no_action=if owner_valid&&(owner-m.pos).length()<32.{Some(0)}else{None};
                        let at=m.pos.block_pos();let mut rng=SchedulerRandom::for_chunk(self.world.seed^m.id,tick,ChunkPos::from_world(at.x,at.z));
                        let mut s=m.parrot_wander.unwrap_or_else(||crate::parrot_wander::Wander::new(m.id,tick-1,(m.id&1)as i32+12));
                        let _=s.tick(m,&self.world,tick,no_action,false,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)),|n|rng.bounded(n));
                        m.parrot_wander=Some(s);
                    }
                }
                #[cfg(feature="qa-parrot-party-app")] {
                    let mut dance=m.parrot_party;dance.tick(m,&self.world,|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));m.parrot_party=dance;
                }
            }
            #[cfg(feature="qa-parrot-shoulder-app")] {
                #[cfg(feature="qa-parrot-egg-native")] let egg_scope=self.spawn_egg_active();
                #[cfg(not(feature="qa-parrot-egg-native"))] let egg_scope=false;
                if !egg_scope{self.tick_parrot_shoulders(tick);}
            }
        }
    }
    #[cfg(feature="qa-parrot-shoulder-app")]
    fn tick_parrot_shoulders(&mut self,tick:u64){
        use crate::{parrot_shoulders::ReleaseFacts,parrot_contract::shoulder::Owner};
        let water=self.player.in_water||crate::fluid::water_contains_point(&self.world,self.player.pos+Vec3::new(0.,0.2,0.));
        let fall=if self.player.on_ground{0.}else{(self.fall_peak_y-self.player.pos.y).max(0.)};
        let facts=ReleaseFacts{fall_distance:fall,water,flying:self.player.flying,sleeping:false,powder_snow:false,damage:self.survival.health<self.parrot_last_hp};
        self.parrot_last_hp=self.survival.health;
        if facts.triggered(){self.release_selected_shoulders(tick,facts);return;}
        if self.survival.is_dead(){return;}
        let owner=Owner{body:self.player.aabb(),is_owner:true,spectator:false,flying:self.player.flying,in_water:water};
        // Actual body overlap, not visual proximity; retain no second Mob.
        let mut candidates=vec![ID];
        #[cfg(feature="qa-parrot-natural-app")]
        if self.parrot_natural_active(){candidates=self.mobs.iter().filter(|m|m.kind==MobKind::Parrot).map(|m|m.id).collect();}
        #[cfg(feature="qa-parrot-wander-app")]
        if self.parrot_wander_active(){candidates=self.mobs.iter().filter(|m|m.kind==MobKind::Parrot).map(|m|m.id).collect();}
        for id in candidates{if self.parrot_shoulders.mount(self.world.dimension,&mut self.mobs,id,owner,tick){self.parrot_flights.remove(&id);}}
    }
    #[cfg(feature="qa-parrot-shoulder-app")]
    fn release_selected_shoulders(&mut self,tick:u64,facts:crate::parrot_shoulders::ReleaseFacts){
        // Safe resident placement; unloaded or blocked release remains in
        // the shoulder. Powder-snow block is not yet represented.
        let dest=self.player.pos+Vec3::new(0.,0.7,0.);
        for slot in 0..2{let _=self.parrot_shoulders.release(&self.world,&mut self.mobs,slot,dest,tick,facts);}
    }
    #[cfg(feature="qa-parrot-shoulder-app")]
    pub(super) fn release_parrot_sleep(&mut self){if self.selected_parrot_scope(){if let Some(c)=self.native_clock{self.release_selected_shoulders(c.simulated_ticks(),crate::parrot_shoulders::ReleaseFacts{sleeping:true,..Default::default()});}}}
    pub(super) fn archive_selected_parrots(&mut self,mixed:bool)->bool{
        let live=self.mobs.iter().chain(self.inactive.iter().flat_map(|d|d.mobs.iter())).any(|m|m.kind==MobKind::Parrot);
        let claim=!self.world.parrot_records().is_empty()||self.inactive.iter().any(|d|!d.world.parrot_records().is_empty());
        #[cfg(feature="qa-parrot-shoulder-app")] let claim=claim||self.parrot_shoulders.slots.iter().any(Option::is_some);
        #[cfg(feature="qa-parrot-shoulder-app")] if !self.parrot_shoulders.valid()||!self.parrot_shoulders.disjoint(&self.mobs){return false;}
        if !live&&!claim&&!self.selected_parrot_scope(){return true;}
        if mixed||!self.selected_parrot_scope()||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))
            ||self.city_profile.is_some()||self.shulker_session.is_some()||self.phantom_timing.is_some()||self.advancement_session.is_some()
            ||self.inactive.iter().any(|d|!d.world.parrot_records().is_empty()||d.mobs.iter().any(|m|m.kind==MobKind::Parrot))
            ||!crate::parrot_archive::can_snapshot(self.world.dimension,&self.mobs){return false;}
        #[cfg(feature="qa-parrot-egg-native")] if self.spawn_egg_active()&&self.mobs.iter().any(|m|m.kind==MobKind::Parrot&&!crate::save::spawn_egg_profile::parrot_id(m.id,self.survival.use_counter)){return false;}
        #[cfg(all(feature="qa-parrot-egg-native",feature="qa-parrot-shoulder-app"))] if self.spawn_egg_active()&&self.parrot_shoulders.slots.iter().any(Option::is_some){return false;}
        self.world.set_parrot_records(&crate::parrot_archive::snapshot(&self.mobs))
    }
}
pub fn prepare_parrot_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..225{
        w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});
    }}}
    #[cfg(feature="qa-parrot-shoulder-app")]
    for x in 17..=20{for z in 7..=10{w.set_block_quiet(IVec3::new(x,220,z),crate::block::WATER);}}
    w.relight_area(ChunkPos::new(0,0));let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let m=Mob::new_selected_parrot(BIRD,ID,|_|Some(2)).ok_or("body invalid")?;
    if !w.set_parrot_records(&crate::parrot_archive::snapshot(&[m])){return Err("arquivo de papagaio inválido".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_SEEDS,64));
    let d=BIRD+Vec3::new(0.,0.45,0.)-(FEET+Vec3::new(0.,1.62,0.));
    let p=PlayerSave::new(FEET,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),FEET,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&e.save_path,&save::game_to_bytes(&w,Some(&p),&HashMap::new()))?;write_new(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("PARROT_STAGE_OK worlds=1 native_body=1");Ok(())
}
pub fn parrot_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-parrot-open-proof.txt"),b"TECHCRAFT PARROT DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("parrot-audio.cfg"))));
        #[cfg(all(feature="qa-irisara-native-visual",feature="qa-general80-equine-combined"))]
        {equine_egg_app::menu_open(&mut a,NAME,&e.save_path)?;return Ok(a);}
        #[cfg(not(all(feature="qa-irisara-native-visual",feature="qa-general80-equine-combined")))]
        {        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;
        a.reset_streaming_around_player();Ok(a)}

    };
    let aim=|a:&mut App|{let d=a.mobs[0].pos+Vec3::new(0.,0.45,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let mut a=open()?;assert_eq!(a.mobs.len(),1);assert!(!a.mobs[0].parrot_tamed);
    #[cfg(feature="qa-irisara-native-visual")] let irisara_calm=a.irisara_body_witness(ID,false,false);
    #[cfg(feature="qa-parrot-party-app")] parrot_party_app_proof(&mut a);
    let mut attempts=0;
    aim(&mut a);
    while !a.mobs[0].parrot_tamed&&attempts<64{a.use_right(true);attempts+=1;}
    assert!(a.mobs[0].parrot_tamed&&attempts>0);
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_SEEDS),64-attempts);
    a.survival.inventory.set_selected(1);aim(&mut a);a.use_right(true);assert!(a.mobs[0].parrot_sitting);
    let old=a.mobs[0].pos;for _ in 0..10{a.update(0.05);}assert_eq!(a.mobs[0].pos,old);
    aim(&mut a);a.use_right(true);assert!(!a.mobs[0].parrot_sitting);
    a.player.pos=Vec3::new(12.5,220.,8.5);a.player.on_ground=true;
    #[cfg(feature="qa-irisara-native-visual")] let mut irisara_flight=false;
    for _ in 0..80{a.update(0.05);
        #[cfg(feature="qa-irisara-native-visual")] if !irisara_flight&&a.mobs[0].vel.length()>0.03{let pose=a.irisara_body_witness(ID,true,false);assert_ne!(pose,irisara_calm);irisara_flight=true;}
        if (a.mobs[0].pos-a.player.pos).length()<=1.{break;}}
    #[cfg(feature="qa-irisara-native-visual")] assert!(irisara_flight);
    assert!((a.mobs[0].pos-old).length()>4.&&(a.mobs[0].pos-a.player.pos).length()<=1.1);
    #[cfg(feature="qa-irisara-native-visual")] let _=a.irisara_body_witness(ID,a.mobs[0].vel.length()>0.03,false);
    let row=crate::parrot_archive::snapshot(&a.mobs);let inv=a.survival.inventory.clone();
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(crate::parrot_archive::snapshot(&a.mobs),row);assert_eq!(a.survival.inventory,inv);
    #[cfg(feature="qa-parrot-shoulder-app")]
    {
        // Actual completed ticks advance shoulder eligibility. Move the
        // player into physical contact only after the delay.
        a.player.pos=a.mobs[0].pos+Vec3::new(2.0,0.,0.);a.player.on_ground=true;
        for _ in 0..102{a.update(0.05);}
        assert_eq!(a.mobs.len(),1);assert!(a.mobs[0].parrot_ride_ticks>100);
        a.player.pos=a.mobs[0].pos;a.player.on_ground=true;
        a.update(0.05);assert!(a.mobs.is_empty());assert!(a.parrot_shoulders.owns(ID));
        #[cfg(feature="qa-irisara-native-visual")] a.irisara_shoulder_witness(ID);
        let slots=a.parrot_shoulders.slots;
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let mut a=open()?;assert!(a.mobs.is_empty());assert_eq!(a.parrot_shoulders.slots,slots);assert_eq!(a.parrot_shoulders.mounted_at,0);
        #[cfg(feature="qa-irisara-native-visual")] a.irisara_shoulder_witness(ID);
        // Actual player enters staged water; release must restore exactly
        // one body, not spawn a second bird or require a manual key.
        a.player.pos=Vec3::new(18.5,220.,8.5);a.player.on_ground=true;
        for _ in 0..12{a.update(0.05);if !a.parrot_shoulders.owns(ID){break;}}
        assert!(!a.parrot_shoulders.owns(ID));assert_eq!(a.mobs.iter().filter(|m|m.id==ID).count(),1);
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let a=open()?;assert_eq!(a.mobs.iter().filter(|m|m.id==ID).count(),1);assert!(!a.parrot_shoulders.owns(ID));
        #[cfg(feature="qa-irisara-native-visual")] println!("IRISARA_NATIVE_SHOULDER_WITNESS_OK actual_PSH1_owned=1 detached_pose=1 cold=1 no_world_body=1 HUD_unchanged=1");
        println!("PARROT_SHOULDER_APP_OK actual_overlap=1 actual_water_release=1 cold_shoulder_body_identity=1 second_cold=1");
    }
    #[cfg(feature="qa-irisara-native-visual")] println!("IRISARA_NATIVE_FOLLOW_WITNESS_OK actual_App=1 native_flight=1 ray_tame_sit=1 cold_PRA1=1 no_visual_mutation=1");
    println!("PARROT_APP_OPEN_OK actual_ray_click=1 seed_debit_exact=1 sit=1 follow_completed=1 cold_body_exact=1 inventory_exact=1 attempts={attempts}");Ok(())
}

#[cfg(feature="qa-parrot-party-app")]
fn parrot_party_app_proof(a:&mut App){
    use crate::jukebox::{JUKEBOX_BLOCK,SongCatalog,disc_id};
    // This helper is invoked ONLY by the signed disposable process proof.
    // An artificial metadata entry exercises gameplay and render state;
    // it never supplies a recording or calls an audio playback backend.
    let at=IVec3::new(8,220,7);
    assert_eq!(a.world.get_block(at),crate::block::AIR);assert!(a.streamer.is_active(ChunkPos::from_world(at.x,at.z)));
    a.world.set_block_quiet(at,JUKEBOX_BLOCK);
    let catalog=SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:state_only","description":"fixture","length_in_seconds":1,"comparator_output":6}"#.to_vec())]);
    a.world.set_jukebox_catalog(&catalog);
    let disc=ItemStack::new(&a.items,disc_id("cat").unwrap(),1);assert!(a.survival.inventory.slots[8].is_none());
    a.survival.inventory.slots[8]=Some(disc);a.survival.inventory.set_selected(8);
    let target=Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5);
    let aim=|a:&mut App|{let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let before=a.mobs[0];assert!(!before.parrot_party.dancing());
    #[cfg(feature="qa-irisara-native-visual")] let idle=a.irisara_body_witness(before.id,false,false);
    aim(a);a.use_right(true);assert_eq!(a.world.jukebox_record(at).unwrap().stack,disc);assert!(a.survival.inventory.slots[8].is_none());
    assert!(a.mobs[0].parrot_party.dancing());
    #[cfg(feature="qa-irisara-native-visual")] {let dancing=a.irisara_body_witness(before.id,false,true);assert_ne!(idle,dancing);}
    let mut calm=Vec::new();let mut dancing=Vec::new();
    parrot_visual_app::vertices(&mut calm,&before,1312,[1.,0.]);parrot_visual_app::vertices(&mut dancing,&a.mobs[0],1312,[1.,0.]);
    assert_eq!(calm.len(),dancing.len());assert!(calm.iter().zip(&dancing).any(|(x,y)|x.position!=y.position));
    assert!(calm.iter().zip(&dancing).all(|(x,y)|x.tile==y.tile&&x.uv==y.uv));
    for _ in 0..5{a.update(0.05);}assert!(a.mobs[0].parrot_party.dancing());assert!(a.world.jukebox_record(at).unwrap().playing);
    for _ in 0..30{a.update(0.05);if !a.world.jukebox_record(at).unwrap().playing{break;}}
    assert!(!a.world.jukebox_record(at).unwrap().playing);assert!(!a.mobs[0].parrot_party.dancing());
    let drops=a.drops.len();aim(a);a.use_right(true);assert!(a.world.jukebox_record(at).is_none());assert_eq!(a.drops.len(),drops+1);
    // Remove only the unique disposable proof drop, returning fixture to
    // its original state before the existing taming/save/shoulder proof.
    a.drops.pop();a.world.set_block_quiet(at,crate::block::AIR);a.world.set_jukebox_catalog(&SongCatalog::default());
    a.survival.inventory.set_selected(0);
    #[cfg(feature="qa-irisara-native-visual")] {let _=a.irisara_body_witness(before.id,false,false);println!("IRISARA_NATIVE_PARTY_WITNESS_OK actual_disc_event=1 real_state_pose=1 completed_stop=1 no_audio_assets=1");}
    println!("PARROT_PARTY_APP_OK actual_ray_disc=1 actual_completed_stop=1 render_pose_uv_unchanged=1 proof_ejection=1 sound_assets=0");
}


#[cfg(all(test,not(feature="qa-irisara-native-visual")))]
#[test]
fn irisara_visual_off_existing_pra1_reader_actual(){
    let Some(path)=std::env::var_os("TECHCRAFT_IRISARA_NATIVE_WITNESS")else{return};
    let raw=std::fs::read(path).unwrap();
    let game=save::game_from_bytes(&raw).unwrap();
    let rows=game.world.parrot_records();assert_eq!(rows.len(),1);assert_eq!(rows[0].body.id,ID);
    assert_eq!(rows[0].variant,crate::parrot_contract::Variant::Green);
    let mut restored=Vec::new();assert!(crate::parrot_archive::restore(game.world.dimension,&mut restored,rows));
    assert_eq!(crate::parrot_archive::snapshot(&restored),rows);
    assert!(restored[0].parrot_tamed);assert!(!restored[0].parrot_sitting);
    println!("IRISARA_VISUAL_OFF_EXISTING_READER_OK actual_PRA1=1 exact_native_body=1 same_schema=1");
}
