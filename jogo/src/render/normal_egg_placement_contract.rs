//! B4A: actual ordinary cold stock click, detached body and claim receipt.
//! Explicit numeric observations are NOT a source RNG or a permission.
//! Neither stock, body, authority nor source RNG is committed here.
use super::*;
use super::normal_egg_detached_candidate::CandidateRejected;
use crate::{slime_spawn::NaturalDraws,save::normal_egg_profile as profile};
use std::cell::Cell;

const KEY:u64=0x0000_6b00_0000_0011; // disposable candidate only, census proves vacancy
#[derive(Clone,Copy,Debug,PartialEq)]
struct Observations{yaw:f32,a:f64,b:f64,hand:f32}
const GOOD:Observations=Observations{yaw:0.25,a:0.75,b:0.125,hand:0.03125};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Arithmetic{yaw_bits:u32,modifier_bits:u64,left_handed:bool}
fn unit_f32(v:f32)->bool{!v.is_sign_negative()&&(0.0..1.0).contains(&v)&&(f64::from(v)*16777216.).fract()==0.}
fn unit_f64(v:f64)->bool{!v.is_sign_negative()&&(0.0..1.0).contains(&v)&&(v*9007199254740992.).fract()==0.}
fn arithmetic(o:Observations)->Option<Arithmetic>{
    if !unit_f32(o.yaw)||!unit_f32(o.hand)||!unit_f64(o.a)||!unit_f64(o.b){return None;}
    // Existing authorized source audit job160913538306: generic permanent
    // FOLLOW_RANGE ADD_MULTIPLIED_BASE triangle(0,0.11485), then handed
    // float <0.05. No attribution to a shared source RNG or Cow base.
    let modifier=0.11485000000000001f64*(o.a-o.b);
    let yaw=(std::f32::consts::PI-(o.yaw*360.).to_radians()).rem_euclid(std::f32::consts::TAU);
    Some(Arithmetic{yaw_bits:yaw.to_bits(),modifier_bits:modifier.to_bits(),left_handed:o.hand<0.05f32})
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Outcome{StaleOwner,Unsupported,Incomplete,OccupiedOrSite,MissingObservation,InvalidObservation,DetachedMismatch,MissingSourceOwnerAndTraitCarrier}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Report{outcome:Outcome,reads:usize,observed:Option<Arithmetic>,claim:Option<u64>,slot:Option<(u8,u8)>}
impl Report{fn refusal(outcome:Outcome,reads:usize)->Self{Self{outcome,reads,observed:None,claim:None,slot:None}}}
thread_local!{
    static INPUT:Cell<Option<Observations>>=const{Cell::new(None)};
    static LAST:Cell<Option<Report>>=const{Cell::new(None)};
}
struct YawOnly{input:Option<Observations>,reads:usize}
impl NaturalDraws for YawOnly{
    fn bounded(&mut self,_:u32)->Option<u32>{self.reads+=1;None}
    fn unit(&mut self)->Option<f32>{self.reads+=1;self.input.map(|v|v.yaw).filter(|v|unit_f32(*v))}
}
fn prep(a:&App,instance:u128,input:Option<Observations>)->Report{
    let fail=|x|Report::refusal(x,0);
    if a.survival.mode!=GameMode::Survival||a.survival.inventory.held().is_none_or(|s|s.item!=crate::spawn_egg::COW||s.count!=31)
        ||a.held_stack()!=a.survival.inventory.held(){return fail(Outcome::Unsupported)}
    let Some(instance)=core::Instance::from_observed(instance)else{return fail(Outcome::StaleOwner)};
    // Actual complete Mob-owner census, not a synthesized empty list.
    // Stock ownership was separately validated by B3B exact physical
    // witness; this compact zero authority is detached body-only.
    let scope=Scope::Ordinary(instance);let epoch=1;
    let survey=a.normal_egg_owner_survey();
    let c=match survey.census(scope,epoch){Ok(c)=>c,Err(e)=>{
        println!("NORMAL_EGG_B4A_CENSUS_BLOCKED {e:?} {:?}",survey.blockers);
        return fail(Outcome::Incomplete)
    }};
    let mut counts=[1usize;3];
    for b in survey.bodies.values().filter(|b|matches!(b.key,Key::Mob(_))){
        let d=b.dimension.id()as usize;let Some(n)=counts[d].checked_add(1)else{return fail(Outcome::Incomplete)};counts[d]=n;
    }
    let limits=core::Limits{token_limit:1,history_limit:1,live_limit:1,stack_limit:0,
        mob_per_dim:counts,farm_per_dim:[crate::farm_save::CAP;3],horse_per_dim:[0;3]};
    let Ok(mut authority)=Authority::fresh_compact(scope,limits,&c,&a.items)else{return fail(Outcome::Incomplete)};
    let prior=authority.clone();
    let mut draw=YawOnly{input,reads:0};
    let mut candidate=match a.prepare_normal_egg_detached(scope,epoch,&authority,Key::Mob(KEY),&mut draw){
        Ok(v)=>v,
        Err(e)=>{
            let outcome=match e{
                CandidateRejected::Authority(core::Rejected::Incomplete)=>Outcome::Incomplete,
                CandidateRejected::UnsupportedCarrier|CandidateRejected::Held=>Outcome::Unsupported,
                CandidateRejected::Kernel(crate::spawn_egg_farm::Rejected::Random) if input.is_none()=>Outcome::MissingObservation,
                CandidateRejected::Kernel(crate::spawn_egg_farm::Rejected::Random)=>Outcome::InvalidObservation,
                CandidateRejected::DetachedMismatch=>Outcome::DetachedMismatch,
                _=>Outcome::OccupiedOrSite,
            };
            assert_eq!(authority,prior);
            return Report::refusal(outcome,draw.reads)
        }
    };
    let Some(obs)=input.and_then(arithmetic)else{return Report::refusal(Outcome::InvalidObservation,draw.reads)};
    let stamp=candidate.plan.marker();
    // Existing scope enables the detached marker only, after real cold
    // owner/witness verification. No App dispatch inside this RAII guard.
    let Ok(_scope)=profile::b3b_scope(instance.raw())else{return Report::refusal(Outcome::StaleOwner,draw.reads)};
    if !candidate.body.mark_normal_cow(stamp,true)||candidate.body.normal_cow_marker()!=Some(stamp)||candidate.body.egg_spawned(){
        return Report::refusal(Outcome::DetachedMismatch,draw.reads)
    }
    // Scope only: explicit yaw axes instead of claiming the old signed
    // kernel's orientation or fixed-seeded draw is a full source result.
    candidate.body.yaw=f32::from_bits(obs.yaw_bits);
    let b=Body{key:Key::Mob(candidate.body.id),dimension:a.world.dimension,kind:Kind::Mob(MobKind::Cow),
        alive:candidate.body.health>0.,farm_row:candidate.body.farm_kept,marker:Some(stamp)};
    let Ok(claim)=authority.commit(&c,candidate.plan,b)else{return Report::refusal(Outcome::DetachedMismatch,draw.reads)};
    let Some(next)=candidate.next_inventory.held()else{return Report::refusal(Outcome::DetachedMismatch,draw.reads)};
    if claim.token!=1||stamp.token!=1||candidate.receipt.id!=KEY||candidate.body.kind!=MobKind::Cow||candidate.body.is_juvenile()
        ||candidate.original.count!=31||next.count!=30||next.item!=crate::spawn_egg::COW||draw.reads!=1||authority==prior{
        return Report::refusal(Outcome::DetachedMismatch,draw.reads)
    }
    // The arithmetic receipt cannot become a real source owner, nor is
    // there a persistent generic Cow trait carrier in B3B. Dropping
    // the detached body/inventory/authority is mandatory, never success.
    Report{outcome:Outcome::MissingSourceOwnerAndTraitCarrier,reads:draw.reads,observed:Some(obs),claim:Some(claim.token),slot:Some((candidate.original.count,next.count))}
}
impl App{
    pub(in crate::render) fn b4a_observe_click(&self)->bool{
        let Some(owner)=self.b4a_checkpoint_authority()else{return false};
        let report=match owner{Ok(instance)=>prep(self,instance,INPUT.with(Cell::get)),Err(_)=>Report::refusal(Outcome::StaleOwner,0)};
        LAST.with(|v|v.set(Some(report)));true
    }
}
fn click(a:&mut App,input:Option<Observations>,expected:Outcome)->Report{
    let inv=a.survival.inventory.clone();let off=a.survival.offhand();let counter=a.survival.use_counter;
    let bodies:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.yaw,m.health,m.normal_cow_marker())).collect();
    let farm=a.world.farm_archive().to_vec();let chunks=super::tests::current(a);let clock=a.native_clock;
    INPUT.with(|v|v.set(input));LAST.with(|v|v.set(None));
    a.use_right(true);let result=LAST.with(Cell::get).expect("real cold right-click entered B4A");
    assert_eq!(result.outcome,expected,"report {result:?}");
    a.use_right(false);assert_eq!(LAST.with(Cell::get),Some(result));
    assert_eq!(a.survival.inventory,inv);assert_eq!(a.survival.offhand(),off);assert_eq!(a.survival.use_counter,counter);
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.yaw,m.health,m.normal_cow_marker())).collect::<Vec<_>>(),bodies);
    assert_eq!(a.world.farm_archive(),farm.as_slice());assert_eq!(super::tests::current(a),chunks);assert_eq!(a.native_clock,clock);
    INPUT.with(|v|v.set(None));result
}
fn aim(a:&mut App,at:IVec3,block:crate::block::BlockId){
    for x in at.x-1..=at.x+1{for z in at.z-1..=at.z+3{for y in 220..=224{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    assert!(a.world.is_resident(at));a.world.set_block_quiet(at,block);
    let feet=Vec3::new(at.x as f32+0.5,220.,at.z as f32+2.5);
    super::aim(a,feet,Vec3::new(at.x as f32+0.5,if block==crate::block::STONE_SLAB_BOTTOM{219.49}else{219.99},at.z as f32+0.5));
}
pub(in crate::render) fn exercise(a:&mut App,at:IVec3,path:&std::path::Path){
    assert!(matches!(a.b4a_checkpoint_authority(),Some(Ok(_))));
    assert_eq!(a.held_stack().unwrap().count,31);
    let prior=std::fs::read(path).unwrap();
    aim(a,at,crate::block::STONE);
    let missing=click(a,None,Outcome::MissingObservation);assert_eq!(missing.reads,1);assert!(missing.observed.is_none());
    let x=click(a,Some(GOOD),Outcome::MissingSourceOwnerAndTraitCarrier);
    assert_eq!(x.claim,Some(1));assert_eq!(x.slot,Some((31,30)));
    let ar=x.observed.unwrap();assert_eq!(ar.modifier_bits,(0.11485000000000001f64*0.625).to_bits());assert!(ar.left_handed);
    assert_eq!(ar.yaw_bits,std::f32::consts::FRAC_PI_2.to_bits());
    let next=click(a,Some(GOOD),Outcome::MissingSourceOwnerAndTraitCarrier);
    assert_eq!(next,x); // no actual token was consumed or reissued
    let bad=Observations{b:1.,..GOOD};assert_eq!(click(a,Some(bad),Outcome::InvalidObservation).reads,1);
    let bad_yaw=Observations{yaw:f32::NAN,..GOOD};assert_eq!(click(a,Some(bad_yaw),Outcome::InvalidObservation).reads,1);
    assert_eq!(arithmetic(Observations{hand:0.5,..GOOD}).unwrap().left_handed,false);
    aim(a,at,crate::block::STONE_SLAB_BOTTOM);
    assert_eq!(click(a,Some(GOOD),Outcome::OccupiedOrSite).reads,0);
    aim(a,at,crate::block::STONE);
    let occupied=Mob::new(MobKind::Cow,Vec3::new(at.x as f32+0.5,220.,at.z as f32+0.5),KEY+2);
    a.mobs.push(occupied);
    assert_eq!(click(a,Some(GOOD),Outcome::OccupiedOrSite).reads,0);assert_eq!(a.mobs.pop().unwrap().id,occupied.id);
    // Known blocked full-top sweep; actual collision geometry, no draw.
    a.world.set_block_quiet(at+IVec3::new(0,2,0),crate::block::STONE);
    assert_eq!(click(a,Some(GOOD),Outcome::OccupiedOrSite).reads,0);
    aim(a,at,crate::block::STONE);
    // Malformed foreign item negative, same real slot restored before
    // any save; no alternate acquisition or stock grant.
    let slot=a.survival.inventory.selected;
    let real=a.survival.inventory.slots[slot].replace(crate::item::ItemStack::new(&a.items,crate::spawn_egg::PIG,31)).unwrap();
    assert_eq!(click(a,Some(GOOD),Outcome::StaleOwner).reads,0);
    a.survival.inventory.slots[slot]=Some(real);
    assert!(a.eco.is_none());a.eco=Some(crate::ecossistema::ClienteEco::novo(a.base_seed,None));
    assert_eq!(click(a,Some(GOOD),Outcome::StaleOwner).reads,0);drop(a.eco.take());
    // Stale physical file actual negative, restore same bytes afterwards.
    let moved=path.with_extension("b4a-temporary");std::fs::rename(path,&moved).unwrap();
    assert_eq!(click(a,Some(GOOD),Outcome::StaleOwner).reads,0);
    std::fs::rename(&moved,path).unwrap();
    // Distinct App with same item transferred in scratch, no grant or
    // persistence; private exact owner must not receive the click.
    let real=a.survival.inventory.slots[slot].take().unwrap();
    let mut foreign=Box::new(App::build(AudioEngine::silent_for_test));
    let slot2=foreign.survival.inventory.selected;let old=foreign.survival.inventory.slots[slot2].replace(real);
    INPUT.with(|v|v.set(Some(GOOD)));LAST.with(|v|v.set(None));
    assert!(foreign.b4a_checkpoint_authority().is_none());foreign.use_right(true);
    assert_eq!(LAST.with(Cell::get),None);assert_eq!(foreign.survival.inventory.slots[slot2],Some(real));
    a.survival.inventory.slots[slot]=foreign.survival.inventory.slots[slot2].take();
    foreign.survival.inventory.slots[slot2]=old;INPUT.with(|v|v.set(None));drop(foreign);
    assert_eq!(std::fs::read(path).unwrap(),prior);assert!(matches!(a.b4a_checkpoint_authority(),Some(Ok(_))));
    println!("NORMAL_EGG_B4A_ACTUAL_OK real_cold_ray=1 exact_stock31_to_detached30=1 detached_marker_token1=1 no_source_owner_or_carrier_refused=1 explicit_numeric_arithmetic=1 missing_invalid2=1 slab_occupied_blocked_zero_observations=3 stale_unsupported_eco_foreign=4 no_debit_body_counter_clock_bytes=1 no_live_claim=1 held_repeat=1");
}

// B4C uses the same actual census/geometry contract with explicitly
// observed fixture inputs. B4A's refusal path above is unchanged.
#[cfg(feature="qa-normal-egg-finalized-app")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(in crate::render) struct B4cObservation(Observations);
#[cfg(feature="qa-normal-egg-finalized-app")]
impl B4cObservation{
    pub(in crate::render) fn explicit(yaw:f32,a:f64,b:f64,hand:f32)->Self{Self(Observations{yaw,a,b,hand})}
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(in crate::render) struct B4cPrepared{
    pub(in crate::render) body:Mob,pub(in crate::render) next_inventory:crate::item::Inventory,
    pub(in crate::render) original:crate::item::ItemStack,pub(in crate::render) selected:usize,
    pub(in crate::render) authority:Authority,
}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn b4c_limits()->core::Limits{
    // Exact one-lifetime fixture, never a normal gameplay cap. Existing
    // physical owners remain surveyed; native FARM CAP is not enlarged.
    let cap=if profile::finalized::creative_two_scope(){2}else{1};
    core::Limits{token_limit:cap as u64,history_limit:cap,live_limit:cap,stack_limit:0,
        mob_per_dim:[usize::MAX;3],farm_per_dim:[crate::farm_save::CAP;3],horse_per_dim:[0;3]}
}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn b4c_ordinary_census_scope(a:&App)->bool{
    let mut scoped=a.spawn_egg_room.is_some()||a.shulker_session.is_some()||a.city_profile.is_some();
    #[cfg(feature="qa-skeleton-trap-app")] {scoped|=a.skeleton_trap.is_some();}
    #[cfg(feature="qa-bat-native")] {scoped|=a.bat_session.is_some();}
    #[cfg(feature="qa-endermite-native")] {scoped|=a.endermite_session.is_some();}
    #[cfg(feature="qa-parrot-native-app")] {scoped|=a.parrot_room.is_some();}
    #[cfg(feature="qa-ocelot-app")] {scoped|=a.ocelot_session.is_some();}
    #[cfg(feature="qa-ocelot-breed-app")] {scoped|=a.ocelot_breed_session.is_some();}
    #[cfg(feature="qa-ocelot-natural-app")] {scoped|=a.ocelot_natural_session.is_some();}
    #[cfg(feature="qa-goat-native-ram-app")] {scoped|=a.goat_native_session.is_some();}
    #[cfg(feature="qa-armadillo-scute-app")] {scoped|=a.armadillo_scute_room.is_some();}
    !scoped&&a.current_world.is_some()&&a.loading.is_none()
}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn b4c_survey(a:&App,paused_bound:bool,bound:Option<&crate::farm_save::FarmRecord>)->Survey{
    let mut survey=a.normal_egg_owner_survey();let dim=a.world.dimension;
    // Private bound SaveAndTitle, not screen mutation or a global
    // permission. Recheck every exact original App-scope predicate.
    if paused_bound&&a.screen==ShellScreen::Paused&&b4c_ordinary_census_scope(a){
        let screen=Blocker{owner:"App-scope",dim,key:None,why:Why::Scope};
        if survey.blockers.iter().filter(|b|**b==screen).count()==1{survey.blockers.retain(|b|*b!=screen);}
    }
    if let Some(old)=bound{
        // Active exact bound raw archive was already checked by the
        // caller. Permit only the stale mirror of the same living
        // marked Cow/traits, never missing/dead or raw-ID-only.
        let key=Key::Mob(old.id);
        let native=a.mobs.iter().find(|m|m.id==old.id&&m.kind==MobKind::Cow&&m.health>0.&&m.farm_kept
            &&m.eco_id.is_none()&&!m.is_juvenile());
        let exact=a.world.farm_records().iter().any(|r|r==old);
        if let Some(m)=native{
            let current=crate::farm_save::snapshot(&[*m],a.farm_clock);
            if exact&&current.len()==1&&matches!(old.extra,Some(crate::farm_save::FarmExtra::NormalEggCowFinalized{..}))
                &&current[0].extra==old.extra&&m.normal_cow_marker().is_some()&&m.normal_cow_finalized_traits().is_some(){
                let stale=Blocker{owner:"FARM",dim,key:Some(key),why:Why::StaleMirror};
                if survey.blockers.iter().filter(|b|**b==stale).count()==1{survey.blockers.retain(|b|*b!=stale);}
            }
        }
    }
    survey
}
#[cfg(feature="qa-normal-egg-finalized-app")]
impl App{
    pub(in crate::render) fn b4c_restore_body_authority(&self,instance:u128,epoch:u64,
        saved:Option<core::Snapshot>)->Result<Authority,String>{
        if profile::finalized::scope_instance()!=Some(instance)||!b4c_ordinary_census_scope(self)||self.screen!=ShellScreen::Playing{return Err("ordinary exact body owner unavailable".into())}
        let scope=Scope::Ordinary(core::Instance::from_observed(instance).ok_or("invalid instance")?);
        let survey=b4c_survey(self,false,None);
        let c=survey.census(scope,epoch).map_err(|e|format!("body census {e:?} {:?}",survey.blockers))?;
        if let Some(s)=saved{
            Authority::restore_compact(scope,b4c_limits(),&c,s,&self.items,Coverage::AllOwners,[]).map_err(|e|format!("body restore {e:?}"))
        }else{Authority::fresh_compact(scope,b4c_limits(),&c,&self.items).map_err(|e|format!("body fresh {e:?}"))}
    }
    pub(in crate::render) fn b4c_body_checkpoint(&self,instance:u128,epoch:u64,authority:&Authority,
        paused_bound:bool,bound:Option<&crate::farm_save::FarmRecord>)->Result<core::Snapshot,String>{
        if profile::finalized::scope_instance()!=Some(instance)||!b4c_ordinary_census_scope(self)
            ||!(self.screen==ShellScreen::Playing||(paused_bound&&self.screen==ShellScreen::Paused)){
            return Err("body checkpoint scope".into())
        }
        let scope=Scope::Ordinary(core::Instance::from_observed(instance).ok_or("invalid instance")?);
        let survey=b4c_survey(self,paused_bound,bound);
        let c=survey.census(scope,epoch).map_err(|e|format!("body census {e:?} {:?}",survey.blockers))?;
        authority.checkpoint(&c,&self.items,Coverage::AllOwners,[]).map_err(|e|format!("body checkpoint {e:?}"))
    }
    pub(in crate::render) fn b4c_prepare_finalized_click(&self,instance:u128,epoch:u64,authority:&Authority,
        input:B4cObservation)->Result<B4cPrepared,String>{
        if profile::finalized::creative_two_scope(){return Err("single carrier scope".into())}
        self.b4c_prepare_finalized_key(instance,epoch,authority,input,KEY,1)
    }
    #[cfg(feature="qa-normal-egg-creative-two")]
    pub(in crate::render) fn b4c_prepare_two_click(&self,instance:u128,epoch:u64,authority:&Authority,
        input:B4cObservation,expected:(u64,u64))->Result<B4cPrepared,String>{
        if !profile::finalized::creative_two_scope()||self.survival.use_counter>=2
            ||profile::finalized::two_counter_id(self.survival.use_counter)!=Some(expected){return Err("exact private native counter".into())}
        self.b4c_prepare_finalized_key(instance,epoch,authority,input,expected.1,expected.0)
    }
    fn b4c_prepare_finalized_key(&self,instance:u128,epoch:u64,authority:&Authority,
        input:B4cObservation,key:u64,token:u64)->Result<B4cPrepared,String>{
        let creative=profile::finalized::creative_scope();
        let required=if creative{GameMode::Creative}else{GameMode::Survival};
        if profile::finalized::scope_instance()!=Some(instance)||!b4c_ordinary_census_scope(self)
            ||self.screen!=ShellScreen::Playing||self.survival.mode!=required
            ||self.survival.inventory.held().is_none_or(|s|s.item!=crate::spawn_egg::COW||s.count!=31){
            return Err("wrong actual source owner/held stack".into())
        }
        let scope=Scope::Ordinary(core::Instance::from_observed(instance).ok_or("invalid instance")?);
        let survey=b4c_survey(self,false,None);
        let c=survey.census(scope,epoch).map_err(|e|format!("body census {e:?} {:?}",survey.blockers))?;
        let mut draw=YawOnly{input:Some(input.0),reads:0};
        let mut candidate=self.prepare_normal_egg_detached(scope,epoch,authority,Key::Mob(key),&mut draw).map_err(|e|format!("ray/body candidate {e:?}"))?;
        let obs=arithmetic(input.0).ok_or("invalid explicit observations")?;
        let traits=crate::mobs::CowFinalizedTraits::from_bits(obs.modifier_bits,obs.left_handed).ok_or("raw traits invalid")?;
        let stamp=candidate.plan.marker();
        if !candidate.body.mark_normal_cow_finalized(stamp,true,traits)||candidate.body.normal_cow_marker()!=Some(stamp)
            ||candidate.body.normal_cow_finalized_traits()!=Some(traits)||candidate.body.egg_spawned(){return Err("detached Cow marker/traits invalid".into())}
        candidate.body.yaw=f32::from_bits(obs.yaw_bits);
        let b=Body{key:Key::Mob(candidate.body.id),dimension:self.world.dimension,kind:Kind::Mob(MobKind::Cow),
            alive:candidate.body.health>0.,farm_row:candidate.body.farm_kept,marker:Some(stamp)};
        let mut next_authority=authority.clone();
        let claim=next_authority.commit(&c,candidate.plan,b).map_err(|e|format!("detached origin {e:?}"))?;
        let next=candidate.next_inventory.held().ok_or("missing detached slot")?;
        if claim.token!=token||stamp.token!=token||candidate.receipt.id!=key||candidate.body.is_juvenile()||candidate.original.count!=31
            ||next.count!=if creative{31}else{30}||next.item!=crate::spawn_egg::COW||draw.reads!=1
            ||(creative&&candidate.next_inventory!=self.survival.inventory){return Err("detached conservation mismatch".into())}
        Ok(B4cPrepared{body:candidate.body,next_inventory:candidate.next_inventory,original:candidate.original,selected:candidate.selected,authority:next_authority})
    }
}

#[cfg(feature="qa-normal-egg-finalized-retirement")]
impl App{
    pub(in crate::render) fn b4d_retire_receipt(&self,instance:u128,epoch:u64,authority:&Authority,old:&crate::farm_save::FarmRecord,index:usize)->Result<Authority,String>{
        if profile::finalized::scope_instance()!=Some(instance)||!b4c_ordinary_census_scope(self)||self.screen!=ShellScreen::Playing{return Err("retirement scope".into())}
        let m=self.mobs.get(index).ok_or("missing actual lethal receipt")?;
        let Some(crate::farm_save::FarmExtra::NormalEggCowFinalized{instance:i,token,traits})=old.extra else{return Err("unbound old row".into())};
        if i!=instance||token!=1||m.id!=old.id||m.kind!=MobKind::Cow||m.health>0.||!m.health.is_finite()||!m.farm_kept||m.is_juvenile()||m.eco_id.is_some()
            ||m.normal_cow_marker().is_none_or(|s|s.instance.raw()!=instance||s.token!=token)||m.normal_cow_finalized_traits()!=Some(traits)
            ||self.world.farm_records().iter().filter(|r|*r==old).count()!=1{return Err("nonmatching native lethal receipt".into())}
        let mut survey=b4c_survey(self,false,None);let key=Key::Mob(old.id);let dim=self.world.dimension;
        let stale=Blocker{owner:"FARM",dim,key:Some(key),why:Why::StaleMirror};
        if survey.blockers.iter().filter(|b|**b==stale).count()!=1{return Err("dead exact prior FARM mirror missing".into())}
        survey.blockers.retain(|b|*b!=stale);
        let b=survey.bodies.get_mut(&key).ok_or("missing dead body")?;
        if b.alive||b.dimension!=dim||b.kind!=Kind::Mob(MobKind::Cow)||b.marker!=m.normal_cow_marker(){return Err("bad dead body census".into())}
        b.farm_row=true;
        let scope=Scope::Ordinary(core::Instance::from_observed(instance).ok_or("invalid instance")?);
        let c=survey.census(scope,epoch).map_err(|e|format!("dead receipt census {e:?} {:?}",survey.blockers))?;
        let mut next=authority.clone();let claim=next.retire(&c,token).map_err(|e|format!("retirement {e:?}"))?;
        if claim.key!=key||claim.token!=1{return Err("wrong native claim".into())}Ok(next)
    }
    pub(in crate::render) fn b4d_body_checkpoint(&self,instance:u128,epoch:u64,authority:&Authority,paused:bool,old:&crate::farm_save::FarmRecord)->Result<core::Snapshot,String>{
        if profile::finalized::scope_instance()!=Some(instance)||!b4c_ordinary_census_scope(self)
            ||!(self.screen==ShellScreen::Playing||(paused&&self.screen==ShellScreen::Paused)){return Err("retired checkpoint scope".into())}
        let key=Key::Mob(old.id);let dim=self.world.dimension;let mut survey=b4c_survey(self,paused,None);
        if survey.bodies.contains_key(&key){return Err("retired identity still present".into())}
        let matches=self.world.farm_records().iter().filter(|r|*r==old).count();
        let missing=Blocker{owner:"FARM",dim,key:Some(key),why:Why::MissingMirror};
        let blockers=survey.blockers.iter().filter(|b|**b==missing).count();
        if matches==1&&blockers==1{survey.blockers.retain(|b|*b!=missing);}
        else if matches!=0||blockers!=0{return Err("unexpected retired mirror".into())}
        let scope=Scope::Ordinary(core::Instance::from_observed(instance).ok_or("invalid instance")?);
        let c=survey.census(scope,epoch).map_err(|e|format!("retired census {e:?} {:?}",survey.blockers))?;
        let b=authority.checkpoint(&c,&self.items,Coverage::AllOwners,[]).map_err(|e|format!("retired authority {e:?}"))?;
        if b.highwater!=1||!b.live.is_empty()||!b.issued.is_empty(){return Err("retirement conservation".into())}Ok(b)
    }
}

#[cfg(feature="qa-normal-egg-creative-two")]
impl App{
    // Actual first admitted native body is the duplicate-key control;
    // no body or key is injected. This is observation, not a second grant.
    pub(in crate::render) fn two_existing_key_refused(&self,instance:u128,epoch:u64,authority:&Authority,key:u64)->bool{
        let Some(i)=core::Instance::from_observed(instance)else{return false};
        let survey=self.normal_egg_owner_survey();
        survey.blockers.is_empty()&&survey.bodies.contains_key(&Key::Mob(key))
            &&matches!(survey.preflight(Scope::Ordinary(i),epoch,authority,crate::spawn_egg::COW,Key::Mob(key),self.world.dimension),
                Err(core::Rejected::Duplicate|core::Rejected::AlreadyIssued))
    }
}
