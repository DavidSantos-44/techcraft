//! Read-only actual-owner survey for Phase A Mob admission. No new body,
//! normal token binding, inventory debit, UI, format, or chunk loading.
//! A missing/stale/ambiguous physical owner blocks; separate typed horse
//! or index-only other carrier cannot itself collide with a Mob candidate.
use super::*;
use crate::{normal_egg_origin_core::{self as core,Body,Key,Kind,Scope,Coverage,Census,Authority,Prepared},
    horse::HorseFleet,endgame::EndgameState};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Why{Scope,Dimension,DuplicateBody,InvalidBody,DuplicateMirror,StaleMirror,MissingMirror,OpaqueReference,EcoAsync,EcoDormant,EcoProjection}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Blocker{owner:&'static str,dim:Dimension,key:Option<Key>,why:Why}
#[derive(Default,Debug)]
pub(super) struct Survey{
    bodies:BTreeMap<Key,Body>,reserved:BTreeSet<Key>,
    pub(super) blockers:Vec<Blocker>,horse_notes:Vec<Blocker>,
    scanned:BTreeSet<(u8,&'static str)>,mirror_count:usize,
    eco_cached:usize,separate_bodies:usize,parked:usize,
}
impl Survey{
    fn issue(&mut self,owner:&'static str,d:Dimension,key:Option<Key>,why:Why){
        let b=Blocker{owner,dim:d,key,why};
        if matches!(key,Some(Key::Horse(_))){self.horse_notes.push(b)}else{self.blockers.push(b)}
    }
    fn see(&mut self,owner:&'static str,d:Dimension){self.scanned.insert((d.id(),owner));}
    fn reserve(&mut self,k:Key){self.reserved.insert(k);}
    fn body(&mut self,owner:&'static str,b:Body,finite:bool){
        self.reserve(b.key);
        if !finite||matches!(b.key,Key::Mob(0)|Key::Horse(0)){
            self.issue(owner,b.dimension,Some(b.key),Why::InvalidBody);return
        }
        if self.bodies.contains_key(&b.key){
            self.issue(owner,b.dimension,Some(b.key),Why::DuplicateBody);return
        }
        self.bodies.insert(b.key,b);
    }
    // Dedup only a saved row whose exact owner-specific current projection
    // matches one and only one physical body. A stale row remains reserved.
    fn mirrors<T:PartialEq>(&mut self,owner:&'static str,d:Dimension,saved:&[T],current:&[T],key:impl Fn(&T)->Key){
        self.see(owner,d);let mut seen=BTreeSet::new();
        let mut index=BTreeMap::new();let mut ambiguous=BTreeSet::new();
        for r in current{let id=key(r);if index.insert(id,r).is_some(){ambiguous.insert(id);}}
        for r in saved{
            let id=key(r);self.reserve(id);
            if !seen.insert(id){self.issue(owner,d,Some(id),Why::DuplicateMirror);continue}
            let Some(body)=self.bodies.get(&id)else{self.issue(owner,d,Some(id),Why::MissingMirror);continue};
            if body.dimension!=d||ambiguous.contains(&id){self.issue(owner,d,Some(id),Why::DuplicateMirror);continue}
            match index.get(&id){
                Some(exact) if *exact==r=>self.mirror_count+=1,
                Some(_)=>self.issue(owner,d,Some(id),Why::StaleMirror),
                None=>self.issue(owner,d,Some(id),Why::StaleMirror),
            }
        }
    }
    fn opaque(&mut self,owner:&'static str,d:Dimension,ids:impl IntoIterator<Item=Key>){
        self.see(owner,d);
        for id in ids{self.reserve(id);self.issue(owner,d,Some(id),Why::OpaqueReference);}
    }
    fn reference(&mut self,owner:&'static str,d:Dimension,id:u64,kind:Option<MobKind>,must_exist:bool){
        if id==0{return}
        let k=Key::Mob(id);self.reserve(k);
        if must_exist&&!self.bodies.get(&k).is_some_and(|b|b.dimension==d&&b.alive&&kind.is_none_or(|m|b.kind==Kind::Mob(m))){
            self.issue(owner,d,Some(k),Why::OpaqueReference)
        }
    }
    /// Completeness here applies to Mob owners only. Horse aliases are
    /// separate diagnostics; no HorseId can reject a candidate MobId.
    /// Scope remains a future externally authenticated binding, not
    /// something minted by this read-only survey.
    fn census(&self,scope:Scope,epoch:u64)->Result<Census,core::Rejected>{
        if !self.blockers.is_empty(){return Err(core::Rejected::Incomplete)}
        Census::observed(scope,Coverage::MobOwners,epoch,self.bodies.values().copied().filter(|b|matches!(b.key,Key::Mob(_))))
    }
    fn preflight(&self,scope:Scope,epoch:u64,authority:&Authority,item:crate::item::ItemId,key:Key,dim:Dimension)->Result<Prepared,core::Rejected>{
        let c=self.census(scope,epoch)?;
        if self.reserved.contains(&key){return Err(core::Rejected::Duplicate)}
        authority.prepare(scope,&c,item,key,dim)
    }
}

fn scan_dimension(report:&mut Survey,w:&World,mobs:&[Mob],horses:&HorseFleet,cod:&crate::cod::CodFleet,
    boats:&crate::boat::BoatFleet,carts:&crate::minecart::CartFleet,end:&EndgameState,now:u64,items:&ItemRegistry){
    let d=w.dimension;
    report.see("live-mob",d);
    let current_farm=crate::farm_save::snapshot(mobs,now);
    let farm_keys:BTreeSet<_>=current_farm.iter().map(|r|r.id).collect();
    for m in mobs{
        #[cfg(feature="qa-normal-egg-cow-fixture")]
        let marker=m.normal_cow_marker();
        #[cfg(not(feature="qa-normal-egg-cow-fixture"))]
        let marker=None;
        #[cfg(feature="qa-normal-egg-cow-fixture")]
        if marker.is_some()&&!crate::save::normal_egg_profile::fixture_access(){report.issue("normal-cow-unbound",d,Some(Key::Mob(m.id)),Why::Scope)}
        report.body("live-mob",Body{key:Key::Mob(m.id),dimension:d,kind:Kind::Mob(m.kind),alive:m.health>0.,
            farm_row:farm_keys.contains(&m.id),marker},m.health.is_finite()&&crate::vehicle::finite(m.pos));
        if m.egg_spawned(){report.issue("signed-mob-origin",d,Some(Key::Mob(m.id)),Why::Scope);}
        #[cfg(feature="qa-creeper-egg-direct")] if m.creeper_egg_body(){report.issue("signed-creeper-origin",d,Some(Key::Mob(m.id)),Why::Scope);}
        // These private Mob target references have no complete read-only
        // accessor in delivered R7. Refuse the affected owner rather
        // than editing unrelated Mob/visual code or ignoring its refs.
        if matches!(m.kind,MobKind::Dolphin|MobKind::PolarBear|MobKind::Panda){
            report.issue("private-mob-anger-reference",d,Some(Key::Mob(m.id)),Why::OpaqueReference);
        }
        #[cfg(feature="qa-skeleton-trap-links")] if m.trap_rider{report.issue("signed-trap-rider",d,Some(Key::Mob(m.id)),Why::Scope);}
    }
    // FARM byte carrier is already validated by World normally. Still
    // fail closed instead of panicking/assuming empty if malformed.
    let farm=if w.farm_archive().is_empty(){Ok(Vec::new())}else{crate::farm_save::decode(w.farm_archive()).map(|v|v.0)};
    match farm{Ok(rows)=>report.mirrors("FARM",d,&rows,&current_farm,|r|Key::Mob(r.id)),Err(_)=>report.issue("FARM",d,None,Why::StaleMirror)}
    report.mirrors("squid",d,w.squid_records(),&crate::squid::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("wolf",d,w.wolf_records(),&crate::wolf::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("armadillo",d,w.armadillo_records(),&crate::armadillo::snapshot(mobs,now),|r|Key::Mob(r.id));
    report.mirrors("witch",d,w.witch_records(),&crate::witch::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("slime",d,w.slime_records(),&crate::slime::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("husk",d,w.husk_records(),&crate::husk::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("cave-spider",d,w.cave_spider_records(),&crate::cave_spider::snapshot(mobs),|r|Key::Mob(r.id));
    report.mirrors("stray",d,w.stray_records(),&crate::tipped_arrow::snapshot_strays(mobs),|r|Key::Mob(r.body.id));
    #[cfg(feature="qa-hut-cat-native")]report.mirrors("hut-cat",d,w.hut_cat_records(),&crate::hut_cat_native::snapshot(mobs),|r|Key::Mob(r.id));
    #[cfg(feature="qa-endermite-ordinary")]report.mirrors("endermite",d,w.ordinary_endermite_records(),&crate::endermite_ordinary::snapshot(mobs),|r|Key::Mob(r.body.id));
    #[cfg(feature="qa-parrot-archive")]report.mirrors("parrot",d,w.parrot_records(),&crate::parrot_archive::snapshot(mobs),|r|Key::Mob(r.body.id));
    #[cfg(feature="qa-ocelot-profile")]report.mirrors("ocelot",d,w.ocelot_records(),&crate::ocelot_record::snapshot(mobs),|r|Key::Mob(r.body.id));
    #[cfg(feature="qa-ocelot-breed-profile")]report.mirrors("ocelot-life",d,w.ocelot_lifecycles(),&crate::ocelot_lifecycle::snapshot(mobs),|r|Key::Mob(r.id));
    let tethers:Vec<_>=mobs.iter().filter(|m|m.health>0.&&m.eco_id.is_none()).filter_map(|m|m.leash.map(|anchor|crate::vela_corda::LeashRecord{mob_id:m.id,kind:m.kind,pos:m.pos,yaw:m.yaw,health:m.health,anchor})).collect();
    report.mirrors("leash",d,w.leash_archive(),&tethers,|r|Key::Mob(r.mob_id));
    let saddles:Vec<_>=mobs.iter().filter(|m|m.health>0.&&m.mount_saddled()).map(|m|m.id).collect();
    report.mirrors("pig-saddle",d,w.pig_saddle_ids(),&saddles,|id|Key::Mob(*id));
    // Structure Mob snapshots are physical owners too; detached scratch
    // projection calls existing serialization helper, not game state.
    let mut cerco=w.cerco.clone();cerco.snapshot(mobs);
    report.mirrors("raid",d,&w.cerco.membros,&cerco.membros,|r|Key::Mob(r.id));
    report.mirrors("mansion",d,&w.cerco.moradores_mansao,&cerco.moradores_mansao,|r|Key::Mob(r.id));
    #[cfg(feature="qa-masmorra")]{
        let mut detached=crate::masmorra::Estado::default();detached.guardar(mobs);
        report.mirrors("dungeon-spawner",d,&w.masmorra.registros,&detached.registros,|r|Key::Mob(r.1.id));
        // Silverfish Peixe has only position/health, index-targeted; not a Mob id.
        report.separate_bodies+=w.masmorra.peixes.len();
    }
    #[cfg(feature="qa-camaras")]{
        report.see("trial-member",d);
        // Existing owner query checks one id only; no complete private
        // arena member iterator exists. Known live members are reserved,
        // any room/members leave this owner incomplete.
        for m in mobs.iter().filter(|m|w.camaras.owns_trial_census_member(m.id)){report.reserve(Key::Mob(m.id));report.issue("trial-arena-private-members",d,Some(Key::Mob(m.id)),Why::OpaqueReference);}
        if !w.camaras.salas.is_empty(){report.issue("trial-arena-private-members",d,None,Why::OpaqueReference);}
    }
    #[cfg(feature="qa-cidade-ancestral")]{
        report.see("warden-interest",d);
        if let Some(g)=&w.cidade.guardiao{
            report.separate_bodies+=1;
            for target in &g.alvos{report.reference("warden-interest",d,target.id,None,false);}
        }
    }
    // Signed auxiliary references are kept reserved until their exact
    // current ownership can be proven. No blind dedup on numeric ID.
    #[cfg(feature="qa-armadillo-scute-archive")]report.opaque("armadillo-scute",d,w.armadillo_scute_records().iter().map(|r|Key::Mob(r.id)));
    #[cfg(feature="qa-goat-cooldown-profile")]report.opaque("goat-cooldown",d,w.goat_cooldowns.iter().map(|r|Key::Mob(r.id)));
    #[cfg(feature="qa-goat-ram-memory-profile")]report.opaque("goat-ram-memory",d,w.goat_ram_memories.iter().map(|r|Key::Mob(r.id)));
    #[cfg(feature="qa-skeleton-trap-profile")]report.opaque("trap-riders",d,w.skeleton_trap_archive().riders.iter().map(|r|Key::Mob(r.body.id)));
    #[cfg(feature="qa-skeleton-trap-gear-profile")]report.opaque("trap-gear",d,w.skeleton_gear_archive().iter().map(|r|Key::Mob(r.owner)));
    #[cfg(feature="qa-skeleton-trap-profile")] {
        report.see("trap-live-link",d);
        match horses.skeleton_trap_archive(&[],mobs,items){
            Some(a) if a.is_empty()=>{},
            Some(a)=>report.opaque("trap-live-link",d,a.riders.iter().map(|r|Key::Mob(r.body.id))),
            None=>report.issue("trap-live-link",d,None,Why::OpaqueReference),
        }
    }
    report.see("villager-farm",d);if let Some(f)=&w.villager_farm{for &id in f.inventories.keys(){report.reference("villager-farm",d,id,Some(MobKind::Villager),true);}}
    report.see("villager-breed",d);if let Some(f)=&w.villager_breed{for &id in f.records.keys(){report.reference("villager-breed",d,id,Some(MobKind::Villager),true);}}
    report.see("projectile-origin",d);for p in &end.projectiles{
        if let crate::endgame::ProjectileOrigin::Mob{id,..}=p.origin{report.reference("projectile-origin",d,id,None,false);}
    }
    // Horse domain represented separately, including ordinary base Horse.
    // Even equal numeric Mob/Horse ids are not a cross-domain collision.
    report.see("horse",d);for h in horses.records(){
        let kind=horses.equine(h.id).map_or(Kind::HorseOrdinary,|v|Kind::Horse(v.species()));
        report.body("horse",Body{key:Key::Horse(h.id),dimension:d,kind,alive:h.health>0.,farm_row:false,marker:None},h.health.is_finite()&&crate::vehicle::finite(h.pos));
    }
    report.mirrors("horse-body-mirror",d,w.horse_records(),horses.records(),|r|Key::Horse(r.id));
    #[cfg(feature="qa-horse-life-native")]if let Some(old)=w.horse_life_archive(){
        match horses.native_archive(){Some(cur)=>report.mirrors("horse-life",d,&old.records,&cur.records,|r|Key::Horse(r.id)),None=>for r in &old.records{report.issue("horse-life",d,Some(Key::Horse(r.id)),Why::StaleMirror);}}
    }
    #[cfg(feature="qa-equine-cargo-profile")]match horses.equine_archive(items){Ok(cur)=>report.mirrors("horse-variant",d,w.equine_archive(),&cur,|r|Key::Horse(r.id)),Err(_)=>for r in w.equine_archive(){report.issue("horse-variant",d,Some(Key::Horse(r.id)),Why::StaleMirror);}}
    // Typed/index-only carriers do not own Mob.id. Their numeric ids,
    // where present, are independent (u32 on fish/bee/vehicles).
    report.see("separate-native-domains",d);
    report.separate_bodies+=cod.records().count()+boats.records().count()+carts.records().count()+w.bees.bees.len()
        +w.item_frames().len()+w.paintings().len()+w.armor_stands().len()+usize::from(end.boss.is_some());
    #[cfg(feature="qa-aldeia")] {report.separate_bodies+=w.aldeia.lhamas.len()+usize::from(w.aldeia.visita.is_some());}
}

impl App{
    pub(super) fn normal_egg_owner_survey(&self)->Survey{
        let mut r=Survey::default();let d=self.world.dimension;
        let mut scoped=self.spawn_egg_room.is_some()||self.shulker_session.is_some()||self.city_profile.is_some();
        #[cfg(feature="qa-skeleton-trap-app")] {scoped|=self.skeleton_trap.is_some();}
        #[cfg(feature="qa-bat-native")] {scoped|=self.bat_session.is_some();}
        #[cfg(feature="qa-endermite-native")] {scoped|=self.endermite_session.is_some();}
        #[cfg(feature="qa-parrot-native-app")] {scoped|=self.parrot_room.is_some();}
        #[cfg(feature="qa-ocelot-app")] {scoped|=self.ocelot_session.is_some();}
        #[cfg(feature="qa-ocelot-breed-app")] {scoped|=self.ocelot_breed_session.is_some();}
        #[cfg(feature="qa-ocelot-natural-app")] {scoped|=self.ocelot_natural_session.is_some();}
        #[cfg(feature="qa-goat-native-ram-app")] {scoped|=self.goat_native_session.is_some();}
        #[cfg(feature="qa-armadillo-scute-app")] {scoped|=self.armadillo_scute_room.is_some();}
        let screen_ok=self.screen==ShellScreen::Playing;
        #[cfg(feature="qa-normal-cow-playable-room")]
        let screen_ok=screen_ok||(self.screen==ShellScreen::Paused&&crate::save::normal_egg_profile::app_fixture_playable()
            &&self.current_world.as_ref().is_some_and(|e|crate::save::normal_egg_profile::app_fixture_owns(&e.save_path)));
        if scoped||self.current_world.is_none()||!screen_ok||self.loading.is_some(){
            r.issue("App-scope",d,None,Why::Scope);
        }
        if let Some(e)=&self.current_world{
            if claims(&e.save_path){r.issue("signed-save-claim",d,None,Why::Scope);}
            #[cfg(feature="qa-skeleton-egg-app")]if equine_egg_app::claims(&e.save_path){r.issue("signed-equine-claim",d,None,Why::Scope);}
        }
        let mut dimensions=BTreeSet::new();
        dimensions.insert(d.id());
        if self.world.seed!=d.seed_for(self.base_seed){r.issue("active-world",d,None,Why::Dimension);}
        scan_dimension(&mut r,&self.world,&self.mobs,&self.horses,&self.cod,&self.boats,&self.carts,&self.endgame,self.farm_clock,&self.items);
        for s in &self.inactive{
            if s.dimension!=s.world.dimension||!dimensions.insert(s.dimension.id())||s.world.seed!=s.dimension.seed_for(self.base_seed){
                r.issue("inactive-world",s.dimension,None,Why::Dimension);
            }
            scan_dimension(&mut r,&s.world,&s.mobs,&s.horses,&s.cod,&s.boats,&s.carts,&s.endgame,self.farm_clock,&self.items);
        }
        if dimensions.len()!=3{r.issue("dimension-set",d,None,Why::Dimension);}
        #[cfg(feature="qa-parrot-shoulder-app")]{
            r.see("parrot-shoulder",d);
            if !self.parrot_shoulders.valid(){r.issue("parrot-shoulder",d,None,Why::InvalidBody);}
            for p in self.parrot_shoulders.slots.iter().flatten(){
                r.body("parrot-shoulder",Body{key:Key::Mob(p.body.id),dimension:d,kind:Kind::Mob(MobKind::Parrot),
                    alive:p.body.floats[7]>0.,farm_row:false,marker:None},p.body.floats.iter().all(|v|v.is_finite()));r.parked+=1;
            }
        }
        #[cfg(feature="qa-parrot-native-app")]{
            r.see("parrot-flight-ref",d);
            for &id in self.parrot_flights.keys(){r.reference("parrot-flight-ref",d,id,Some(MobKind::Parrot),true);}
        }
        // ECO materializes actual Mob.id = base|identity. Published
        // snapshot is read-only and not a barrier: never mark complete
        // while asynchronous worker or dormant saved ecology exists.
        r.see("ECO",Dimension::Overworld);
        let eco_base=crate::ecossistema::ECO_MOB_ID_BASE;
        if let Some(eco)=&self.eco{
            r.issue("ECO-worker",Dimension::Overworld,None,Why::EcoAsync);
            if let Some(snapshot)=eco.atual(){
                for a in &snapshot.animais{r.reserve(Key::Mob(eco_base|a.id));r.eco_cached+=1;}
            }
        }else if let Some(text)=self.eco_texto.as_deref(){
            r.issue("ECO-cold-text",Dimension::Overworld,None,Why::EcoDormant);
            if let Ok(model)=crate::ecossistema::EcoWorld::load_text(text){
                for a in model.animals(){r.reserve(Key::Mob(eco_base|a.id));r.eco_cached+=1;}
            }
        }
        for m in self.mobs.iter().chain(self.inactive.iter().flat_map(|s|s.mobs.iter())){
            if let Some(id)=m.eco_id{
                r.reserve(Key::Mob(eco_base|id));
                if m.id!=(eco_base|id)||self.eco.is_none(){
                    r.issue("ECO-projection",Dimension::Overworld,Some(Key::Mob(m.id)),Why::EcoProjection);
                }
            }
        }
        r
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{normal_egg_origin_core::{Instance,Limits},chunk::{Chunk,ChunkPos},math::Vec3,save::PlayerSave,ecossistema::{EcoWorld,ClienteEco,ECO_MOB_ID_BASE}};
    pub(super) fn scope()->Scope{Scope::Ordinary(Instance::from_observed(91).unwrap())}
    pub(super) fn limits()->Limits{Limits{token_limit:20,history_limit:20,live_limit:8,stack_limit:8,
        mob_per_dim:[64;3],farm_per_dim:[32;3],horse_per_dim:[0;3]}}
    fn body(kind:MobKind,id:u64,pos:Vec3)->Mob{Mob::new(kind,pos,id)}
    pub(super) fn current(a:&App)->[(u8,usize);3]{
        let mut v=vec![(a.world.dimension.id(),a.world.chunk_count())];
        v.extend(a.inactive.iter().map(|s|(s.dimension.id(),s.world.chunk_count())));v.sort_unstable();v.try_into().unwrap()
    }
    pub(super) struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn normal_fixture()->(Scratch,Box<App>){normal_fixture_with_seed(197)}
    pub(super) fn normal_fixture_with_seed(seed:u64)->(Scratch,Box<App>){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("tc-normal-owner-census-{}-{nonce}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let pos=Vec3::new(8.5,220.,8.5);
        let mut world=World::new(seed);world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let mut nether=World::new_dimension(seed,Dimension::Infernal);nether.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let end=World::new_dimension(seed,Dimension::Final);
        let mut cow=body(MobKind::Cow,81,pos);cow.farm_kept=true;
        let mut pig=body(MobKind::Pig,83,pos);pig.farm_kept=true;
        let wolf=body(MobKind::Wolf,85,pos);
        assert!(world.set_farm_records(&crate::farm_save::snapshot(&[cow],0)).is_ok());
        assert!(nether.set_farm_records(&crate::farm_save::snapshot(&[pig],0)).is_ok());
        assert!(world.set_wolf_records(&crate::wolf::snapshot(&[wolf])));
        // Same numeric id in a genuinely distinct native horse carrier.
        assert!(world.set_horse_records(&[crate::horse::HorseRecord{id:81,pos,yaw:0.,temper:0,tamed:false,saddled:false,health:15.,armor:None},crate::horse::HorseRecord{id:103,pos,yaw:0.,temper:0,tamed:false,saddled:false,health:15.,armor:None}]));
        let p=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let raw=save::game_to_bytes_dimensions(seed,&world,Some(&p),&extras,&[(&nether,&extras),(&end,&extras)]);assert!(!raw.is_empty());
        let cold=save::game_from_bytes(&raw).unwrap();
        assert_eq!(cold.world.farm_records().len(),1);assert_eq!(cold.world.wolf_records().len(),1);
        assert_eq!(cold.world.horse_records().len(),2);assert_eq!(cold.others.iter().find(|s|s.dimension==Dimension::Infernal).unwrap().world.farm_records().len(),1);
        let entry=create_world_entry(&root.join("mundos"),"Censo normal descartável",seed,GameMode::Survival.name()).unwrap();
        put(&entry.save_path,&raw).unwrap();
        let mut app=Box::new(App::build(AudioEngine::silent_for_test));app.current_world=Some(entry.clone());
        app.load_save_from(&entry.save_path).unwrap();
        app.screen=ShellScreen::Playing;app.loading=None;app.eco=None;
        assert_eq!(app.base_seed,seed);assert!(app.mobs.iter().any(|m|m.id==81&&m.kind==MobKind::Cow));
        assert!(app.mobs.iter().any(|m|m.id==85&&m.kind==MobKind::Wolf));
        assert!(app.world.wolf_records().is_empty()); // actual load consumed this native owner
        assert!(app.world.farm_records().iter().any(|r|r.id==81)); // actual load retained FARM mirror
        assert!(app.inactive.iter().find(|s|s.dimension==Dimension::Infernal).unwrap().mobs.iter().any(|m|m.id==83));
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),raw);
        (Scratch(root),app)
    }
    #[test]
    fn normal_egg_origin_census_actual_app_load_and_preflight(){
        let (_scratch,mut app)=normal_fixture();
        let before=current(&app);
        let survey=app.normal_egg_owner_survey();
        assert!(survey.blockers.is_empty(),"unexpected blockers {:?}",survey.blockers);
        assert_eq!(survey.mirror_count,2);assert!(survey.bodies.contains_key(&Key::Mob(81)));assert!(survey.bodies.contains_key(&Key::Horse(81)));
        assert!(survey.scanned.contains(&(Dimension::Infernal.id(),"FARM")));
        assert!(survey.scanned.contains(&(Dimension::Final.id(),"ocelot")));
        assert!(survey.scanned.contains(&(Dimension::Overworld.id(),"wolf")));
        let c=survey.census(scope(),1).unwrap(); // fixture supplies ordinary instance; not runtime activation
        let authority=Authority::fresh(scope(),limits(),&c,&app.items,Coverage::AllOwners,[]).unwrap();
        let before_authority=authority.clone();let inv=app.survival.inventory.clone();let counter=app.survival.use_counter;
        let n=app.mobs.len();let five=[spawn_egg::CHICKEN,spawn_egg::COW,spawn_egg::PIG,spawn_egg::RABBIT,spawn_egg::SHEEP];
        for (i,item) in five.into_iter().enumerate(){
            let plan=survey.preflight(scope(),1,&authority,item,Key::Mob(101+2*i as u64),Dimension::Overworld).unwrap();
            assert_eq!(plan.claim().token,1);
        }
        assert_eq!(survey.preflight(scope(),1,&authority,spawn_egg::COW,Key::Mob(83),Dimension::Overworld),Err(core::Rejected::Duplicate));
        assert_eq!(survey.preflight(scope(),1,&authority,spawn_egg::COW,Key::Horse(81),Dimension::Overworld),Err(core::Rejected::Duplicate));
        assert_eq!(authority,before_authority);assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.use_counter,counter);
        assert_eq!(app.mobs.len(),n);assert_eq!(before,current(&app));
        // Stored mirror remains stale after actual body changes: don't
        // guess equality of origin by raw id, and don't rehydrate.
        let i=app.mobs.iter().position(|m|m.id==81).unwrap();let hp=app.mobs[i].health;
        app.mobs[i].health=hp-1.;
        let stale=app.normal_egg_owner_survey();
        assert!(stale.blockers.iter().any(|b|b.owner=="FARM"&&b.key==Some(Key::Mob(81))&&b.why==Why::StaleMirror));
        assert_eq!(stale.preflight(scope(),2,&authority,spawn_egg::COW,Key::Mob(109),Dimension::Overworld),Err(core::Rejected::Incomplete));
        app.mobs[i].health=hp;
        let farm=app.world.farm_records();let mut with_orphan=farm.clone();
        let mut ghost=body(MobKind::Cow,89,Vec3::new(8.5,220.,8.5));ghost.farm_kept=true;
        with_orphan.extend(crate::farm_save::snapshot(&[ghost],0));assert!(app.world.set_farm_records(&with_orphan).is_ok());
        let orphan=app.normal_egg_owner_survey();
        assert!(orphan.reserved.contains(&Key::Mob(89)));assert!(orphan.blockers.iter().any(|b|b.why==Why::MissingMirror&&b.key==Some(Key::Mob(89))));
        assert!(app.world.set_farm_records(&farm).is_ok());
        let mut even=body(MobKind::Cow,91,Vec3::new(8.5,220.,8.5));even.id=90;
        app.inactive.iter_mut().find(|s|s.dimension==Dimension::Final).unwrap().mobs.push(even);
        let observed=app.normal_egg_owner_survey();
        assert!(observed.blockers.is_empty());assert!(observed.bodies.contains_key(&Key::Mob(90)));
        assert_eq!(observed.preflight(scope(),3,&authority,spawn_egg::COW,Key::Mob(92),Dimension::Overworld),Err(core::Rejected::Identity));
        let duplicate=app.mobs[i];
        app.inactive.iter_mut().find(|s|s.dimension==Dimension::Final).unwrap().mobs.push(duplicate);
        let dup=app.normal_egg_owner_survey();assert!(dup.blockers.iter().any(|b|b.why==Why::DuplicateBody&&b.key==Some(Key::Mob(81))));
        assert_eq!(dup.preflight(scope(),4,&authority,spawn_egg::COW,Key::Mob(109),Dimension::Overworld),Err(core::Rejected::Incomplete));
        assert_eq!(before,current(&app));assert_eq!(authority,before_authority);
        println!("NORMAL_EGG_CENSUS_APP_OK actual_save_load=1 live_active_inactive=3 exact_FARM_mirror=2 horse_typed_overlap=1 fixture_preflight5=1 stale_orphan_duplicate_refused=3 even_observed_not_candidate=1 no_mutation_no_chunk_load=1");
    }
    #[test]
    fn normal_egg_origin_census_worker_and_projectile_reservation(){
        let (_scratch,mut app)=normal_fixture();
        let before=current(&app);
        let s=app.normal_egg_owner_survey();assert!(s.blockers.is_empty());
        let c=s.census(scope(),1).unwrap();let authority=Authority::fresh(scope(),limits(),&c,&app.items,Coverage::AllOwners,[]).unwrap();
        let mut shot=Projectile::skeleton_arrow(Vec3::new(5.,220.,5.),Vec3::new(6.,220.,5.));
        shot.origin=crate::endgame::ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:201};app.endgame.projectiles.push(shot);
        let refs=app.normal_egg_owner_survey();assert!(refs.blockers.is_empty());assert!(refs.reserved.contains(&Key::Mob(201)));
        assert_eq!(refs.preflight(scope(),2,&authority,spawn_egg::COW,Key::Mob(201),Dimension::Overworld),Err(core::Rejected::Duplicate));
        let mut model=EcoWorld::new(app.base_seed);
        for x in 0..8{model.garantir_regiao((x,0));if model.animals().iter().any(|a|a.id&1==0){break}}
        let id=model.animals().iter().find(|a|a.id&1==0).unwrap().id;
        let text=model.save_text();
        app.eco_texto=Some(text.clone());
        let dormant=app.normal_egg_owner_survey();assert!(dormant.blockers.iter().any(|b|b.why==Why::EcoDormant));
        assert!(dormant.reserved.contains(&Key::Mob(ECO_MOB_ID_BASE|id)));
        app.eco=Some(ClienteEco::novo(app.base_seed,Some(&text)));
        let cached=app.eco.as_ref().unwrap().atual().unwrap().animais.len();
        let async_view=app.normal_egg_owner_survey();
        assert!(async_view.blockers.iter().any(|b|b.why==Why::EcoAsync));
        assert_eq!(async_view.eco_cached,cached);assert!(async_view.reserved.contains(&Key::Mob(ECO_MOB_ID_BASE|id)));
        assert_eq!(async_view.preflight(scope(),3,&authority,spawn_egg::COW,Key::Mob(203),Dimension::Overworld),Err(core::Rejected::Incomplete));
        assert_eq!(app.eco.as_ref().unwrap().atual().unwrap().animais.len(),cached);
        assert_eq!(before,current(&app));
        println!("NORMAL_EGG_CENSUS_ECO_OK projectile_owner_reserved=1 dormant_ECO_ids=1 actual_worker_cached=1 even_projection_id=1 async_refused=1 no_poll_no_chunk_load=1");
    }
}

#[cfg(feature="qa-normal-egg-detached-candidate")]
#[path="normal_egg_detached_candidate.rs"] mod normal_egg_detached_candidate;

#[cfg(test)]
#[path="normal_egg_owner_lifecycle.rs"] mod normal_egg_owner_lifecycle;

#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
#[path="normal_egg_cow_fixture.rs"] pub(super) mod normal_egg_cow_fixture;

#[cfg(all(test,feature="qa-normal-egg-placement-contract"))]
#[path="normal_egg_placement_contract.rs"] pub(super) mod normal_egg_placement_contract;
