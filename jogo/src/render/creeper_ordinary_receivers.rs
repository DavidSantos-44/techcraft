//! Candidate-only ordinary native Creeper receiver readiness snapshot.
//! It inventories live engine carriers before any future terminal effect.
//! Geometry receipts are NOT damage admissions, loot, or source proof
//! for unsupported carriers. Never bind this to the ordinary fuse until
//! every receiver, the shared damage state, terrain and loot are proven.
use super::*;
use crate::{creeper_game_effect::{self as geo,Admission,Power,Receipt},creeper_game_damage::adult_farm_geometry};
use std::collections::{BTreeMap,HashSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
enum Carrier{
    Player,Mob,Horse,Boat,Cart,Fish,Bee,ArmorStand,ItemFrame,Painting,
    Drop,Orb,Projectile,NativePearl,Fishing,Falling,Trident,Wither,Warden,Silverfish,Phantom,
    Dragon,Shulker,ShulkerBolt,DragonBreath,Lingering,Cat,Shoulder,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum UnresolvedScope{Ecology,ForeignPhantom,SignedCat,SignedProjectile,MountedPlayer,ShoulderIdentity,UnexpectedEndCarrier}
#[derive(Clone,Copy,Debug,PartialEq)]
enum Readiness{
    /// Only geometry; never a proof of current shared hurt history,
    /// resistance, equipment, entity immunity, effects, death or loot.
    Geometry(Receipt),
    CoincidentGeometry,
    OutsideGeometry,
    Unsupported,
    Unknown,
}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Row{
    carrier:Carrier,key:u64,pos:[f64;3],body:Option<crate::math::Aabb>,hp:Option<f32>,readiness:Readiness
}
#[derive(Clone,Debug,PartialEq)]
struct Report{
    seed:u64,source:u64,center:Vec3,power:Power,source_hp:f32,tick:u64,
    rows:Vec<Row>,outside:BTreeMap<Carrier,usize>,unknown_scopes:Vec<UnresolvedScope>,
    unavailable:Vec<ChunkPos>
}
fn p64(p:Vec3)->[f64;3]{[f64::from(p.x),f64::from(p.y),f64::from(p.z)]}
fn diameter(power:Power)->f64{match power{Power::Ordinary=>6.,Power::Charged=>12.}}
fn center_to_body(center:[f64;3],pos:[f64;3],body:Option<crate::math::Aabb>)->Option<f64>{
    if pos.into_iter().any(|x|!x.is_finite()||x.abs()>30_000_000.){return None;}
    let mut closest=pos;
    if let Some(bb)=body{
        let lo=p64(bb.min);let hi=p64(bb.max);
        if (0..3).any(|i|!lo[i].is_finite()||!hi[i].is_finite()||lo[i]>hi[i]||hi[i]-lo[i]>32.){return None;}
        closest=std::array::from_fn(|i|center[i].clamp(lo[i],hi[i]));
    }
    let distance=|q:[f64;3]|(0..3).map(|i|(q[i]-center[i]).powi(2)).sum::<f64>();
    // Include if either the actual engine position OR any point of the
    // actual collision bounds is within the source distance. This is a
    // conservative receiver census, not a claim of per-type admission.
    Some(distance(pos).min(distance(closest)))
}
impl Report{
    fn geometry_closed(&self)->bool{
        self.unavailable.is_empty()&&self.unknown_scopes.is_empty()&&
            self.rows.iter().all(|r|matches!(r.readiness,Readiness::Geometry(_)|Readiness::CoincidentGeometry|Readiness::OutsideGeometry))
    }
    fn add(&mut self,carrier:Carrier,key:u64,pos:[f64;3],body:Option<crate::math::Aabb>,hp:Option<f32>,
        compute:impl FnOnce()->Readiness){
        let distance=center_to_body(p64(self.center),pos,body);
        if hp.is_some_and(|v|v.is_finite()&&v<=0.){return;}
        if hp.is_some_and(|v|!v.is_finite())||distance.is_none(){
            self.rows.push(Row{carrier,key,pos,body,hp,readiness:Readiness::Unknown});return;
        }
        if distance.unwrap()>diameter(self.power).powi(2){
            *self.outside.entry(carrier).or_default()+=1;return;
        }
        self.rows.push(Row{carrier,key,pos,body,hp,readiness:compute()});
    }
    fn unsupported(&mut self,carrier:Carrier,key:u64,pos:Vec3,body:Option<crate::math::Aabb>,hp:Option<f32>){
        self.add(carrier,key,p64(pos),body,hp,||Readiness::Unsupported);
    }
}
fn mapped(a:Admission)->Readiness{match a{
    Admission::Known(g)=>Readiness::Geometry(g),Admission::CoincidentDirection=>Readiness::CoincidentGeometry,
    // A conservative body-intersection row may be outside actual
    // source-position geometry; do not mislabel it as a damage target.
    Admission::Outside=>Readiness::OutsideGeometry,Admission::Unknown=>Readiness::Unknown
}}
impl App{
    /// Only an actual positive ordinary native Creeper body in the active
    /// Overworld can serve as the source of this diagnostic/preflight.
    /// A fresh report must be computed at terminal time; comparing this
    /// geometry-only report is not enough for an effect commit.
    fn ordinary_creeper_receiver_report(&self,source:u64)->Option<Report>{
        if self.world.dimension!=Dimension::Overworld||self.screen!=ShellScreen::Playing||
            self.creeper_tick_probe.is_some()||self.survival.is_dead(){return None;}
        let mut ids=HashSet::with_capacity(self.mobs.len());
        if self.mobs.iter().any(|m|m.id==0||!ids.insert(m.id)){return None;}
        let source_body=self.mobs.iter().find(|m|m.id==source)?;
        if !crate::creeper_native_archive::confirmed(source_body)||!source_body.health.is_finite()||source_body.health<=0.||
            !crate::vehicle::finite(source_body.pos)||!self.world.is_resident(source_body.pos.block_pos())||
            !self.streamer.is_active(ChunkPos::from_world(source_body.pos.block_pos().x,source_body.pos.block_pos().z)){return None;}
        let center=source_body.pos;let power=if source_body.creeper_charged{Power::Charged}else{Power::Ordinary};
        let tick=self.native_clock?.simulated_ticks();
        let mut r=Report{seed:self.world.seed,source,center,power,source_hp:source_body.health,tick,rows:Vec::new(),outside:BTreeMap::new(),unknown_scopes:Vec::new(),unavailable:Vec::new()};
        // Conservative resident/active coverage across the complete
        // source-distance square plus one exterior cell for the entity
        // query margin. Never generate or activate a chunk here.
        let radius=diameter(power)+1.;
        let lo=ChunkPos::from_world((f64::from(center.x)-radius).floor()as i32,(f64::from(center.z)-radius).floor()as i32);
        let hi=ChunkPos::from_world((f64::from(center.x)+radius).floor()as i32,(f64::from(center.z)+radius).floor()as i32);
        for z in lo.z..=hi.z{for x in lo.x..=hi.x{let cp=ChunkPos::new(x,z);
            if self.world.chunk(cp).is_none()||!self.streamer.is_active(cp){r.unavailable.push(cp);}
        }}
        if self.eco.is_some(){r.unknown_scopes.push(UnresolvedScope::Ecology);}
        if self.player.seated{r.unknown_scopes.push(UnresolvedScope::MountedPlayer);}
        if self.survival.mode!=GameMode::Survival{
            r.unsupported(Carrier::Player,1,self.player.pos,Some(self.player.aabb()),Some(self.survival.health));
        }else{
            r.add(Carrier::Player,1,p64(self.player.pos),Some(self.player.aabb()),Some(self.survival.health),||{
                mapped(geo::classify_actual_geometry(&self.world,power,center,self.player.pos,self.player.eye().y,self.player.aabb(),0.))
            });
        }
        for m in &self.mobs{
            if m.id==source{continue;}
            r.add(Carrier::Mob,m.id,p64(m.pos),Some(m.aabb()),Some(m.health),||{
                if crate::creeper_game_damage::source_farm_dimensions(m.kind,false).is_none(){Readiness::Unsupported}
                else{mapped(adult_farm_geometry(&self.world,power,center,m))}
            });
        }
        for h in self.horses.records(){r.unsupported(Carrier::Horse,u64::from(h.id),h.pos,Some(self.horses.body_for(h)),Some(h.health));}
        for b in self.boats.records(){r.unsupported(Carrier::Boat,u64::from(b.id),b.pos,Some(crate::vehicle::body(b.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT)),None);}
        for c in self.carts.records(){r.unsupported(Carrier::Cart,u64::from(c.id),c.pos,Some(crate::vehicle::body(c.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT)),None);}
        for f in self.cod.records(){let(h,y)=f.species.body_for(f.puff);r.unsupported(Carrier::Fish,u64::from(f.id),f.pos,Some(crate::vehicle::body(f.pos,h,y)),Some(f32::from(f.health)));}
        // Colony records may include inside-hive occupants. Conservatively
        // keep them as blockers near their actual stored position; do
        // not assume that destruction/release is a normal Mob hit.
        for b in &self.world.bees.bees{r.unsupported(Carrier::Bee,u64::from(b.id),b.pos,None,Some(b.health));}
        for (i,s) in self.world.armor_stands().iter().enumerate(){r.unsupported(Carrier::ArmorStand,i as u64,s.pos,Some(s.aabb()),None);}
        for (i,f) in self.world.item_frames().iter().enumerate(){if f.state!=crate::item_frame::FrameState::Removed{r.unsupported(Carrier::ItemFrame,i as u64,f.center(),Some(f.bounds()),None);}}
        for (i,p) in self.world.paintings().iter().enumerate(){r.unsupported(Carrier::Painting,i as u64,p.center(),Some(p.bounds()),None);}
        // Ground items, XP, projectiles and nonliving bodies are not
        // proven explosion immune. Their vector ordinal is diagnostic
        // only, not a stable identity suitable for a future commit.
        for (i,d) in self.drops.iter().enumerate(){r.unsupported(Carrier::Drop,i as u64,d.pos,None,None);}
        for (i,o) in self.orbs.iter().enumerate(){r.unsupported(Carrier::Orb,i as u64,o.pos,None,None);}
        for (i,p) in self.endgame.projectiles.iter().enumerate(){r.unsupported(Carrier::Projectile,i as u64,p.pos,None,None);}
        #[cfg(feature="qa-pearl-ordinary-archive")]
        if let Some(s)=self.world.native_pearl_archive(){for p in s.flights.rows(){
            r.add(Carrier::NativePearl,p.id,p.flight.position,None,None,||Readiness::Unsupported);
        }}
        if let Some(p)=self.fishing.bobber(){r.unsupported(Carrier::Fishing,0,p,None,None);}
        for f in self.falling.active(){let pos=Vec3::new(f.column.0 as f32+0.5,f.y,f.column.1 as f32+0.5);r.unsupported(Carrier::Falling,f.serial,pos,Some(crate::vehicle::body(pos,0.5,1.)),None);}
        #[cfg(feature="qa-tridente")]
        if let Some((_,p))=self.world.tridente.lancado.as_ref(){r.unsupported(Carrier::Trident,0,p.pos,None,None);}
        if let Some(w)=self.wither.as_ref(){r.unsupported(Carrier::Wither,0,w.pos,Some(w.aabb()),Some(w.health));}
        #[cfg(feature="qa-cidade-ancestral")]
        if let Some(w)=self.world.cidade.guardiao.as_ref(){r.unsupported(Carrier::Warden,0,w.pos,Some(w.caixa()),Some(w.vida));}
        #[cfg(feature="qa-masmorra")]
        for(i,f)in self.world.masmorra.peixes.iter().enumerate(){r.unsupported(Carrier::Silverfish,i as u64,f.pos,Some(f.caixa()),Some(f.vida));}
        if let Some(p)=self.phantom_qa.as_ref(){
            let rows:Vec<_>=p.census_bodies(&self.world).collect();
            if rows.len()!=p.len(){r.unknown_scopes.push(UnresolvedScope::ForeignPhantom);}
            for (i,b) in rows.into_iter().enumerate(){r.unsupported(Carrier::Phantom,i as u64,b.pos,None,Some(b.health));}
        }
        if self.endgame.boss.is_some()||!self.endgame.shulkers.guards.is_empty()||!self.endgame.shulkers.bolts.is_empty(){
            r.unknown_scopes.push(UnresolvedScope::UnexpectedEndCarrier);
        }
        // An Overworld default crystal mask is not an active End crystal
        // carrier. Unexpected live End entities still block near effects.
        if let Some(b)=self.endgame.boss.as_ref(){r.unsupported(Carrier::Dragon,0,b.pos,None,Some(b.health));}
        for(i,s)in self.endgame.shulkers.guards.iter().enumerate(){r.unsupported(Carrier::Shulker,i as u64,Vec3::new(s.pos.x as f32+0.5,s.pos.y as f32,s.pos.z as f32+0.5),None,Some(s.health));}
        for(i,b)in self.endgame.shulkers.bolts.iter().enumerate(){r.unsupported(Carrier::ShulkerBolt,i as u64,b.pos,None,None);}
        for(i,c)in self.endgame.dragon_breath.clouds().enumerate(){r.unsupported(Carrier::DragonBreath,i as u64,c.pos,Some(c.bounds()),None);}
        for(i,c)in self.endgame.lingering.clouds.iter().enumerate(){r.unsupported(Carrier::Lingering,i as u64,c.pos,Some(c.bounds()),None);}
        #[cfg(feature="qa-cat-arena")]
        if let Some(c)=self.cat_qa.as_ref(){r.unknown_scopes.push(UnresolvedScope::SignedCat);r.unsupported(Carrier::Cat,0,c.pos(),None,None);}
        #[cfg(feature="qa-parrot-shoulder-app")]
        {
            if !self.parrot_shoulders.disjoint(&self.mobs)||!self.parrot_shoulders.valid(){r.unknown_scopes.push(UnresolvedScope::ShoulderIdentity);}
            for (i,_) in self.parrot_shoulders.slots.iter().enumerate().filter(|(_,v)|v.is_some()){
                r.unsupported(Carrier::Shoulder,i as u64,self.player.pos,Some(self.player.aabb()),None);
            }
        }
        // Signed projectile carriers do not participate in ordinary
        // receiver selection: explicitly refuse rather than infer that
        // their hidden state is empty.
        #[cfg(any(all(test,feature="qa-pearl-kinematics"),feature="qa-pearl-runtime"))]
        if self.pearl_test.is_some(){r.unknown_scopes.push(UnresolvedScope::SignedProjectile);}
        #[cfg(feature="qa-player-snowball-runtime")]
        if self.snowball_trial.is_some(){r.unknown_scopes.push(UnresolvedScope::SignedProjectile);}
        Some(r)
    }
}

#[test]
fn ordinary_creeper_actual_receiver_preflight_geometry_and_blockers(){
    use crate::{block::{AIR,STONE},slime_spawn::SchedulerRandom};
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();a.drops.clear();a.orbs.clear();
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;
    let center=Vec3::new(8.5,231.,8.5);a.player=Player::new(Vec3::new(5.5,231.,8.5));
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),2);
    a.native_clock=Some(crate::native_world_clock::Clock::from_parts(18_000,0,0,false).unwrap());
    for x in -5..24{for z in -5..24{for y in 230..236{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==230{STONE}else{AIR});
    }}}
    let n=a.world.chunk_count();let mut source=Mob::new(MobKind::Creeper,center,913);
    let mut random=SchedulerRandom::for_chunk(73,1,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut source,&mut random));source.positive_ordinary_spawn();
    let cow=Mob::new(MobKind::Cow,Vec3::new(11.5,231.,8.5),917);
    let far=Mob::new(MobKind::Zombie,Vec3::new(18.5,231.,8.5),919);
    a.mobs.extend([source,cow,far]);
    let original=a.ordinary_creeper_receiver_report(913).expect("actual source report");
    assert!(original.geometry_closed());assert!(original.unavailable.is_empty());
    assert_eq!(original.rows.len(),2);assert_eq!(original.outside.get(&Carrier::Mob),Some(&1));
    assert!(!original.rows.iter().any(|r|r.carrier==Carrier::Mob&&r.key==913));
    let cow_raw=|report:&Report|{
        let r=report.rows.iter().find(|r|r.carrier==Carrier::Mob&&r.key==917).unwrap();
        let Readiness::Geometry(g)=r.readiness else{panic!("cow geometry unsupported: {r:?}")};g
    };
    let clear=cow_raw(&original);assert_eq!(clear.raw_hp,16.75);assert_eq!(clear.coverage.visible,clear.coverage.total);
    for z in 7..=9{for y in 231..=233{a.world.set_block_quiet(IVec3::new(10,y,z),STONE);}}
    let wall=a.ordinary_creeper_receiver_report(913).unwrap();let blocked=cow_raw(&wall);
    assert_eq!(blocked.raw_hp,1.);assert_eq!(blocked.coverage.visible,0);assert_ne!(wall,original);
    let state_before:Vec<_>=a.mobs.iter().map(|m|(m.id,m.pos,m.health)).collect();let survival=a.survival.clone();
    assert_eq!(a.ordinary_creeper_receiver_report(913).unwrap(),wall);
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.pos,m.health)).collect::<Vec<_>>(),state_before);assert_eq!(a.survival,survival);
    // Actual charged native source expands the prior source distance;
    // the known far unsupported Zombie is now a potential receiver.
    a.mobs[0].creeper_charged=true;
    let charged=a.ordinary_creeper_receiver_report(913).unwrap();assert_eq!(charged.power,Power::Charged);
    assert!(charged.rows.iter().any(|r|r.carrier==Carrier::Mob&&r.key==919&&r.readiness==Readiness::Unsupported));assert!(!charged.geometry_closed());
    a.mobs[0].creeper_charged=false;
    // Actual restoration/placement into all existing live carrier
    // collections; these are not stand-in MobKind aliases.
    let near=Vec3::new(8.5,231.,5.5);
    assert!(a.horses.restore(&[crate::horse::HorseRecord{id:31,pos:near,yaw:0.,temper:0,tamed:false,saddled:false,health:25.,armor:None}]));
    assert!(a.boats.restore(&[crate::boat::BoatRecord{id:32,pos:near,yaw:0.}]));
    assert!(a.carts.restore(&[crate::minecart::CartRecord{id:33,pos:near,yaw:0.}]));
    assert!(a.cod.restore(&[crate::cod::CodRecord{id:34,pos:near,yaw:0.,health:3,name:None,species:crate::cod::FishSpecies::Cod,puff:crate::pufferfish::PuffState::Small,tropical:None}]));
    assert!(a.world.restore_armor_stands(vec![crate::armor_stand::Stand::new(near,0.).unwrap()],&a.items));
    let frame=crate::item_frame::ItemFrame::placed(IVec3::new(9,231,6),IVec3::new(0,0,1)).unwrap();
    a.world.set_block_quiet(frame.support(),STONE);assert!(a.world.place_item_frame(frame));
    let p=crate::painting::Painting::new(IVec3::new(10,232,10),IVec3::new(0,0,1),&crate::painting::Variant{id:"kebab".into(),width:1,height:1}).unwrap();
    a.world.set_block_quiet(IVec3::new(10,232,9),STONE);assert!(a.world.place_painting(p));
    a.world.bees.bees.push(crate::bee::Bee{id:35,pos:near,hive:None,flower:None,phase:crate::bee::Phase::Seek,nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0});
    a.world.bees.next_id=36;
    a.drops.push(DroppedItem::new(ItemStack::new(&a.items,crate::item::ITEM_DIRT,1),near,Vec3::ZERO));
    a.orbs.push(XpOrb::new(3,near));a.endgame.projectiles.push(crate::endgame::Projectile::new(ProjectileKind::PlayerArrow,near,Vec3::ZERO,3.));
    a.falling=crate::falling_blocks::FallingRuntime::restore(&[crate::falling_blocks::FallRecord::Flying{piece:crate::falling_blocks::FallingBlock{serial:36,block:crate::block::SAND,column:(8,5),y:233.,vy:-0.1},paused:false}]).unwrap();
    #[cfg(feature="qa-masmorra")] assert!(a.world.masmorra.liberar(IVec3::new(8,231,6)));
    let report=a.ordinary_creeper_receiver_report(913).unwrap();
    let kinds:HashSet<_>=report.rows.iter().filter(|r|r.readiness==Readiness::Unsupported).map(|r|r.carrier).collect();
    for k in [Carrier::Horse,Carrier::Boat,Carrier::Cart,Carrier::Fish,Carrier::Bee,Carrier::ArmorStand,Carrier::ItemFrame,
        Carrier::Painting,Carrier::Drop,Carrier::Orb,Carrier::Projectile,Carrier::Falling]{
        assert!(kinds.contains(&k),"actual {k:?} omitted from receiver blockers");
    }
    #[cfg(feature="qa-masmorra")] assert!(kinds.contains(&Carrier::Silverfish));
    assert!(!report.geometry_closed());assert_ne!(report,wall);
    let _=a.world.drenar_mudancas();
    let again=a.ordinary_creeper_receiver_report(913).unwrap();assert_eq!(report,again);
    assert!(a.world.drenar_mudancas().0.is_empty());
    assert_eq!(a.world.chunk_count(),n);assert_eq!(a.drops.len(),1);assert_eq!(a.orbs.len(),1);
    assert_eq!(a.horses.records().len(),1);assert_eq!(a.boats.records().len(),1);assert_eq!(a.carts.records().len(),1);assert_eq!(a.cod.records().count(),1);
    // Missing potential chunks must be explicit, not implicitly clear.
    a.mobs[0].creeper_charged=true;let missing=ChunkPos::new(1,0);assert!(a.world.remove_chunk(missing).is_some());let before=a.world.chunk_count();
    let unloaded=a.ordinary_creeper_receiver_report(913).unwrap();assert!(unloaded.unavailable.contains(&missing));assert!(!unloaded.geometry_closed());
    assert_eq!(a.world.chunk_count(),before);assert_ne!(unloaded,report);
    assert!(a.ordinary_creeper_receiver_report(919).is_none());
    a.mobs.push(a.mobs[0]);assert!(a.ordinary_creeper_receiver_report(913).is_none());a.mobs.pop();
    assert!(!a.mobs[0].native_creeper_fuse_state().unwrap().ignited);
    assert_eq!(a.survival,survival);
    println!("CREEPER_ORDINARY_RECEIVERS_OK positive_native_source_only=1 source_excluded=1 player_cow_actual_geometry=2 clear_hp={} wall_hp={} actual_unsupported_carriers={} charged_far_unsupported=1 unavailable_no_load=1 duplicate_refused=1 geometry_snapshot_repeat=1 stale_wall_and_receivers=1 no_hp_wear_drop_or_latch_write=1 terminal_not_enabled=1",clear.raw_hp,blocked.raw_hp,kinds.len());
}
