//! Detached Phase A candidate transaction prerequisite only. Uses the
//! real ordinary player's ray, verified signed-common body kernel on a
//! scratch vector and scratch inventory, and successful read-only survey.
//! No App insert, debit, origin marker, persistent token or ordinary UI.
use super::*;
use crate::{spawn_egg_farm::{self,Site,Receipt},slime_spawn::NaturalDraws,
    item::{Inventory,ItemStack},math::{Aabb,Vec3,IVec3}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum CandidateRejected{Authority(core::Rejected),Held,Site,Geometry,Occupied,UnsupportedCarrier,Kernel(spawn_egg_farm::Rejected),DetachedMismatch}

pub(super) struct DetachedCandidate{
    pub(super) plan:Prepared,pub(super) receipt:Receipt,pub(super) body:Mob,
    pub(super) original:ItemStack,pub(super) selected:usize,pub(super) next_inventory:Inventory,
}
impl App{
    /// Candidate is returned only on explicit external fixture authority.
    /// Source RNG owner is intentionally supplied by caller, not guessed
    /// from the real use_counter. None of this is an App input route.
    pub(super) fn prepare_normal_egg_detached(&self,scope:Scope,epoch:u64,authority:&Authority,key:Key,
        draw:&mut impl NaturalDraws)->Result<DetachedCandidate,CandidateRejected>{
        let reject=CandidateRejected::Authority;
        if self.survival.is_dead()||self.player.seated{return Err(CandidateRejected::Held)}
        let original=self.held_stack().ok_or(CandidateRejected::Held)?;
        let selected=self.survival.inventory.selected;
        if self.survival.inventory.held()!=Some(original)||!spawn_egg_farm::plain(original)
            ||!crate::item::persistable_stack(original,&self.items){return Err(CandidateRejected::Held)}
        #[cfg(feature="qa-item-components-live")]if !original.components.is_empty(){return Err(CandidateRejected::Held)}
        let survey=self.normal_egg_owner_survey();
        let plan=survey.preflight(scope,epoch,authority,original.item,key,self.world.dimension).map_err(reject)?;
        let Key::Mob(id)=key else{return Err(CandidateRejected::Authority(core::Rejected::Identity))};
        let Kind::Mob(kind)=plan.claim().kind else{return Err(CandidateRejected::Authority(core::Rejected::Unsupported))};
        let mode=self.survival.mode;let eye=self.player.eye();let dir=self.player.look_dir();
        let Site::Block{clicked,face}=spawn_egg_farm::ray_site(&self.world,&self.mobs,mode,eye,dir).map_err(CandidateRejected::Kernel)?
            else{return Err(CandidateRejected::Site)};
        // First ordinary proof is full solid top, not a claim of complete
        // getYOffset/offspring/side/slab/liquid/cage/dispenser behavior.
        if face!=IVec3::new(0,1,0)||!self.world.is_resident(clicked)||spawn_egg_farm::station(&self.world,self.world.get_block(clicked)){return Err(CandidateRejected::Site)}
        let base=Vec3::new(clicked.x as f32,clicked.y as f32,clicked.z as f32);
        let boxes=self.world.collision_boxes(clicked);
        if boxes.len()!=1||boxes[0].min!=base||boxes[0].max!=base+Vec3::new(1.,1.,1.){return Err(CandidateRejected::Geometry)}
        // Real horse AABB and ray are a separate typed carrier. Other
        // physical owners lack a complete shared normal ray/shape proof;
        // refuse while present in this active dimension rather than
        // inventing a collision or globally suppressing their scheduler.
        let mut unsupported=self.cod.records().next().is_some()||self.boats.records().next().is_some()
            ||self.carts.records().next().is_some()||!self.world.bees.bees.is_empty()
            ||!self.world.item_frames().is_empty()||!self.world.paintings().is_empty()||!self.world.armor_stands().is_empty()
            ||self.endgame.boss.is_some()||self.endgame.shulkers.records().len()!=0||self.wither.is_some();
        #[cfg(feature="qa-masmorra")] {unsupported|=!self.world.masmorra.peixes.is_empty();}
        #[cfg(feature="qa-cidade-ancestral")] {unsupported|=self.world.cidade.guardiao.is_some();}
        #[cfg(feature="qa-aldeia")] {unsupported|=self.world.aldeia.visita.is_some()||!self.world.aldeia.lhamas.is_empty();}
        if unsupported{return Err(CandidateRejected::UnsupportedCarrier)}
        let block_reach=if mode.is_creative(){5.}else{4.5};let entity_reach=if mode.is_creative(){5.}else{3.};
        let ray=crate::raycast::raycast_selection(&self.world,eye,dir,block_reach).ok_or(CandidateRejected::Site)?;
        if ray.block!=clicked||ray.normal!=face{return Err(CandidateRejected::Site)}
        let unknown=crate::raycast::spawn_egg_unknown_distance(&self.world,eye,dir,block_reach).unwrap_or(f32::INFINITY);
        let limit=ray.distance.min(entity_reach).min(unknown);
        if self.horses.records().iter().filter(|h|h.health>0.).any(|h|crate::endgame::ray_hit_aabb(self.horses.body_for(h),eye,dir,limit).is_some()){return Err(CandidateRejected::Occupied)}
        // Source-selected adult hitbox from the existing native engine,
        // no finalizer/draw yet. Only the detached full-top target and
        // its one-block vertical sweep are within the proven route.
        let pos=base+Vec3::new(0.5,1.,0.5);
        let mut geometry=Mob::new(kind,pos,id);
        if !geometry.select_source_farm_dimensions(){return Err(CandidateRejected::Geometry)}
        let bb=geometry.aabb();let swept=Aabb{min:bb.min,max:bb.max+Vec3::new(0.,1.,0.)};
        if crate::vehicle::blocked(&self.world,swept,true){return Err(CandidateRejected::Geometry)}
        if self.player.aabb().intersects(bb)||self.mobs.iter().filter(|m|m.health>0.).any(|m|m.aabb().intersects(bb))
            ||self.horses.records().iter().filter(|h|h.health>0.).any(|h|self.horses.body_for(h).intersects(bb)){return Err(CandidateRejected::Occupied)}
        // The exact existing kernel operates solely on detached native
        // vector and slots. Core already checked declared owner capacity;
        // this local limit allows exactly one append, no new gameplay cap.
        let mut scratch=self.mobs.clone();let mut next_inventory=self.survival.inventory.clone();
        let cap=scratch.len().checked_add(1).ok_or(CandidateRejected::Geometry)?;
        let receipt=spawn_egg_farm::use_egg(&self.world,&mut scratch,&mut next_inventory,mode,Site::Block{clicked,face},id,self.farm_clock,cap,draw)
            .map_err(CandidateRejected::Kernel)?;
        let body=scratch.pop().ok_or(CandidateRejected::DetachedMismatch)?;
        let mut expected=self.survival.inventory.clone();
        if !mode.is_creative()&&!expected.consume_from(selected,1){return Err(CandidateRejected::DetachedMismatch)}
        if scratch.len()!=self.mobs.len()||scratch.iter().zip(&self.mobs).any(|(m,old)|m.id!=old.id||m.pos!=old.pos||m.kind!=old.kind||m.health!=old.health)
            ||body.id!=id||body.kind!=kind||body.pos!=pos||body.aabb()!=bb||body.is_juvenile()
            ||body.eco_id.is_some()||!body.egg_spawned()||!body.farm_kept
            ||receipt.id!=id||receipt.kind!=kind||receipt.pos!=pos||receipt.baby||receipt.consumed==mode.is_creative()
            ||next_inventory!=expected{return Err(CandidateRejected::DetachedMismatch)}
        // This is still the *existing selected kernel* marker in a local
        // body. Normal carrier marker and token commit are not present.
        Ok(DetachedCandidate{plan,receipt,body,original,selected,next_inventory})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::tests::{normal_fixture_with_seed,current,scope,limits};
    use crate::slime_spawn::SchedulerRandom;
    struct Draws{rng:SchedulerRandom,calls:usize}
    impl Draws{fn new(seed:u64)->Self{Self{rng:SchedulerRandom::direct_reference_seed(seed),calls:0}}}
    impl NaturalDraws for Draws{
        fn bounded(&mut self,n:u32)->Option<u32>{self.calls+=1;self.rng.bounded(n)}
        fn unit(&mut self)->Option<f32>{self.calls+=1;self.rng.unit()}
    }
    fn place_and_aim(app:&mut App,at:IVec3,block:crate::block::BlockId){
        // Disposable actual App world fixture only; survey never writes.
        for x in at.x-1..=at.x+1{for z in at.z-1..=at.z+3{for y in 220..=224{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
        app.world.set_block_quiet(at,block);
        let feet=Vec3::new(at.x as f32+0.5,220.,at.z as f32+2.5);
        aim(app,feet,Vec3::new(at.x as f32+0.5,219.99,at.z as f32+0.5));
    }
    fn give(app:&mut App,id:crate::item::ItemId,mode:GameMode){
        // Explicit injection for a test; normal UI still hides the eggs.
        app.survival.mode=mode;app.survival.inventory.selected=0;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,id,2));
    }
    fn seed()->u64{(197..400).find(|&s|crate::biome::biome_at(s,4,4)!=crate::biome::Biome::Mountains).unwrap()}
    #[test]
    fn normal_egg_detached_actual_five_body_slot_preparation(){
        let (_scratch,mut a)=normal_fixture_with_seed(seed());
        let at=IVec3::new(4,219,4);place_and_aim(&mut a,at,crate::block::STONE);
        let s=scope();let census=a.normal_egg_owner_survey().census(s,1).unwrap();
        let authority=Authority::fresh(s,limits(),&census,&a.items,Coverage::AllOwners,[]).unwrap();
        let prior=authority.clone();let chunks=current(&a);
        let bodies:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health)).collect();
        let horses=a.horses.records().to_vec();let counter=a.survival.use_counter;
        let five=[spawn_egg::CHICKEN,spawn_egg::COW,spawn_egg::PIG,spawn_egg::RABBIT,spawn_egg::SHEEP];
        for mode in [GameMode::Survival,GameMode::Creative]{
            for (i,item) in five.into_iter().enumerate(){
                give(&mut a,item,mode);let inv=a.survival.inventory.clone();let mut draw=Draws::new(73+i as u64);
                let id=301+2*i as u64;
                let candidate=a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(id),&mut draw).unwrap_or_else(|e|panic!("candidate {:?}: {e:?}",item));
                assert_eq!(candidate.plan.claim().token,1);assert_eq!(candidate.body.id,id);
                assert_eq!(candidate.body.kind,spawn_egg::by_item(item).unwrap().kind);
                assert_eq!(candidate.body.pos,Vec3::new(4.5,220.,4.5));
                assert!(!candidate.receipt.baby&&candidate.body.farm_kept&&candidate.body.egg_spawned());
                assert_eq!(candidate.original,inv.held().unwrap());assert_eq!(candidate.selected,0);
                assert_eq!(candidate.next_inventory.held().unwrap().count,if mode.is_creative(){2}else{1});
                assert_eq!(candidate.receipt.consumed,!mode.is_creative());assert!(draw.calls>0);
                if item==spawn_egg::RABBIT{assert!(candidate.body.egg_rabbit_variant().is_some());}
                if item==spawn_egg::CHICKEN{assert!(candidate.body.egg_remaining_secs().is_some());}
                assert_eq!(a.survival.inventory,inv);
                assert_eq!(a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health)).collect::<Vec<_>>(),bodies);
                assert_eq!(a.horses.records(),horses);assert_eq!(a.survival.use_counter,counter);assert_eq!(authority,prior);
                assert_eq!(current(&a),chunks);assert_eq!(a.world.get_block(at),crate::block::STONE);
            }
        }
        println!("NORMAL_EGG_DETACHED_FIVE_OK actual_ordinary_save_load=1 real_ray_full_top=10 native_kernel_body=10 survival_candidate_debit5=1 creative_candidate_no_debit5=1 source_rabbit_chicken=1 actual_App_unchanged=1 token_not_committed=1 no_chunk_load=1");
    }
    #[test]
    fn normal_egg_detached_actual_refusals_no_rng_or_write(){
        let (_scratch,mut a)=normal_fixture_with_seed(seed());
        let at=IVec3::new(4,219,4);place_and_aim(&mut a,at,crate::block::STONE);
        let s=scope();let c=a.normal_egg_owner_survey().census(s,1).unwrap();
        let authority=Authority::fresh(s,limits(),&c,&a.items,Coverage::AllOwners,[]).unwrap();
        let prior=authority.clone();let counter=a.survival.use_counter;
        let mut draw=Draws::new(73);
        for item in [spawn_egg::CREEPER,spawn_egg::SKELETON_HORSE]{
            give(&mut a,item,GameMode::Survival);let inv=a.survival.inventory.clone();
            assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(311),&mut draw),Err(CandidateRejected::Authority(core::Rejected::Unsupported))));
            assert_eq!(a.survival.inventory,inv);
        }
        give(&mut a,spawn_egg::COW,GameMode::Survival);
        let inv=a.survival.inventory.clone();
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(83),&mut draw),Err(CandidateRejected::Authority(core::Rejected::Duplicate))));
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(312),&mut draw),Err(CandidateRejected::Authority(core::Rejected::Identity))));
        place_and_aim(&mut a,at,crate::block::STONE_SLAB_BOTTOM);
        // Aim at its actual half-height selection top, not air above
        // the slab. Prove the clicked shape before the refusal.
        aim(&mut a,Vec3::new(4.5,220.,6.5),Vec3::new(4.5,219.49,4.5));
        assert_eq!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),
            Ok(Site::Block{clicked:at,face:IVec3::new(0,1,0)}));
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(313),&mut draw),Err(CandidateRejected::Geometry)));
        place_and_aim(&mut a,at,crate::block::BLAZE_SPAWNER);
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(313),&mut draw),Err(CandidateRejected::Site)));
        place_and_aim(&mut a,at,crate::block::STONE);
        // Valid legacy body already at prospective target, not a signed
        // parent. Actual entity ray/overlap must fail before source draws.
        a.mobs.push(Mob::new(MobKind::Cow,Vec3::new(4.5,220.,4.5),319));
        let refused=a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(313),&mut draw);
        assert!(matches!(refused,Err(CandidateRejected::Site|CandidateRejected::Occupied)));
        a.mobs.pop();
        // Retained FARM mirror is now stale; real survey refuses first.
        let i=a.mobs.iter().position(|m|m.id==81).unwrap();let hp=a.mobs[i].health;a.mobs[i].health=hp-1.;
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(313),&mut draw),Err(CandidateRejected::Authority(core::Rejected::Incomplete))));
        a.mobs[i].health=hp;
        // Worker remains running; no poll or disable to make scope pass.
        a.eco=Some(crate::ecossistema::ClienteEco::novo(a.base_seed,None));
        assert!(matches!(a.prepare_normal_egg_detached(s,1,&authority,Key::Mob(313),&mut draw),Err(CandidateRejected::Authority(core::Rejected::Incomplete))));
        assert_eq!(draw.calls,0);assert_eq!(authority,prior);assert_eq!(a.survival.inventory,inv);
        assert_eq!(a.survival.use_counter,counter);assert!(a.eco.is_some());
        println!("NORMAL_EGG_DETACHED_REFUSALS_OK unsupported2=1 collision_even=2 slab_station=2 occupied=1 stale=1 worker=1 zero_draws=1 actual_inventory_token_unchanged=1");
    }
}
