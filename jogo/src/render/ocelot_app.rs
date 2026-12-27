//! Signed disposable selected Ocelot room. Actual player input, completed
//! ticks, native ground movement and OCA1. No ordinary natural registration.
use super::*;
use crate::{native_world_clock::{self,Clock},slime_population::EngineOccupation,slime_spawn::{NaturalDraws,SchedulerRandom},
    ocelot_goal::Target,ocelot_ground,ocelot_contract::UseResult,shell::create_world_entry,save::PlayerSave};
use std::io::Write;
const ROOT:&str="ocelot-bancada.cfg";const SCENE:&str="ocelot-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT OCELOT DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT OCELOT BODY ROOM 1\n";
const NAME:&str="Jaguatirica - confianca e fuga";const SEED:u64=935;const ID:u64=931001;
const FEET:Vec3=Vec3::new(6.5,220.,7.5);const BODY:Vec3=Vec3::new(12.5,220.,7.5);
pub(super) struct Session{path:std::path::PathBuf,state:ocelot_ground::Session,nonce:u64}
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
pub(super) fn visual_root_authenticated()->bool{
    #[cfg(feature="qa-ocelot-egg-native")] if spawn_egg_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-ocelot-breed-app")] if ocelot_breed_app::visual_root_authenticated(){return true;}
    #[cfg(feature="qa-ocelot-natural-app")] if ocelot_natural_app::visual_root_authenticated(){return true;}
    crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))
}
fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false;};let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg" ,"ocelot-breed-cena.cfg" ,"ocelot-natural-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    #[cfg(feature="qa-ocelot-egg-native")] if spawn_egg_app::signed(path){return Ok(false);}
    #[cfg(feature="qa-ocelot-breed-app")]
    if ocelot_breed_app::claims_breed(path){return ocelot_breed_app::prepare_breed_open(path);}
    #[cfg(feature="qa-ocelot-natural-app")] if ocelot_natural_app::claims_natural(path){return ocelot_natural_app::prepare_natural_open(path);}
    let claimed=path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::ocelot_profile_header(path);
    if !claimed{return Ok(false);}if !signed(path){return Err("OCA1 fora da bancada descartável assinada".into());}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.dimension!=Dimension::Overworld||g.world.seed!=SEED||g.world.native_clock.is_none()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!g.village_mobs.is_empty()
        ||!g.world.farm_records().is_empty()||g.world.ocelot_records().len()>1
        ||g.world.ocelot_records().iter().any(|r|r.body.id!=ID)
        ||g.others.iter().any(|d|d.world.chunk_count()!=0||!d.world.ocelot_records().is_empty()){
        return Err("estado de jaguatirica incompatível".into());
    }
    Ok(true)
}
impl App{
    fn selected_ocelot_scope(&self)->bool{
        self.world.dimension==Dimension::Overworld&&self.base_seed==SEED
            &&self.ocelot_session.as_ref().is_some_and(|s|self.current_world.as_ref().is_some_and(|e|e.save_path==s.path))
    }
    pub(super) fn bind_ocelot_room(&mut self,path:&Path)->Result<(),String>{
        #[cfg(feature="qa-ocelot-breed-app")]
        if ocelot_breed_app::signed_breed(path){return self.bind_ocelot_breed(path);}
        #[cfg(feature="qa-ocelot-natural-app")] if ocelot_natural_app::signed_natural(path){return self.bind_ocelot_natural(path);}
        if !signed(path)||self.world.dimension!=Dimension::Overworld||self.base_seed!=SEED||self.mobs.iter().any(|m|m.kind!=MobKind::Ocelot||m.id!=ID){return Err("jaguatirica não admitida".into());}
        let clock=self.native_clock.ok_or("relógio ausente")?;
        self.ocelot_session=Some(Session{path:path.to_path_buf(),state:ocelot_ground::Session::new(ID,clock.simulated_ticks(),12),nonce:0});
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
    pub(super) fn ocelot_target(&self)->Target{
        Target{pos:self.player.pos,yaw_deg:self.player.yaw.to_degrees(),pitch_deg:self.player.pitch.to_degrees(),
            primary:self.held_stack().map(|s|s.item),secondary:self.survival.offhand().map(|s|s.item),targetable:!self.survival.is_dead()}
    }
    pub(super) fn use_selected_ocelot(&mut self,index:usize)->bool{
        #[cfg(feature="qa-ocelot-breed-app")]
        if self.ocelot_breed_active(){return self.use_breeding_ocelot(index);}
        #[cfg(feature="qa-ocelot-natural-app")] if self.ocelot_natural_active(){return self.use_natural_ocelot(index);}
        if self.mobs.get(index).is_none_or(|m|m.kind!=MobKind::Ocelot){return false;}
        if !self.selected_ocelot_scope()||self.mobs[index].id!=ID{return true;}
        let target=self.ocelot_target();let s=self.ocelot_session.as_mut().unwrap();let m=&mut self.mobs[index];
        let Some(ctx)=s.state.click_context(m,target,self.survival.mode.is_creative())else{return true;};
        s.nonce=s.nonce.wrapping_add(1);let at=m.pos.block_pos();
        let mut rng=SchedulerRandom::for_chunk(self.world.seed^m.id,self.native_clock.map_or(0,|c|c.simulated_ticks())^s.nonce,ChunkPos::from_world(at.x,at.z));
        let result=m.ocelot_held_interact(&mut self.survival.inventory,&self.items,ctx,|n|rng.bounded(n));
        if let UseResult::TrustAttempt{success,..}=result{
            self.audio.play(Sound::UiClick,0.35);if success{crate::diag::info("Jaguatirica ganhou confiança (não domesticada)");}
        }
        // AnimalFood is separately delegated in a future breeding scope.
        // Do not run generic owner/cat logic or debit a second fish here.
        true
    }
    pub(super) fn complete_ocelot_ticks(&mut self,before:u64,advanced:Clock){
        #[cfg(feature="qa-ocelot-breed-app")]
        if self.ocelot_breed_active(){self.complete_ocelot_breed_ticks(before,advanced);return;}
        #[cfg(feature="qa-ocelot-natural-app")] if self.ocelot_natural_active(){self.complete_ocelot_natural_ticks(before,advanced);return;}
        if !self.selected_ocelot_scope(){return;}
        let target=self.ocelot_target();let Some(s)=self.ocelot_session.as_mut()else{return;};
        for tick in before+1..=advanced.simulated_ticks(){
            let streamer=&self.streamer;
            for m in self.mobs.iter_mut().filter(|m|m.kind==MobKind::Ocelot&&m.id==ID&&m.health>0.){
                let _=m.tick_selected_ocelot_ground(&self.world,&mut s.state,tick,Some(target),|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)));
            }
        }
    }
    pub(super) fn archive_selected_ocelot(&mut self,mixed:bool)->bool{
        #[cfg(feature="qa-ocelot-breed-app")]
        if self.ocelot_breed_active(){return self.archive_ocelot_breed(mixed);}
        #[cfg(feature="qa-ocelot-natural-app")] if self.ocelot_natural_active(){return self.archive_ocelot_natural(mixed);}
        let live=self.mobs.iter().chain(self.inactive.iter().flat_map(|d|d.mobs.iter())).any(|m|m.kind==MobKind::Ocelot);
        let claim=!self.world.ocelot_records().is_empty()||self.inactive.iter().any(|d|!d.world.ocelot_records().is_empty());
        if !live&&!claim&&!self.selected_ocelot_scope(){return true;}
        if mixed||!self.selected_ocelot_scope()||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))
            ||self.city_profile.is_some()||self.shulker_session.is_some()||self.phantom_timing.is_some()||self.advancement_session.is_some()
            ||self.inactive.iter().any(|d|!d.world.ocelot_records().is_empty()||d.mobs.iter().any(|m|m.kind==MobKind::Ocelot))
            ||!crate::ocelot_record::can_snapshot(self.world.dimension,&self.mobs){return false;}
        self.world.set_ocelot_records(&crate::ocelot_record::snapshot(&self.mobs))
    }
}
pub fn prepare_ocelot_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;write_new(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..24{for z in 0..24{for y in 219..225{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.relight_area(ChunkPos::new(0,0));let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let m=Mob::new_selected_ocelot(BODY,ID).ok_or("body invalid")?;
    if !w.set_ocelot_records(&crate::ocelot_record::snapshot(&[m])){return Err("arquivo de jaguatirica inválido".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_COD,64));
    let d=BODY+Vec3::new(0.,0.35,0.)-(FEET+Vec3::new(0.,1.62,0.));
    let p=PlayerSave::new(FEET,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),FEET,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&e.save_path,&save::game_to_bytes(&w,Some(&p),&HashMap::new()))?;write_new(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("OCELOT_STAGE_OK worlds=1 native_body=1");Ok(())
}
pub fn ocelot_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-ocelot-open-proof.txt"),b"TECHCRAFT OCELOT DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("ocelot-audio.cfg"))));
        a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let aim=|a:&mut App|{let d=a.mobs[0].pos+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    let mut a=open()?;assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].kind,MobKind::Ocelot);assert!(!a.mobs[0].ocelot_trusting);
    let old=a.mobs[0].pos;
    for _ in 0..120{a.update(0.05);if (a.mobs[0].pos-a.player.pos).length()<2.9{break;}}
    assert!((a.mobs[0].pos-old).length()>3.);assert!(a.ocelot_session.as_ref().unwrap().state.goal.running());
    aim(&mut a);let mut attempts=0;
    while !a.mobs[0].ocelot_trusting&&attempts<64{a.use_right(true);attempts+=1;}
    assert!(a.mobs[0].ocelot_trusting&&attempts>0);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_COD),64-attempts);
    let row=crate::ocelot_record::snapshot(&a.mobs);let inv=a.survival.inventory.clone();
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open()?;assert_eq!(crate::ocelot_record::snapshot(&a.mobs),row);assert_eq!(a.survival.inventory,inv);assert!(a.mobs[0].ocelot_trusting);assert_eq!(a.mobs[0].ocelot_age_ticks,0);
    println!("OCELOT_APP_OPEN_OK actual_approach=1 actual_ray_fish=1 exact_debit=1 no_owner_conversion=1 cold_trust_body=1 transient_age_reset=1 attempts={attempts}");Ok(())
}
