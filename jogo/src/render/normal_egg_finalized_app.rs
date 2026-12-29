//! B4C private actual App transaction: fresh ordinary test world only.
//! Explicit fixture observations, not a Java RNG owner or normal mode.
use super::*;
use crate::{normal_egg_origin_core as origin,save::normal_egg_profile::{self as profile,finalized,B3bPlace,B3bWitness},
    farm_save::FarmRecord};
use crate::render::spawn_egg_app::normal_egg_origin_census::normal_egg_placement_contract::{B4cObservation,B4cPrepared};
const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
#[cfg(feature="qa-normal-egg-creative-two")]
#[derive(Clone,Debug,PartialEq)]
struct TwoReceipt{app:usize,path:PathBuf,prior:Vec<u8>,epoch:u64,before:u64,next:(u64,u64),
    ray:(IVec3,IVec3),input:B4cObservation}
#[derive(Clone)]
struct Owner{
    root:PathBuf,path:PathBuf,prior:Vec<u8>,app:Option<usize>,permit:Option<usize>,
    committed:Option<finalized::AppCheckpoint>,witness:B3bWitness,authority:origin::Authority,
    epoch:u64,ready:bool,observation:Option<B4cObservation>,
    creative:bool,two:bool,
    #[cfg(feature="qa-normal-egg-creative-two")] two_receipt:Option<TwoReceipt>,
    #[cfg(feature="qa-normal-egg-finalized-retirement")] retired:Option<FarmRecord>,
    #[cfg(feature="qa-normal-egg-finalized-retirement")] melee_permit:bool,
    #[cfg(feature="qa-normal-egg-hopper-durable")] h2:bool,
    #[cfg(feature="qa-normal-egg-hopper-durable")] h2_receipts:Vec<finalized::H2Receipt>,
}
#[derive(Clone)]
struct Attempt{
    app:usize,path:PathBuf,prior:Vec<u8>,prior_farm:Vec<u8>,rows:Vec<FarmRecord>,
    witness:B3bWitness,body:origin::Snapshot,archive_verified:bool,epoch:u64,
    #[cfg(feature="qa-normal-egg-hopper-durable")] h2:bool,
    #[cfg(feature="qa-normal-egg-hopper-durable")] h2_receipts:Vec<finalized::H2Receipt>,
}
thread_local!{
    static OWNER:RefCell<Option<Owner>>=const{RefCell::new(None)};
    static ATTEMPT:RefCell<Option<Attempt>>=const{RefCell::new(None)};
}
struct SessionGuard;
impl Drop for SessionGuard{fn drop(&mut self){OWNER.with(|v|*v.borrow_mut()=None);}}
pub(in crate::render) struct SaveAttempt{_scope:finalized::FinalizedScope}
impl Drop for SaveAttempt{fn drop(&mut self){ATTEMPT.with(|v|*v.borrow_mut()=None);}}
fn state()->Option<Owner>{OWNER.with(|v|v.borrow().clone())}
fn replace(s:Owner){OWNER.with(|v|*v.borrow_mut()=Some(s));}
fn attempt()->Option<Attempt>{ATTEMPT.with(|v|v.borrow().clone())}
fn error(e:impl std::fmt::Debug)->String{format!("{e:?}")}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_owned_app(a:&App)->bool{state().is_some_and(|s|s.h2&&(s.app==Some(identity(a))||s.permit==Some(identity(a))))}
fn owner_scope(s:&Owner)->Result<finalized::FinalizedScope,save::SaveError>{
    #[cfg(feature="qa-normal-egg-creative-two")] if s.two{return finalized::begin_creative_two_scope(INSTANCE)}
    #[cfg(feature="qa-normal-egg-creative-app")] if s.creative{return finalized::begin_creative_scope(INSTANCE)}
    #[cfg(feature="qa-normal-egg-hopper-durable")] if s.h2{return finalized::begin_hopper_scope(INSTANCE)}
    let _=s;finalized::begin_finalized_scope(INSTANCE)
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_native(a:&App)->Result<finalized::H2Native,String>{
    finalized::h2_native_snapshot(std::iter::once((&a.world,&a.tech)).chain(a.inactive.iter().map(|d|(&d.world,&d.tech)))).map_err(error)
}
fn witness(a:&App)->Result<B3bWitness,String>{
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    let h2=h2_owned_app(a);
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    let r=if h2{h1_inspect_app(a)}else{inspect_app(a)};
    #[cfg(not(feature="qa-normal-egg-hopper-durable"))]
    let r=inspect_app(a);
    let(rows,bits)=r.frozen().map_err(error)?;
    let mut out=vec![];
    for(p,s)in rows{
        let loc=match p{Place::Main(i)=>B3bPlace::Main(i),Place::Offhand=>B3bPlace::Offhand,
            Place::Chest(d,p,i)=>B3bPlace::Chest(d,p,i),Place::Drop(d,i)=>B3bPlace::Drop(d,i),
            #[cfg(feature="qa-normal-egg-hopper-durable")] Place::Hopper(d,p,i) if h2=>B3bPlace::Hopper(d,p,i),
            _=>return Err("unsupported physical owner".into())};
        out.push((loc,s,bits.get(&p).copied()));
    }
    #[cfg(feature="qa-normal-egg-hopper-durable")] if h2{return B3bWitness::h2_new(out).map_err(error)}
    B3bWitness::new(out).map_err(error)
}
fn rows(mobs:&[Mob],now:u64)->Vec<FarmRecord>{
    let mut r=crate::farm_save::snapshot(mobs,now);r.sort_unstable_by_key(|r|r.id);r
}
fn closed(a:&App)->bool{
    !a.ui_open&&a.cursor_stack.is_none()&&a.craft_grid.cells.iter().all(Option::is_none)
        &&a.cpu_grid.iter().all(Option::is_none)&&a.trade_session.inputs.iter().all(Option::is_none)
        &&a.smithing.template.is_none()&&a.smithing.base.is_none()&&a.smithing.addition.is_none()
}
fn world_ok(a:&App)->bool{let s=state();world_ok_mode(a,s.as_ref().is_some_and(|s|s.creative),s.as_ref().is_some_and(|s|s.two))}
fn world_ok_mode(a:&App,creative:bool,two:bool)->bool{
    let required=if creative{GameMode::Creative}else{GameMode::Survival};
    if a.base_seed!=197||a.world.dimension!=Dimension::Overworld||a.native_clock.is_none()||a.spawn_egg_room.is_some()
        ||a.city_profile.is_some()||a.java_end_runtime.is_some()||a.shulker_session.is_some()||a.survival.is_dead()
        ||a.eco.is_some()||a.eco_texto.is_some()||a.phantom_timing.is_some()||a.advancement_session.is_some()
        ||profile::app_fixture_active()||a.survival.mode!=required{return false}
    let mut mixed=false;
    #[cfg(feature="qa-golem-creation-app")] {mixed|=a.golem_creation_session.is_some();}
    #[cfg(feature="qa-bat-native")] {mixed|=a.bat_session.is_some();}
    #[cfg(feature="qa-endermite-native")] {mixed|=a.endermite_session.is_some();}
    #[cfg(feature="qa-player-snowball-runtime")] {mixed|=a.snowball_trial.is_some();}
    #[cfg(any(all(test,feature="qa-pearl-flight-envelope"),feature="qa-pearl-runtime"))] {mixed|=a.pearl_test.is_some();}
    #[cfg(feature="qa-regional-clock-prototype")] {mixed|=a.regional_clock_session.is_some();}
    #[cfg(feature="qa-feather-runtime-room")] {mixed|=a.feather_room_active;}
    #[cfg(feature="qa-skeleton-trap-item-app")] {mixed|=a.skeleton_trap.is_some();}
    #[cfg(feature="qa-goat-native-ram-app")] {mixed|=a.goat_native_session.is_some();}
    #[cfg(feature="qa-ocelot-app")] {mixed|=a.ocelot_session.is_some();}
    #[cfg(feature="qa-parrot-native-app")] {mixed|=a.parrot_room.is_some();}
    #[cfg(feature="qa-omen-app")] {mixed|=a.omen_app.is_some();}
    #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))] {mixed|=a.world.qa_composter.is_some();}
    #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))] {mixed|=a.world.qa_shelf.is_some();}
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")] {mixed|=a.world.qa_shelves_multi.is_some();}
    if mixed{return false}
    let Some(clock)=a.native_clock else{return false};
    let Some(occ)=&a.world.engine_occupation else{return false};
    if a.world.native_clock!=Some(clock)||!occ.known()||crate::slime_population::EngineOccupation::restore(clock,true,occ.sampled_ticks(),&occ.records()).as_ref()!=Some(occ){return false}
    if a.inactive.len()!=2||a.inactive.iter().any(|d|d.world.native_clock.is_some()||d.world.engine_occupation.is_some()
        ||crate::farm_save::normal_header(d.world.farm_archive())||crate::farm_save::finalized_header(d.world.farm_archive())){return false}
    #[cfg(feature="qa-normal-egg-creative-two")]
    if two&&(a.survival.use_counter>2||a.mobs.iter().filter(|m|m.normal_cow_marker().is_some()).count()!=a.survival.use_counter as usize
        ||a.mobs.iter().any(|m|m.normal_cow_marker().is_some_and(|s|s.token==0||s.token>2||
            finalized::two_counter_id(s.token-1)!=Some((s.token,m.id))))){return false}
    if a.mobs.iter().any(|m|m.egg_spawned()||m.mount_saddled()||m.normal_cow_marker().is_some_and(|s|s.instance.raw()!=INSTANCE||(!two&&s.token!=1)
        ||m.kind!=MobKind::Cow||m.health<=0.||m.normal_cow_finalized_traits().is_none()))
        ||a.inactive.iter().flat_map(|d|&d.mobs).any(|m|m.egg_spawned()||m.mount_saddled()||m.normal_cow_marker().is_some()||m.normal_cow_finalized_traits().is_some()){return false}
    if a.mobs.iter().any(|m|m.normal_cow_marker().is_none()&&m.normal_cow_finalized_traits().is_some()){return false}
    if std::iter::once(&a.world).chain(a.inactive.iter().map(|d|&d.world)).any(|w|!w.dispensers.orphaned.is_empty()||!w.pig_saddle_ids().is_empty()){return false}
    true
}
fn path_matches(a:&App,s:&Owner)->bool{
    a.current_world.as_ref().and_then(|e|regular_world(&s.root,&e.save_path)).as_ref()==Some(&s.path)
        &&std::fs::read(&s.path).is_ok_and(|b|b==s.prior)
        &&matches!(s.path.with_extension("tmp").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}
fn anchor_matches(a:&App,s:&Owner)->bool{
    let raw=a.world.farm_archive();
    if crate::farm_save::normal_header(raw){return false}
    if let Some(c)=&s.committed{
        raw==c.anchor.as_slice()&&crate::farm_save::finalized_header(raw)
    }else{!crate::farm_save::finalized_header(raw)}
}
fn same_checkpoint(a:&finalized::AppCheckpoint,b:&finalized::AppCheckpoint)->bool{
    let same=a.bytes==b.bytes&&a.anchor==b.anchor&&a.witness==b.witness&&a.body==b.body&&a.rows==b.rows&&a.clock==b.clock&&a.occupation==b.occupation;
    #[cfg(feature="qa-normal-egg-hopper-durable")] return same&&a.h2_native==b.h2_native;
    #[cfg(not(feature="qa-normal-egg-hopper-durable"))] same
}
fn bound(s:&Owner)->Option<&FarmRecord>{
    s.committed.as_ref().and_then(|c|c.rows.iter().find(|r|matches!(r.extra,Some(crate::farm_save::FarmExtra::NormalEggCowFinalized{..}))))
}
fn retired(s:&Owner)->bool{
    #[cfg(feature="qa-normal-egg-finalized-retirement")] {s.retired.is_some()}
    #[cfg(not(feature="qa-normal-egg-finalized-retirement"))] {let _=s;false}
}
fn body_checkpoint(a:&App,s:&Owner)->Result<origin::Snapshot,String>{
    #[cfg(feature="qa-normal-egg-finalized-retirement")]
    if let Some(old)=&s.retired{return a.b4d_body_checkpoint(INSTANCE,s.epoch,&s.authority,a.screen==ShellScreen::Paused,old)}
    // V2 never uses the one-body stale mirror exception. Every retained
    // native row must actually equal its last cold/committed projection.
    a.b4c_body_checkpoint(INSTANCE,s.epoch,&s.authority,a.screen==ShellScreen::Paused,if s.two{None}else{bound(s)})
}
fn begin_session(a:&App)->Result<SessionGuard,String>{begin_session_mode(a,false,false)}
fn begin_session_mode(a:&App,creative:bool,two:bool)->Result<SessionGuard,String>{
    if creative&&!cfg!(feature="qa-normal-egg-creative-app")||two&&(!creative||!cfg!(feature="qa-normal-egg-creative-two")){return Err("private Creative mode absent".into())}
    if !scope_matches(a)||!owned(a)||a.screen!=ShellScreen::Playing||!world_ok_mode(a,creative,two)||!closed(a)||state().is_some(){return Err("fresh ordinary acquisition ticket required".into())}
    let stock=witness(a)?;if stock.total()!=65||stock.len()!=4||a.survival.inventory.held().is_none_or(|s|s.item!=spawn_egg::COW||s.count!=31){return Err("four exact physical holders required".into())}
    let(root,path,prior)=AUTH.with(|v|{let v=v.borrow();let t=v.as_ref().expect("exact B3 ticket");(t.root.clone(),t.path.clone(),t.initial.clone())});
    if two{
        let g=save::game_from_bytes(&prior).map_err(error)?;
        if a.survival.use_counter!=0||!g.player.as_ref().is_some_and(|p|p.survival.mode==GameMode::Creative&&p.survival.use_counter==0){
            return Err("actual initial native counter not zero".into())
        }
    }
    #[cfg(feature="qa-normal-egg-creative-two")]
    let _scope=if two{finalized::begin_creative_two_scope(INSTANCE)}else if creative{finalized::begin_creative_scope(INSTANCE)}else{finalized::begin_finalized_scope(INSTANCE)}.map_err(error)?;
    #[cfg(all(feature="qa-normal-egg-creative-app",not(feature="qa-normal-egg-creative-two")))]
    let _scope=if creative{finalized::begin_creative_scope(INSTANCE)}else{finalized::begin_finalized_scope(INSTANCE)}.map_err(error)?;
    #[cfg(not(feature="qa-normal-egg-creative-app"))]
    let _scope=finalized::begin_finalized_scope(INSTANCE).map_err(error)?;
    let authority=a.b4c_restore_body_authority(INSTANCE,1,None)?;
    let s=Owner{root,path,prior,app:Some(identity(a)),permit:None,committed:None,witness:stock,authority,
        epoch:1,ready:false,observation:None,creative,two,
        #[cfg(feature="qa-normal-egg-creative-two")] two_receipt:None,
        #[cfg(feature="qa-normal-egg-finalized-retirement")] retired:None,
        #[cfg(feature="qa-normal-egg-finalized-retirement")] melee_permit:false,
        #[cfg(feature="qa-normal-egg-hopper-durable")] h2:false,
        #[cfg(feature="qa-normal-egg-hopper-durable")] h2_receipts:vec![]};
    if !path_matches(a,&s)||!anchor_matches(a,&s){return Err("initial path/anchor changed".into())}
    replace(s);Ok(SessionGuard)
}
impl App{
    pub(in crate::render) fn b4c_begin_save(&self,new_city:bool)->Result<Option<SaveAttempt>,String>{
        let Some(s)=state()else{return Ok(None)};
        if s.app!=Some(identity(self)){
            if self.current_world.as_ref().and_then(|e|regular_world(&s.root,&e.save_path)).as_ref()==Some(&s.path){return Err("checkpoint belongs to another App".into())}
            return Ok(None)
        }
        if new_city||!matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused)||!world_ok(self)||!closed(self)
            ||!path_matches(self,&s)||!anchor_matches(self,&s)||attempt().is_some(){return Err("stale or incompatible finalized checkpoint".into())}
        #[cfg(feature="qa-normal-egg-creative-two")]
        if s.two&&s.two_receipt.is_some(){return Err("unconsumed private V2 observation".into())}
        let stock=witness(self)?;if stock!=s.witness{return Err("changed physical stock witness".into())}
        let scope=owner_scope(&s).map_err(error)?;
        let body=body_checkpoint(self,&s)?;
        let mut shape=stock.len()==4;
        #[cfg(feature="qa-normal-egg-hopper-durable")]
        if s.h2{
            let c=s.committed.as_ref().ok_or("H2 committed stock absent")?;
            if body.highwater!=1||retired(&s)||!matches!(stock.len(),4|5)||body!=c.body{return Err("H2 actual body or stock shape".into())}
            finalized::h2_chain(&c.witness,&stock,s.epoch,&s.h2_receipts).map_err(error)?;
            shape=true;
        }
        let expected_stock=if s.creative{65}else{65-body.highwater.min(1) as u32};
        let cap=if s.two{2}else{1};
        if (s.creative&&retired(&s))||body.highwater>cap||body.live.len()!=(if retired(&s){0}else{body.highwater as usize})||stock.total()!=expected_stock||!shape
            ||s.two&&self.survival.use_counter!=body.highwater{
            return Err("native body/stock conservation mismatch".into())
        }
        let farm=rows(&self.mobs,self.farm_clock);
        crate::farm_save::encode_finalized(&farm,INSTANCE).map_err(error)?;
        let prior_farm=self.world.farm_archive().to_vec();
        ATTEMPT.with(|v|*v.borrow_mut()=Some(Attempt{app:identity(self),path:s.path,prior:s.prior,prior_farm,rows:farm,witness:stock,body,archive_verified:false,epoch:s.epoch,
            #[cfg(feature="qa-normal-egg-hopper-durable")] h2:s.h2,
            #[cfg(feature="qa-normal-egg-hopper-durable")] h2_receipts:s.h2_receipts.clone()}));
        Ok(Some(SaveAttempt{_scope:scope}))
    }
    pub(in crate::render) fn b4c_save_attempt_active(&self)->bool{attempt().is_some_and(|a|a.app==identity(self))}
    pub(in crate::render) fn b4c_archive_farm(world:&World,mobs:&[Mob],now:u64)->Result<bool,crate::farm_save::FarmCodecError>{
        let Some(a)=attempt()else{return Ok(false)};
        if world.dimension!=Dimension::Overworld{return Ok(false)}
        if a.archive_verified||world.farm_archive()!=a.prior_farm.as_slice()||rows(mobs,now)!=a.rows{
            return Err(crate::farm_save::FarmCodecError::InvalidRecord)
        }
        ATTEMPT.with(|v|v.borrow_mut().as_mut().unwrap().archive_verified=true);
        // Native actual save archive step verified, deliberately no
        // World mutation before the atomic writer. Inactive unchanged.
        Ok(true)
    }
    pub(in crate::render) fn b4c_write_checkpoint(&self,path:&Path,p:&save::PlayerSave,e:&save::SaveExtras<'_>,others:&[(&World,&save::SaveExtras<'_>)])->Option<Result<finalized::AppCommit,String>>{
        let a=attempt()?;let Some(s)=state()else{return Some(Err("missing session".into()))};
        Some((||{
            if a.app!=identity(self)||s.app!=Some(identity(self))||a.epoch!=s.epoch||!a.archive_verified
                ||regular_world(&s.root,path).as_ref()!=Some(&a.path)||!path_matches(self,&s)||!anchor_matches(self,&s)
                ||!closed(self)||!world_ok(self)||witness(self)?!=a.witness||rows(&self.mobs,self.farm_clock)!=a.rows
                ||self.world.farm_archive()!=a.prior_farm.as_slice(){return Err("projection changed before native writer".into())}
            let body=body_checkpoint(self,&s)?;
            if body!=a.body{return Err("body authority changed before native writer".into())}
            #[cfg(feature="qa-normal-egg-hopper-durable")]
            {
                if a.h2!=s.h2||a.h2_receipts!=s.h2_receipts{return Err("H2 receipt chain changed before native writer".into())}
                if s.h2{
                    return finalized::app_persist_h2(path,&a.prior,&a.prior_farm,&a.rows,&a.body,&a.witness,&self.world,p,e,others,
                        &self.weather,self.recipe_discovery.archived(),a.epoch,&a.h2_receipts).map_err(error)
                }
            }
            finalized::app_persist_mode(path,&a.prior,&a.prior_farm,&a.rows,&a.body,&a.witness,&self.world,p,e,others,&self.weather,self.recipe_discovery.archived(),retired(&s)).map_err(error)
        })())
    }
    pub(in crate::render) fn b4c_finish_save(&mut self,c:finalized::AppCommit)->Result<(),String>{
        let a=attempt().ok_or("missing actual save attempt")?;let mut s=state().ok_or("missing owner")?;
        if a.app!=identity(self)||s.app!=Some(identity(self)){return Err("wrong actual save owner".into())}
        // File is already durable and independently decoded. Never
        // roll it back or silently downgrade if adoption surprises.
        let result=(||{
            if c.previous_farm!=a.prior_farm||self.world.farm_archive()!=a.prior_farm.as_slice()
                ||c.checkpoint.rows!=a.rows||c.checkpoint.body!=a.body||c.checkpoint.witness!=a.witness
                ||std::fs::read(&a.path).map_err(error)?!=c.checkpoint.bytes||witness(self)?!=a.witness
                ||rows(&self.mobs,self.farm_clock)!=a.rows{return Err("durable checkpoint needs actual reopen".into())}
            #[cfg(feature="qa-normal-egg-hopper-durable")]
            if s.h2&&(c.checkpoint.h2_native.as_ref()!=Some(&h2_native(self)?)||a.h2_receipts!=s.h2_receipts){return Err("H2 actual native ownership requires reopen".into())}
            self.world.set_finalized_cow_farm_schema(&a.rows,INSTANCE).map_err(error)?;
            if self.world.farm_archive()!=c.checkpoint.anchor.as_slice(){return Err("durable anchor needs actual reopen".into())}
            Ok(())
        })();
        s.prior=c.checkpoint.bytes.clone();s.committed=Some(c.checkpoint);
        #[cfg(feature="qa-normal-egg-hopper-durable")]
        if result.is_ok(){s.h2_receipts.clear();}
        if result.is_err(){s.app=None;s.permit=None;s.ready=false;s.observation=None;}
        replace(s);result
    }
    pub(in crate::render) fn b4c_begin_open(&self,path:&Path)->Result<Option<finalized::FinalizedScope>,String>{
        let raw=std::fs::read(path).ok();let new=raw.as_deref().and_then(save::save_version_of)==Some(finalized::VERSION);
        let Some(s)=state()else{return if new{Err("private finalized cold permit required".into())}else{Ok(None)}};
        if s.permit!=Some(identity(self)){return if new{Err("exact finalized App permit required".into())}else{Ok(None)}}
        if !new||s.app.is_some()||self.current_world.is_some()||self.screen!=ShellScreen::Loading||has_stock(self)
            ||regular_world(&s.root,path).as_ref()!=Some(&s.path)||raw.as_ref()!=Some(&s.prior){return Err("wrong/stale finalized cold permit".into())}
        let scope=owner_scope(&s).map_err(error)?;
        let actual=finalized::app_read_mode(&s.prior,INSTANCE,retired(&s)).map_err(error)?;
        if s.committed.as_ref().is_none_or(|c|!same_checkpoint(c,&actual)){return Err("cold checkpoint witness mismatch".into())}
        Ok(Some(scope))
    }
    pub(in crate::render) fn b4c_use_click(&mut self)->bool{
        let Some(mut s)=state()else{return false};
        if s.app!=Some(identity(self)){return false}
        #[cfg(feature="qa-normal-egg-creative-two")] if s.two{return self.two_use_click(s)}
        // This exact private owner always consumes the event routing,
        // not the observation or an item, on rejected input.
        if !s.ready||s.committed.as_ref().is_none_or(|c|c.body.highwater!=0)
            ||self.screen!=ShellScreen::Playing||!world_ok(self)||!closed(self)||!path_matches(self,&s)||!anchor_matches(self,&s)
            ||witness(self).ok().as_ref()!=Some(&s.witness)||attempt().is_some(){return true}
        let Some(input)=s.observation else{return true};
        let Ok(_scope)=owner_scope(&s)else{return true};
        let Ok(B4cPrepared{body,next_inventory,original,selected,authority})=self.b4c_prepare_finalized_click(INSTANCE,s.epoch,&s.authority,input)else{return true};
        let Some(next)=next_inventory.held()else{return true};
        #[cfg(feature="qa-normal-egg-creative-app")]
        let result=if s.creative{
            if next_inventory!=self.survival.inventory{return true}
            finalized::app_witness_after_creative(&s.witness,selected,original,next)
        }else{finalized::app_witness_after_debit(&s.witness,selected,original,next)};
        #[cfg(not(feature="qa-normal-egg-creative-app"))]
        let result=finalized::app_witness_after_debit(&s.witness,selected,original,next);
        let Ok(next_witness)=result else{return true};
        let Some(epoch)=s.epoch.checked_add(1)else{return true};
        if self.survival.inventory.selected!=selected||self.survival.inventory.held()!=Some(original)
            ||witness(self).ok().as_ref()!=Some(&s.witness)||!path_matches(self,&s)||self.mobs.try_reserve(1).is_err(){return true}
        // All fallible observations/checks/reservation complete. Same
        // synchronous App event: one body + one slot debit + one claim.
        s.authority=authority;s.witness=next_witness;s.epoch=epoch;s.ready=false;s.observation=None;
        self.mobs.push(body);self.survival.inventory=next_inventory;replace(s);true
    }
}
fn detach(a:&App){
    let mut s=state().unwrap();assert_eq!(s.app,Some(identity(a)));assert_eq!(a.screen,ShellScreen::Title);
    assert!(closed(a)&&path_matches(a,&s)&&anchor_matches(a,&s));assert_eq!(witness(a).unwrap(),s.witness);
    let c=s.committed.as_ref().unwrap();assert_eq!(c.witness,s.witness);assert_eq!(c.bytes,s.prior);
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if s.h2{assert!(s.h2_receipts.is_empty());assert_eq!(c.h2_native.as_ref(),Some(&h2_native(a).unwrap()));}
    s.app=None;s.permit=None;s.ready=false;s.observation=None;
    #[cfg(feature="qa-normal-egg-creative-two")] {s.two_receipt=None;}
    #[cfg(feature="qa-normal-egg-finalized-retirement")] {s.melee_permit=false;}
    replace(s);
}
fn cold_open(permit:bool)->Box<App>{
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();assert_eq!(a.screen,ShellScreen::Title);
    if permit{let mut s=state().unwrap();assert!(s.app.is_none()&&s.permit.is_none()&&s.committed.is_some());assert!(!has_stock(&a));s.permit=Some(identity(&a));replace(s);}
    menu(&mut a,shell::title_buttons(16./9.,true),ButtonId::Play);assert_eq!(a.screen,ShellScreen::Worlds);assert_eq!(a.worlds.len(),1);
    assert!(!a.shell_key(KeyCode::Enter));
    if permit{
        frames(&mut a);let mut s=state().unwrap();assert_eq!(s.permit,Some(identity(&a)));assert!(path_matches(&a,&s)&&anchor_matches(&a,&s)&&world_ok(&a));
        let c=s.committed.clone().unwrap();assert_eq!(witness(&a).unwrap(),c.witness);assert_eq!(rows(&a.mobs,a.farm_clock),c.rows);
        assert_eq!(a.native_clock,Some(c.clock));assert_eq!(a.world.engine_occupation.as_ref(),Some(&c.occupation));
        #[cfg(feature="qa-normal-egg-hopper-durable")]
        if s.h2{assert!(s.h2_receipts.is_empty());assert_eq!(c.h2_native.as_ref(),Some(&h2_native(&a).unwrap()));}
        let _scope=owner_scope(&s).unwrap();s.epoch+=1;
        s.authority=a.b4c_restore_body_authority(INSTANCE,s.epoch,Some(c.body.clone())).unwrap();
        if s.two{assert_eq!(a.survival.use_counter,c.body.highwater);}
        s.app=Some(identity(&a));s.permit=None;s.ready=c.body.highwater<if s.two{2}else{1};s.observation=None;
        #[cfg(feature="qa-normal-egg-creative-two")] {s.two_receipt=None;}
        replace(s);
        assert!(!active(&a)&&!a.spawn_egg_active());
    }else{
        for _ in 0..200{if a.screen!=ShellScreen::Loading{break}a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Error);assert!(a.current_world.is_none());no_stock(&a);
    }
    a
}
fn save_title(a:&mut App){
    a.goto(ShellScreen::Paused);menu(a,shell::pause_buttons(16./9.),ButtonId::SaveAndTitle);
    assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
}
fn export(name:&str,b:&[u8]){
    let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B4C_EXPORT").expect("isolated export"));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),b).unwrap();
}
fn verify(a:&App,label:&str,highwater:u64,total:u32,hpc:bool){
    let s=state().unwrap();assert!(path_matches(a,&s)&&anchor_matches(a,&s));
    let _scope_owner=s.clone();
    let c=s.committed.unwrap();assert_eq!(c.body.highwater,highwater);assert_eq!(c.body.live.len(),highwater as usize);
    assert_eq!(c.witness.total(),total);
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if _scope_owner.h2{assert!(matches!(c.witness.len(),4|5));assert_eq!(c.h2_native.as_ref(),Some(&h2_native(a).unwrap()));}
    else{assert_eq!(c.witness.len(),4);}
    #[cfg(not(feature="qa-normal-egg-hopper-durable"))]
    assert_eq!(c.witness.len(),4);
    assert_eq!(witness(a).unwrap(),c.witness);
    assert_eq!(c.rows,rows(&a.mobs,a.farm_clock));assert_eq!(a.world.farm_archive(),c.anchor.as_slice());
    assert!(save::game_from_bytes(&c.bytes).is_err());
    let _scope=owner_scope(&_scope_owner).unwrap();
    let loaded=finalized::app_read(&c.bytes,INSTANCE).unwrap();assert!(same_checkpoint(&loaded,&c));
    let stripped=finalized::app_strip(&c.bytes,INSTANCE).unwrap();let forged=finalized::app_forged_old(&c.bytes,INSTANCE).unwrap();
    assert!(save::game_from_bytes(&stripped).is_err());assert!(save::game_from_bytes(&forged).is_err());
    let numeric=finalized::app_numeric(&c.bytes,INSTANCE).unwrap();
    if highwater>0{assert_eq!(save::save_version_of(&numeric),Some(save::SAVE_VERSION_NEW_MOBS));let n=numeric.len();assert_eq!(&numeric[n-8..n-4],b"MOB1");}
    else if !crate::farm_save::new_mobs_format(&c.anchor){assert_ne!(save::save_version_of(&numeric),Some(save::SAVE_VERSION_NEW_MOBS));}
    let f=stripped.len()-16;let n=u32::from_le_bytes(stripped[f..f+4].try_into().unwrap())as usize;let start=f-n;
    assert_eq!(&stripped[f+4..f+8],b"NWC1");assert_eq!(&stripped[start-4..start],b"NWCF");
    if hpc{assert_eq!(&stripped[start-8..start-4],b"HPC1");}else{assert_ne!(&stripped[start-8..start-4],b"HPC1");}
    export(&format!("app-outer-{label}.dvxl"),&c.bytes);export(&format!("app-stripped-{label}.dvxl"),&stripped);export(&format!("app-forged-old-{label}.dvxl"),&forged);
    #[cfg(feature="qa-normal-egg-creative-app")]
    if _scope_owner.creative{export(&format!("app-numeric-{label}.dvxl"),&numeric);}
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if _scope_owner.h2{
        export(&format!("app-numeric-{label}.dvxl"),&numeric);
        if c.h2_native.as_ref().unwrap().iter().any(|r|r.3.iter().flatten().any(|s|egg(*s))){
            finalized::h2_codec_refusals(&c.bytes).unwrap();
        }
    }
}
fn observation(a:&App,value:Option<B4cObservation>){
    let mut s=state().unwrap();assert_eq!(s.app,Some(identity(a)));assert!(s.ready);
    s.observation=value;replace(s);
}
fn refused_click(a:&mut App){
    let s=state().unwrap();let before=a.survival.inventory.clone();let counter=a.survival.use_counter;
    let bodies:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health,m.normal_cow_marker(),m.normal_cow_finalized_traits())).collect();
    let farm=a.world.farm_archive().to_vec();let old_file=std::fs::read(&s.path).ok();
    a.use_right(true);a.use_right(false);let next=state().unwrap();
    assert_eq!(next.authority,s.authority);assert_eq!(next.epoch,s.epoch);assert_eq!(next.observation,s.observation);assert_eq!(next.witness,s.witness);
    assert_eq!(a.survival.inventory,before);assert_eq!(a.survival.use_counter,counter);assert_eq!(a.world.farm_archive(),farm.as_slice());
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health,m.normal_cow_marker(),m.normal_cow_finalized_traits())).collect::<Vec<_>>(),bodies);
    assert_eq!(std::fs::read(&s.path).ok(),old_file);
}
fn add_non_egg_hopper(a:&mut App)->IVec3{
    let p=a.player.pos.block_pos()+IVec3::new(5,3,0);assert!(a.world.is_resident(p));a.world.set_block_quiet(p,crate::block::HOPPER);
    a.tech.ensure_kinetic(p);let n=a.tech.kinetic.nodes.get_mut(&p).unwrap();assert!(n.claim_common_hopper(&a.items));
    let s=[Some(ItemStack::new(&a.items,crate::item::ITEM_STONE,2)),Some(ItemStack::new(&a.items,crate::item::ITEM_SEEDS,5)),
        Some(ItemStack::new(&a.items,crate::item::ITEM_BONE_MEAL,13)),Some(ItemStack::new(&a.items,crate::item::ITEM_WHEAT,4)),Some(ItemStack::new(&a.items,crate::item::ITEM_COAL,1))];
    assert!(n.replace_common_hopper_slots(s,&a.items));n.hopper_cooldown=6;p
}
fn check_hopper(a:&App,p:IVec3){
    let n=&a.tech.kinetic.nodes[&p];assert_eq!(n.common_hopper_slots().unwrap().map(|s|s.unwrap().count),[2,5,13,4,1]);assert_eq!(n.hopper_cooldown,6);
}
#[test]
fn normal_egg_finalized_app_b4c_actual_process(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_B4C_ROOT")else{return};
    let creative=cfg!(feature="qa-normal-egg-creative-app")&&std::env::var_os("TC_NORMAL_EGG_CREATIVE_ROOT").is_some();
    if creative{
        assert_eq!(std::env::var_os("TC_NORMAL_EGG_CREATIVE_ROOT"),Some(root.clone()));
        for k in ["TC_NORMAL_EGG_H1_ROOT","TC_NORMAL_EGG_H2_ROOT","TC_NORMAL_EGG_B4D_ROOT"]{assert!(std::env::var_os(k).is_none());}
    }
    let (after_slot,after_total)=if creative{(31,65)}else{(30,64)};
    let root=PathBuf::from(root).canonicalize().unwrap();let exe=std::env::current_exe().unwrap();
    assert!(real(&root,true)&&root==std::env::current_dir().unwrap().canonicalize().unwrap()&&real(&exe,false)&&exe.parent().unwrap().canonicalize().unwrap()==root);
    assert!(!root.join("mundos").exists());let binding=crate::launch_root::select_process().unwrap();
    assert!(!binding.is_general()&&binding.mode()=="normal"&&binding.root().canonicalize().unwrap()==root);crate::launch_root::install_process_binding(&binding).unwrap();
    let mut a=create();let path=a.current_world.as_ref().unwrap().save_path.clone();let initial=std::fs::read(&path).unwrap();
    let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    export("ordinary-create.dvxl",&initial);normal_hidden(&mut a);let ticket=begin(&mut a,&root).unwrap();
    a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_eq!(a.creative_filtered().as_ref(),&[CreativeOffer::Item(spawn_egg::COW)]);
    let l=crate::hud::creative_layout(a.aspect());ui(&mut a,l.catalog[0],true);at(&a,Place::Cursor,1);
    let one=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[one],false);
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,l.catalog[0],false);a.keys.remove(&KeyCode::ShiftLeft);total(&a,65);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let full=select_slot(&a,64);assert!(full<9);a.open_ui(2,2);let l=a.personal_inventory_layout();ui(&mut a,l.inventory[full],true);
    let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();assert!(free<9);ui(&mut a,l.inventory[free],false);a.close_ui();
    a.select_hotbar(free);a.swap_secondary();at(&a,Place::Offhand,32);a.select_hotbar(full);
    let(left,right,_barrel)=physical_fixture(&mut a);let single=select_slot(&a,1);a.open_chest(left);let(l,_)=a.chest_layout_for(true);
    ui(&mut a,l.inventory[single],false);ui(&mut a,l.chest[27],false);a.close_ui();at(&a,Place::Chest(0,xyz(right),0),1);
    a.drop_key();assert_eq!(a.held_stack().unwrap().count,31);let before=witness(&a).unwrap();assert_eq!(before.total(),65);assert_eq!(before.len(),4);
    if creative{a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Creative);assert_eq!(witness(&a).unwrap(),before);}
    let _session=if creative{begin_session_mode(&a,true,false)}else{begin_session(&a)}.unwrap();let farm=a.world.farm_archive().to_vec();
    // Temporary real UI stock: actual save must not close/settle or
    // mutate the prior legacy file/FARM anchor.
    a.open_chest(left);let(l,_)=a.chest_layout_for(true);ui(&mut a,l.chest[27],false);
    assert!(a.cursor_stack.is_some_and(egg));refuse_save(&mut a,&path,&initial,&meta,false);
    assert_eq!(a.world.farm_archive(),farm.as_slice());assert!(a.cursor_stack.is_some_and(egg));
    ui(&mut a,l.chest[27],false);a.close_ui();assert_eq!(witness(&a).unwrap(),before);
    refused_click(&mut a); // before pre-click cold, no observation/claim
    save_title(&mut a);assert_eq!(witness(&a).unwrap(),before);verify(&a,"zero",0,65,false);
    let backups=std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok)
        .filter(|e|e.path()!=path&&e.file_type().is_ok_and(|t|t.is_file())&&std::fs::read(e.path()).is_ok_and(|b|b==initial)).count();
    assert_eq!(backups,1);
    detach(&a);drop(ticket);drop(a);
    let foreign=cold_open(false);drop(foreign);
    let foreign_path=root.join("foreign-finalized-copy.dvxl");let raw=state().unwrap().prior;
    std::fs::write(&foreign_path,&raw).unwrap();let mut wrong=Box::new(App::build(AudioEngine::silent_for_test));wrong.init_shell();
    menu(&mut wrong,shell::title_buttons(16./9.,true),ButtonId::Play);assert!(!wrong.shell_key(KeyCode::Enter));assert_eq!(wrong.screen,ShellScreen::Loading);
    let mut s=state().unwrap();s.permit=Some(identity(&wrong));replace(s);
    assert!(wrong.load_save_from(&foreign_path).is_err());assert!(wrong.current_world.is_none());no_stock(&wrong);assert_eq!(std::fs::read(&foreign_path).unwrap(),raw);
    let mut s=state().unwrap();s.permit=None;replace(s);std::fs::remove_file(&foreign_path).unwrap();drop(wrong);
    let mut a=cold_open(true);assert_eq!(witness(&a).unwrap(),before);assert!(state().unwrap().ready);
    if creative{
        assert_eq!(a.survival.mode,GameMode::Creative);
        // Real wrong-mode input and SaveAndTitle must leave old bytes and stock intact.
        // Actual valid source ray and observation remain pending on a wrong mode.
        let site=IVec3::new(a.player.pos.block_pos().x,219,a.player.pos.block_pos().z);
        aim_site(&mut a,site,crate::block::STONE);
        let input=B4cObservation::explicit(0.25,0.75,0.125,0.03125);observation(&a,Some(input));
        a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
        let wrong=state().unwrap().prior;let wrong_meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
        refused_click(&mut a);refuse_save(&mut a,&path,&wrong,&wrong_meta,true);
        a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Creative);assert_eq!(witness(&a).unwrap(),before);
        assert_eq!(state().unwrap().observation,Some(input));observation(&a,None);
    }
    let slot=select_slot(&a,31);a.select_hotbar(slot);
    let hp=add_non_egg_hopper(&mut a);check_hopper(&a,hp);
    let at=IVec3::new(a.player.pos.block_pos().x,219,a.player.pos.block_pos().z);aim_site(&mut a,at,crate::block::STONE);
    refused_click(&mut a); // valid ray, missing explicit observation
    let invalid=B4cObservation::explicit(0.25,0.75,1.,0.03125);observation(&a,Some(invalid));refused_click(&mut a);
    let good=B4cObservation::explicit(0.25,0.75,0.125,0.03125);
    // Explicit test operator withdraws the malformed observation; the
    // rejected actual click never consumed it.
    observation(&a,Some(good));
    aim_site(&mut a,at,crate::block::STONE_SLAB_BOTTOM);refused_click(&mut a);
    aim_site(&mut a,at,crate::block::STONE);
    let occupied=Mob::new(MobKind::Cow,Vec3::new(at.x as f32+0.5,220.,at.z as f32+0.5),333);
    a.mobs.push(occupied);refused_click(&mut a);assert_eq!(a.mobs.pop().unwrap().id,333);
    a.world.set_block_quiet(at+IVec3::new(0,2,0),crate::block::STONE);refused_click(&mut a);aim_site(&mut a,at,crate::block::STONE);
    let moved=path.with_extension("b4c-temporary");std::fs::rename(&path,&moved).unwrap();refused_click(&mut a);std::fs::rename(&moved,&path).unwrap();
    let real=a.survival.inventory.slots[slot].replace(ItemStack::new(&a.items,spawn_egg::PIG,31)).unwrap();refused_click(&mut a);a.survival.inventory.slots[slot]=Some(real);
    assert!(a.eco.is_none());a.eco=Some(crate::ecossistema::ClienteEco::novo(a.base_seed,None));refused_click(&mut a);drop(a.eco.take());
    // Physical Cow from actual chest routed through an unsupported
    // aggregate only in this explicit negative, recovered exactly.
    let old=a.chests.get_mut(&right).unwrap().slots[0].take().unwrap();
    let dp=left+IVec3::new(0,0,-2);a.world.set_block_quiet(dp,crate::block::STORAGE_DRIVE);a.tech.ensure_digital_device(dp,crate::block::STORAGE_DRIVE);
    let drive=a.tech.digital.drives.get_mut(&dp).unwrap();assert!(drive.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));assert_eq!(drive.cells[0].insert(old.item,u32::from(old.count)),0);
    refused_click(&mut a);let current=state().unwrap().prior;let current_meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    refuse_save(&mut a,&path,&current,&current_meta,false);
    let returned=a.tech.digital.remove_block(dp,&a.items);assert!(returned.iter().any(|s|*s==old));a.world.set_block_quiet(dp,crate::block::AIR);
    a.chests.get_mut(&right).unwrap().slots[0]=Some(*returned.iter().find(|s|**s==old).unwrap());
    assert_eq!(witness(&a).unwrap(),before);
    // Foreign actual App click with the same existing physical stack
    // temporarily moved, never a raw new grant or persisted stock.
    let real=a.survival.inventory.slots[slot].take().unwrap();let mut other=Box::new(App::build(AudioEngine::silent_for_test));
    let os=other.survival.inventory.selected;let old=other.survival.inventory.slots[os].replace(real);
    let other_count=other.mobs.len();other.use_right(true);assert_eq!(other.survival.inventory.slots[os],Some(real));assert_eq!(other.mobs.len(),other_count);
    a.survival.inventory.slots[slot]=other.survival.inventory.slots[os].take();other.survival.inventory.slots[os]=old;drop(other);
    assert_eq!(witness(&a).unwrap(),before);assert_eq!(state().unwrap().observation,Some(good));
    let old_bytes=state().unwrap().prior;let old_farm=a.world.farm_archive().to_vec();let counter=a.survival.use_counter;let old_count=a.mobs.len();
    let old_inventory=a.survival.inventory.clone();
    a.use_right(true);
    let s=state().unwrap();assert!(!s.ready&&s.observation.is_none());assert_eq!(s.witness.total(),after_total);assert_eq!(witness(&a).unwrap(),s.witness);
    assert_eq!(a.survival.inventory.held().unwrap().count,after_slot);assert_eq!(a.mobs.len(),old_count+1);assert_eq!(a.survival.use_counter,counter);
    if creative{assert_eq!(a.survival.inventory,old_inventory);assert_eq!(s.witness,before);}
    let body=*a.mobs.last().unwrap();let stamp=body.normal_cow_marker().unwrap();let traits=body.normal_cow_finalized_traits().unwrap();
    assert_eq!(stamp.instance.raw(),INSTANCE);assert_eq!(stamp.token,1);assert_eq!(traits.modifier_bits(),(0.11485000000000001f64*0.625).to_bits());
    assert!(traits.left_handed()&&!body.egg_spawned()&&!body.is_juvenile());assert_eq!(body.yaw.to_bits(),std::f32::consts::FRAC_PI_2.to_bits());
    assert_eq!(a.world.farm_archive(),old_farm.as_slice());assert_eq!(std::fs::read(&path).unwrap(),old_bytes);
    refused_click(&mut a); // held + second initial click cannot regrant
    // Actual native body update, not a simulated death or source RNG.
    let result=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,true,1.,0.05);
    assert!(!result.deaths.iter().any(|d|d.id==body.id));
    let live=a.mobs.iter().find(|m|m.id==body.id).unwrap();assert!(live.health>0.);assert_eq!(live.normal_cow_marker(),Some(stamp));assert_eq!(live.normal_cow_finalized_traits(),Some(traits));
    let actual_aabb=live.aabb();let actual_row=rows(&a.mobs,a.farm_clock).into_iter().find(|r|r.id==body.id).unwrap();
    save_title(&mut a);verify(&a,"marked",1,after_total,true);detach(&a);drop(a);
    let mut a=cold_open(true);check_hopper(&a,hp);
    let live=a.mobs.iter().find(|m|m.id==body.id).unwrap();assert_eq!(live.normal_cow_marker(),Some(stamp));assert_eq!(live.normal_cow_finalized_traits(),Some(traits));
    assert_eq!(rows(&a.mobs,a.farm_clock).into_iter().find(|r|r.id==body.id).unwrap(),actual_row);assert_eq!(live.aabb(),actual_aabb);
    let slot=select_slot(&a,after_slot);a.select_hotbar(slot);refused_click(&mut a);
    let kept=witness(&a).unwrap();if !creative{a.toggle_mode();}assert!(a.survival.mode.is_creative());a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_ne!(a.creative_tab,CreativeTab::SpawnEggs);
    catalog_tab(&mut a,CreativeTab::Search);assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if *id==spawn_egg::COW)));a.close_ui();if !creative{a.toggle_mode();}assert_eq!(witness(&a).unwrap(),kept);
    // Missing actual owner negative: temporary removal, restored before
    // any successful save. This is not a death/retirement simulation.
    let i=a.mobs.iter().position(|m|m.id==body.id).unwrap();let saved_body=a.mobs.remove(i);let current=state().unwrap().prior;
    let current_meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    refuse_save(&mut a,&path,&current,&current_meta,false);a.mobs.insert(i,saved_body);
    let result=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,true,1.,0.05);
    assert!(!result.deaths.iter().any(|d|d.id==body.id));
    save_title(&mut a);verify(&a,"marked-update",1,after_total,true);detach(&a);drop(a);
    let mut a=cold_open(true);check_hopper(&a,hp);assert_eq!(witness(&a).unwrap().total(),after_total);
    assert_eq!(a.mobs.iter().filter(|m|m.normal_cow_marker()==Some(stamp)).count(),1);
    if creative{
        assert_eq!(a.survival.mode,GameMode::Creative);assert_eq!(witness(&a).unwrap(),before);
        assert_eq!(a.survival.inventory,old_inventory);
        refused_click(&mut a);
        println!("NORMAL_EGG_CREATIVE_APP_OK actual_catalog65_four_owners=1 actual_ordinary_App_right_click=1 stock65_to65_held31_to31_full_inventory_exact=1 one_native_body_token1=1 explicit_observation_only=1 native_update2=1 cold_zero1_live2=1 no_duplicate_no_regrant=1 wrong_mode_click_save_refused=1 stale_foreign_slab_occupied_eco_aggregate_refused=1 no_RNG_or_default_activation=1");
        return;
    }
    println!("NORMAL_EGG_B4C_ACTUAL_OK ordinary_create_acquire65_four_holders=1 pre_click_save_cold_zero=1 actual_initial_ray_append_debit31_to30_token1=1 explicit_one_shot_observations=1 raw_traits_native_update2=1 actual_save_title_cold64_claim1=2 no_regrant_no_duplicate=1 no_source_rng_AI_base_or_default=1");
    println!("NORMAL_EGG_B4C_REFUSALS_OK before_cold_missing_invalid_slab_occupied_blocked_stale_foreign_unsupported_eco_aggregate_temp=1 zero_live_side_effects=1 observation_retained_until_success=1 missing_body_save_refused=1 no_death_or_retirement_claim=1 prior_bytes_anchor_untouched=1");
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if std::env::var_os("TC_NORMAL_EGG_H2_ROOT").is_some(){h2_actual(a,body.id,hp);return;}
    #[cfg(feature="qa-normal-egg-hopper-ownership")]
    if std::env::var_os("TC_NORMAL_EGG_H1_ROOT").is_some(){h1_actual(a,body.id,hp);return;}
    #[cfg(feature="qa-normal-egg-finalized-retirement")]
    if std::env::var_os("TC_NORMAL_EGG_B4D_ROOT").is_some(){b4d_actual(a,body.id,hp);}

}

#[cfg(feature="qa-normal-egg-finalized-retirement")]
pub(in crate::render) struct RetirementEvent{
    previous:Owner,next:origin::Authority,old:FarmRecord,epoch:u64,
    drops:usize,orbs:usize,
}
#[cfg(feature="qa-normal-egg-finalized-retirement")]
impl App{
    pub(in crate::render) fn b4d_melee_preflight(&self,index:usize)->bool{
        let Some(m)=self.mobs.get(index)else{return false};
        if m.normal_cow_finalized_traits().is_none(){return true}
        let Some(s)=state()else{return false};
        if s.creative||!s.melee_permit||s.app!=Some(identity(self))||retired(&s)||s.ready||s.observation.is_some()||self.screen!=ShellScreen::Playing
            ||!world_ok(self)||!closed(self)||!path_matches(self,&s)||!anchor_matches(self,&s)||attempt().is_some()
            ||self.held_stack().is_some()||self.survival.inventory.held().is_some()||witness(self).ok().as_ref()!=Some(&s.witness)
            ||s.witness.total()!=64||s.witness.len()!=4{return false}
        #[cfg(feature="qa-creeper-farm-terminal")]
        if self.creeper_tick_probe.is_some(){return false}
        let Some(old)=bound(&s)else{return false};
        if old.id!=m.id||m.health<=0.||!m.health.is_finite(){return false}
        let Ok(_scope)=finalized::begin_finalized_scope(INSTANCE)else{return false};
        let Ok(b)=body_checkpoint(self,&s)else{return false};
        b.highwater==1&&b.live.len()==1&&b.issued.len()==1&&b.live[0].key==origin::Key::Mob(m.id)
            &&b.live[0].token==1&&s.committed.as_ref().is_some_and(|c|c.body==b)
    }
    pub(in crate::render) fn b4d_native_died(&self,index:usize)->Result<Option<RetirementEvent>,String>{
        let Some(m)=self.mobs.get(index)else{return Err("missing native lethal index".into())};
        if m.normal_cow_finalized_traits().is_none(){return Ok(None)}
        let s=state().ok_or("missing exact private lethal owner")?;
        if s.creative||!s.melee_permit||s.app!=Some(identity(self))||retired(&s)||!path_matches(self,&s)||!anchor_matches(self,&s)
            ||witness(self)?!=s.witness||self.held_stack().is_some(){return Err("stale native lethal owner".into())}
        let old=*bound(&s).ok_or("missing prior marked row")?;
        let _scope=finalized::begin_finalized_scope(INSTANCE).map_err(error)?;
        let next=self.b4d_retire_receipt(INSTANCE,s.epoch,&s.authority,&old,index)?;
        let epoch=s.epoch.checked_add(1).ok_or("epoch overflow")?;
        Ok(Some(RetirementEvent{previous:s,next,old,epoch,drops:self.drops.len(),orbs:self.orbs.len()}))
    }
    pub(in crate::render) fn b4d_finish_native_died(&mut self,event:Result<Option<RetirementEvent>,String>){
        let result:Result<(),String>=(||{
            let Some(e)=event? else{return Ok(())};
            let mut s=state().ok_or("private death owner lost")?;
            if s.app!=Some(identity(self))||s.epoch!=e.previous.epoch||s.authority!=e.previous.authority||s.witness!=e.previous.witness
                ||!path_matches(self,&s)||!anchor_matches(self,&s)||!world_ok(self)||witness(self)?!=s.witness
                ||self.drops.len()<e.drops||self.orbs.len()<e.orbs||self.drops[e.drops..].iter().any(|d|egg(d.stack))
                ||self.mobs.iter().any(|m|m.id==e.old.id){return Err("native terminal mismatch".into())}
            let _scope=finalized::begin_finalized_scope(INSTANCE).map_err(error)?;
            self.b4d_body_checkpoint(INSTANCE,e.epoch,&e.next,false,&e.old)?;
            s.authority=e.next;s.epoch=e.epoch;s.retired=Some(e.old);s.melee_permit=false;replace(s);Ok(())
        })();
        if let Err(reason)=result{
            if let Some(mut s)=state(){s.app=None;s.permit=None;s.ready=false;s.observation=None;s.melee_permit=false;replace(s);}
            self.goto(ShellScreen::Error);self.error_message=format!("Private native retirement: {reason}; reopen prior checkpoint");
        }
    }
}

#[cfg(feature="qa-normal-egg-finalized-retirement")]
fn b4d_actual(mut a:Box<App>,id:u64,hp:IVec3){
    let s=state().unwrap();let old=s.committed.as_ref().unwrap().clone();assert_eq!(old.body.highwater,1);assert_eq!(old.body.live.len(),1);
    let m=*a.mobs.iter().find(|m|m.id==id).unwrap();let def=m.def();
    assert!(a.survival.mode==GameMode::Survival&&!a.survival.is_dead());
    let empty=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();a.select_hotbar(empty);
    assert!(a.held_stack().is_none());assert_eq!(a.attack_cooldown,0.);
    // Actual authored test ray from 2 blocks away; native AABB/LOS,
    // no health, knockback, cooldown, lethal flag or damage injection.
    let target=m.pos+Vec3::new(0.,def.height*0.5,0.);
    a.player.pos=m.pos+Vec3::new(0.,0.,2.);
    let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
    let (i,dist)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),3.8).unwrap();
    assert_eq!(a.mobs[i].id,id);assert!(raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).is_none_or(|h|h.distance>=dist));
    a.grabbed=true;a.mouse_left=true;
    let stock=witness(&a).unwrap();let drops=a.drops.len();let orbs=a.orbs.len();
    // No permit and stale path with permit exercise the actual held-left route.
    a.break_tick(0.05);assert_eq!(a.mobs[i].health,m.health);assert_eq!(a.attack_cooldown,0.);assert_eq!(a.drops.len(),drops);assert_eq!(a.orbs.len(),orbs);
    let mut s=state().unwrap();s.melee_permit=true;replace(s);
    let path=state().unwrap().path;let moved=path.with_extension("b4d-temporary");std::fs::rename(&path,&moved).unwrap();
    a.break_tick(0.05);std::fs::rename(&moved,&path).unwrap();
    assert_eq!(a.mobs[i].health,m.health);assert_eq!(a.attack_cooldown,0.);assert_eq!(witness(&a).unwrap(),stock);
    assert_eq!(state().unwrap().committed.as_ref().unwrap().body,old.body);
    let mut reductions=0;let mut cooldown_wait=0;let mut prior_health=m.health;
    for _ in 0..256{
        a.break_tick(0.05);assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        if let Some(b)=a.mobs.iter().find(|b|b.id==id){
            assert!(b.health>0.&&b.health<=prior_health);
            if b.health<prior_health{reductions+=1;assert!(a.attack_cooldown>0.);prior_health=b.health;}
            else{cooldown_wait+=1;}
            assert_eq!(a.drops.len(),drops);assert_eq!(a.orbs.len(),orbs);
        }else{break;}
    }
    a.mouse_left=false;a.grabbed=false;
    assert!(reductions>=1&&cooldown_wait>=1);
    assert!(!a.mobs.iter().any(|m|m.id==id));
    let s=state().unwrap();assert!(retired(&s));assert!(!s.melee_permit);assert_eq!(witness(&a).unwrap(),stock);assert_eq!(s.witness,stock);
    assert_eq!(a.world.farm_archive(),old.anchor.as_slice());assert_eq!(std::fs::read(&path).unwrap(),old.bytes);
    assert!(crate::vanilla_data::global().is_none(),"fallback fixture unexpectedly imported data");
    let loot:Vec<_>=a.drops[drops..].iter().map(|d|d.stack).collect();
    assert!(loot.iter().all(|s|!egg(*s)&&[Some(def.drop),def.extra_drop].into_iter().flatten().any(|(i,_,_)|i==s.item)));
    for (item,min,max) in [Some(def.drop),def.extra_drop].into_iter().flatten(){
        let count:u32=loot.iter().filter(|s|s.item==item).map(|s|u32::from(s.count)).sum();
        assert!((u32::from(min)..=u32::from(max)).contains(&count));
    }
    let xp:u32=a.orbs[orbs..].iter().map(|o|o.amount).sum();assert!((def.xp.0..=def.xp.1).contains(&xp));
    let drop_count=a.drops.len();let orb_count=a.orbs.len();
    // Native right click cannot revive/regrant; a failed save retains
    // the marked file even after actual outcome. Restore exact stock.
    let slot=select_slot(&a,30);a.select_hotbar(slot);refused_click(&mut a);
    a.open_ui(2,2);let l=a.personal_inventory_layout();ui(&mut a,l.inventory[slot],false);
    let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    refuse_save(&mut a,&path,&old.bytes,&meta,false);assert_eq!(a.world.farm_archive(),old.anchor.as_slice());assert!(a.cursor_stack.is_some_and(egg));
    ui(&mut a,l.inventory[slot],false);a.close_ui();assert_eq!(witness(&a).unwrap(),stock);
    assert_eq!(a.drops.len(),drop_count);assert_eq!(a.orbs.len(),orb_count);
    save_title(&mut a);
    let c=state().unwrap().committed.unwrap();
    assert_eq!(c.body.highwater,1);assert!(c.body.live.is_empty()&&c.body.issued.is_empty());assert_eq!(c.witness,stock);
    assert!(!c.rows.iter().any(|r|r.id==id));assert_eq!(a.world.farm_archive(),c.anchor.as_slice());
    assert_eq!(witness(&a).unwrap(),stock);
    {
        let _scope=finalized::begin_finalized_scope(INSTANCE).unwrap();
        assert!(finalized::app_read(&c.bytes,INSTANCE).is_err());
        let decoded=finalized::app_read_mode(&c.bytes,INSTANCE,true).unwrap();
        assert!(same_checkpoint(&decoded,&c));
        let bare=finalized::app_retired_strip(&c.bytes,INSTANCE).unwrap();
        let forged=finalized::app_forged_old_mode(&c.bytes,INSTANCE,true).unwrap();
        assert!(save::game_from_bytes(&bare).is_err());assert!(save::game_from_bytes(&forged).is_err());
        export("app-outer-retired.dvxl",&c.bytes);export("app-stripped-retired.dvxl",&bare);export("app-forged-old-retired.dvxl",&forged);
    }
    assert!(save::game_from_bytes(&c.bytes).is_err());
    detach(&a);drop(a);
    let foreign=cold_open(false);drop(foreign);
    let mut a=cold_open(true);check_hopper(&a,hp);assert_eq!(witness(&a).unwrap(),stock);
    assert!(!a.mobs.iter().any(|m|m.id==id||m.normal_cow_finalized_traits().is_some()));
    assert_eq!(a.drops.len(),drop_count);assert_eq!(a.orbs.len(),orb_count);
    assert_eq!(a.drops[drops..].iter().map(|d|d.stack).collect::<Vec<_>>(),loot);
    assert_eq!(a.orbs[orbs..].iter().map(|o|o.amount).sum::<u32>(),xp);
    let slot=select_slot(&a,30);a.select_hotbar(slot);refused_click(&mut a);
    assert_eq!(a.drops.len(),drop_count);assert_eq!(a.orbs.len(),orb_count);
    save_title(&mut a);let c2=state().unwrap().committed.unwrap();assert_eq!(c2.body,c.body);assert_eq!(c2.witness,stock);
    detach(&a);drop(a);let a=cold_open(true);assert!(!a.mobs.iter().any(|m|m.id==id));assert_eq!(a.drops.len(),drop_count);assert_eq!(a.orbs.len(),orb_count);assert_eq!(witness(&a).unwrap(),stock);
    println!("NORMAL_EGG_B4D_ACTUAL_OK actual_held_left_survival_no_health_injection=1 native_nonlethal={reductions} cooldown_wait={cooldown_wait} native_terminal_loot_once={} xp={xp} retired_highwater1_live0_stock64_cold2=1 no_regrant_or_other_death_mode=1",loot.len());
    println!("NORMAL_EGG_B4D_REFUSALS_OK no_permit_stale_hit_no_effect=1 failed_retired_save_keeps_marked_bytes=1 old_live_only_app_refuses_retired=1 foreign_cold_refused=1 no_missing_body_inference=1");
}

#[cfg(feature="qa-normal-egg-hopper-ownership")]
type H1Witness=(std::collections::BTreeMap<Place,ItemStack>,std::collections::BTreeMap<Place,[u32;8]>);
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_snapshot(a:&App)->H1Witness{
    let r=h1_inspect_app(a);assert_eq!(r.total(),64);
    assert!(r.aggregate.is_empty()&&r.references.is_empty());
    r.frozen().unwrap_or_else(|e|panic!("H1 detached native owner {e:?} {:?}",r.blockers))
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_step(a:&App,previous:&mut H1Witness,from:Place,to:Place,stock:ItemStack){
    let mut expected=previous.clone();
    assert_eq!(expected.0.remove(&from),Some(stock));
    assert!(expected.0.insert(to,stock).is_none());
    let actual=h1_snapshot(a);assert_eq!(actual,expected);*previous=actual;
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_cursor(a:&App,one:ItemStack){
    let r=h1_inspect_app(a);assert_eq!(a.cursor_stack,Some(one));assert_eq!(r.rows.get(&Place::Cursor),Some(&one));
    assert_eq!(r.total(),64);assert!(r.blockers.contains(&(Place::Cursor,Why::Temporary)));assert!(r.frozen().is_err());
    assert!(r.aggregate.is_empty()&&r.references.is_empty());
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_chest_move(a:&mut App,pos:IVec3,physical:u8,inv:usize,to_inventory:bool,one:ItemStack){
    let view=world_chest_view(&a.world,pos).unwrap();
    let i=(0..view.len()).find(|&i|view.locate(i)==Some((pos,physical as usize))).expect("exact physical chest slot");
    a.open_chest(pos);let(l,_)=a.chest_layout_for(view.len()>27);
    if to_inventory{ui(a,l.chest[i],false);h1_cursor(a,one);ui(a,l.inventory[inv],false);}
    else{ui(a,l.inventory[inv],false);h1_cursor(a,one);ui(a,l.chest[i],false);}
    assert!(a.cursor_stack.is_none());a.close_ui();
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_open_hopper(a:&mut App,p:IVec3,empty:usize){
    a.select_hotbar(empty);assert!(a.held_stack().is_none());a.grabbed=true;
    a.player.pos=Vec3::new(p.x as f32-1.5,p.y as f32-1.,p.z as f32+0.5);
    let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.8,p.z as f32+0.5)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,p);
    a.use_right(true);assert_eq!(a.hopper_qa_open,Some(p));assert!(a.ui_open);
    assert_eq!(a.hopper_qa_layout().chest_len,5);
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_hopper_move(a:&mut App,p:IVec3,slot:usize,inv:usize,empty:usize,one:ItemStack){
    h1_open_hopper(a,p,empty);let l=a.hopper_qa_layout();
    ui(a,l.inventory[inv],false);h1_cursor(a,one);ui(a,l.chest[slot],false);
    assert!(a.cursor_stack.is_none());a.close_ui();
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_tick(a:&mut App,chunks:usize){
    // Exact existing App native hopper tick entry. No claim that this
    // isolated call measures full App frame cadence or Java timing.
    a.tick_common_composters();assert_eq!(a.world.chunk_count(),chunks);
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_actual(mut a:Box<App>,body_id:u64,hp:IVec3){
    use crate::{block::{AIR,CHEST,HOPPER,LEVER_OFF,LEVER_ON,STONE},item::{ITEM_STONE,ITEM_SEEDS,ITEM_COAL,ITEM_BONE_MEAL}};
    let owner=state().unwrap();let before_body=owner.committed.as_ref().unwrap().body.clone();
    assert_eq!(before_body.highwater,1);assert_eq!(before_body.live.len(),1);assert_eq!(owner.witness.total(),64);
    assert!(path_matches(&a,&owner)&&anchor_matches(&a,&owner));let original=h1_snapshot(&a);
    assert_eq!(inspect_app(&a).frozen().unwrap(),original);
    let one=ItemStack::new(&a.items,spawn_egg::COW,1);
    let (old_place,old_pos,old_slot)=original.0.iter().find_map(|(&k,&s)|match k{
        Place::Chest(d,[x,y,z],i) if d==0&&s==one=>Some((k,IVec3::new(x,y,z),i)),_=>None
    }).expect("existing single physical chest Cow");
    let mut expected=original.clone();let d=a.world.dimension.id();
    let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();
    let empty=a.survival.inventory.slots[..9].iter().enumerate().find(|(i,s)|*i!=free&&s.is_none()).unwrap().0;
    let inv=Place::Main(free as u16);
    h1_chest_move(&mut a,old_pos,old_slot,free,true,one);h1_step(&a,&mut expected,old_place,inv,one);
    let start=a.player.pos.block_pos();
    let near=|p:IVec3,q:IVec3|p.x.abs_diff(q.x)<=4&&p.z.abs_diff(q.z)<=4;
    let cow_pos=a.mobs.iter().find(|m|m.id==body_id).unwrap().pos.block_pos();
    let p=[(10,8),(8,10),(-10,8),(10,-8),(-10,-8),(8,-10)].into_iter()
        .map(|(x,z)|IVec3::new(start.x+x,219,start.z+z)).find(|&p|{
            !near(p,hp)&&!near(p,old_pos)&&!near(p,cow_pos)
                &&a.drops.iter().filter(|d|egg(d.stack)).all(|d|!near(p,d.pos.block_pos()))
                &&(p.x-3..=p.x+1).all(|x|(p.z-1..=p.z+1).all(|z|{
                    let q=IVec3::new(x,219,z);a.world.is_resident(q)&&a.streamer.is_active(ChunkPos::from_world(x,z))
                }))
        }).expect("resident active isolated hopper fixture, no chunk load");
    let src=p+IVec3::new(0,1,0);let sink=p+IVec3::new(0,-1,0);let lever=p+IVec3::new(0,0,1);
    assert_ne!(p,hp);
    for x in p.x-3..=p.x+1{for z in p.z-1..=p.z+1{for y in 218..=222{
        let q=IVec3::new(x,y,z);assert!(a.world.is_resident(q)&&a.streamer.is_active(ChunkPos::from_world(q.x,q.z)));
        a.world.set_block_quiet(q,AIR);
    }}}
    // Fixture block geometry only. All Cow stock travels via actual
    // UI/native transfer, never a raw grant or slot setter.
    a.world.set_block_quiet(p,HOPPER);a.world.set_block_quiet(src,CHEST);a.world.set_block_quiet(sink,CHEST);
    a.world.set_block_quiet(lever,LEVER_ON);
    for q in [src,sink]{a.open_chest(q);assert!(a.ui_open);a.close_ui();assert!(a.chests[&q].is_empty());}
    h1_open_hopper(&mut a,p,empty);a.close_ui();assert!(a.tech.kinetic.nodes[&p].common_hopper_valid(&a.items));
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    assert!(crate::redstone::power_at(&a.world,p)>0);
    let chunks=a.world.chunk_count();let old_hp=a.tech.kinetic.nodes[&hp].common_hopper_slots().unwrap();
    let hp_active=a.streamer.is_active(ChunkPos::from_world(hp.x,hp.z));let hp_clock=if hp_active{0}else{a.tech.kinetic.nodes[&hp].hopper_cooldown};
    let path=owner.path.clone();let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    let sink_place=Place::Chest(d,xyz(sink),0);let src_place=Place::Chest(d,xyz(src),0);
    for slot in 0..5{
        a.world.set_block_quiet(lever,LEVER_ON);assert!(crate::redstone::power_at(&a.world,p)>0);
        let dest=Place::Hopper(d,xyz(p),slot as u8);
        h1_hopper_move(&mut a,p,slot,free,empty,one);h1_step(&a,&mut expected,inv,dest,one);
        let slots=a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap();
        assert_eq!(slots[slot],Some(one));assert_eq!(slots.into_iter().flatten().count(),1);
        // Old codec refusal before any save or mirror mutation, for
        // each real slot including tail-only (legacy survey misses it).
        let before=h1_snapshot(&a);refuse_save(&mut a,&path,&owner.prior,&meta,false);
        assert_eq!(h1_snapshot(&a),before);assert_eq!(a.world.farm_archive(),owner.committed.as_ref().unwrap().anchor.as_slice());
        h1_tick(&mut a,chunks);assert_eq!(h1_snapshot(&a),expected);
        assert!(a.chests[&sink].is_empty());assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,0);
        a.world.set_block_quiet(lever,LEVER_OFF);assert_eq!(crate::redstone::power_at(&a.world,p),0);
        h1_tick(&mut a,chunks);h1_step(&a,&mut expected,dest,sink_place,one);
        assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap(),[None;5]);
        assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
        for left in (0..8).rev(){h1_tick(&mut a,chunks);assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,left);assert_eq!(h1_snapshot(&a),expected);}
        h1_chest_move(&mut a,sink,0,free,true,one);h1_step(&a,&mut expected,sink_place,inv,one);
    }
    // Authored non-egg blockers only; native pull is forced into tail4
    // and full output chest cannot admit any of the earlier slots.
    let blockers=[Some(ItemStack::new(&a.items,ITEM_STONE,1)),Some(ItemStack::new(&a.items,ITEM_SEEDS,1)),
        Some(ItemStack::new(&a.items,ITEM_COAL,1)),Some(ItemStack::new(&a.items,ITEM_BONE_MEAL,1)),None];
    assert!(a.tech.kinetic.nodes.get_mut(&p).unwrap().replace_common_hopper_slots(blockers,&a.items));
    assert!(a.chests[&sink].is_empty());a.chests.get_mut(&sink).unwrap().slots=[Some(ItemStack::new(&a.items,ITEM_STONE,64));27];
    h1_chest_move(&mut a,src,0,free,false,one);h1_step(&a,&mut expected,inv,src_place,one);
    a.world.set_block_quiet(lever,LEVER_ON);assert!(crate::redstone::power_at(&a.world,p)>0);
    h1_tick(&mut a,chunks);assert_eq!(h1_snapshot(&a),expected);
    a.world.set_block_quiet(lever,LEVER_OFF);assert_eq!(crate::redstone::power_at(&a.world,p),0);
    let tail=Place::Hopper(d,xyz(p),4);h1_tick(&mut a,chunks);h1_step(&a,&mut expected,src_place,tail,one);
    let mut exact=blockers;exact[4]=Some(one);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some(exact));
    assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);assert!(a.chests[&src].is_empty());
    // Invalid active physical block cannot certify a native tail; no raw
    // Cow move or count loss, restore fixture block before any tick.
    a.world.set_block_quiet(p,STONE);let invalid=h1_inspect_app(&a);assert_eq!(invalid.total(),64);assert!(invalid.frozen().is_err());
    a.world.set_block_quiet(p,HOPPER);assert_eq!(h1_snapshot(&a),expected);
    let before=h1_snapshot(&a);refuse_save(&mut a,&path,&owner.prior,&meta,false);assert_eq!(h1_snapshot(&a),before);
    for left in (0..8).rev(){h1_tick(&mut a,chunks);assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,left);assert_eq!(h1_snapshot(&a),expected);}
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some(exact));
    // Remove only the four non-Cow blockers through the genuine five
    // slot UI, then prove full destination still blocks the tail.
    h1_open_hopper(&mut a,p,empty);let l=a.hopper_qa_layout();
    a.keys.insert(KeyCode::ShiftLeft);for i in 0..4{ui(&mut a,l.chest[i],false);}a.keys.remove(&KeyCode::ShiftLeft);a.close_ui();
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None,None,None,None,Some(one)]));
    h1_tick(&mut a,chunks);assert_eq!(h1_snapshot(&a),expected);assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,0);
    assert_eq!(a.chests[&sink].slots,[Some(ItemStack::new(&a.items,ITEM_STONE,64));27]);
    // Free exactly one physical destination slot through actual UI.
    a.open_chest(sink);let(l,_)=a.chest_layout_for(false);
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,l.chest[0],false);a.keys.remove(&KeyCode::ShiftLeft);a.close_ui();
    assert!(a.chests[&sink].slots[0].is_none());
    h1_tick(&mut a,chunks);h1_step(&a,&mut expected,tail,sink_place,one);
    assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    // Shift-clicked authored non-egg stacks may occupy the former inv
    // slot. Pick a new exact free physical inventory locator if needed.
    let back=a.survival.inventory.slots.iter().position(Option::is_none).unwrap();let back_place=Place::Main(back as u16);
    h1_chest_move(&mut a,sink,0,back,true,one);h1_step(&a,&mut expected,sink_place,back_place,one);
    h1_chest_move(&mut a,old_pos,old_slot,back,false,one);h1_step(&a,&mut expected,back_place,old_place,one);
    assert_eq!(expected,original);assert_eq!(witness(&a).unwrap(),owner.witness);
    assert_eq!(state().unwrap().authority,owner.authority);assert_eq!(state().unwrap().committed.as_ref().unwrap().body,before_body);
    assert_eq!(a.tech.kinetic.nodes[&hp].common_hopper_slots(),Some(old_hp));assert_eq!(a.tech.kinetic.nodes[&hp].hopper_cooldown,hp_clock);
    let live=*a.mobs.iter().find(|m|m.id==body_id).unwrap();assert!(live.health>0.);
    let stamp=live.normal_cow_marker();let traits=live.normal_cow_finalized_traits();assert!(stamp.is_some()&&traits.is_some());
    assert_eq!(std::fs::read(&path).unwrap(),owner.prior);assert!(path_matches(&a,&owner)&&anchor_matches(&a,&owner));
    save_title(&mut a);verify(&a,"h1-returned",1,64,true);detach(&a);drop(a);
    let a=cold_open(true);assert_eq!(h1_snapshot(&a),original);assert_eq!(witness(&a).unwrap(),owner.witness);
    assert_eq!(a.mobs.iter().filter(|m|m.normal_cow_marker()==stamp&&m.normal_cow_finalized_traits()==traits).count(),1);
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
    assert_eq!(a.tech.kinetic.nodes[&hp].common_hopper_slots(),Some(old_hp));assert_eq!(a.tech.kinetic.nodes[&hp].hopper_cooldown,hp_clock);
    assert!(a.chests[&src].is_empty());assert!(a.chests[&sink].slots[0].is_none());
    println!("NORMAL_EGG_H1_ACTUAL_OK actual_ray_five_slot_ui_output5_tail4_pull=1 full_destination_power_lock_cooldown8_to0=1 slot0_once_native_tail4 exact_physical64=1 no_raw_cow_or_digital_aggregate=1 native_App_tick_no_chunk_load=1");
    println!("NORMAL_EGG_H1_REFUSALS_OK invalid_native_owner_refused=1 old_save_refuses_all5_and_tail_only=1 prior_file_farm_mirror_untouched=1 original_physical_rows_returned_actual_save_cold_body_traits=1 no_regrant=1 no_schema_or_full_update_claim=1");
}

#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_activate(a:&App){
    let mut s=state().unwrap();assert!(!s.creative&&!s.h2&&s.h2_receipts.is_empty());
    let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_H2_ROOT").expect("exact isolated H2 root")).canonicalize().unwrap();
    assert_eq!(root,s.root);assert_eq!(root,std::env::current_dir().unwrap().canonicalize().unwrap());
    assert!(std::env::var_os("TC_NORMAL_EGG_H1_ROOT").is_none()&&std::env::var_os("TC_NORMAL_EGG_B4D_ROOT").is_none());
    assert_eq!(s.app,Some(identity(a)));assert!(world_ok(a)&&closed(a)&&path_matches(a,&s)&&anchor_matches(a,&s));
    assert!(!s.ready&&s.observation.is_none()&&!retired(&s));
    let old=s.committed.as_ref().unwrap();assert_eq!(old.body.highwater,1);assert_eq!(old.body.live.len(),1);
    assert_eq!(old.witness.total(),64);
    let _scope=finalized::begin_hopper_scope(INSTANCE).unwrap();
    let loaded=finalized::app_read(&s.prior,INSTANCE).unwrap();let mut expected=old.clone();
    expected.h2_native=Some(h2_native(a).unwrap());assert!(same_checkpoint(&loaded,&expected));
    s.committed=Some(loaded);s.h2=true;replace(s);
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_place(p:Place)->B3bPlace{match p{
    Place::Main(i)=>B3bPlace::Main(i),Place::Chest(d,p,i)=>B3bPlace::Chest(d,p,i),Place::Hopper(d,p,i)=>B3bPlace::Hopper(d,p,i),
    _=>panic!("unsupported H2 transfer place"),}}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_move(a:&mut App,from:Place,to:Place,act:impl FnOnce(&mut App)){
    let mut s=state().unwrap();
    assert!(s.h2&&s.app==Some(identity(a))&&s.permit.is_none()&&!s.ready&&!retired(&s)&&s.observation.is_none()
        &&attempt().is_none()&&a.screen==ShellScreen::Playing&&closed(a)&&world_ok(a)&&path_matches(a,&s)&&anchor_matches(a,&s));
    let before=witness(a).unwrap();assert_eq!(before,s.witness);
    let native_before=h2_native(a).unwrap();
    let receipt=finalized::h2_receipt(&before,h2_place(from),h2_place(to),s.epoch,s.h2_receipts.len()).unwrap();
    let snap=s.committed.as_ref().unwrap().body.clone();
    let authority=s.authority.clone();
    act(a);
    let post=(||->Result<B3bWitness,String>{
        if !closed(a)||!world_ok(a)||!path_matches(a,&s)||!anchor_matches(a,&s)||a.screen!=ShellScreen::Playing||attempt().is_some(){return Err("H2 post-action owner mismatch".into())}
        let now=state().ok_or("H2 owner disappeared")?;
        if now.app!=s.app||now.prior!=s.prior||now.epoch!=s.epoch||now.authority!=authority||now.committed.as_ref().is_none_or(|c|c.body!=snap)
            ||now.h2_receipts!=s.h2_receipts||now.witness!=before{return Err("H2 transaction owner changed".into())}
        let after=witness(a)?;let native_after=h2_native(a)?;
        if &after!=receipt.after(){return Err("H2 actual physical transfer differs from predicted one-item receipt".into())}
        for (place,source) in [(from,true),(to,false)]{
            if let Place::Hopper(d,p,i)=place{
                let b=native_before.iter().find(|r|r.0==d&&r.1==p).ok_or("missing native source hopper")?;
                let q=native_after.iter().find(|r|r.0==d&&r.1==p).ok_or("missing native destination hopper")?;
                let one=Some(ItemStack::new(&a.items,spawn_egg::COW,1));
                if (source&&(b.3[i as usize]!=one||q.3[i as usize].is_some()))
                    ||(!source&&(b.3[i as usize].is_some()||q.3[i as usize]!=one))
                    ||(0..5).any(|j|j!=i as usize&&b.3[j]!=q.3[j]){return Err("H2 native slot/mirror differs".into())}
            }
        }
        Ok(after)
    })();
    match post{Ok(after)=>{s.witness=after;s.h2_receipts.push(receipt);replace(s);},
        Err(e)=>{s.app=None;s.permit=None;s.ready=false;replace(s);panic!("{e}")}}
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_cold(mut a:Box<App>,label:&str,body_id:u64)->Box<App>{
    let live=*a.mobs.iter().find(|m|m.id==body_id).unwrap();
    let mark=live.normal_cow_marker();let traits=live.normal_cow_finalized_traits();assert!(mark.is_some()&&traits.is_some());
    let native=h2_native(&a).unwrap();let stock=witness(&a).unwrap();
    save_title(&mut a);verify(&a,label,1,64,true);
    assert!(state().unwrap().h2_receipts.is_empty());detach(&a);drop(a);
    let a=cold_open(true);
    assert_eq!(witness(&a).unwrap(),stock);assert_eq!(h2_native(&a).unwrap(),native);
    assert_eq!(a.mobs.iter().filter(|m|m.id==body_id&&m.normal_cow_marker()==mark&&m.normal_cow_finalized_traits()==traits).count(),1);
    assert_eq!(a.mobs.iter().filter(|m|m.normal_cow_marker()==mark).count(),1);
    a
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_actual(mut a:Box<App>,body_id:u64,hp:IVec3){
    use crate::{block::{AIR,CHEST,HOPPER,LEVER_OFF,LEVER_ON,STONE},item::{ITEM_STONE,ITEM_SEEDS,ITEM_COAL,ITEM_BONE_MEAL}};
    h2_activate(&a);
    let owner=state().unwrap();let original=h1_snapshot(&a);let original_witness=witness(&a).unwrap();
    let one=ItemStack::new(&a.items,spawn_egg::COW,1);
    let (old_place,old_pos,old_slot)=original.0.iter().find_map(|(&k,&s)|match k{
        Place::Chest(d,[x,y,z],i) if d==0&&s==one=>Some((k,IVec3::new(x,y,z),i)),_=>None
    }).expect("existing singleton Cow chest");
    let d=a.world.dimension.id();let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();
    let empty=a.survival.inventory.slots[..9].iter().enumerate().find(|(i,s)|*i!=free&&s.is_none()).unwrap().0;
    let inv=Place::Main(free as u16);let start=a.player.pos.block_pos();
    let near=|p:IVec3,q:IVec3|p.x.abs_diff(q.x)<=4&&p.z.abs_diff(q.z)<=4;
    let cow_pos=a.mobs.iter().find(|m|m.id==body_id).unwrap().pos.block_pos();
    let p=[(10,8),(8,10),(-10,8),(10,-8),(-10,-8),(8,-10)].into_iter()
        .map(|(x,z)|IVec3::new(start.x+x,219,start.z+z)).find(|&p|{
            !near(p,hp)&&!near(p,old_pos)&&!near(p,cow_pos)
                &&a.drops.iter().filter(|d|egg(d.stack)).all(|d|!near(p,d.pos.block_pos()))
                &&(p.x-3..=p.x+1).all(|x|(p.z-1..=p.z+1).all(|z|{
                    let q=IVec3::new(x,219,z);a.world.is_resident(q)&&a.streamer.is_active(ChunkPos::from_world(x,z))
                }))
        }).expect("active resident fixture without chunk load");
    let src=p+IVec3::new(0,1,0);let sink=p+IVec3::new(0,-1,0);let lever=p+IVec3::new(0,0,1);
    for x in p.x-3..=p.x+1{for z in p.z-1..=p.z+1{for y in 218..=222{
        let q=IVec3::new(x,y,z);assert!(a.world.is_resident(q)&&a.streamer.is_active(ChunkPos::from_world(q.x,q.z)));a.world.set_block_quiet(q,AIR);
    }}}
    a.world.set_block_quiet(p,HOPPER);a.world.set_block_quiet(src,CHEST);a.world.set_block_quiet(sink,CHEST);a.world.set_block_quiet(lever,LEVER_ON);
    for q in [src,sink]{a.open_chest(q);a.close_ui();assert!(a.chests[&q].is_empty());}
    h1_open_hopper(&mut a,p,empty);a.close_ui();
    assert!(a.tech.kinetic.nodes[&p].common_hopper_valid(&a.items));assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    let mut chunks=a.world.chunk_count();let sink_place=Place::Chest(d,xyz(sink),0);let src_place=Place::Chest(d,xyz(src),0);
    // Actual split, not a fixed four-row assumption.
    let main=select_slot(&a,30);let main_place=Place::Main(main as u16);let h0=Place::Hopper(d,xyz(p),0);
    h2_move(&mut a,main_place,h0,|a|{
        h1_open_hopper(a,p,empty);let l=a.hopper_qa_layout();
        ui(a,l.inventory[main],false);assert_eq!(a.cursor_stack.unwrap().count,30);
        ui(a,l.chest[0],true);assert_eq!(a.cursor_stack.unwrap().count,29);
        ui(a,l.inventory[main],false);assert!(a.cursor_stack.is_none());a.close_ui();
    });
    assert_eq!(witness(&a).unwrap().len(),5);assert_eq!(a.survival.inventory.slots[main].unwrap().count,29);
    a=h2_cold(a,"h2-split",body_id);chunks=a.world.chunk_count();
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[0],Some(one));
    h2_move(&mut a,h0,main_place,|a|{
        h1_open_hopper(a,p,empty);let l=a.hopper_qa_layout();ui(a,l.chest[0],false);h1_cursor(a,one);
        ui(a,l.inventory[main],false);assert!(a.cursor_stack.is_none());a.close_ui();
    });
    assert_eq!(a.survival.inventory.slots[main].unwrap().count,30);assert_eq!(witness(&a).unwrap(),original_witness);
    a=h2_cold(a,"h2-merged",body_id);chunks=a.world.chunk_count();
    println!("NORMAL_EGG_H2_SPLIT_OK actual_UI_30_to_29_plus1=1 exact_rows4_5_4=1 cold_both=1");
    // Same physical singleton used one time per native slot, no raw egg grant.
    h2_move(&mut a,old_place,inv,|a|h1_chest_move(a,old_pos,old_slot,free,true,one));
    for slot in 0..5{
        a.world.set_block_quiet(lever,LEVER_ON);assert!(crate::redstone::power_at(&a.world,p)>0);
        let dest=Place::Hopper(d,xyz(p),slot as u8);
        h2_move(&mut a,inv,dest,|a|h1_hopper_move(a,p,slot,free,empty,one));
        let slots=a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap();assert_eq!(slots[slot],Some(one));assert_eq!(slots.into_iter().flatten().count(),1);
        if slot==0{
            let s=state().unwrap();let meta=std::fs::read(s.path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
            let mut bad=s.clone();bad.h2_receipts.clear();replace(bad);
            refuse_save(&mut a,&s.path,&s.prior,&meta,false);assert_eq!(a.world.farm_archive(),s.committed.as_ref().unwrap().anchor.as_slice());
            let mut bad=s.clone();bad.h2_receipts.push(bad.h2_receipts[0].clone());replace(bad);
            refuse_save(&mut a,&s.path,&s.prior,&meta,false);
            let mut bad=s.clone();assert_eq!(bad.h2_receipts.len(),2);bad.h2_receipts.reverse();replace(bad);
            refuse_save(&mut a,&s.path,&s.prior,&meta,false);
            assert!(finalized::h2_chain(&s.committed.as_ref().unwrap().witness,&s.witness,s.epoch+1,&s.h2_receipts).is_err());
            replace(s.clone());
            let tmp=s.path.with_extension("tmp");assert!(!tmp.exists());std::fs::write(&tmp,b"H2 disposable occupied temp").unwrap();
            refuse_save(&mut a,&s.path,&s.prior,&meta,false);assert_eq!(std::fs::read(&tmp).unwrap(),b"H2 disposable occupied temp");std::fs::remove_file(tmp).unwrap();
            assert_eq!(a.world.farm_archive(),s.committed.as_ref().unwrap().anchor.as_slice());
            assert_eq!(witness(&a).unwrap(),s.witness);
            println!("NORMAL_EGG_H2_RECEIPT_REFUSALS_OK missing_chain=1 duplicate_chain=1 reversed_chain=1 stale_epoch=1 occupied_temp=1 prior_file_anchor_preserved=1");
        }
        let before=witness(&a).unwrap();h1_tick(&mut a,chunks);assert_eq!(witness(&a).unwrap(),before);
        assert!(a.chests[&sink].is_empty());
        a=h2_cold(a,&format!("h2-slot{slot}"),body_id);chunks=a.world.chunk_count();
        assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));
        a.world.set_block_quiet(lever,LEVER_OFF);assert_eq!(crate::redstone::power_at(&a.world,p),0);
        h2_move(&mut a,dest,sink_place,|a|h1_tick(a,chunks));
        assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
        a=h2_cold(a,&format!("h2-output{slot}"),body_id);chunks=a.world.chunk_count();
        for left in (0..8).rev(){let stock=witness(&a).unwrap();h1_tick(&mut a,chunks);assert_eq!(witness(&a).unwrap(),stock);assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,left);}
        h2_move(&mut a,sink_place,inv,|a|h1_chest_move(a,sink,0,free,true,one));
    }
    // Non-egg authored blockers are set only while hopper contains no Cow.
    let blockers=[Some(ItemStack::new(&a.items,ITEM_STONE,1)),Some(ItemStack::new(&a.items,ITEM_SEEDS,1)),
        Some(ItemStack::new(&a.items,ITEM_COAL,1)),Some(ItemStack::new(&a.items,ITEM_BONE_MEAL,1)),None];
    assert!(a.tech.kinetic.nodes.get_mut(&p).unwrap().replace_common_hopper_slots(blockers,&a.items));
    assert!(a.chests[&sink].is_empty());a.chests.get_mut(&sink).unwrap().slots=[Some(ItemStack::new(&a.items,ITEM_STONE,64));27];
    h2_move(&mut a,inv,src_place,|a|h1_chest_move(a,src,0,free,false,one));
    a.world.set_block_quiet(lever,LEVER_ON);let stock=witness(&a).unwrap();h1_tick(&mut a,chunks);assert_eq!(witness(&a).unwrap(),stock);
    a.world.set_block_quiet(lever,LEVER_OFF);let tail=Place::Hopper(d,xyz(p),4);
    h2_move(&mut a,src_place,tail,|a|h1_tick(a,chunks));
    let mut exact=blockers;exact[4]=Some(one);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some(exact));
    assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
    a=h2_cold(a,"h2-tail-pull",body_id);chunks=a.world.chunk_count();assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some(exact));
    assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
    let s=state().unwrap();let meta=std::fs::read(s.path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    a.world.set_block_quiet(p,STONE);assert!(witness(&a).is_err());
    refuse_save(&mut a,&s.path,&s.prior,&meta,false);a.world.set_block_quiet(p,HOPPER);
    assert_eq!(witness(&a).unwrap(),s.witness);assert_eq!(a.world.farm_archive(),s.committed.as_ref().unwrap().anchor.as_slice());
    for left in (0..8).rev(){let stock=witness(&a).unwrap();h1_tick(&mut a,chunks);assert_eq!(witness(&a).unwrap(),stock);assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,left);}
    h1_open_hopper(&mut a,p,empty);let l=a.hopper_qa_layout();
    a.keys.insert(KeyCode::ShiftLeft);for i in 0..4{ui(&mut a,l.chest[i],false);}a.keys.remove(&KeyCode::ShiftLeft);a.close_ui();
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None,None,None,None,Some(one)]));
    let stock=witness(&a).unwrap();h1_tick(&mut a,chunks);assert_eq!(witness(&a).unwrap(),stock);
    assert_eq!(a.chests[&sink].slots,[Some(ItemStack::new(&a.items,ITEM_STONE,64));27]);
    a=h2_cold(a,"h2-tail-full",body_id);chunks=a.world.chunk_count();
    a.open_chest(sink);let(l,_)=a.chest_layout_for(false);
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,l.chest[0],false);a.keys.remove(&KeyCode::ShiftLeft);a.close_ui();
    h2_move(&mut a,tail,sink_place,|a|h1_tick(a,chunks));assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    let back=a.survival.inventory.slots.iter().position(Option::is_none).unwrap();let back_place=Place::Main(back as u16);
    h2_move(&mut a,sink_place,back_place,|a|h1_chest_move(a,sink,0,back,true,one));
    h2_move(&mut a,back_place,old_place,|a|h1_chest_move(a,old_pos,old_slot,back,false,one));
    assert_eq!(h1_snapshot(&a),original);assert_eq!(witness(&a).unwrap(),original_witness);
    a=h2_cold(a,"h2-returned",body_id);chunks=a.world.chunk_count();
    assert_eq!(witness(&a).unwrap(),original_witness);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots(),Some([None;5]));
    assert_eq!(a.world.chunk_count(),chunks);assert_eq!(state().unwrap().committed.unwrap().body,owner.committed.unwrap().body);
    println!("NORMAL_EGG_H2_ACTUAL_OK actual_UI_hopper_slots5_cold=1 actual_output5_cold=1 actual_tail4_pull_full_cold=1 power_lock_cooldown8_to0=1 exact_all_native_slots_cooldown=1 stock64_one_hopper63_other=1 return_cold_no_regrant=1 no_raw_Cow_or_chunk_load=1");
    println!("NORMAL_EGG_H2_INVALID_OWNER_OK prior_file_FAR8_unchanged=1");
}

#[cfg(feature="qa-normal-egg-creative-two")]
fn two_ray(a:&App)->Option<(IVec3,IVec3)>{
    let crate::spawn_egg_farm::Site::Block{clicked,face}=crate::spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).ok()? else{return None};
    let ray=crate::raycast::raycast_selection(&a.world,a.player.eye(),a.player.look_dir(),5.)?;
    (face==IVec3::new(0,1,0)&&ray.block==clicked&&ray.normal==face&&a.world.is_resident(clicked)).then_some((clicked,face))
}
#[cfg(feature="qa-normal-egg-creative-two")]
fn two_receipt_matches(a:&App,s:&Owner,r:&TwoReceipt)->bool{
    s.two&&s.creative&&s.ready&&s.app==Some(identity(a))&&r.app==identity(a)&&r.path==s.path&&r.prior==s.prior&&r.epoch==s.epoch
        &&s.permit.is_none()&&s.observation.is_none()&&a.screen==ShellScreen::Playing&&world_ok(a)&&closed(a)
        &&path_matches(a,s)&&anchor_matches(a,s)&&attempt().is_none()&&witness(a).ok().as_ref()==Some(&s.witness)
        &&s.committed.as_ref().is_some_and(|c|c.body.highwater==r.before)&&r.before==a.survival.use_counter&&r.before<2
        &&finalized::two_counter_id(r.before)==Some(r.next)&&two_ray(a)==Some(r.ray)
}
#[cfg(feature="qa-normal-egg-creative-two")]
fn two_install(a:&App,r:TwoReceipt)->Result<(),String>{
    let mut s=state().ok_or("no exact V2 owner")?;
    if s.two_receipt.is_some()||!two_receipt_matches(a,&s,&r){return Err("stale or wrong native V2 receipt".into())}
    s.two_receipt=Some(r);replace(s);Ok(())
}
#[cfg(feature="qa-normal-egg-creative-two")]
fn two_offer(a:&App,input:B4cObservation)->Result<TwoReceipt,String>{
    let s=state().ok_or("no V2 owner")?;
    let before=a.survival.use_counter;
    let r=TwoReceipt{app:identity(a),path:s.path.clone(),prior:s.prior.clone(),epoch:s.epoch,before,
        next:finalized::two_counter_id(before).ok_or("native counter unavailable")?,ray:two_ray(a).ok_or("no actual full-top ray")?,input};
    two_install(a,r.clone())?;Ok(r)
}
#[cfg(feature="qa-normal-egg-creative-two")]
impl App{
    fn two_use_click(&mut self,mut s:Owner)->bool{
        let Some(r)=s.two_receipt.clone()else{return true};
        if !two_receipt_matches(self,&s,&r){return true}
        let Ok(_scope)=owner_scope(&s)else{return true};
        let Ok(B4cPrepared{body,next_inventory,original,selected,authority})=self.b4c_prepare_two_click(INSTANCE,s.epoch,&s.authority,r.input,r.next)else{return true};
        let Some(next)=next_inventory.held()else{return true};
        let Ok(next_witness)=finalized::app_witness_after_creative(&s.witness,selected,original,next)else{return true};
        let Some(epoch)=s.epoch.checked_add(1)else{return true};
        if next_inventory!=self.survival.inventory||next_witness!=s.witness||self.survival.inventory.selected!=selected
            ||self.survival.inventory.held()!=Some(original)||!two_receipt_matches(self,&s,&r)||self.mobs.try_reserve(1).is_err(){return true}
        // Actual synchronous App event, same checked native item-use
        // counter commit boundary as the signed producer. All fallible
        // observations, owner checks and allocation reserve precede it.
        s.authority=authority;s.epoch=epoch;s.ready=false;s.two_receipt=None;
        self.mobs.push(body);self.survival.inventory=next_inventory;self.survival.use_counter=r.next.0;
        replace(s);true
    }
}
#[cfg(feature="qa-normal-egg-creative-two")]
fn two_unchanged_click(a:&mut App,initial:bool){
    let s=state().unwrap();let inv=a.survival.inventory.clone();let counter=a.survival.use_counter;
    let farm=a.world.farm_archive().to_vec();let bytes=std::fs::read(&s.path).unwrap();
    let bodies=rows(&a.mobs,a.farm_clock);
    let all:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health,m.normal_cow_marker(),m.normal_cow_finalized_traits())).collect();
    a.use_right(initial);
    let after=state().unwrap();assert_eq!(after.two_receipt,s.two_receipt);assert_eq!(after.epoch,s.epoch);
    assert_eq!(after.authority,s.authority);assert_eq!(after.witness,s.witness);
    assert_eq!(a.survival.inventory,inv);assert_eq!(a.survival.use_counter,counter);
    assert_eq!(rows(&a.mobs,a.farm_clock),bodies);assert_eq!(a.world.farm_archive(),farm.as_slice());
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health,m.normal_cow_marker(),m.normal_cow_finalized_traits())).collect::<Vec<_>>(),all);
    assert_eq!(std::fs::read(&s.path).unwrap(),bytes);
}
#[cfg(feature="qa-normal-egg-creative-two")]
#[test]
fn normal_egg_creative_two_actual_process(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_ROOT")else{return};
    let root=PathBuf::from(root).canonicalize().unwrap();let exe=std::env::current_exe().unwrap();
    assert!(real(&root,true)&&root==std::env::current_dir().unwrap().canonicalize().unwrap()&&real(&exe,false)&&exe.parent().unwrap().canonicalize().unwrap()==root);
    assert!(!root.join("mundos").exists());let binding=crate::launch_root::select_process().unwrap();
    assert!(!binding.is_general()&&binding.mode()=="normal"&&binding.root().canonicalize().unwrap()==root);crate::launch_root::install_process_binding(&binding).unwrap();
    let mut a=create();let path=a.current_world.as_ref().unwrap().save_path.clone();let initial=std::fs::read(&path).unwrap();
    assert_eq!(a.survival.use_counter,0);assert_eq!(save::game_from_bytes(&initial).unwrap().player.unwrap().survival.use_counter,0);
    export("ordinary-create.dvxl",&initial);normal_hidden(&mut a);let ticket=begin(&mut a,&root).unwrap();
    a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_eq!(a.creative_filtered().as_ref(),&[CreativeOffer::Item(spawn_egg::COW)]);
    let l=crate::hud::creative_layout(a.aspect());ui(&mut a,l.catalog[0],true);at(&a,Place::Cursor,1);
    let one=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[one],false);
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,l.catalog[0],false);a.keys.remove(&KeyCode::ShiftLeft);total(&a,65);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let full=select_slot(&a,64);a.open_ui(2,2);let l=a.personal_inventory_layout();ui(&mut a,l.inventory[full],true);
    let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[free],false);a.close_ui();
    a.select_hotbar(free);a.swap_secondary();at(&a,Place::Offhand,32);a.select_hotbar(full);
    let(left,right,_barrel)=physical_fixture(&mut a);let single=select_slot(&a,1);a.open_chest(left);let(l,_)=a.chest_layout_for(true);
    ui(&mut a,l.inventory[single],false);ui(&mut a,l.chest[27],false);a.close_ui();at(&a,Place::Chest(0,xyz(right),0),1);
    a.drop_key();assert_eq!(a.held_stack().unwrap().count,31);let stock=witness(&a).unwrap();assert_eq!(stock.total(),65);assert_eq!(stock.len(),4);
    a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Creative);assert_eq!(a.survival.use_counter,0);assert_eq!(witness(&a).unwrap(),stock);
    let _session=begin_session_mode(&a,true,true).unwrap();
    save_title(&mut a);verify(&a,"two-zero",0,65,false);detach(&a);drop(ticket);drop(a);
    let foreign=cold_open(false);drop(foreign);
    let mut a=cold_open(true);assert_eq!(a.survival.use_counter,0);
    let slot=select_slot(&a,31);a.select_hotbar(slot);let inv=a.survival.inventory.clone();
    let hp=add_non_egg_hopper(&mut a);check_hopper(&a,hp);
    let site1=IVec3::new(a.player.pos.block_pos().x,219,a.player.pos.block_pos().z);aim_site(&mut a,site1,crate::block::STONE);
    two_unchanged_click(&mut a,true);
    let first=two_offer(&a,B4cObservation::explicit(0.25,0.75,0.125,0.03125)).unwrap();
    assert_eq!(first.next,(1,0x0000_6800_0000_0003));two_unchanged_click(&mut a,false);
    let durable=state().unwrap().prior;let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    refuse_save(&mut a,&path,&durable,&meta,true);assert_eq!(state().unwrap().two_receipt,Some(first.clone()));
    assert_eq!(a.survival.use_counter,0);assert_eq!(a.survival.inventory,inv);
    let prior_count=a.mobs.len();a.use_right(true);assert_eq!(a.mobs.len(),prior_count+1);
    assert_eq!(a.survival.use_counter,1);assert_eq!(a.survival.inventory,inv);assert_eq!(witness(&a).unwrap(),stock);
    let first_body=*a.mobs.last().unwrap();let first_stamp=first_body.normal_cow_marker().unwrap();
    assert_eq!(first_body.id,first.next.1);assert_eq!(first_stamp.token,1);assert_eq!(first_stamp.instance.raw(),INSTANCE);
    let first_traits=first_body.normal_cow_finalized_traits().unwrap();
    assert!(first_traits.left_handed()&&!first_body.is_juvenile()&&!first_body.egg_spawned()&&first_body.farm_kept);
    assert_eq!(first_traits.modifier_bits(),(0.11485000000000001f64*0.625).to_bits());
    assert_eq!(first_body.yaw.to_bits(),std::f32::consts::FRAC_PI_2.to_bits());
    assert!(two_install(&a,first.clone()).is_err());two_unchanged_click(&mut a,true);two_unchanged_click(&mut a,false);
    save_title(&mut a);verify(&a,"two-first",1,65,true);detach(&a);drop(a);
    let mut a=cold_open(true);assert_eq!(a.survival.use_counter,1);check_hopper(&a,hp);
    let first_row=rows(&a.mobs,a.farm_clock).into_iter().find(|r|r.id==first_body.id).unwrap();
    let live=a.mobs.iter().find(|m|m.id==first_body.id).unwrap();assert_eq!(live.normal_cow_marker(),Some(first_stamp));
    assert_eq!(live.aabb(),first_body.aabb());assert_eq!(live.normal_cow_finalized_traits(),first_body.normal_cow_finalized_traits());
    let s=state().unwrap();{let _scope=owner_scope(&s).unwrap();assert!(a.two_existing_key_refused(INSTANCE,s.epoch,&s.authority,first_body.id));}
    assert!(two_install(&a,first.clone()).is_err());two_unchanged_click(&mut a,true);
    let site2=site1+IVec3::new(-6,0,0);assert!(a.world.is_resident(site2));aim_site(&mut a,site2,crate::block::STONE);
    let second=two_offer(&a,B4cObservation::explicit(0.5,0.125,0.75,0.5)).unwrap();
    assert_eq!(second.next,(2,0x0000_6800_0000_0005));assert_ne!(first.ray,second.ray);assert_ne!(first.epoch,second.epoch);
    assert!(two_install(&a,first.clone()).is_err());two_unchanged_click(&mut a,false);
    // Real changed target while a receipt is pending cannot redirect it.
    let look=(a.player.yaw,a.player.pitch);a.player.yaw+=std::f32::consts::PI;assert_ne!(two_ray(&a),Some(second.ray));
    two_unchanged_click(&mut a,true);a.player.yaw=look.0;a.player.pitch=look.1;
    assert_eq!(two_ray(&a),Some(second.ray));
    let prior_count=a.mobs.len();a.use_right(true);assert_eq!(a.mobs.len(),prior_count+1);
    assert_eq!(a.survival.use_counter,2);assert_eq!(a.survival.inventory,inv);assert_eq!(witness(&a).unwrap(),stock);
    let second_body=*a.mobs.last().unwrap();let second_stamp=second_body.normal_cow_marker().unwrap();
    assert_eq!(second_body.id,second.next.1);assert_eq!(second_stamp.token,2);assert_eq!(second_stamp.instance.raw(),INSTANCE);
    let second_traits=second_body.normal_cow_finalized_traits().unwrap();
    assert!(!second_traits.left_handed()&&!second_body.is_juvenile()&&!second_body.egg_spawned()&&second_body.farm_kept);
    assert_eq!(second_traits.modifier_bits(),(0.11485000000000001f64*(-0.625)).to_bits());
    assert_eq!(second_body.yaw.to_bits(),0.0f32.to_bits());
    assert!(!second_body.aabb().intersects(first_body.aabb()));
    assert_ne!(first_body.normal_cow_finalized_traits(),second_body.normal_cow_finalized_traits());
    assert_eq!(rows(&a.mobs,a.farm_clock).into_iter().find(|r|r.id==first_body.id).unwrap(),first_row);
    assert!(two_install(&a,second.clone()).is_err());two_unchanged_click(&mut a,true);
    let pair=rows(&a.mobs,a.farm_clock);save_title(&mut a);verify(&a,"two-second",2,65,true);detach(&a);drop(a);
    let mut a=cold_open(true);check_hopper(&a,hp);assert_eq!(a.survival.use_counter,2);assert_eq!(a.survival.inventory,inv);
    assert_eq!(witness(&a).unwrap(),stock);assert_eq!(rows(&a.mobs,a.farm_clock),pair);
    for prior in [first_body,second_body]{let m=a.mobs.iter().find(|m|m.id==prior.id).unwrap();assert_eq!(m.aabb(),prior.aabb());
        assert_eq!(m.normal_cow_marker(),prior.normal_cow_marker());assert_eq!(m.normal_cow_finalized_traits(),prior.normal_cow_finalized_traits());}
    assert!(two_install(&a,first).is_err()&&two_install(&a,second).is_err());
    let site3=site1+IVec3::new(0,0,-6);assert!(a.world.is_resident(site3));aim_site(&mut a,site3,crate::block::STONE);
    assert!(two_ray(&a).is_some());
    assert!(two_offer(&a,B4cObservation::explicit(0.5,0.125,0.75,0.5)).is_err());
    two_unchanged_click(&mut a,true);
    let native=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,true,1.,0.05);
    assert!(!native.deaths.iter().any(|d|d.id==first_body.id||d.id==second_body.id));
    assert!(a.mobs.iter().any(|m|m.normal_cow_marker()==Some(first_stamp))&&a.mobs.iter().any(|m|m.normal_cow_marker()==Some(second_stamp)));
    println!("NORMAL_EGG_CREATIVE_TWO_ACTUAL_OK actual_initial_source_counter0=1 actual_catalog65_four_owners=1 distinct_actual_App_right_rays2=1 fresh_receipts2=1 native_counter0_1_2=1 native_Cow_token1_2=1 inventory_and_stock65_exact=1 first_exact_native_cold_and_second_preserved=1 stale_receipt_held_wrong_ray_duplicate_key_pending_save_refused=1 native_cold_zero_first_second=1 no_third_no_regrant=1 native_postcold_update_only=1 no_RNG_or_ordinary_activation=1");
}
