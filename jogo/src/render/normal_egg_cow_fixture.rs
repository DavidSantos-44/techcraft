//! Actual Cow-only ordinary App transaction fixture. No production
//! constructor for this authority or generic creative/item route.
use super::*;
use crate::{normal_egg_origin_core::{self as origin,Instance,Snapshot,Claim,Marker,Limits},
    farm_save::{FarmExtra,FarmRecord},save::normal_egg_profile as profile,
    slime_spawn::SchedulerRandom,math::{Vec3,IVec3},item::ItemStack};
use std::cell::RefCell;
const FIXTURE_KEY:u64=313;
const DRAW_SEED:u64=73;
#[derive(Clone)]
struct Session{
    scope:Scope,epoch:u64,authority:Authority,
    bound:BTreeMap<Key,(Dimension,FarmRecord)>,retired:BTreeSet<Key>,
    #[cfg(feature="qa-normal-cow-playable-room")] created:BTreeMap<Key,Marker>,
    #[cfg(feature="qa-normal-egg-pending-stock")] pending:bool,
    #[cfg(feature="qa-normal-egg-pending-stock")] pending_mode:bool,
}
thread_local!{static SESSION:RefCell<Option<Session>>=const{RefCell::new(None)};}
struct CleanSession;impl Drop for CleanSession{fn drop(&mut self){SESSION.with(|v|*v.borrow_mut()=None);}}
fn session()->Option<Session>{SESSION.with(|v|v.borrow().clone())}
fn replace(value:Session){SESSION.with(|v|*v.borrow_mut()=Some(value))}
fn limits()->Limits{Limits{token_limit:20,history_limit:8,live_limit:8,stack_limit:1,mob_per_dim:[64;3],farm_per_dim:[32;3],horse_per_dim:[0;3]}}
fn path(a:&App)->Option<std::path::PathBuf>{
    let p=a.current_world.as_ref()?.save_path.clone();
    (profile::app_fixture_owns(&p)&&a.screen==ShellScreen::Playing&&a.loading.is_none()&&a.spawn_egg_room.is_none()).then_some(p)
}
fn checkpoint_path(a:&App)->Option<std::path::PathBuf>{
    if let Some(p)=path(a){return Some(p)}
    #[cfg(feature="qa-normal-cow-playable-room")]
    if profile::app_fixture_playable()&&a.screen==ShellScreen::Paused&&a.loading.is_none()&&a.spawn_egg_room.is_none(){
        let p=a.current_world.as_ref()?.save_path.clone();if profile::app_fixture_owns(&p){return Some(p)}
    }
    None
}
fn marker(row:&FarmRecord)->Option<Marker>{
    let Some(FarmExtra::NormalEggCow{instance,token})=row.extra else{return None};
    Some(Marker{instance:Instance::from_observed(instance)?,token})
}
fn archived(a:&App)->BTreeMap<Key,(Dimension,FarmRecord)>{
    std::iter::once(&a.world).chain(a.inactive.iter().map(|d|&d.world))
        .flat_map(|w|w.farm_records().into_iter().filter(|r|marker(r).is_some()).map(move|r|(Key::Mob(r.id),(w.dimension,r)))).collect()
}
/// Only for actual checkpoint or retirement, never the click admission:
/// exact previous checkpoint projection + private lifetime stamp, not
/// raw ID or mutable position/health comparison. Ordinary stale remains
/// refused. A retired row remains reserved until successful checkpoint.
fn checkpoint_survey(a:&App,s:&Session)->Survey{
    let mut r=a.normal_egg_owner_survey();
    let archive=archived(a);
    let mut allowed=BTreeSet::new();
    for b in r.blockers.iter().copied(){
        if b.owner!="FARM"||!matches!(b.why,Why::StaleMirror|Why::MissingMirror){continue}
        let Some(k)=b.key else{continue};
        let Some((dim,old))=s.bound.get(&k)else{continue};
        if *dim!=b.dim||archive.get(&k)!=Some(&(*dim,*old)){continue}
        let Some(stamp)=marker(old)else{continue};
        match r.bodies.get_mut(&k){
            Some(body) if b.why==Why::StaleMirror&&body.dimension==*dim&&body.kind==Kind::Mob(MobKind::Cow)&&body.marker==Some(stamp)=>{
                if !body.alive{body.farm_row=true;}allowed.insert(k);
            }
            None if b.why==Why::MissingMirror&&s.retired.contains(&k)=>{allowed.insert(k);}
            _=>{}
        }
    }
    r.blockers.retain(|b|!(b.owner=="FARM"&&matches!(b.why,Why::StaleMirror|Why::MissingMirror)&&b.key.is_some_and(|k|allowed.contains(&k))));
    #[cfg(feature="qa-normal-cow-playable-room")]
    for (key,stamp) in &s.created{
        // Unsaved lifetime is bound by the actual successful click.
        // It may die before first checkpoint; never infer from raw id.
        if let Some(b)=r.bodies.get_mut(key){
            if !b.alive&&b.marker==Some(*stamp)&&b.kind==Kind::Mob(MobKind::Cow)&&!s.bound.contains_key(key){b.farm_row=true;}
        }
    }
    r
}

#[cfg(feature="qa-normal-egg-pending-stock")]
fn pending_live_exact(a:&App)->bool{
    let expected=ItemStack::new(&a.items,spawn_egg::COW,1);
    if a.survival.mode!=GameMode::Survival||a.survival.is_dead()||a.survival.inventory.slots[0]!=Some(expected)
        ||a.survival.inventory.slots[1..].iter().any(Option::is_some)||a.survival.offhand().is_some()
        ||a.survival.armor.iter().any(Option::is_some)||a.survival.ender_storage().is_some()||a.survival.hive_bundles.has_archive()
        ||a.world.dimension!=Dimension::Overworld||a.eco.is_some()||a.eco_texto.is_some(){return false}
    if !profile::pending_world_eligible(&a.world,&a.tech)||!a.mobs.is_empty()||!a.drops.is_empty()
        ||!a.chests.is_empty()||!a.furnaces.is_empty()||!a.enchanting.is_empty()||!a.anvils.is_empty()||!a.brewing.is_empty()
        ||!a.endgame.projectiles.is_empty()||!a.horses.records().is_empty()||a.boats.records().next().is_some()
        ||a.carts.records().next().is_some()||a.cod.records().next().is_some(){return false}
    for d in &a.inactive{
        if !profile::pending_world_eligible(&d.world,&d.tech)||!d.mobs.is_empty()||!d.drops.is_empty()
            ||!d.chests.is_empty()||!d.furnaces.is_empty()||!d.enchanting.is_empty()||!d.anvils.is_empty()||!d.brewing.is_empty()
            ||!d.endgame.projectiles.is_empty()||!d.horses.records().is_empty()||d.boats.records().next().is_some()
            ||d.carts.records().next().is_some()||d.cod.records().next().is_some(){return false}
    }
    true
}

fn snapshot(a:&App,s:&Session,for_checkpoint:bool)->Result<Snapshot,origin::Rejected>{
    let r=if for_checkpoint{checkpoint_survey(a,s)}else{a.normal_egg_owner_survey()};
    let c=r.census(s.scope,s.epoch)?;
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if s.pending{
        if !pending_live_exact(a){return Err(origin::Rejected::Stack)}
        return s.authority.checkpoint(&c,&a.items,Coverage::AllOwners,[a.survival.inventory.slots[0].unwrap()])
    }
    s.authority.checkpoint(&c,&a.items,Coverage::AllOwners,[])
}
fn bind_after_actual_checkpoint(a:&App)->Result<(),String>{
    let p=checkpoint_path(a).ok_or("not fixture App")?;
    let saved=profile::app_fixture_read(&p).map_err(|e|e.to_string())?;
    let scope=Scope::Ordinary(saved.instance);
    let epoch=session().map_or(1,|s|s.epoch.saturating_add(1));
    let r=a.normal_egg_owner_survey();let c=r.census(scope,epoch).map_err(|e|format!("cold census {e:?}: {:?}",r.blockers))?;
    #[cfg(feature="qa-normal-egg-pending-stock")]
    let pending=!saved.items.is_empty();
    #[cfg(feature="qa-normal-egg-pending-stock")]
    let stacks=if pending{
        if !profile::app_fixture_pending_mode()||!pending_live_exact(a){return Err("pending cold holder mismatch".into())}
        vec![a.survival.inventory.slots[0].unwrap()]
    }else{Vec::new()};
    #[cfg(not(feature="qa-normal-egg-pending-stock"))]
    let stacks=Vec::<ItemStack>::new();
    let authority=Authority::restore_compact(scope,limits(),&c,saved.clone(),&a.items,Coverage::AllOwners,stacks).map_err(|e|format!("cold authority {e:?}"))?;
    let s=Session{scope,epoch,authority,bound:archived(a),retired:BTreeSet::new(),
        #[cfg(feature="qa-normal-cow-playable-room")] created:BTreeMap::new(),
        #[cfg(feature="qa-normal-egg-pending-stock")] pending,
        #[cfg(feature="qa-normal-egg-pending-stock")] pending_mode:profile::app_fixture_pending_mode(),
    };
    if snapshot(a,&s,false).map_err(|e|format!("cold projection {e:?}"))?!=saved{return Err("cold snapshot mismatch".into())}
    replace(s);Ok(())
}
#[cfg(test)]
fn initialize(a:&mut App,instance:Instance)->Result<(),String>{
    let p=path(a).ok_or("not fixture App")?;
    if profile::app_fixture_instance()!=Some(instance.raw())||session().is_some()||a.world.dimension!=Dimension::Overworld
        ||crate::farm_save::normal_header(a.world.farm_archive()){return Err("not fresh explicit fixture".into())}
    let scope=Scope::Ordinary(instance);let r=a.normal_egg_owner_survey();
    let c=r.census(scope,1).map_err(|e|format!("initial census {e:?}: {:?}",r.blockers))?;
    let authority=Authority::fresh_compact(scope,limits(),&c,&a.items).map_err(|e|format!("{e:?}"))?;
    let s=Session{scope,epoch:1,authority,bound:BTreeMap::new(),retired:BTreeSet::new(),
        #[cfg(feature="qa-normal-cow-playable-room")] created:BTreeMap::new(),
        #[cfg(feature="qa-normal-egg-pending-stock")] pending:profile::app_fixture_pending_mode(),
        #[cfg(feature="qa-normal-egg-pending-stock")] pending_mode:profile::app_fixture_pending_mode(),
    };
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if s.pending{
        if a.survival.inventory.slots.iter().any(Option::is_some){return Err("fresh fixture must not carry stock".into())}
        a.survival.inventory.selected=0;
        a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,spawn_egg::COW,1));
        if !pending_live_exact(a){return Err("initial pending holder not clean".into())}
    }
    let rows=a.world.farm_records();a.world.set_normal_egg_farm_schema(&rows,Some(instance.raw())).map_err(|e|format!("{e:?}"))?;
    replace(s);
    if !a.save_game(){return Err(a.error_message.clone())}
    assert!(profile::header(&p));
    bind_after_actual_checkpoint(a)
}
impl App{
    pub(crate) fn normal_cow_fixture_can_save(&self)->bool{
        let Some(path)=checkpoint_path(self)else{return false};let Some(s)=session()else{return false};
        if self.survival.mode!=GameMode::Survival{return false}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        if s.pending{if !s.pending_mode||!pending_live_exact(self){return false}}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        let no_pending=!s.pending;
        #[cfg(not(feature="qa-normal-egg-pending-stock"))] let no_pending=true;
        if no_pending&&(self.survival.inventory.slots.iter().flatten().any(|i|signed_room_item(i.item))
            ||self.survival.offhand().is_some_and(|i|signed_room_item(i.item))){return false}
        let Ok(saved)=snapshot(self,&s,true)else{return false};
        profile::app_fixture_set_snapshot(&path,&saved).is_ok()
    }
    pub(crate) fn normal_cow_fixture_click(&mut self){
        let Some(_)=path(self)else{return};let Some(mut s)=session()else{return};
        if self.survival.mode!=GameMode::Survival||!self.held_stack().is_some_and(|stack|stack.item==spawn_egg::COW&&stack.count==1){return}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        if s.pending_mode&&(!s.pending||self.survival.inventory.selected!=0||!pending_live_exact(self)){return}
        let mut draw=SchedulerRandom::direct_reference_seed(DRAW_SEED);
        let Ok(mut candidate)=self.prepare_normal_egg_detached(s.scope,s.epoch,&s.authority,Key::Mob(FIXTURE_KEY),&mut draw)else{return};
        let r=self.normal_egg_owner_survey();let Ok(c)=r.census(s.scope,s.epoch)else{return};
        let stamp=candidate.plan.marker();
        if !candidate.body.mark_normal_cow(stamp,true)||candidate.body.normal_cow_marker()!=Some(stamp)||candidate.body.egg_spawned(){return}
        let b=Body{key:Key::Mob(candidate.body.id),dimension:self.world.dimension,kind:Kind::Mob(MobKind::Cow),alive:candidate.body.health>0.,farm_row:candidate.body.farm_kept,marker:Some(stamp)};
        if s.authority.commit(&c,candidate.plan,b).is_err(){return}
        let Some(epoch)=s.epoch.checked_add(1)else{return};s.epoch=epoch;
        if candidate.next_inventory.held().is_some()||self.survival.inventory.held()!=Some(candidate.original)||self.mobs.try_reserve(1).is_err(){return}
        // All fallible checks complete: one actual native body, one slot
        // debit, one token. The ordinary QA use_counter is untouched.
        #[cfg(feature="qa-normal-egg-pending-stock")]
        if s.pending_mode{s.pending=false;}
        #[cfg(feature="qa-normal-cow-playable-room")]
        {s.created.insert(Key::Mob(candidate.body.id),stamp);}
        self.mobs.push(candidate.body);self.survival.inventory=candidate.next_inventory;replace(s);
        #[cfg(feature="qa-normal-cow-playable-room")]
        if self.normal_cow_playable_active(){crate::diag::info("NORMAL_COW_PLAYABLE_COW_CLICK_OK");}
    }
}
fn retire_dead_fixture(a:&App)->Result<(),String>{
    let mut s=session().ok_or("no fixture session")?;
    let r=checkpoint_survey(a,&s);let c=r.census(s.scope,s.epoch).map_err(|e|format!("retire census {e:?} {:?}",r.blockers))?;
    let b=r.bodies.get(&Key::Mob(FIXTURE_KEY)).ok_or("missing actual native Cow")?;
    if b.alive{return Err("still alive".into())}
    let stamp=b.marker.ok_or("missing actual lifetime")?;
    s.authority.retire(&c,stamp.token).map_err(|e|format!("retire {e:?}"))?;
    s.retired.insert(b.key);s.epoch+=1;replace(s);Ok(())
}

#[cfg(feature="qa-normal-cow-playable-room")]
impl App{
    pub(crate) fn normal_cow_playable_active(&self)->bool{
        profile::app_fixture_playable()&&self.current_world.as_ref().is_some_and(|e|profile::app_fixture_owns(&e.save_path))
    }
    pub(crate) fn normal_cow_pending_locked(&self)->bool{self.normal_cow_playable_active()&&session().is_none_or(|s|s.pending)}
    pub(crate) fn normal_cow_bind_playable(&mut self)->Result<(),String>{
        if !self.normal_cow_playable_active()||self.base_seed!=crate::render::normal_cow_playable::SEED||self.world.dimension!=Dimension::Overworld
            ||self.survival.mode!=GameMode::Survival||self.survival.is_dead()||self.eco.is_some()||self.eco_texto.is_some(){return Err("Escopo de vaca QA inválido".into())}
        #[cfg(feature="qa-native-world-clock")]
        if self.native_clock.is_some(){return Err("Relógio comum não autorizado na sala vaca QA".into())}
        // This inert disposable room owns one body only, not normal spawning.
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
        bind_after_actual_checkpoint(self)?;
        if self.normal_cow_pending_locked(){crate::diag::info("NORMAL_COW_PLAYABLE_OPEN_PENDING");}
        else{crate::diag::info("NORMAL_COW_PLAYABLE_OPEN_SPENT");}
        Ok(())
    }
    pub(crate) fn normal_cow_retire_before_native_update(&self)->Result<(),String>{
        if self.normal_cow_playable_active()&&self.mobs.iter().any(|m|m.normal_cow_marker().is_some()&&m.health<=0.){
            retire_dead_fixture(self)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{chunk::{Chunk,ChunkPos},save::PlayerSave};
    const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn open(entry:&crate::shell::WorldEntry)->Box<App>{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());
        a.load_save_from(&entry.save_path).unwrap();a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;a.ui_open=false;
        assert!(a.eco.is_none());assert!(a.spawn_egg_room.is_none());a
    }
    fn fixture()->(Scratch,crate::shell::WorldEntry,Box<App>){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-ordinary-cow-fixture-{}-{nonce}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let seed=197;let pos=Vec3::new(4.5,220.,6.5);let mut w=World::new(seed);
        w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));w.set_block_quiet(IVec3::new(4,219,4),crate::block::STONE);
        let nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
        let p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let raw=save::game_to_bytes_dimensions(seed,&w,Some(&p),&extras,&[(&nether,&extras),(&end,&extras)]);assert!(!raw.is_empty());
        let entry=create_world_entry(&root.join("mundos"),"Cow ordinary disposable",seed,GameMode::Survival.name()).unwrap();
        put(&entry.save_path,&raw).unwrap();let a=open(&entry);
        assert!(a.mobs.is_empty());(Scratch(root),entry,a)
    }
    fn aim_at(a:&mut App,block:crate::block::BlockId){
        let at=IVec3::new(4,219,4);
        for x in 3..=5{for z in 3..=7{for y in 220..=224{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
        a.world.set_block_quiet(at,block);
        aim(a,Vec3::new(4.5,220.,6.5),Vec3::new(4.5,if block==crate::block::STONE_SLAB_BOTTOM{219.49}else{219.99},4.5));
    }
    fn give(a:&mut App){a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,spawn_egg::COW,1));}
    fn exports(entry:&crate::shell::WorldEntry,name:&str){
        if let Some(root)=std::env::var_os("TC_NORMAL_COW_TRANSACTION_EXPORT"){
            let root=std::path::PathBuf::from(root);std::fs::create_dir_all(&root).unwrap();
            std::fs::copy(&entry.save_path,root.join(format!("{name}.dvxl"))).unwrap();
            if profile::header(&entry.save_path){std::fs::write(root.join(format!("{name}-stripped.dvxl")),profile::app_fixture_stripped(&entry.save_path).unwrap()).unwrap();}
        }
    }
    #[test]
    fn normal_cow_fixture_actual_click_debit_cold_death_and_reissue(){
        let (_scratch,entry,mut a)=fixture();let _clean=CleanSession;
        exports(&entry,"ordinary");
        // No capability: actual ordinary input still refuses.
        aim_at(&mut a,crate::block::STONE);give(&mut a);let prior=a.survival.inventory.clone();
        a.use_right(true);assert_eq!(a.survival.inventory,prior);assert!(a.mobs.is_empty());
        a.survival.inventory.slots[0]=None;
        let _cap=profile::begin_app_fixture(&entry.save_path,INSTANCE).unwrap();
        initialize(&mut a,Instance::from_observed(INSTANCE).unwrap()).unwrap();
        exports(&entry,"zero-initial");
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert!(a.mobs.is_empty());let use_counter=a.survival.use_counter;
        // Actual slab click refuses before candidate debit/body/authority.
        aim_at(&mut a,crate::block::STONE_SLAB_BOTTOM);give(&mut a);
        let inv=a.survival.inventory.clone();let prior_auth=session().unwrap().authority;
        let prior_file=std::fs::read(&entry.save_path).unwrap();
        a.use_right(true);assert_eq!(a.survival.inventory,inv);assert!(a.mobs.is_empty());
        assert_eq!(session().unwrap().authority,prior_auth);assert_eq!(std::fs::read(&entry.save_path).unwrap(),prior_file);
        aim_at(&mut a,crate::block::STONE);a.use_right(true);
        assert!(a.survival.inventory.held().is_none());assert_eq!(a.mobs.len(),1);
        let stamp=a.mobs[0].normal_cow_marker().unwrap();assert_eq!(stamp.instance.raw(),INSTANCE);assert_eq!(stamp.token,1);
        assert_eq!(a.mobs[0].id,FIXTURE_KEY);assert!(!a.mobs[0].egg_spawned());assert_eq!(a.survival.use_counter,use_counter);
        assert!(a.save_game(),"{}",a.error_message);bind_after_actual_checkpoint(&a).unwrap();exports(&entry,"live-one");
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].normal_cow_marker(),Some(stamp));
        assert!(a.mobs[0].source_farm_dimensions_selected());assert!(!a.mobs[0].egg_spawned());
        assert!(a.survival.inventory.held().is_none());
        // Actual native dead marker, explicit retirement before engine
        // removal. Existing native death step removes the physical body.
        a.mobs[0].health=0.;
        retire_dead_fixture(&a).unwrap();
        let outcome=crate::mobs::update_mobs(&mut a.mobs,&a.world,a.player.pos,false,0.,0.);
        assert!(outcome.deaths.iter().any(|d|d.id==FIXTURE_KEY&&d.kind==MobKind::Cow));assert!(a.mobs.is_empty());
        // Old archived lifetime still reserves key until real checkpoint.
        aim_at(&mut a,crate::block::STONE);give(&mut a);let inv=a.survival.inventory.clone();
        let prior_auth=session().unwrap().authority;a.use_right(true);
        assert_eq!(a.survival.inventory,inv);assert!(a.mobs.is_empty());assert_eq!(session().unwrap().authority,prior_auth);
        a.survival.inventory.slots[0]=None; // explicit fixture cleanup, not an admission debit
        assert!(a.save_game(),"{}",a.error_message);bind_after_actual_checkpoint(&a).unwrap();exports(&entry,"zero-retired");
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert!(a.mobs.is_empty());
        let s=session().unwrap();let snap=snapshot(&a,&s,false).unwrap();assert_eq!(snap.highwater,1);assert!(snap.issued.is_empty());
        aim_at(&mut a,crate::block::STONE);give(&mut a);a.use_right(true);
        assert!(a.survival.inventory.held().is_none());assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].id,FIXTURE_KEY);
        let second=a.mobs[0].normal_cow_marker().unwrap();assert_eq!(second.token,2);assert_ne!(second,stamp);
        assert_eq!(a.survival.use_counter,use_counter);
        assert!(a.save_game(),"{}",a.error_message);bind_after_actual_checkpoint(&a).unwrap();exports(&entry,"live-two");
        let a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].normal_cow_marker(),Some(second));assert!(a.survival.inventory.held().is_none());
        assert_eq!(snapshot(&a,&session().unwrap(),false).unwrap().highwater,2);
        let foreign=entry.dir.join("foreign.dvxl");std::fs::copy(&entry.save_path,&foreign).unwrap();assert!(prepare_open(&foreign).is_err());
        println!("NORMAL_COW_FIXTURE_APP_OK actual_right_clicks=2 survival_debits=2 actual_save_cold=4 native_marker=2 dead_receipt=1 reserved_until_checkpoint=1 compact_zero_highwater=1 same_key_new_token=1 invalid_unscoped_slab_stale_no_debit=3 prior_file_unchanged=1 generic_counter_unchanged=1 foreign_path_refused=1 no_creative_or_default=1");
    }
    #[cfg(feature="qa-normal-egg-pending-stock")]
    #[test]
    fn normal_cow_pending_actual_preclick_save_cold_and_atomic_consume(){
        let (_scratch,entry,mut a)=fixture();let _clean=CleanSession;
        exports(&entry,"pending-ordinary");
        let _cap=profile::begin_pending_app_fixture(&entry.save_path,INSTANCE).unwrap();
        initialize(&mut a,Instance::from_observed(INSTANCE).unwrap()).unwrap();
        exports(&entry,"pending-before");
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        let stock=ItemStack::new(&a.items,spawn_egg::COW,1);
        assert_eq!(a.survival.inventory.slots[0],Some(stock));assert!(a.mobs.is_empty());
        let s=session().unwrap();assert!(s.pending&&s.pending_mode);
        assert_eq!(snapshot(&a,&s,false).unwrap().items,[origin::StackClaim{item:spawn_egg::COW,count:1}]);
        // Selecting a different slot doesn't move ownership; an actual
        // pre-click save/reopen remains possible.
        a.survival.inventory.selected=1;assert!(a.save_game(),"{}",a.error_message);
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert_eq!(a.survival.inventory.slots[0],Some(stock));assert_eq!(a.survival.inventory.selected,1);
        let prior_file=std::fs::read(&entry.save_path).unwrap();let prior_auth=session().unwrap().authority;
        // Fixture-injected illegal holder states are not valid transfers.
        // Actual UI movement lock is a separate playable-room step.
        a.survival.inventory.slots[0]=None;a.survival.inventory.slots[1]=Some(stock);
        let prior=a.survival.inventory.clone();a.use_right(true);
        assert_eq!(a.survival.inventory,prior);assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),prior_file);
        a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;a.ui_open=false;
        a.survival.inventory.slots[1]=None;a.survival.inventory.slots[0]=Some(stock);a.survival.inventory.selected=0;
        a.survival.inventory.slots[2]=Some(stock);let inv=a.survival.inventory.clone();a.use_right(true);
        assert_eq!(a.survival.inventory,inv);assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),prior_file);
        a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;a.ui_open=false;a.survival.inventory.slots[2]=None;
        a.survival.inventory.slots[0]=None;a.drops.push(crate::drops::DroppedItem::new(stock,Vec3::new(4.5,220.,4.5),Vec3::ZERO));
        assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),prior_file);
        a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;a.ui_open=false;a.drops.clear();a.survival.inventory.slots[0]=Some(stock);
        a.tech.digital.ensure_drive(IVec3::new(9,220,9));let inv=a.survival.inventory.clone();a.use_right(true);
        assert_eq!(a.survival.inventory,inv);assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),prior_file);
        a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;a.ui_open=false;a.tech.digital.drives.clear();
        assert_eq!(session().unwrap().authority,prior_auth);assert!(session().unwrap().pending);assert!(a.mobs.is_empty());
        aim_at(&mut a,crate::block::STONE_SLAB_BOTTOM);let inv=a.survival.inventory.clone();a.use_right(true);
        assert_eq!(a.survival.inventory,inv);assert_eq!(session().unwrap().authority,prior_auth);assert!(session().unwrap().pending);
        aim_at(&mut a,crate::block::STONE);let use_counter=a.survival.use_counter;a.use_right(true);
        assert!(a.survival.inventory.held().is_none());assert_eq!(a.mobs.len(),1);
        assert_eq!(a.mobs[0].normal_cow_marker().unwrap().token,1);assert!(!session().unwrap().pending);
        assert_eq!(a.survival.use_counter,use_counter);
        assert!(a.save_game(),"{}",a.error_message);bind_after_actual_checkpoint(&a).unwrap();exports(&entry,"pending-after");
        let mut a=open(&entry);bind_after_actual_checkpoint(&a).unwrap();
        assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].normal_cow_marker().unwrap().token,1);
        assert!(a.survival.inventory.held().is_none());assert!(!session().unwrap().pending);
        let saved=std::fs::read(&entry.save_path).unwrap();let auth=session().unwrap().authority;
        give(&mut a);let inv=a.survival.inventory.clone();a.use_right(true);
        assert_eq!(a.survival.inventory,inv);assert_eq!(a.mobs.len(),1);assert_eq!(session().unwrap().authority,auth);
        assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),saved);
        println!("NORMAL_COW_PENDING_APP_OK actual_preclick_save_cold2=1 exactly_one_stock=1 wrong_slot_duplicate_drop_unknown_refused4=1 slab_no_debit=1 actual_click_debit_marker_token_claim=1 actual_postclick_cold=1 no_regrant_or_post_token1=1 prior_file_unchanged=1");
    }

}
