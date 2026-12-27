//! Selected common-spider row diagnostic at the actual completed native
//! MONSTER scheduler boundary. A selected catalogue row is not a
//! registered placement predicate or finalized entity. This candidate
//! observes a real engine collision footprint and inherited instance
//! light only, never inserts a spider, changes weights, or spends a
//! category receipt. No source JAR retrieval; local catalogue already
//! supplies the original row and its exact draws.
use super::*;
use crate::math::Aabb;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum RowKind{Spider,Other}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Selection{
    species:RowKind,biome:crate::slime_biome_projection::Kind,row:usize,
    weight:u32,min:u8,max:u8,total:u32,weighted_draw:u32,group_draw:u32,attempts:usize,costed:bool
}
impl Selection{
    pub(super) fn from_row(r:SelectedRow<'_>)->Self{
        Self{species:if r.entry.id=="spider"{RowKind::Spider}else{RowKind::Other},biome:r.kind,row:r.row,
            weight:r.entry.weight,min:r.entry.min,max:r.entry.max,total:r.total,weighted_draw:r.weighted_draw,
            group_draw:r.group_draw,attempts:r.attempts,costed:r.costed}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Diagnostic{Costed,UnknownGeometry,InactiveOrMissing,Blocked,WalkLight,GeometryOnly}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Witness{selection:Selection,at:IVec3,diagnostic:Diagnostic,ordinary_static_unverified:bool}
#[derive(Default)]
pub(super) struct Probe{
    selected:u64,costed:u64,unknown_geometry:u64,inactive_or_missing:u64,blocked:u64,walk_light:u64,fit:u64,
    unsupported_other:u64,no_named:u64,factual_no_named:u64,
    last:Option<Witness>,row_bits:[u64;2],obstacles:Vec<Aabb>
}
impl Probe{
    fn record(&mut self,selection:Selection,at:IVec3,diagnostic:Diagnostic){
        self.selected=self.selected.saturating_add(1);
        if selection.row<128{self.row_bits[selection.row/64]|=1u64<<(selection.row%64);}
        let counter=match diagnostic{
            Diagnostic::Costed=>&mut self.costed,Diagnostic::UnknownGeometry=>&mut self.unknown_geometry,
            Diagnostic::InactiveOrMissing=>&mut self.inactive_or_missing,Diagnostic::Blocked=>&mut self.blocked,
            Diagnostic::WalkLight=>&mut self.walk_light,Diagnostic::GeometryOnly=>&mut self.fit,
        };*counter=counter.saturating_add(1);
        self.last=Some(Witness{selection,at,diagnostic,ordinary_static_unverified:true});
    }
    pub(super) fn no_named_row(&mut self,factual:bool){
        if factual{self.factual_no_named=self.factual_no_named.saturating_add(1);}
        else{self.no_named=self.no_named.saturating_add(1);}
    }
    pub(super) fn observe(&mut self,r:Selection,world:&World,a:&App,eligible:&pop::Eligibility,at:IVec3,sky_darken:u8,admitted_choice:bool){
        if r.species!=RowKind::Spider{
            if !admitted_choice{self.unsupported_other=self.unsupported_other.saturating_add(1);}
            return;
        }
        debug_assert!(!admitted_choice,"a projection-only spider row must not become a supported choice");
        if r.costed{self.record(r,at,Diagnostic::Costed);return;}
        self.obstacles.clear();collect_creeper_obstacles(a,&mut self.obstacles);
        let result=geometry(world,eligible,&a.mobs,&self.obstacles,at,sky_darken);
        self.record(r,at,result);
    }
}
// Source inherited HostileEntity walk-target function, previously
// validated on all f32 raw light boundaries in ff8856e3. Spider's
// static spawn predicate and finalizeSpawn remain deliberately absent.
fn inherited_walk(sky:u8,block:u8,darken:u8)->Option<bool>{
    if sky>15||block>15||darken>15{return None;}
    let raw=block.max(sky.saturating_sub(darken));let f=f32::from(raw)/15.;
    Some((0.5-f/(4.-3.*f))>=0.)
}
fn geometry(world:&World,eligible:&pop::Eligibility,mobs:&[Mob],extra:&[Aabb],at:IVec3,sky_darken:u8)->Diagnostic{
    if world.dimension!=Dimension::Overworld||at.y<=0||at.y>=crate::chunk::WORLD_HEIGHT{return Diagnostic::UnknownGeometry;}
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    // The actual engine spider body, not a fabricated smaller box or
    // source registry dimension claim. No shared RNG, ordinary-origin
    // mark or finalized state: this transient constructed value dies
    // here; no Mob vector or census receipt is modified.
    let body=Mob::new(MobKind::Spider,pos,1);let bb=body.aabb();
    if !crate::vehicle::finite(bb.min)||!crate::vehicle::finite(bb.max){return Diagnostic::UnknownGeometry;}
    let x0=bb.min.x.floor()as i32;let x1=bb.max.x.ceil()as i32-1;
    let y0=bb.min.y.floor()as i32;let y1=bb.max.y.ceil()as i32-1;
    let z0=bb.min.z.floor()as i32;let z1=bb.max.z.ceil()as i32-1;
    if y0<0||y1>=crate::chunk::WORLD_HEIGHT||x0>x1||y0>y1||z0>z1||
        i64::from(x1)-i64::from(x0)>4||i64::from(y1)-i64::from(y0)>4||i64::from(z1)-i64::from(z0)>4{return Diagnostic::UnknownGeometry;}
    for y in y0..=y1{for z in z0..=z1{for x in x0..=x1{
        if !eligible.contains(ChunkPos::from_world(x,z))||!world.is_resident(IVec3::new(x,y,z)){return Diagnostic::InactiveOrMissing;}
    }}}
    for y in y0..=y1{for z in z0..=z1{for x in x0..=x1{
        if world.collision_boxes(IVec3::new(x,y,z)).iter().any(|shape|shape.intersects(bb)){return Diagnostic::Blocked;}
    }}}
    if mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(bb))||extra.iter().any(|b|b.intersects(bb)){return Diagnostic::Blocked;}
    let(sky,block)=world.get_light(at);
    match inherited_walk(sky,block,sky_darken){
        Some(true)=>Diagnostic::GeometryOnly,Some(false)=>Diagnostic::WalkLight,None=>Diagnostic::UnknownGeometry
    }
}

#[test]
fn spider_projection_exact_row_identity_cost_and_unknown_no_reroll(){
    use crate::slime_biome_projection::Kind;
    struct Script{draws:std::collections::VecDeque<u32>,bounds:Vec<u32>}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{panic!("weighted row never draws float")}
        fn bounded(&mut self,max:u32)->Option<u32>{self.bounds.push(max);self.draws.pop_front()}
    }
    let version=br#"{"id":"1.21.1"}"#;
    // Authored fixture, not Minecraft weight table.
    let rows=br#"{"spawners":{"monster":[{"type":"minecraft:spider","weight":2,"minCount":2,"maxCount":4},{"type":"minecraft:qa_unknown","weight":3,"minCount":1,"maxCount":1},{"type":"minecraft:spider","weight":1,"minCount":1,"maxCount":1},{"type":"minecraft:creeper","weight":2,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let costed=std::str::from_utf8(rows).unwrap().replace(r#""spawn_costs":{}"#,r#""spawn_costs":{"minecraft:spider":{"charge":1,"energy_budget":1}}"#);
    let catalog=Catalog::bake(version,[(format!("data/minecraft/worldgen/biome/plains.json"),rows.to_vec()),(format!("data/minecraft/worldgen/biome/swamp.json"),costed.into_bytes())]).unwrap();
    let r=Runtime::ordinary(catalog,StructureCatalog::bake(version,[]).unwrap(),0);
    let draw=|kind,weighted,group,span|{
        let mut rng=Script{draws:[weighted,group].into_iter().collect(),bounds:Vec::new()};let mut recorded=None;
        let selected=r.choose_group_observed(kind,&mut rng,|row|{assert!(recorded.is_none());recorded=Some(Selection::from_row(row));});
        assert_eq!(rng.bounds,[8,span]);assert!(rng.draws.is_empty());(selected,recorded.unwrap())
    };
    let(first,a)=draw(Kind::Plains,0,2,3);assert_eq!(first,None);assert_eq!((a.row,a.attempts,a.weight,a.group_draw),(0,4,2,2));
    let(second,b)=draw(Kind::Plains,5,0,1);assert_eq!(second,None);assert_eq!((b.row,b.attempts,b.weight),(2,1,1));
    let(unknown,c)=draw(Kind::Plains,2,0,1);assert_eq!(unknown,None);assert_eq!(c.species,RowKind::Other);
    let(cost,d)=draw(Kind::Swamp,1,1,3);assert_eq!(cost,None);assert!(d.costed);assert_eq!(d.attempts,3);
    let(creeper,e)=draw(Kind::Plains,7,0,1);assert_eq!(creeper,Some((4,MobKind::Creeper)));assert_eq!(e.row,3);
    let mut rng=Script{draws:[8].into_iter().collect(),bounds:Vec::new()};
    assert!(r.choose_group_observed(Kind::Plains,&mut rng,|_|panic!("invalid draw recorded")).is_none());assert_eq!(rng.bounds,[8]);
    let mut invalid_group=Script{draws:[0,3].into_iter().collect(),bounds:Vec::new()};
    assert!(r.choose_group_observed(Kind::Plains,&mut invalid_group,|_|panic!("invalid group recorded")).is_none());assert_eq!(invalid_group.bounds,[8,3]);
    #[cfg(feature="qa-slime-factual-fallback")]
    {let f=Runtime::factual(0);let mut rng=Script{draws:[400,0].into_iter().collect(),bounds:Vec::new()};
        assert_eq!(f.choose_group_observed(Kind::Plains,&mut rng,|_|panic!("fallback cannot identify spider row")),Some((4,MobKind::Slime)));assert_eq!(rng.bounds,[515,1]);}
    println!("SPIDER_PROJECTION_ROW_OK exact_two_draws=1 duplicate_rows_distinct=1 costed_refused=1 unknown_refused=1 invalid_weight_and_group_refused=2 native_creeper_unchanged=1 fallback_no_species_guess=1 no_reroll=1");
}

#[test]
fn spider_projection_actual_wide_clearance_light_and_active_boundary(){
    use crate::{chunk::Chunk,block::{STONE,AIR}};
    let cp=ChunkPos::new(0,0);let mut w=World::new(73);
    w.insert_chunk(Chunk::new(cp));let p=IVec3::new(15,150,8);
    let e=pop::Eligibility::checked(&w,cp,[cp]).unwrap();
    assert_eq!(geometry(&w,&e,&[],&[],p,15),Diagnostic::InactiveOrMissing);
    w.insert_chunk(Chunk::new(cp.offset(1,0)));
    assert_eq!(geometry(&w,&e,&[],&[],p,15),Diagnostic::InactiveOrMissing);
    let e=pop::Eligibility::checked(&w,cp,[cp,cp.offset(1,0)]).unwrap();
    assert_eq!(geometry(&w,&e,&[],&[],p,15),Diagnostic::GeometryOnly);
    let side=IVec3::new(16,150,8);w.set_block_quiet(side,STONE);
    assert_eq!(geometry(&w,&e,&[],&[],p,15),Diagnostic::Blocked);
    w.set_block_quiet(side,AIR);
    let blocker=Mob::new(MobKind::Cow,Vec3::new(15.5,150.,8.5),3);
    assert_eq!(geometry(&w,&e,&[blocker],&[],p,15),Diagnostic::Blocked);
    assert_eq!(geometry(&w,&e,&[],&[blocker.aabb()],p,15),Diagnostic::Blocked);
    for raw in 0..=15u8{assert_eq!(inherited_walk(raw,0,0),Some(raw<12));}
    assert_eq!(inherited_walk(16,0,0),None);
    assert_eq!(w.chunk_count(),2);
    println!("SPIDER_PROJECTION_GEOMETRY_OK actual_wide_body=1 adjacent_column=1 cached_not_active_refused=1 unloaded_refused=1 actual_mob_and_extra_collision=2 inherited_instance_light=1 no_static_policy_claim=1 no_load=1");
}

#[test]
fn spider_projection_actual_native_scheduler_no_distribution_change(){
    use crate::{block::STONE,slime_population::EngineOccupation};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    a.world=World::new(seed);a.mobs.clear();a.screen=ShellScreen::Playing;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(8.5,231.,8.5));a.world_spawn=Vec3::new(1000.5,231.,1000.5);
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),4);
    let positions:Vec<_>=a.streamer.active_positions().into_iter().collect();assert_eq!(positions.len(),81);
    for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{
        a.world.set_block_quiet(IVec3::new(x+dx,230,z+dz),STONE);
        a.world.set_block_quiet(IVec3::new(x+dx,234,z+dz),STONE);
    }}}
    a.world.relight_positions(&positions);let chunks=a.world.chunk_count();
    let version=br#"{"id":"1.21.1"}"#;
    // Authored test rows only. Actual runtime local catalogue uses the
    // player's authorized metadata; no numeric species projection.
    let rows=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4},{"type":"minecraft:spider","weight":2,"minCount":2,"maxCount":4},{"type":"minecraft:spider","weight":1,"minCount":1,"maxCount":1},{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1},{"type":"minecraft:qa_unknown","weight":1,"minCount":2,"maxCount":2}]},"spawn_costs":{}}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let catalog=||Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),rows.to_vec()))).unwrap();
    let mut old=None;
    for on in [false,true]{
        a.mobs.clear();a.spawner=Spawner::new(seed);
        let clock=Clock::from_parts(18_000,0,0,false).unwrap();a.native_clock=Some(clock);
        a.world.engine_occupation=EngineOccupation::restore(clock,true,0,&[]);
        let mut runtime=Runtime::ordinary(catalog(),StructureCatalog::bake(version,[]).unwrap(),0);
        assert!(runtime.spider_projection.is_none(),"no ordinary default probe");
        if on{runtime.spider_projection=Some(Probe::default());}
        a.slime_scheduler=Some(runtime);
        let mut legacy=std::collections::HashSet::new();
        for _ in 0..600{
            a.advance_native_world_clock(0.05);
            if let Some(m)=a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,a.player.pos,-1.,0.05,a.settings.difficulty.hostile_cap(),false){
                if !a.native_creeper_owns_legacy(&m){assert!(legacy.insert(m.id));a.mobs.push(m);}
            }
        }
        assert_eq!(a.world.chunk_count(),chunks);
        assert!(a.mobs.iter().filter(|m|m.kind==MobKind::Spider).all(|m|legacy.contains(&m.id)));
        let r=a.slime_scheduler.as_ref().unwrap();
        assert!(r.admitted>0,"fixture must exercise real native admission");
        assert_eq!(a.ordinary_monster_counts().unwrap().global,a.mobs.len()as u32);
        let bodies:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.native_creeper_traits(),m.slime_size())).collect();
        let receipt=(r.completed,r.sampled,r.admitted,r.crossed,r.projection_bakes,r.projection_hits,bodies);
        if on{
            assert_eq!(old.as_ref(),Some(&receipt));
            let p=r.spider_projection.as_ref().unwrap();
            assert!(p.selected>0&&p.fit>0&&p.unsupported_other>0);
            assert_eq!(p.row_bits[0]&6,6,"actual duplicate spider rows must both be selected");
            assert_eq!(p.selected,p.costed+p.unknown_geometry+p.inactive_or_missing+p.blocked+p.walk_light+p.fit);
            let last=p.last.expect("real selected row");assert!(last.ordinary_static_unverified);
            println!("SPIDER_PROJECTION_RUNTIME_OK ticks=600 active=81 selected={} fit={} blocked={} inactive={} walk_light={} unsupported_other={} native_admissions={} actual_census={} actual_duplicate_rows=2 legacy_spiders_only=1 exact_native_and_legacy_body_receipts=1 no_rng_or_distribution_change=1 no_load=1 no_default=1 no_static_policy_or_finalization=1",p.selected,p.fit,p.blocked,p.inactive_or_missing,p.walk_light,p.unsupported_other,r.admitted,a.mobs.len());
        }else{old=Some(receipt);}
    }
}
