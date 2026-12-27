//! Actual completed-tick natural Slime scheduler for ordinary known-history
//! worlds. Native 1.21.1 source shape: WORLD_SURFACE+1 inclusive, 3 groups,
//! ceil(unit*4) initial attempts, +/- difference of two bounded(6) draws,
//! weighted entry once then min..max attempts, max 4 successful per chunk.
//! Slime and opt-in Creeper slices: unsupported species/structure/costed
//! tables remain excluded, legacy other spawns unchanged. The separate
//! ordinary mixed-producer safety candidate gives the fast native Creeper
//! path only resident roof-covered sites and preserves the legacy mixed
//! surface producer while shared native MONSTER coverage is incomplete. Per-chunk stream
//! independent of global Java RNG; destination must be actively simulated
//! and the selected local biome row retains its identity.
use super::*;
use std::path::PathBuf;
use crate::{native_world_clock::Clock,slime_population::{self as pop,Population},
    slime_biome_catalog::{Catalog,structure::StructureCatalog},
    slime_biome_projection::ProjectionChunk,slime_spawn::{self,NaturalDraws,SchedulerRandom,SiteInput}};

pub(super) struct Runtime{
    catalog:Option<Catalog>,
    _structures:Option<StructureCatalog>,
    #[cfg(feature="qa-creeper-scheduler-native")] creeper_enabled:bool,
    #[cfg(feature="qa-monster-mix-covered-caves")] creeper_covered_only:bool,
    #[cfg(feature="qa-creeper-scheduler-native")] creeper_obstacles:Vec<crate::math::Aabb>,
    last_tick:u64,
    projections:std::collections::HashMap<ChunkPos,ProjectionChunk>,
    projection_bakes:u64,projection_hits:u64,
    #[cfg(feature="qa-slime-height-summary")] fast_height:bool,
    // Small counters for the real clock/fixture witness. No allocations
    // or output per tick. Nothing is serialized or used for spawn rate.
    completed:u64,sampled:u64,admitted:u64,crossed:u64,
}
/// Restrict fallback to the same authorized installation roots and the
/// exact 1.21.1 sibling of a local pin. No recursive scan or download.
pub(super) fn local_catalog_candidates(pin:Option<PathBuf>,roots:&[PathBuf])->Vec<PathBuf>{
    let mut out=Vec::new();
    let mut push=|path:PathBuf|{
        if path.is_absolute()&&path.extension().and_then(|v|v.to_str()).is_some_and(|v|v.eq_ignore_ascii_case("jar"))
            &&path.is_file()&&!out.contains(&path){out.push(path);}
    };
    if let Some(pin)=pin{
        push(pin.clone());
        if let Some(root)=crate::texpack::java_root_for_pin(&pin){push(root.join("versions").join("1.21.1").join("1.21.1.jar"));}
    }
    for root in roots{push(root.join("versions").join("1.21.1").join("1.21.1.jar"));}
    out
}
impl Runtime{
    fn load_first(candidates:Vec<PathBuf>,tick:u64)->Result<Self,String>{
        let mut last=None;
        for path in candidates{
            match Self::load(&path,tick){Ok(runtime)=>return Ok(runtime),Err(error)=>last=Some(error)}
        }
        Err(last.unwrap_or_else(||"Minecraft Java local 1.21.1 nao encontrado".into()))
    }
    fn load(path:&Path,tick:u64)->Result<Self,String>{
        let(catalog,structures)=crate::vanilla_data::slime_spawn_catalogs_from_local_jar(path)?;
        if catalog.count()!=64||structures.count()!=6{return Err("catalogo 1.21.1 local incompleto".into());}
        #[cfg(feature="qa-monster-mix-covered-caves")]
        {return Ok(Self::ordinary(catalog,structures,tick));}
        #[cfg(not(feature="qa-monster-mix-covered-caves"))]
        Ok(Self::new(catalog,structures,tick))
    }
    fn new(catalog:Catalog,structures:StructureCatalog,last_tick:u64)->Self{
        #[cfg(feature="qa-creeper-scheduler-native")] let creeper_enabled=catalog.has_uncosted_creeper();
        Self{catalog:Some(catalog),_structures:Some(structures),
            #[cfg(feature="qa-creeper-scheduler-native")] creeper_enabled,
            #[cfg(feature="qa-creeper-scheduler-native")] creeper_obstacles:Vec::new(),
            #[cfg(feature="qa-monster-mix-covered-caves")] creeper_covered_only:false,
            last_tick,projections:Default::default(),projection_bakes:0,projection_hits:0,#[cfg(feature="qa-slime-height-summary")] fast_height:true,completed:0,sampled:0,admitted:0,crossed:0}
    }
    /// Candidate only: give the fast native Creeper producer resident
    /// covered columns that the legacy surface_height+1 producer cannot
    /// reach. Keep surface Creepers with the existing legacy mixed
    /// producer. This is producer partitioning, NOT a source requirement
    /// or a full cave classifier. An extensive covered area can still
    /// favour the incomplete native MONSTER category. Existing source
    /// trials keep their unrestricted constructor.
    #[cfg(feature="qa-monster-mix-covered-caves")]
    fn ordinary(catalog:Catalog,structures:StructureCatalog,last_tick:u64)->Self{
        let mut r=Self::new(catalog,structures,last_tick);
        r.creeper_covered_only=true;
        r
    }
    #[cfg(feature="qa-creeper-scheduler-native")]
    fn owns_creeper_site(&self,world:&World,at:IVec3)->bool{
        if !self.creeper_enabled{return false;}
        #[cfg(feature="qa-monster-mix-covered-caves")]
        if self.creeper_covered_only{return resident_creeper_roof(world,at);}
        #[cfg(not(feature="qa-monster-mix-covered-caves"))]
        let _=(world,at);
        true
    }
    #[cfg(feature="qa-slime-factual-fallback")]
    fn factual(last_tick:u64)->Self{
        Self{catalog:None,_structures:None,
            #[cfg(feature="qa-creeper-scheduler-native")] creeper_enabled:false,
            #[cfg(feature="qa-creeper-scheduler-native")] creeper_obstacles:Vec::new(),
            #[cfg(feature="qa-monster-mix-covered-caves")] creeper_covered_only:false,
            last_tick,projections:Default::default(),projection_bakes:0,projection_hits:0,
            #[cfg(feature="qa-slime-height-summary")] fast_height:true,
            completed:0,sampled:0,admitted:0,crossed:0}
    }
    fn choose_group(&self,kind:crate::slime_biome_projection::Kind,rng:&mut impl NaturalDraws)->Option<(usize,MobKind)>{
        if let Some(catalog)=self.catalog.as_ref(){
            let b=catalog.biome(kind.local_key())?;
            if b.total_weight()==0{return None;}
            let (_,entry)=rng.bounded(b.total_weight()).and_then(|draw|b.choose(draw))?;
            let draw=rng.bounded(u32::from(entry.max-entry.min)+1)?;
            let attempts=usize::from(entry.min)+draw as usize;
            if b.has_cost(&entry.id){return None;}
            let species=match entry.id.as_str(){
                "slime"=>MobKind::Slime,
                #[cfg(feature="qa-creeper-scheduler-native")] "creeper" if self.creeper_enabled=>MobKind::Creeper,
                _=>return None,
            };
            return Some((attempts,species));
        }
        #[cfg(feature="qa-slime-factual-fallback")]
        {return factual_slime_group(kind,rng).map(|n|(n,MobKind::Slime));}
        #[cfg(not(feature="qa-slime-factual-fallback"))]
        None
    }
    fn tick(&mut self,a:&mut App,clock:Clock){
        let t=clock.simulated_ticks();
        if self.last_tick.checked_add(1)!=Some(t){self.last_tick=t;return;}
        self.last_tick=t;self.completed=self.completed.saturating_add(1);
        if a.world.dimension!=Dimension::Overworld||a.settings.difficulty==crate::shell::Difficulty::Peaceful||a.survival.is_dead()
            ||!matches!(a.survival.mode,GameMode::Survival|GameMode::Creative){return;}
        let world=&a.world;let streamer=&a.streamer;
        let Some(history)=world.engine_occupation.as_ref().filter(|h|h.known()&&h.sampled_ticks()==t)else{return;};
        let Some(eligible)=pop::engine_eligible(world,streamer,a.player.pos)else{return;};
        // Cache only active geometry projections; edits do not change the
        // deterministic terrain/structure projection, at() still validates
        // current resident positive structure provenance.
        self.projections.retain(|cp,_|eligible.contains(*cp));
        let Some(counts)=a.ordinary_monster_counts()else{return;};
        let Some(mut population)=Population::new(eligible.clone(),70,counts.global,counts.local)else{return;};
        if counts.global>=population.cap()||counts.local>=70{return;}
        let rain=if matches!(a.weather.kind,crate::weather::WeatherKind::Rain|crate::weather::WeatherKind::Thunder){a.weather.intensity}else{0.};
        let thunder=if a.weather.kind==crate::weather::WeatherKind::Thunder{rain}else{0.};
        let Some(sky)=crate::phantom_attempt::java_overworld_sky_darken(clock.day_ticks(),rain,thunder)else{return;};
        let player=a.player.pos;let spawn=a.world_spawn;
        #[cfg(feature="qa-creeper-scheduler-native")] let mut collected_obstacles=false;
        #[cfg(feature="qa-creeper-scheduler-native")] self.creeper_obstacles.clear();
        #[cfg(feature="qa-creeper-scheduler-native")] let high_allowed=self.creeper_enabled;
        #[cfg(not(feature="qa-creeper-scheduler-native"))] let high_allowed=false;
        // Full eligible chunk sweep (maximum 289). Cheap column/Y and
        // habitat rejection before costly biome/structure projection.
        for cp in eligible.chunks(){
            let (global,local)=population.counts();
            if global>=population.cap()||local>=70{break;}
            let mut rng=SchedulerRandom::for_chunk(world.seed,t,cp);
            self.sampled=self.sampled.saturating_add(1);
            #[cfg(feature="qa-slime-height-summary")]
            let start=sample_start_with_height(world,cp,&mut rng,self.fast_height);
            #[cfg(not(feature="qa-slime-height-summary"))]
            let start=sample_start(world,cp,&mut rng);
            let Some(start)=start else{continue;};
            if start.y<1||start.y>=crate::chunk::WORLD_HEIGHT{continue;}
            // Walk keeps Y but may enter another eligible chunk. The
            // slime-chunk rule belongs to the actual destination, not
            // the starting column; only the impossible Y ranges skip.
            if !high_allowed&&start.y>=104&&!(115..=133).contains(&start.y){continue;}
            let id=world.get_block(start);let def=world.registry.get(id);
            if def.solid&&def.opaque&&crate::block::is_full_cube(id){continue;}
            let Some(mut permit)=population.begin(cp,4)else{continue;};
            let mut successes=0usize;
            for group in 0..3u64{
                if successes==4{break;}
                let Some(unit)=rng.unit()else{break;};
                let mut attempts=(unit*4.).ceil()as usize;
                let mut at=start;let mut chosen=None;
                let mut i=0usize;
                while i<attempts&&successes<4{
                    let Some(next)=walk(at,&mut rng)else{break;};at=next;
                    i+=1;
                    let dst=ChunkPos::from_world(at.x,at.z);
                    if !eligible.contains(dst)||!world.is_resident(at)||!slime_spawn::scheduled_distance(at,player,spawn){continue;}
                    if !self.projections.contains_key(&dst){
                        let Ok(projection)=ProjectionChunk::capture(world,dst)else{continue;};
                        self.projections.insert(dst,projection);self.projection_bakes=self.projection_bakes.saturating_add(1);
                    }else{self.projection_hits=self.projection_hits.saturating_add(1);}
                    let Ok(kind)=self.projections[&dst].at(world,at)else{
                        // Unknown/structure first selection consumes the
                        // group instead of searching for another biome.
                        if chosen.is_none(){break;}continue;
                    };
                    if chosen.is_none(){
                        let Some((group_attempts,species))=self.choose_group(kind,&mut rng)else{break;};
                        attempts=group_attempts;
                        chosen=Some((kind,species));
                    }
                    // Java rechecks membership of the exact selected
                    // SpawnerData object in the current list. Separate
                    // local biome rows retain separate identity.
                    let Some((selected_kind,species))=chosen else{continue;};if selected_kind!=kind{continue;}
                    let Some(inhabited)=history.at(dst,world,streamer)else{continue;};
                    let effective=crate::phantom_attempt::java_regional_difficulty_at(a.settings.difficulty,clock.day_ticks(),Some(inhabited));
                    let k=world.seed^t.rotate_left(13)^(at.x as i64 as u64).rotate_left(7)^
                        (at.z as i64 as u64).rotate_left(37)^(group<<32)^(i as u64).wrapping_mul(0x9e3779b97f4a7c15);
                    let mut seed=k.wrapping_mul(0xbf58476d1ce4e5b9);seed^=seed>>31;
                    let input=SiteInput{at,player,spawn,moon_phase:clock.phase(),sky_darken:sky,hostile_cap:70,size:1,mob_seed:seed,
                        surface_coin:0.,moon_draw:0.,light_draw:0,underground_draw:0};
                    let admitted=match species{
                        MobKind::Slime=>permit.try_scheduled(world,&mut a.mobs,input,kind,effective,&mut rng).is_some(),
                        #[cfg(feature="qa-creeper-scheduler-native")]
                        MobKind::Creeper=>{
                            // The chosen row and count are already consumed.
                            // A surface owned by the legacy producer is
                            // a refusal, not permission to reroll species.
                            if !self.owns_creeper_site(world,at){continue;}
                            if !collected_obstacles{
                                // Actual non-Mob body carriers, collected once lazily per tick,
                                // reusing storage. Mob bodies are checked live per admission.
                                collect_creeper_obstacles(a,&mut self.creeper_obstacles);
                                collected_obstacles=true;
                            }
                            let c=crate::creeper_ground::Context{at,player,spawn,sky_darken:sky,
                                thunder:thunder>0.9,peaceful:false,seed};
                            permit.try_creeper(world,&mut a.mobs,&self.creeper_obstacles,c,&mut rng)
                        },
                        _=>false,
                    };
                    if admitted{
                        successes+=1;self.admitted=self.admitted.saturating_add(1);
                        if dst!=cp{self.crossed=self.crossed.saturating_add(1);}
                    }
                }
            }
        }
    }
}

// Numeric factual projection audited against Java 1.21.1 in independent
// gate 51985345291. No biome definitions, assets or entity lists embedded.
// Only total weight, the slime selection intervals and the width of
// the one subsequent group-size RNG draw are needed by this slice.
// For unsupported outcomes consume that draw, then reject exactly as the
// local catalogue does. In particular do not turn all rolls into slimes.
#[cfg(feature="qa-slime-factual-fallback")]
fn factual_slime_row(kind:crate::slime_biome_projection::Kind)->(u32,u32,u32,u32,Option<u32>){
    use crate::slime_biome_projection::Kind::*;
    // (total, slime start, slime end, variable group width start,
    // optional additional one-member slime draw)
    match kind{
        Plains|Forest|SnowyTaiga|Savanna|Beach|DarkForest|LushCaves=>(515,400,500,500,None),
        Desert=>(515,320,420,420,None),
        Jungle=>(517,400,500,500,None),
        Ocean|DeepOcean=>(520,400,500,500,None),
        River=>(615,400,500,500,None),
        Swamp=>(516,370,470,470,Some(485)),
        DripstoneCaves=>(610,400,500,500,None),
        DeepDark=>(0,0,0,0,None),
    }
}
#[cfg(feature="qa-slime-factual-fallback")]
fn factual_slime_group(kind:crate::slime_biome_projection::Kind,rng:&mut impl NaturalDraws)->Option<usize>{
    let(total,start,end,variable,single)=factual_slime_row(kind);
    if total==0{return None;}
    let pick=rng.bounded(total)?;
    if pick>=total{return None;}
    let span=if (variable..variable+10).contains(&pick){4}
        else if kind==crate::slime_biome_projection::Kind::Jungle&&(515..517).contains(&pick){3}else{1};
    let draw=rng.bounded(span)?;
    if draw>=span{return None;}
    if (start..end).contains(&pick){Some(4)}
    else if single==Some(pick){Some(1)}else{None}
}

#[cfg(all(test,feature="qa-slime-factual-fallback"))]
#[test]
fn slime_scheduler_factual_all_weights_and_rng_bounds(){
    use crate::slime_biome_projection::Kind::*;
    // Independent explicit expected facts, all weighted integer picks and
    // all valid second draws. The negative deep-dark path draws nothing.
    let expected=[
        (Plains,515,400,500,500,None),(Forest,515,400,500,500,None),
        (Desert,515,320,420,420,None),(SnowyTaiga,515,400,500,500,None),
        (Jungle,517,400,500,500,None),(Savanna,515,400,500,500,None),
        (Ocean,520,400,500,500,None),(DeepOcean,520,400,500,500,None),
        (Beach,515,400,500,500,None),(River,615,400,500,500,None),
        (DarkForest,515,400,500,500,None),(Swamp,516,370,470,470,Some(485)),
        (LushCaves,515,400,500,500,None),(DripstoneCaves,610,400,500,500,None),
        (DeepDark,0,0,0,0,None),
    ];
    struct Script{picks:std::collections::VecDeque<u32>,bounds:Vec<u32>}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{panic!("unexpected float")}
        fn bounded(&mut self,n:u32)->Option<u32>{self.bounds.push(n);self.picks.pop_front()}
    }
    let mut cases=0;
    for (kind,total,start,end,variable,single) in expected{
        assert_eq!(factual_slime_row(kind),(total,start,end,variable,single));
        if total==0{
            let mut r=Script{picks:Default::default(),bounds:vec![]};
            assert_eq!(factual_slime_group(kind,&mut r),None);assert!(r.bounds.is_empty());continue;
        }
        for pick in 0..total{
            let span=if (variable..variable+10).contains(&pick){4}else if kind==Jungle&&pick>=515{3}else{1};
            for second in 0..span{
                let mut r=Script{picks:[pick,second].into_iter().collect(),bounds:vec![]};
                let want=if (start..end).contains(&pick){Some(4)}else if single==Some(pick){Some(1)}else{None};
                assert_eq!(factual_slime_group(kind,&mut r),want);
                assert_eq!(r.bounds,[total,span]);assert!(r.picks.is_empty());cases+=1;
            }
        }
    }
    let r=Runtime::factual(72);assert!(r.catalog.is_none()&&r._structures.is_none());assert_eq!(r.last_tick,72);
    #[cfg(feature="qa-creeper-scheduler-native")] assert!(!r.creeper_enabled);
    println!("SLIME_FACTUAL_WEIGHTS_OK mapped=15 exact_integer_cases={cases} extra_swamp_row=1 empty_deep_dark=1 no_reroll=1 no_creeper=1");
}

/// The source uses WORLD_SURFACE (any non-air, including fluids and
/// foliage), not TechCraft's solid-only surface_height helper.
#[cfg(not(feature="qa-slime-height-summary"))]
fn sample_start(world:&World,cp:ChunkPos,rng:&mut impl NaturalDraws)->Option<IVec3>{sample_start_with_height(world,cp,rng,false)}
#[cfg(all(test,feature="qa-slime-height-summary"))]
fn sample_start(world:&World,cp:ChunkPos,rng:&mut impl NaturalDraws)->Option<IVec3>{sample_start_with_height(world,cp,rng,true)}
fn sample_start_with_height(world:&World,cp:ChunkPos,rng:&mut impl NaturalDraws,_fast:bool)->Option<IVec3>{
    let chunk=world.chunk(cp)?;
    let lx=rng.bounded(16)? as i32;let lz=rng.bounded(16)? as i32;
    if lx>=16||lz>=16{return None;}
    let old=|| (0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|!chunk.get(lx,y,lz).is_air()).unwrap_or(-1);
    #[cfg(feature="qa-slime-height-summary")] let top=if _fast{chunk.world_surface_non_air(lx,lz)}else{old()};
    #[cfg(not(feature="qa-slime-height-summary"))] let top=old();
    let y=rng.bounded((top+2)as u32)? as i32;
    if y>top+1{return None;}
    let(x,z)=cp.origin();Some(IVec3::new(x+lx,y,z+lz))
}
fn walk(at:IVec3,rng:&mut impl NaturalDraws)->Option<IVec3>{
    let dx=rng.bounded(6)? as i32-rng.bounded(6)? as i32;
    let dz=rng.bounded(6)? as i32-rng.bounded(6)? as i32;
    if dx.abs()>5||dz.abs()>5{return None;}
    Some(at+IVec3::new(dx,0,dz))
}
/// Evidence of a real roof above the actual 1.7-high Creeper body in
/// this resident column. Highest *solid* matches the existing legacy
/// surface producer; a known opaque full cube above the body proves this
/// candidate is strictly below that producer's feet. Transparent/partial
/// blocks alone are not counted as a roof. No arbitrary Y or load.
/// This proves covered geometry, not topological closure or cave biome.
#[cfg(feature="qa-monster-mix-covered-caves")]
fn resident_creeper_roof(world:&World,at:IVec3)->bool{
    if world.dimension!=Dimension::Overworld||at.y<1||at.y>=crate::chunk::WORLD_HEIGHT-2||!world.is_resident(at){return false;}
    let surface=world.surface_height(at.x,at.z);
    if surface<at.y+2{return false;}
    // Inspect from the cached top down: an ordinary opaque surface
    // proves coverage immediately, without scanning a tall air cavity.
    for y in (at.y+2..=surface).rev(){
        let p=IVec3::new(at.x,y,at.z);
        if !world.is_resident(p){return false;}
        let id=world.get_block(p);let d=world.registry.get(id);
        if d.solid&&d.opaque&&crate::block::is_full_cube(id){return true;}
    }
    false
}
#[cfg(feature="qa-creeper-scheduler-native")]
fn collect_creeper_obstacles(a:&App,out:&mut Vec<crate::math::Aabb>){
    use crate::vehicle::body;
    out.push(a.player.aabb());
    out.extend(a.horses.records().iter().filter(|h|h.health>0.).map(|h|a.horses.body_for(h)));
    out.extend(a.boats.records().map(|r|body(r.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT)));
    out.extend(a.carts.records().map(|r|body(r.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT)));
    out.extend(a.cod.records().filter(|r|r.health>0).map(|r|{let(h,y)=r.species.body_for(r.puff);body(r.pos,h,y)}));
    out.extend(a.world.armor_stands().iter().map(|r|r.aabb()));
    out.extend(a.wither.iter().filter(|r|r.health>0.).map(|r|r.aabb()));
    #[cfg(feature="qa-cidade-ancestral")]
    out.extend(a.world.cidade.guardiao.iter().filter(|r|r.vida>0.).map(|r|r.caixa()));
    #[cfg(feature="qa-masmorra")]
    out.extend(a.world.masmorra.peixes.iter().filter(|r|r.vida>0.).map(|r|r.caixa()));
    out.extend(a.phantom_qa.iter().flat_map(|e|e.visible_flights(&a.world)).map(|f|f.bounds()));
}
impl App{
    /// Only ordinary exact local catalogue and current known
    /// occupation history establish this candidate's surface witness.
    #[cfg(any(feature="qa-monster-mix-shared-cap",feature="qa-monster-mix-surface-distance"))]
    fn legacy_partition_eligibility(&self)->Option<pop::Eligibility>{
        if self.world.dimension!=Dimension::Overworld||!self.slime_scheduler.as_ref().is_some_and(|r|r.creeper_enabled&&r.creeper_covered_only){return None;}
        let clock=self.native_clock?;
        self.world.engine_occupation.as_ref().filter(|h|h.known()&&h.sampled_ticks()==clock.simulated_ticks())?;
        pop::engine_eligible(&self.world,&self.streamer,self.player.pos)
    }
    #[cfg(feature="qa-monster-mix-shared-cap")]
    fn legacy_shared_ceiling(&self)->Option<(bool,pop::Eligibility)>{
        let eligible=self.legacy_partition_eligibility()?;
        let counts=self.ordinary_monster_counts()?;
        let cap=pop::scaled_cap(70,eligible.count())?;
        Some((counts.global<cap&&counts.local<70,eligible))
    }
    #[cfg(any(feature="qa-monster-mix-shared-cap",feature="qa-monster-mix-surface-distance"))]
    pub(super) fn tick_partitioned_legacy_spawner(&mut self,sun:f32,dt:f32,passives:bool)->Option<Mob>{
        self.tick_partitioned_legacy_spawner_policy(sun,dt,passives,cfg!(feature="qa-monster-mix-shared-cap"),cfg!(feature="qa-monster-mix-surface-distance"))
    }
    #[cfg(any(feature="qa-monster-mix-shared-cap",feature="qa-monster-mix-surface-distance"))]
    fn tick_partitioned_legacy_spawner_policy(&mut self,sun:f32,dt:f32,passives:bool,shared_cap:bool,source_distance:bool)->Option<Mob>{
        let policy=if self.spawner.ordinary_surface_due(dt){
            // Unknown cap census preserves prior legacy ceiling, without
            // removing an independently selected, proven distance rule.
            let mut policy=None;
            #[cfg(feature="qa-monster-mix-shared-cap")]
            if shared_cap{policy=self.legacy_shared_ceiling();}
            #[cfg(not(feature="qa-monster-mix-shared-cap"))] let _=shared_cap;
            if policy.is_none()&&source_distance{
                policy=self.legacy_partition_eligibility().map(|eligible|(true,eligible));
            }
            policy
        }else{None};
        let cap=self.settings.difficulty.hostile_cap();
        let world=&self.world;
        if let Some((allow,eligible))=policy{
            let player=self.player.pos;let spawn=self.world_spawn;
            // Source distance is a position test, not another RNG draw.
            // The existing legacy roll and at most six position attempts
            // remain, and the old special/passive paths bypass this test.
            let accept=|feet:IVec3|eligible.contains(ChunkPos::from_world(feet.x,feet.z))&&world.is_resident(feet)&&
                world.is_resident(feet+IVec3::new(0,-1,0))&&world.is_resident(feet+IVec3::new(0,1,0))&&
                (!source_distance||slime_spawn::scheduled_distance(feet,player,spawn));
            self.spawner.tick_difficulty_passivos_surface(world,&self.mobs,self.player.pos,sun,dt,cap,passives,Some((allow,&accept)))
        }else{
            self.spawner.tick_difficulty_passivos(world,&self.mobs,self.player.pos,sun,dt,cap,passives)
        }
    }
    #[cfg(feature="qa-creeper-scheduler-native")]
    pub(super) fn native_creeper_owns_legacy(&self,mob:&Mob)->bool{
        self.world.dimension==Dimension::Overworld&&self.slime_scheduler.as_ref().is_some_and(|r|r.owns_creeper_site(&self.world,mob.pos.block_pos()))
            &&mob.kind==MobKind::Creeper&&mob.native_census_persistence()==pop::Persistence::No
            &&mob.native_creeper_traits().is_none()
    }
    pub(super) fn prepare_slime_scheduler(&mut self){
        let path=self.current_world.as_ref().map(|w|w.save_path.clone());
        self.prepare_slime_scheduler_at(path.as_deref());
    }
    #[cfg(feature="qa-slime-factual-fallback")]
    pub(super) fn prepare_slime_scheduler_loaded(&mut self,path:&Path){
        self.prepare_slime_scheduler_at(Some(path));
    }
    fn prepare_slime_scheduler_at(&mut self,path:Option<&Path>){
        self.slime_scheduler=None;
        #[cfg(feature="qa-general66-stage")]
        {self.feedback_slime_room=path.is_some_and(|p|super::general57_stage::feedback_slime_room(p,self.base_seed));if self.feedback_slime_room{self.eco=None;self.eco_texto=None;}}
        let Some(clock)=self.native_clock else{return;};
        let Some(path)=path else{return;};
        if !java_end_runtime::ordinary_path(path){return;}
        let history=if self.world.dimension==Dimension::Overworld{self.world.engine_occupation.as_ref()}
            else{self.inactive.iter().find(|d|d.dimension==Dimension::Overworld).and_then(|d|d.world.engine_occupation.as_ref())};
        if !history.is_some_and(|h|h.known()&&h.sampled_ticks()==clock.simulated_ticks()){return;}
        // An explicitly disabled data source stays disabled. A texture
        // pin may be 1.21.8; do not silently abandon an installed exact
        // 1.21.1 data catalogue in the same conventional game root.
        if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return;}
        let candidates=local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots());
        match Runtime::load_first(candidates,clock.simulated_ticks()){
            Ok(mut runtime)=>{
                #[cfg(all(feature="qa-general66-stage",feature="qa-creeper-scheduler-native"))]
                if self.feedback_slime_room{runtime.creeper_enabled=false;crate::diag::info("Bancada descartavel de slimes: apenas a selecao natural de slimes; creepers e outros hostis isolados.");}
                #[cfg(feature="qa-monster-mix-covered-caves")]
                if runtime.creeper_enabled&&runtime.creeper_covered_only{
                    crate::diag::info("MONSTER candidato: Creeper nativo apenas em coluna residente coberta; produtor comum misto continua dono da superficie. Isso nao equivale ao conjunto Java completo.");
                }
                self.slime_scheduler=Some(runtime);crate::diag::info("Spawn de slime nativo: catalogo local 1.21.1, relogio e ocupacao conhecidos");}
            Err(e)=>{
                #[cfg(feature="qa-slime-factual-fallback")]
                {
                    self.slime_scheduler=Some(Runtime::factual(clock.simulated_ticks()));
                    crate::diag::info(&format!("Spawn de slime nativo: regras numericas internas 1.21.1 (sem JAR local: {e}); somente biomas mapeados, sem creeper nativo"));
                }
                #[cfg(not(feature="qa-slime-factual-fallback"))]
                crate::diag::warn(&format!("Spawn de slime nativo desativado: {e}"));
            },
        }
    }
    pub(super) fn complete_slime_scheduler_ticks(&mut self,before:u64,advanced:Clock){
        // A completed frame can contain two game ticks; occupation and
        // native admission consume each actual tick, not two copies of
        // the final tick/day. The fractional phase remains in App.clock.
        if before==advanced.simulated_ticks(){self.sample_engine_occupation(advanced);return;}
        for t in before+1..=advanced.simulated_ticks(){
            let day=if advanced.daylight(){advanced.day_ticks().saturating_sub(advanced.simulated_ticks()-t)}else{advanced.day_ticks()};
            let Ok(clock)=Clock::from_parts(day,t,0,advanced.daylight())else{continue;};
            self.sample_engine_occupation(clock);
            if let Some(mut runtime)=self.slime_scheduler.take(){runtime.tick(self,clock);self.slime_scheduler=Some(runtime);}
            #[cfg(feature="qa-creeper-tick-app")] if self.creeper_tick_probe.is_some(){self.complete_creeper_probe_tick(t);}
        }
    }
}

#[cfg(test)]
#[test]
fn slime_scheduler_world_surface_and_random_walk_witness(){
    use crate::{block::{AIR,WATER,STONE},chunk::Chunk};
    let cp=ChunkPos::new(-3,4);let mut w=World::new(73);w.insert_chunk(Chunk::new(cp));
    let(x,z)=cp.origin();w.set_block_quiet(IVec3::new(x+2,80,z+3),STONE);
    w.set_block_quiet(IVec3::new(x+2,95,z+3),WATER);
    w.set_block_quiet(IVec3::new(x+2,96,z+3),AIR);
    struct Script{draw:std::collections::VecDeque<u32>,bounds:Vec<u32>}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{None}
        fn bounded(&mut self,n:u32)->Option<u32>{self.bounds.push(n);self.draw.pop_front()}
    }
    let mut s=Script{draw:[2,3,96,5,0,1,5].into_iter().collect(),bounds:vec![]};
    assert_eq!(sample_start(&w,cp,&mut s),Some(IVec3::new(x+2,96,z+3)));
    assert_eq!(s.bounds,[16,16,97]); // highest non-air INCLUDING water
    assert_eq!(walk(IVec3::new(x+2,96,z+3),&mut s),Some(IVec3::new(x+7,96,z-1)));
    assert_eq!(s.bounds,[16,16,97,6,6,6,6]);assert!(s.draw.is_empty());
    println!("SLIME_SCHEDULE_POSITION_OK world_surface_water=1 inclusive_top_plus_one=1 walk_bounds=4 negative_chunk=1");
}

#[cfg(test)]
#[test]
fn slime_scheduler_actual_completed_tick_and_cold_cap(){
    use crate::{block::{AIR,STONE},chunk::Chunk,slime_biome_catalog::structure::StructureCatalog,slime_population::EngineOccupation};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);a.mobs.clear();
    let cp=(-8..0).flat_map(|z|(-8..0).map(move|x|ChunkPos::new(x,z))).find(|c|slime_spawn::slime_chunk(seed,c.x,c.z)).unwrap();
    a.world.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));
    let projection=ProjectionChunk::capture(&a.world,cp).unwrap();
    let (x,z)=cp.origin();
    // Select a deterministic completed tick with a real admitted underground first
    // position, not an injected RNG or a fake spawn callback.
    let(tick,start,expected,kind)=(1..20_000u64).find_map(|t|{
        let mut r=SchedulerRandom::for_chunk(seed,t,cp);
        let start=sample_start(&a.world,cp,&mut r)?;
        if !(12..=100).contains(&start.y){return None;}
        let lx=start.x-x;let lz=start.z-z;
        let chunk=a.world.chunk(cp)?;
        let top=(0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|!chunk.get(lx,y,lz).is_air()).unwrap_or(-1);
        if top<start.y+6{return None;}
        if (r.unit()?*4.).ceil()<1.{return None;}
        let site=walk(start,&mut r)?;
        if !(2..=13).contains(&(site.x-x))||!(2..=13).contains(&(site.z-z)){return None;}
        let kind=projection.at(&a.world,site).ok()?;
        r.bounded(1)?;r.bounded(1)?; // one weighted entry and one group size
        if r.bounded(10)?!=0{return None;}
        Some((t,start,site,kind))
    }).expect("deterministic known slime candidate");
    for dx in 0..16{for dz in 0..16{for dy in -1..=4{
        a.world.set_block_quiet(IVec3::new(x+dx,start.y+dy,z+dz),if dy==-1{STONE}else{AIR});
    }}}
    assert_eq!(sample_start(&a.world,cp,&mut SchedulerRandom::for_chunk(seed,tick,cp)),Some(start));
    let target=Vec3::new(expected.x as f32+0.5,expected.y as f32,expected.z as f32+0.5);
    a.player=Player::new(target+Vec3::new(-35.,0.,0.));a.world_spawn=target+Vec3::new(0.,0.,35.);
    a.spawn=a.player.pos; // bed/player respawn is intentionally different from shared spawn
    a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let p=a.player.pos.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    a.streamer=ChunkStreamer::new(StreamConfig::default());
    // One actual eligible habitat plus four resident empty chunks:
    // global cap 1 and no alternate natural habitat in the fixture.
    for q in [center,center.offset(0,1),center.offset(0,-1),center.offset(-1,0)]{
        assert_ne!(q,cp);a.world.insert_chunk(Chunk::new(q));a.streamer.prime(&mut a.world,q,0);
    }
    a.streamer.prime(&mut a.world,cp,0);
    let clock=Clock::from_parts(tick-1,tick-1,0,true).unwrap();
    a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::restore(clock,true,tick-1,&[]);
    let data=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let version=br#"{"id":"1.21.1"}"#;
    let catalog=Catalog::bake(version,[(format!("data/minecraft/worldgen/biome/{}.json",kind.local_key()),data.to_vec())]).unwrap();
    let structures=StructureCatalog::bake(version,[]).unwrap();
    a.slime_scheduler=Some(Runtime::new(catalog,structures,tick-1));
    a.advance_native_world_clock(0.02);assert!(a.mobs.is_empty());
    assert_eq!(a.slime_scheduler.as_ref().unwrap().completed,0);
    a.advance_native_world_clock(0.03);
    let runtime=a.slime_scheduler.as_ref().unwrap();
    assert_eq!(runtime.completed,1);assert!((1..=5).contains(&runtime.sampled));assert!(runtime.admitted>=1);
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::Slime&&m.pos==target&&m.slime_origin_known()));
    let count=a.mobs.len();assert_eq!(a.native_clock.unwrap().simulated_ticks(),tick);
    a.screen=ShellScreen::Paused;a.advance_native_world_clock(0.1);assert_eq!(a.slime_scheduler.as_ref().unwrap().completed,1);
    a.screen=ShellScreen::Playing;a.advance_native_world_clock(0.05);
    assert_eq!(a.slime_scheduler.as_ref().unwrap().completed,2);assert_eq!(a.mobs.len(),count);
    println!("SLIME_SCHEDULE_REAL_TICK_OK actual_spawn={} sampled_bounded=1 split=1 pause=1 cap_next_tick=1 shared_spawn=1",count);
}

#[cfg(test)]
#[test]
fn slime_scheduler_actual_radius6_stage_budget(){
    use crate::{slime_biome_catalog::structure::StructureCatalog,slime_population::EngineOccupation};
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();
    a.player=Player::new(Vec3::new(8.5,130.,8.5));a.world_spawn=Vec3::new(0.5,130.,0.5);
    a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let cp=ChunkPos::new(0,0);a.streamer=ChunkStreamer::new(StreamConfig::default());
    a.streamer.prime(&mut a.world,cp,6);let chunks=a.world.chunk_count();
    let clock=Clock::fresh();a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::new(clock);
    // Authored non-slime row tests the complete weighted sweep without
    // population cap prematurely short-circuiting the benchmark.
    let data=br#"{"spawners":{"monster":[{"type":"minecraft:qa_other","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let version=br#"{"id":"1.21.1"}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let catalog=Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),data.to_vec()))).unwrap();
    a.slime_scheduler=Some(Runtime::new(catalog,StructureCatalog::bake(version,[]).unwrap(),0));
    for _ in 0..10{a.advance_native_world_clock(0.05);}
    let mut times=Vec::with_capacity(60);
    for _ in 0..60{let t=std::time::Instant::now();a.advance_native_world_clock(0.05);times.push(t.elapsed().as_secs_f64()*1000.);}
    times.sort_by(f64::total_cmp);
    let r=a.slime_scheduler.as_ref().unwrap();assert_eq!(r.completed,70);assert_eq!(r.sampled,169*70);
    assert_eq!(r.admitted,0);assert!(a.mobs.is_empty());assert_eq!(a.world.chunk_count(),chunks);
    assert!(r.projection_bakes>0&&r.projection_hits>0&&r.projections.len()<=169);
    println!("SLIME_SCHEDULE_RADIUS6_CPU_OK active=169 ticks=70 sampled={} cached={} hits={} p50_ms={:.6} p95_ms={:.6} no_load=1 no_acer_claim=1",r.sampled,r.projections.len(),r.projection_hits,times[30],times[56]);
}

#[cfg(test)]
#[test]
fn slime_scheduler_cross_chunk_actual_admission_and_distance(){
    use crate::{block::{AIR,STONE},chunk::Chunk,slime_biome_catalog::structure::StructureCatalog,slime_population::EngineOccupation};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);a.mobs.clear();
    let start_cp=(-10..0).flat_map(|z|(-10..0).map(move|x|ChunkPos::new(x,z)))
        .find(|p|!slime_spawn::slime_chunk(seed,p.x,p.z)&&slime_spawn::slime_chunk(seed,p.x+1,p.z)).unwrap();
    let dst=start_cp.offset(1,0);let (sx,sz)=start_cp.origin();let (dx,dz)=dst.origin();
    for cp in [start_cp,dst]{a.world.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));}
    let projection=ProjectionChunk::capture(&a.world,dst).unwrap();
    let (tick,start,site,kind)=(1..100_000u64).find_map(|t|{
        let mut r=SchedulerRandom::for_chunk(seed,t,start_cp);let start=sample_start(&a.world,start_cp,&mut r)?;
        if !(12..=100).contains(&start.y)||start.x<sx+12{return None;}
        let chunk=a.world.chunk(start_cp)?;
        let top=(0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|!chunk.get(start.x-sx,y,start.z-sz).is_air()).unwrap_or(-1);
        if top<start.y+6||(r.unit()?*4.).ceil()<1.{return None;}
        let site=walk(start,&mut r)?;
        if ChunkPos::from_world(site.x,site.z)!=dst||!(2..=13).contains(&(site.x-dx))||!(2..=13).contains(&(site.z-dz)){return None;}
        let kind=projection.at(&a.world,site).ok()?;
        r.bounded(1)?;r.bounded(1)?;
        if r.bounded(10)?!=0{return None;}
        Some((t,start,site,kind))
    }).expect("deterministic walk from non-slime chunk into native slime habitat");
    for (ox,oz) in [(sx,sz),(dx,dz)]{for x in 0..16{for z in 0..16{for y in -1..=4{
        a.world.set_block_quiet(IVec3::new(ox+x,start.y+y,oz+z),if y==-1{STONE}else{AIR});
    }}}}
    assert_eq!(sample_start(&a.world,start_cp,&mut SchedulerRandom::for_chunk(seed,tick,start_cp)),Some(start));
    let target=Vec3::new(site.x as f32+0.5,site.y as f32,site.z as f32+0.5);
    a.player=Player::new(target+Vec3::new(-40.,0.,0.));a.world_spawn=target+Vec3::new(0.,0.,35.);
    a.spawn=a.player.pos;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    let p=a.player.pos.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    a.streamer=ChunkStreamer::new(StreamConfig::default());
    for cp in [center,center.offset(-1,0),center.offset(0,-1),center.offset(-1,-1)]{
        assert_ne!(cp,start_cp);assert_ne!(cp,dst);
        a.world.insert_chunk(Chunk::new(cp));a.streamer.prime(&mut a.world,cp,0);
    }
    a.streamer.prime(&mut a.world,start_cp,0);
    assert!(a.world.chunk(dst).is_some()&&!a.streamer.is_active(dst));
    let data=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let version=br#"{"id":"1.21.1"}"#;
    let catalog=||Catalog::bake(version,[(format!("data/minecraft/worldgen/biome/{}.json",kind.local_key()),data.to_vec())]).unwrap();
    let clock=Clock::from_parts(tick-1,tick-1,0,true).unwrap();
    let reset=|a:&mut App|{
        a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::restore(clock,true,tick-1,&[]);
        a.slime_scheduler=Some(Runtime::new(catalog(),StructureCatalog::bake(version,[]).unwrap(),tick-1));
    };
    reset(&mut a);let resident=a.world.chunk_count();a.advance_native_world_clock(0.05);
    assert!(a.mobs.is_empty());assert_eq!(a.slime_scheduler.as_ref().unwrap().crossed,0);
    assert_eq!(a.world.chunk_count(),resident); // cached but inactive destination, no load
    a.streamer.prime(&mut a.world,dst,0);reset(&mut a);a.advance_native_world_clock(0.05);
    assert_eq!(a.world.chunk_count(),resident);let r=a.slime_scheduler.as_ref().unwrap();assert!(r.crossed>=1);
    assert!(a.mobs.iter().any(|m|m.pos==target&&m.slime_origin_known()));
    assert!(r.projections.len()<=6);
    // At 24 exactly from the player reject. At 24 horizontally from
    // the shared spawn block, the actual center includes +0.5 in Y.
    let sd=slime_spawn::scheduled_distance;
    assert!(!sd(site,target+Vec3::new(24.,0.,0.),a.world_spawn));
    assert!(sd(site,target+Vec3::new(128.,0.,0.),a.world_spawn));
    assert!(!sd(site,target+Vec3::new(128.25,0.,0.),a.world_spawn));
    assert!(sd(site,a.player.pos,target+Vec3::new(24.,0.,0.)));
    assert!(!sd(site,a.player.pos,target+Vec3::new(23.,0.,0.)));
    println!("SLIME_SCHEDULE_CROSS_CHUNK_OK non_slime_source=1 cached_refused=1 actual_destination=1 no_load=1 distance_center=1");
}

#[cfg(all(test,feature="qa-slime-height-summary"))]
#[test]
fn slime_scheduler_world_surface_ab_exact_after_edits(){
    use crate::{block::{AIR,STONE,WATER,LEAVES},chunk::Chunk};
    let mut chunk=Chunk::new(ChunkPos::new(-3,-7));
    let check=|c:&Chunk,x,z|{
        let old=(0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|!c.get(x,y,z).is_air()).unwrap_or(-1);
        assert_eq!(c.world_surface_non_air(x,z),old);old
    };
    assert_eq!(check(&chunk,2,3),-1);
    chunk.set(2,12,3,STONE);chunk.set(2,63,3,WATER);chunk.set(2,255,3,LEAVES);
    assert_eq!(check(&chunk,2,3),255);
    chunk.set(2,255,3,AIR);assert_eq!(check(&chunk,2,3),63);
    chunk.set(2,63,3,AIR);assert_eq!(check(&chunk,2,3),12);
    chunk.set(2,12,3,AIR);assert_eq!(check(&chunk,2,3),-1);
    let mut columns=0usize;
    for z in -4..=4{for x in -4..=4{
        let mut generated=crate::generation::generate_chunk(73,ChunkPos::new(x,z));
        for lz in 0..16{for lx in 0..16{check(&generated,lx,lz);columns+=1;}}
        for (lx,lz) in [(2,3),(0,0),(15,15)]{
            let top=check(&generated,lx,lz);let previous=generated.get(lx,255,lz);
            generated.set(lx,255,lz,WATER);assert_eq!(check(&generated,lx,lz),255);
            generated.set(lx,255,lz,previous);assert_eq!(check(&generated,lx,lz),top);
        }
    }}
    assert_eq!(columns,81*256);
    println!("SLIME_HEIGHT_SUMMARY_EXACT_OK real_columns={columns} edits=243 empty=1 water=1 leaves=1 no_new_storage=1");
}

#[cfg(all(test,feature="qa-slime-height-summary"))]
#[test]
fn slime_scheduler_world_surface_actual_radius6_ab(){
    use crate::{slime_biome_catalog::structure::StructureCatalog,slime_population::EngineOccupation};
    fn build(fast:bool)->Box<App>{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();
        a.player=Player::new(Vec3::new(8.5,130.,8.5));a.world_spawn=Vec3::new(0.5,130.,0.5);
        a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
        a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),6);
        let clock=Clock::fresh();a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::new(clock);
        // Authored mixed weighted rows; preserve selection and outcomes.
        let data=br#"{"spawners":{"monster":[{"type":"minecraft:qa_other","weight":99,"minCount":1,"maxCount":1},{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
        let version=br#"{"id":"1.21.1"}"#;
        let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
        let catalog=Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),data.to_vec()))).unwrap();
        let mut r=Runtime::new(catalog,StructureCatalog::bake(version,[]).unwrap(),0);r.fast_height=fast;a.slime_scheduler=Some(r);a
    }
    let mut a=build(false);let mut b=build(true);let n=a.world.chunk_count();assert_eq!(n,b.world.chunk_count());
    assert_eq!(a.streamer.active_count(),169);assert_eq!(b.streamer.active_count(),169);
    let mut old=Vec::with_capacity(80);let mut new=Vec::with_capacity(80);
    fn sample(a:&mut App)->f64{let t=std::time::Instant::now();a.advance_native_world_clock(0.05);t.elapsed().as_secs_f64()*1000.}
    for i in 0..90{
        let (o,c)=if i%2==0{let x=sample(&mut a);let y=sample(&mut b);(x,y)}else{let y=sample(&mut b);let x=sample(&mut a);(x,y)};
        if i>=10{old.push(o);new.push(c);}
        assert_eq!(a.native_clock,b.native_clock);
        assert_eq!(crate::slime::snapshot(&a.mobs),crate::slime::snapshot(&b.mobs));
        let x=a.slime_scheduler.as_ref().unwrap();let y=b.slime_scheduler.as_ref().unwrap();
        assert_eq!((x.completed,x.sampled,x.admitted,x.crossed,x.projection_bakes,x.projection_hits),(y.completed,y.sampled,y.admitted,y.crossed,y.projection_bakes,y.projection_hits));
    }
    assert_eq!(a.world.engine_occupation.as_ref().unwrap().records(),b.world.engine_occupation.as_ref().unwrap().records());
    assert_eq!(a.world.chunk_count(),n);assert_eq!(b.world.chunk_count(),n);
    let r=a.slime_scheduler.as_ref().unwrap();assert_eq!(r.completed,90);assert!(r.sampled>=169*30);
    old.sort_by(f64::total_cmp);new.sort_by(f64::total_cmp);
    let gain=(old[40]-new[40])/old[40];let decision=if gain>=0.15&&new[75]<=old[75]{"PASS"}else{"VETO"};
    println!("SLIME_HEIGHT_SUMMARY_AB_OK ticks=90 real_samples={} actual_slimes={} exact_receipts=1 old_p50_ms={:.6} new_p50_ms={:.6} old_p95_ms={:.6} new_p95_ms={:.6} gain_pct={:.2} decision={} no_acer_claim=1",r.sampled,r.admitted,old[40],new[40],old[75],new[75],gain*100.,decision);
}

#[cfg(feature="qa-general57-stage")]
impl App{
    /// Used only by the signed disposable G57 process. Authored metadata
    /// is not persisted or used by ordinary runtime's local-Java loader.
    pub(super) fn general57_slime_room_proof(&mut self)->Result<(),String>{
        if !self.native_clock.is_some_and(|c|self.world.engine_occupation.as_ref().is_some_and(|h|h.known()&&h.sampled_ticks()==c.simulated_ticks())){
            return Err("known ordinary clock and occupation required".into());
        }
        let clock=self.native_clock.unwrap();let ox=(self.player.pos.x+31.5).round()as i32;let oz=(self.player.pos.z-8.5).round()as i32;
        let cp=ChunkPos::from_world(ox,oz);assert_eq!(cp.origin(),(ox,oz));
        assert!(slime_spawn::slime_chunk(self.world.seed,cp.x,cp.z)&&slime_spawn::slime_chunk(self.world.seed,cp.x+1,cp.z));
        let center=ChunkPos::from_world(self.player.pos.block_pos().x,self.player.pos.block_pos().z);
        self.streamer.prime(&mut self.world,center,4);
        assert!(self.streamer.is_active(cp)&&self.streamer.is_active(cp.offset(1,0)));
        self.mobs.clear();
        let data=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
        let version=br#"{"id":"1.21.1"}"#;
        let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
        let catalog=Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),data.to_vec())))?;
        self.slime_scheduler=Some(Runtime::new(catalog,StructureCatalog::bake(version,[])? ,clock.simulated_ticks()));
        let in_room=|m:&Mob|m.kind==MobKind::Slime&&m.slime_origin_known()&&m.pos.x>=ox as f32&&m.pos.x<(ox+32)as f32&&m.pos.z>=oz as f32&&m.pos.z<(oz+16)as f32&&(72.0..104.0).contains(&m.pos.y);
        let mut ticks=0;
        for _ in 0..1600{
            self.advance_native_world_clock(0.05);ticks+=1;
            if self.mobs.iter().any(in_room){break;}
        }
        let admitted=self.slime_scheduler.take().unwrap().admitted;
        if !self.mobs.iter().any(in_room){return Err(format!("authored proof: no natural slime in actual viewing room after {ticks} ticks, admitted={admitted}"));}
        println!("GENERAL57_ROOM_NATIVE_SLIME_OK ticks={ticks} admitted={admitted} local_user_catalog_not_bundled=1");Ok(())
    }
}

#[cfg(all(test,feature="qa-creeper-scheduler-native"))]
#[test]
fn creeper_scheduler_native_actual_high_y_weighted_shared_cap(){
    use crate::{block::{AIR,STONE},chunk::Chunk,slime_population::EngineOccupation,horse::HorseRecord};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);a.mobs.clear();
    let cp=ChunkPos::new(-3,4);let(x,z)=cp.origin();
    a.world.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));
    let projection=ProjectionChunk::capture(&a.world,cp).unwrap();
    // Above cave-slime range and outside swamp Y. Actual projected biome,
    // natural top, real seed stream, and actual monster-light draws.
    let (tick,start,site,kind)=(1..50_000).find_map(|t|{
        let mut r=SchedulerRandom::for_chunk(seed,t,cp);
        let start=sample_start(&a.world,cp,&mut r)?;
        if !(105..=114).contains(&start.y){return None;}
        let c=a.world.chunk(cp)?;
        let top=(0..crate::chunk::WORLD_HEIGHT).rev().find(|&y|!c.get(start.x-x,y,start.z-z).is_air()).unwrap_or(-1);
        if top<start.y+6||(r.unit()?*4.).ceil()<1.{return None;}
        let site=walk(start,&mut r)?;
        if !(4..=11).contains(&(site.x-x))||!(4..=11).contains(&(site.z-z)){return None;}
        let k=projection.at(&a.world,site).ok()?;
        r.bounded(1)?;r.bounded(1)?;
        if r.bounded(32)?<15||r.bounded(8)?<7{return None;}
        Some((t,start,site,k))
    }).expect("known non-slime-height actual Creeper position");
    for dx in 0..16{for dz in 0..16{for dy in -1..=4{
        a.world.set_block_quiet(IVec3::new(x+dx,start.y+dy,z+dz),if dy==-1||dy==4{STONE}else{AIR});
    }}}
    a.world.relight_area(cp);
    assert_eq!(sample_start(&a.world,cp,&mut SchedulerRandom::for_chunk(seed,tick,cp)),Some(start));
    let target=Vec3::new(site.x as f32+0.5,site.y as f32,site.z as f32+0.5);
    a.player=Player::new(target+Vec3::new(-35.,0.,0.));a.world_spawn=target+Vec3::new(0.,0.,35.);
    a.spawn=a.player.pos;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let p=a.player.pos.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    a.streamer=ChunkStreamer::new(StreamConfig::default());
    for q in [center,center.offset(0,1),center.offset(0,-1),center.offset(-1,0)]{
        assert_ne!(q,cp);a.world.insert_chunk(Chunk::new(q));a.streamer.prime(&mut a.world,q,0);
    }
    a.streamer.prime(&mut a.world,cp,0);
    let version=br#"{"id":"1.21.1"}"#;
    let data=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let other=br#"{"spawners":{"monster":[{"type":"minecraft:qa_unsupported","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let catalog=|bytes:&[u8]|Catalog::bake(version,[(format!("data/minecraft/worldgen/biome/{}.json",kind.local_key()),bytes.to_vec()),("data/minecraft/worldgen/biome/qa_unmapped.json".into(),data.to_vec())]).unwrap();
    let clock=Clock::from_parts(18_000,tick-1,0,false).unwrap();
    let reset=|a:&mut App,data:&[u8]|{
        a.mobs.clear();a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::restore(clock,true,tick-1,&[]);
        a.slime_scheduler=Some(Runtime::new(catalog(data),StructureCatalog::bake(version,[]).unwrap(),tick-1));
    };
    reset(&mut a,other);a.advance_native_world_clock(0.05);
    assert!(a.mobs.is_empty());assert!(a.slime_scheduler.as_ref().unwrap().creeper_enabled); // selected unsupported, no reroll
    reset(&mut a,data);
    assert!(a.horses.restore(&[HorseRecord{id:101,pos:target,yaw:0.,temper:0,tamed:false,saddled:false,health:20.,armor:None}]));
    a.advance_native_world_clock(0.05);
    assert!(a.mobs.iter().all(|m|m.pos!=target),"real horse occupancy must forbid the first site");
    assert!(a.horses.restore(&[]));reset(&mut a,data);
    a.advance_native_world_clock(0.02);assert!(a.mobs.is_empty());
    a.advance_native_world_clock(0.03);
    let r=a.slime_scheduler.as_ref().unwrap();assert_eq!(r.completed,1);assert!(r.admitted>=1);
    let spawned=a.mobs.iter().find(|m|m.pos==target).expect("real completed-tick native body");
    assert!(crate::creeper_native_archive::confirmed(spawned));
    assert!(spawned.native_creeper_traits().is_some());assert_eq!(spawned.kind,MobKind::Creeper);
    assert_eq!(a.ordinary_monster_counts().unwrap().global,a.mobs.len()as u32);
    let before=a.mobs.len();assert!((1..=4).contains(&before));a.advance_native_world_clock(0.05);assert_eq!(a.mobs.len(),before);
    let mut legacy=Mob::new(MobKind::Creeper,target,919);legacy.positive_ordinary_spawn();
    let mut zombie=Mob::new(MobKind::Zombie,target,921);zombie.positive_ordinary_spawn();
    assert!(a.native_creeper_owns_legacy(&legacy));assert!(!a.native_creeper_owns_legacy(&zombie));assert!(!a.native_creeper_owns_legacy(&a.mobs[0]));
    #[cfg(feature="qa-monster-mix-covered-caves")]
    {
        // Existing native bodies remain valid/censused. The genuine
        // high-Y cave source path still owns this resident covered site.
        assert!(resident_creeper_roof(&a.world,site));
        let ids=a.mobs.iter().map(|m|m.id).collect::<Vec<_>>();
        a.slime_scheduler=Some(Runtime::ordinary(catalog(data),StructureCatalog::bake(version,[]).unwrap(),a.native_clock.unwrap().simulated_ticks()));
        assert!(a.slime_scheduler.as_ref().unwrap().catalog.as_ref().unwrap().has_uncosted_creeper());
        assert!(a.native_creeper_owns_legacy(&legacy));
        assert_eq!(a.mobs.iter().map(|m|m.id).collect::<Vec<_>>(),ids);
        let surface=a.world.surface_height(site.x,site.z)+1;
        let mut surface_legacy=Mob::new(MobKind::Creeper,Vec3::new(target.x,surface as f32,target.z),923);
        surface_legacy.positive_ordinary_spawn();
        assert!(!resident_creeper_roof(&a.world,surface_legacy.pos.block_pos()));
        assert!(!a.native_creeper_owns_legacy(&surface_legacy));
        reset(&mut a,data);
        a.slime_scheduler=Some(Runtime::ordinary(catalog(data),StructureCatalog::bake(version,[]).unwrap(),tick-1));
        a.advance_native_world_clock(0.05);
        assert!(a.mobs.iter().any(|m|m.pos==target&&m.native_creeper_traits().is_some()));
        assert_eq!(a.slime_scheduler.as_ref().unwrap().completed,1);
        println!("MONSTER_MIX_CAVE_PRESERVED_OK actual_high_y=1 legacy_surface_allowed=1 covered_legacy_suppressed=1 existing_bodies_preserved=1");
    }
    a.slime_scheduler=None;assert!(!a.native_creeper_owns_legacy(&legacy));
    println!("CREEPER_SCHEDULER_NATIVE_OK actual_y={} weighted_no_reroll=1 horse_collision=1 shared_cap=1 split_tick=1 finalized=1 selective_legacy=1 fallback=1",site.y);
}

#[cfg(all(test,feature="qa-creeper-scheduler-native",feature="qa-slime-height-summary"))]
#[test]
fn creeper_scheduler_native_radius6_cost_witness(){
    use crate::{slime_biome_catalog::structure::StructureCatalog,slime_population::EngineOccupation};
    let base:&[u8]=br#"{"spawners":{"monster":[{"type":"minecraft:qa_other","weight":1000000,"minCount":1,"maxCount":1}]}, "spawn_costs":{}}"#;
    let extra:&[u8]=br#"{"spawners":{"monster":[{"type":"minecraft:qa_other","weight":1000000,"minCount":1,"maxCount":1},{"type":"minecraft:creeper","weight":1,"minCount":1,"maxCount":1}]}, "spawn_costs":{}}"#;
    let v=br#"{"id":"1.21.1"}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();
    a.player=Player::new(Vec3::new(8.5,130.,8.5));a.world_spawn=Vec3::new(0.5,130.,0.5);
    a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),6);
    let chunks=a.world.chunk_count();let mut old=Vec::new();let mut new=Vec::new();
    for round in 0..4{for enabled in if round%2==0{[false,true]}else{[true,false]}{
        let bytes=if enabled{extra}else{base};
        let catalog=Catalog::bake(v,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),bytes.to_vec()))).unwrap();
        let clock=Clock::fresh();a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::new(clock);a.mobs.clear();
        a.slime_scheduler=Some(Runtime::new(catalog,StructureCatalog::bake(v,[]).unwrap(),0));
        for _ in 0..10{a.advance_native_world_clock(0.05);}
        let samples=if enabled{&mut new}else{&mut old};
        for _ in 0..60{let t=std::time::Instant::now();a.advance_native_world_clock(0.05);samples.push(t.elapsed().as_secs_f64()*1000.);}
        let r=a.slime_scheduler.as_ref().unwrap();assert_eq!(r.completed,70);assert_eq!(r.sampled,169*70);assert_eq!(a.world.chunk_count(),chunks);
        assert_eq!(r.creeper_enabled,enabled);
        // Authored rare row and fixed daylight, intentionally no body
        // throughput claim; actual positive admission is a separate test.
        assert_eq!(r.admitted,0);assert!(a.mobs.is_empty());assert!(r.projections.len()<=169);
    }}
    old.sort_by(f64::total_cmp);new.sort_by(f64::total_cmp);
    println!("CREEPER_SCHEDULER_COST_OK active=169 ticks=560 samples=240_each authored_rare=1 actual_bodies=0 no_load=1 baseline_p50_ms={:.6} baseline_p95_ms={:.6} native_p50_ms={:.6} native_p95_ms={:.6} no_acer_claim=1",old[120],old[228],new[120],new[228]);
}

#[cfg(test)]
#[test]
fn slime_scheduler_local_exact_reference_with_wrong_version_pin(){
    // Authored valid ZIP container, intentionally no sound/texture and no
    // third-party data. Strict catalogue reader still inspects 64+6 rows.
    fn zip(rows:&[(String,Vec<u8>)])->Vec<u8>{
        fn w16(b:&mut Vec<u8>,n:u16){b.extend(n.to_le_bytes());}
        fn w32(b:&mut Vec<u8>,n:u32){b.extend(n.to_le_bytes());}
        let mut out=Vec::new();let mut central=Vec::new();
        for (name,data) in rows{
            let offset=out.len()as u32;let crc=crate::texpack::crc32(data);let n=data.len()as u32;
            w32(&mut out,0x04034b50);w16(&mut out,20);for _ in 0..4{w16(&mut out,0);}
            w32(&mut out,crc);w32(&mut out,n);w32(&mut out,n);w16(&mut out,name.len()as u16);w16(&mut out,0);out.extend(name.as_bytes());out.extend(data);
            w32(&mut central,0x02014b50);w16(&mut central,20);w16(&mut central,20);for _ in 0..4{w16(&mut central,0);}
            w32(&mut central,crc);w32(&mut central,n);w32(&mut central,n);w16(&mut central,name.len()as u16);for _ in 0..4{w16(&mut central,0);}
            w32(&mut central,0);w32(&mut central,offset);central.extend(name.as_bytes());
        }
        let start=out.len()as u32;let len=central.len()as u32;out.extend(&central);w32(&mut out,0x06054b50);w16(&mut out,0);w16(&mut out,0);
        w16(&mut out,rows.len()as u16);w16(&mut out,rows.len()as u16);w32(&mut out,len);w32(&mut out,start);w16(&mut out,0);out
    }
    fn jar(version:&str)->Vec<u8>{
        let mut rows=vec![("version.json".into(),format!(r#"{{"id":"{version}"}}"#).into_bytes())];
        for i in 0..64{
            // Authored row only, not copied from the game. It proves that
            // a real local catalog with a Creeper row cannot itself enable
            // the disproportionate ordinary spawn producer.
            let data=if i==0{br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":11,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#.as_slice()}else{br#"{"spawners":{"monster":[]},"spawn_costs":{}}"#.as_slice()};
            rows.push((format!("data/minecraft/worldgen/biome/qa_{i}.json"),data.to_vec()));
        }
        for key in crate::slime_biome_catalog::structure::KEYS{
            rows.push((format!("data/minecraft/worldgen/structure/{key}.json"),br#"{"spawn_overrides":{"monster":{"bounding_box":"piece","spawns":[]}}}"#.to_vec()));
        }
        zip(&rows)
    }
    struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=std::env::temp_dir().join(format!("tc-slime-local-exact-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let _scratch=Scratch(root.clone());let install=root.join("curseforge").join("minecraft").join("Install");
    let wrong=install.join("versions/1.21.8/1.21.8.jar");let right=install.join("versions/1.21.1/1.21.1.jar");
    std::fs::create_dir_all(wrong.parent().unwrap()).unwrap();std::fs::create_dir_all(right.parent().unwrap()).unwrap();
    let bad=jar("1.21.8");let exact=jar("1.21.1");std::fs::write(&wrong,&bad).unwrap();std::fs::write(&right,&exact).unwrap();
    let candidates=local_catalog_candidates(Some(wrong.clone()),&[install.clone(),install.clone()]);
    assert_eq!(candidates,vec![wrong.clone(),right.clone()]);assert!(Runtime::load(&wrong,0).is_err());
    let r=Runtime::load_first(candidates,721).unwrap();assert_eq!(r.catalog.as_ref().unwrap().count(),64);assert_eq!(r._structures.as_ref().unwrap().count(),6);assert_eq!(r.last_tick,721);
    #[cfg(feature="qa-monster-mix-covered-caves")]
    {
        assert!(r.catalog.as_ref().unwrap().has_uncosted_creeper());
        assert!(r.creeper_enabled&&r.creeper_covered_only);
        println!("MONSTER_MIX_LOCAL_LOADER_OK authored_row_preserved=1 ordinary_native_creeper_covered_only=1 source_no_download=1");
    }
    assert_eq!(std::fs::read(&wrong).unwrap(),bad);assert_eq!(std::fs::read(&right).unwrap(),exact);
    assert_eq!(local_catalog_candidates(None,&[install.clone()]),vec![right.clone()]);
    std::fs::remove_file(&right).unwrap();assert!(Runtime::load_first(local_catalog_candidates(Some(wrong.clone()),&[install]),0).is_err());
    println!("SLIME_EXACT_LOCAL_REF_OK wrong_pin_refused=1 exact_sibling=1 duplicate_roots=1 no_download=1 sources_unchanged=1");
}

#[cfg(feature="qa-general66-stage")]
impl App{
    pub(super) fn general66_factual_room_proof(&mut self)->Result<u64,String>{
        let r=self.slime_scheduler.as_ref().ok_or("agendador ausente na abertura real")?;
        if r.catalog.is_some()||r._structures.is_some(){return Err("prova requer raiz vazia sem Java local".into());}
        let ox=(self.player.pos.x+31.5).round()as i32;let oz=(self.player.pos.z-8.5).round()as i32;
        let cp=ChunkPos::from_world(ox,oz);
        if cp.origin()!=(ox,oz)||!slime_spawn::slime_chunk(self.world.seed,cp.x,cp.z)||!slime_spawn::slime_chunk(self.world.seed,cp.x+1,cp.z){
            return Err("geometria da sala invalida".into());
        }
        let in_room=|m:&Mob|m.kind==MobKind::Slime&&m.slime_origin_known()&&m.pos.x>=ox as f32&&m.pos.x<(ox+32)as f32&&m.pos.z>=oz as f32&&m.pos.z<(oz+16)as f32&&(72.0..104.0).contains(&m.pos.y);
        if self.mobs.iter().any(in_room){return Err("slime pre-existente".into());}
        // No synthetic catalogue, no injected mob, no clearing ordinary
        // census or forcing time. Advance the same completed App frames
        // as play. First exercise the difficulty gate.
        self.settings.difficulty=crate::shell::Difficulty::Peaceful;
        for _ in 0..40{self.update(0.05);}
        if self.mobs.iter().any(in_room)||self.slime_scheduler.as_ref().is_none_or(|r|r.admitted!=0){
            return Err("spawn indevido em Pacifico".into());
        }
        self.settings.difficulty=crate::shell::Difficulty::Normal;
        for tick in 1..=2400{
            self.update(0.05);
            if self.mobs.iter().any(in_room){
                let r=self.slime_scheduler.as_ref().ok_or("agendador perdido")?;
                println!("SLIME_FACTUAL_APP_ROOM_OK tick={tick} completed={} sampled={} admitted={} crossed={} actual_update=1 peaceful_negative=1 local_assets=0",r.completed,r.sampled,r.admitted,r.crossed);
                return Ok(tick);
            }
        }
        let diag=self.slime_scheduler.as_ref().map(|r|(r.completed,r.sampled,r.admitted,r.crossed,r.projection_bakes,r.projection_hits));
        Err(format!("sem slime natural na sala apos 2400 ticks; scheduler={diag:?} census={:?} player={:?} spawn={:?} active_pair={}/{} clock={:?}",self.ordinary_monster_counts(),self.player.pos,self.world_spawn,self.streamer.is_active(cp),self.streamer.is_active(cp.offset(1,0)),self.native_clock))
    }
}

#[cfg(all(test,feature="qa-general66-stage",feature="qa-creeper-scheduler-native"))]
#[test]
fn feedback_slime_room_catalog_does_not_turn_creeper_rolls_into_slimes(){
    use crate::slime_biome_projection::Kind;
    let version=br#"{"id":"1.21.1"}"#;
    let data=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let catalog=Catalog::bake(version,[("data/minecraft/worldgen/biome/plains.json".into(),data.to_vec())]).unwrap();
    let mut r=Runtime::new(catalog,StructureCatalog::bake(version,[]).unwrap(),0);
    assert!(r.creeper_enabled);
    struct Draw(usize);
    impl NaturalDraws for Draw{fn unit(&mut self)->Option<f32>{None}fn bounded(&mut self,n:u32)->Option<u32>{assert_eq!(n,1);self.0+=1;Some(0)}}
    let mut draw=Draw(0);assert_eq!(r.choose_group(Kind::Plains,&mut draw),Some((4,MobKind::Creeper)));assert_eq!(draw.0,2);
    r.creeper_enabled=false;let mut draw=Draw(0);assert_eq!(r.choose_group(Kind::Plains,&mut draw),None);assert_eq!(draw.0,2);
    println!("FEEDBACK_SLIME_SCOPE_OK source_creeper_group=4 isolated_rejection=1 draws_unchanged=2 no_reroll=1");
}


#[cfg(all(test,feature="qa-monster-mix-covered-caves"))]
#[test]
fn monster_mix_resident_roof_witness(){
    use crate::{block::{AIR,STONE,GLASS,COBBLESTONE_WALL},chunk::Chunk};
    let mut w=World::new(73);let cp=ChunkPos::new(0,0);w.insert_chunk(Chunk::new(cp));
    let feet=IVec3::new(8,150,8);let roof=feet+IVec3::new(0,4,0);
    w.set_block_quiet(feet+IVec3::new(0,-1,0),STONE);
    assert!(!resident_creeper_roof(&w,feet));
    w.set_block_quiet(roof,GLASS);assert!(!resident_creeper_roof(&w,feet));
    w.set_block_quiet(roof,COBBLESTONE_WALL);assert!(!resident_creeper_roof(&w,feet));
    w.set_block_quiet(roof,STONE);assert!(resident_creeper_roof(&w,feet));
    assert!(!resident_creeper_roof(&w,IVec3::new(8,w.surface_height(8,8)+1,8)));
    assert!(!resident_creeper_roof(&w,IVec3::new(16,150,8)));
    w.set_block_quiet(roof,AIR);assert!(!resident_creeper_roof(&w,feet));
    assert_eq!(w.chunk_count(),1);
    // Exact selected Creeper row/group in both policies. Ownership is a
    // geometry decision after both original bounded draws, never a new
    // choice or a reduced source group. No replacement RNG is involved.
    let version=br#"{"id":"1.21.1"}"#;
    let row=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let catalog=||Catalog::bake(version,[("data/minecraft/worldgen/biome/plains.json".into(),row.to_vec())]).unwrap();
    let unrestricted=Runtime::new(catalog(),StructureCatalog::bake(version,[]).unwrap(),0);
    let split=Runtime::ordinary(catalog(),StructureCatalog::bake(version,[]).unwrap(),0);
    struct Draw(usize);
    impl NaturalDraws for Draw{
        fn unit(&mut self)->Option<f32>{panic!("weighted group uses bounded draws only")}
        fn bounded(&mut self,n:u32)->Option<u32>{assert_eq!(n,1);self.0+=1;Some(0)}
    }
    let mut original=Draw(0);let mut partition=Draw(0);
    let kind=crate::slime_biome_projection::Kind::Plains;
    assert_eq!(unrestricted.choose_group(kind,&mut original),Some((4,MobKind::Creeper)));
    assert_eq!(split.choose_group(kind,&mut partition),Some((4,MobKind::Creeper)));
    assert!(unrestricted.owns_creeper_site(&w,feet));assert!(!split.owns_creeper_site(&w,feet));
    w.set_block_quiet(roof,STONE);assert!(split.owns_creeper_site(&w,feet));
    assert_eq!((original.0,partition.0),(2,2));
    println!("MONSTER_MIX_ROOF_WITNESS_OK opaque_full=1 glass_partial_refused=2 surface_refused=1 edit_invalidation=1 unloaded_refused=1 no_load=1 same_group4=1 draws_unchanged=2");
}
#[cfg(all(test,feature="qa-monster-mix-covered-caves"))]
#[test]
fn monster_mix_actual_producers_authored_ab(){
    use crate::{block::STONE,slime_population::EngineOccupation};
    let seed=73;
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    a.world=World::new(seed);a.mobs.clear();a.screen=ShellScreen::Playing;
    a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(8.5,231.,8.5));a.world_spawn=Vec3::new(1000.5,231.,1000.5);
    a.streamer=ChunkStreamer::new(StreamConfig::default());
    a.streamer.prime(&mut a.world,ChunkPos::new(0,0),4);
    let positions:Vec<_>=a.streamer.active_positions().into_iter().collect();
    assert_eq!(positions.len(),81);
    for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{
        a.world.set_block_quiet(IVec3::new(x+dx,230,z+dz),STONE);
    }}}
    a.world.relight_positions(&positions);
    let chunks=a.world.chunk_count();
    let version=br#"{"id":"1.21.1"}"#;
    // Same authored weights and group ranges as the fallback A/B; not a
    // claim about vanilla. Both producers use real resident geometry.
    let rows=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4},{"type":"minecraft:zombie","weight":1,"minCount":4,"maxCount":4},{"type":"minecraft:skeleton","weight":1,"minCount":4,"maxCount":4},{"type":"minecraft:spider","weight":1,"minCount":4,"maxCount":4},{"type":"minecraft:enderman","weight":1,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let catalog=||Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),rows.to_vec()))).unwrap();
    let mut results=Vec::new();
    // Open fixture A/B and then the partition in a huge resident roof
    // fixture. The last trial exposes incomplete MONSTER coverage in
    // caves even when the surface producer has disjoint ownership.
    let trials=if cfg!(all(feature="qa-monster-mix-shared-cap",feature="qa-monster-mix-surface-distance")){9}
        else if cfg!(feature="qa-monster-mix-shared-cap"){5}else{3};
    for (index,(partition,roof_heavy)) in [(false,false),(true,false),(true,true),(true,false),(true,true),(true,false),(true,true),(true,false),(true,true)].into_iter().take(trials).enumerate(){
        // Restore the identical open geometry before each paired mode.
        if index>=3&&!roof_heavy{
            for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{
                a.world.set_block_quiet(IVec3::new(x+dx,234,z+dz),crate::block::AIR);
            }}}
            a.world.relight_positions(&positions);
        }
        if roof_heavy{
            for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{
                a.world.set_block_quiet(IVec3::new(x+dx,234,z+dz),STONE);
            }}}
            a.world.relight_positions(&positions);
        }
        a.mobs.clear();a.spawner=Spawner::new(seed);
        let clock=Clock::from_parts(18_000,0,0,false).unwrap();
        a.native_clock=Some(clock);a.world.engine_occupation=EngineOccupation::restore(clock,true,0,&[]);
        let structures=StructureCatalog::bake(version,[]).unwrap();
        a.slime_scheduler=Some(if partition{Runtime::ordinary(catalog(),structures,0)}else{Runtime::new(catalog(),structures,0)});
        let mut legacy_admitted=0;let mut legacy_suppressed=0;let mut legacy_creepers=0;
        for _ in 0..600{
            a.advance_native_world_clock(0.05);
            #[cfg(feature="qa-monster-mix-shared-cap")]
            let admitted=match index{
                0..=2=>a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,a.player.pos,-1.,0.05,a.settings.difficulty.hostile_cap(),false),
                3|4=>a.tick_partitioned_legacy_spawner_policy(-1.,0.05,false,true,false),
                5|6=>a.tick_partitioned_legacy_spawner_policy(-1.,0.05,false,false,true),
                _=>a.tick_partitioned_legacy_spawner(-1.,0.05,false),
            };
            #[cfg(not(feature="qa-monster-mix-shared-cap"))]
            let admitted=a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,a.player.pos,-1.,0.05,a.settings.difficulty.hostile_cap(),false);
            if let Some(m)=admitted{
                if index>=5{assert!(slime_spawn::scheduled_distance(m.pos.block_pos(),a.player.pos,a.world_spawn),"legacy distance gate admitted near body");}
                if m.kind==MobKind::Creeper{assert!(!resident_creeper_roof(&a.world,m.pos.block_pos()),"legacy Creeper was not surface-owned");}
                if !a.native_creeper_owns_legacy(&m){
                    if m.kind==MobKind::Creeper{legacy_creepers+=1;}
                    a.mobs.push(m);legacy_admitted+=1;
                }else{legacy_suppressed+=1;}
            }
        }
        let r=a.slime_scheduler.as_ref().unwrap();
        assert_eq!(r.completed,600);assert_eq!(a.world.chunk_count(),chunks);
        let creepers=a.mobs.iter().filter(|m|m.kind==MobKind::Creeper).count();
        let native=a.mobs.iter().filter(|m|m.native_creeper_traits().is_some()).count();
        let covered=a.mobs.iter().filter(|m|m.native_creeper_traits().is_some()&&resident_creeper_roof(&a.world,m.pos.block_pos())).count();
        let surface=native-covered;
        let other=a.mobs.iter().filter(|m|matches!(m.kind,MobKind::Zombie|MobKind::Spider|MobKind::Skeleton|MobKind::Enderman)).count();
        assert_eq!(native as u64,r.admitted);assert_eq!(creepers,native+legacy_creepers);
        assert_eq!(a.mobs.len(),native+legacy_admitted);
        assert_eq!(a.ordinary_monster_counts().unwrap().global,a.mobs.len()as u32);
        if partition{assert_eq!(surface,0,"covered-only native admitted a surface body");assert_eq!(legacy_suppressed,0);}
        results.push((creepers,native,covered,surface,other,legacy_creepers,legacy_admitted,legacy_suppressed));
        a.settings.difficulty=crate::shell::Difficulty::Peaceful;let n=a.mobs.len();
        a.advance_native_world_clock(0.05);assert!(a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,a.player.pos,-1.,2.,0,false).is_none());assert_eq!(a.mobs.len(),n);
        a.settings.difficulty=crate::shell::Difficulty::Normal;
    }
    let (before,after,roof)=(results[0],results[1],results[2]);
    #[cfg(feature="qa-monster-mix-shared-cap")]{
        let (shared_open,shared_roof)=(results[3],results[4]);
        assert_eq!(after,shared_open,"shared gate must not increase open frequency");
        assert_eq!(roof,shared_roof,"shared gate must not increase roof frequency");
        println!("MONSTER_SHARED_FREQUENCY_OK shared_open_creepers={} shared_open_others={} shared_roof_creepers={} shared_roof_others={} same_open_roof=1 residual_cave_mix=1",shared_open.0,shared_open.4,shared_roof.0,shared_roof.4);
    }
    #[cfg(all(feature="qa-monster-mix-shared-cap",feature="qa-monster-mix-surface-distance"))]{
        let (distance_open,distance_roof,combined_open,combined_roof)=(results[5],results[6],results[7],results[8]);
        println!("MONSTER_COMBINED_OBSERVATION base_open={}/{} base_roof={}/{} cap_open={}/{} cap_roof={}/{} distance_open={}/{} distance_roof={}/{} combined_open={}/{} combined_roof={}/{} no_near_legacy=1",after.0,after.4,roof.0,roof.4,results[3].0,results[3].4,results[4].0,results[4].4,distance_open.0,distance_open.4,distance_roof.0,distance_roof.4,combined_open.0,combined_open.4,combined_roof.0,combined_roof.4);
        assert!(combined_open.0<=after.0&&combined_roof.0<=roof.0,"combined Creeper increase: open {after:?} -> {combined_open:?}, roof {roof:?} -> {combined_roof:?}");
        assert!(combined_open.2>0&&combined_roof.2>0,"native covered bodies must remain");
        assert_eq!(combined_open,distance_open,"in 81 active region cap-only test is neutral");
        assert_eq!(combined_roof,distance_roof,"in 81 active region cap-only test is neutral");
        println!("MONSTER_COMBINED_FREQUENCY_OK native_covered_preserved=1 combined_no_increase=1 combined_no_near=1 independent_controls=2");
    }
    assert!(before.3>0,"open fixture must exercise native surface admission");
    assert!(after.2>0,"partition must retain a real resident covered admission");
    assert!(roof.2>0,"roof-heavy geometry must exercise native covered admission");
    assert!(after.4>=before.4,"open fixture common neighbours did not improve: {before:?} versus {after:?}");
    println!("MONSTER_MIX_PARTITION_AB_OK ticks=600 active=81 fixture_not_vanilla=1 old_creepers={} old_native={} old_native_covered={} old_native_surface={} old_others={} old_legacy_creepers={} new_creepers={} new_native={} new_native_covered={} new_native_surface={} new_others={} new_legacy_creepers={} roof_creepers={} roof_native_covered={} roof_native_surface={} roof_others={} roof_legacy_creepers={} no_load=1 peaceful_refused=3",before.0,before.1,before.2,before.3,before.4,before.5,after.0,after.1,after.2,after.3,after.4,after.5,roof.0,roof.2,roof.3,roof.4,roof.5);
}

#[cfg(all(test,feature="qa-monster-mix-shared-cap"))]
#[test]
fn monster_shared_ceiling_real_surface_and_fallback(){
    use crate::{block::STONE,slime_population::{EngineOccupation,Counts}};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);
    a.mobs.clear();a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(8.5,231.,8.5));a.world_spawn=Vec3::new(1000.5,231.,1000.5);
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),2);
    let positions:Vec<_>=a.streamer.active_positions().into_iter().collect();assert_eq!(positions.len(),25);
    for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{a.world.set_block_quiet(IVec3::new(x+dx,230,z+dz),STONE);}}}
    a.world.relight_positions(&positions);
    let version=br#"{"id":"1.21.1"}"#;
    let rows=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let catalog=||Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),rows.to_vec()))).unwrap();
    let clock=Clock::from_parts(18_000,0,0,false).unwrap();a.native_clock=Some(clock);
    a.world.engine_occupation=EngineOccupation::restore(clock,true,0,&[]);
    a.slime_scheduler=Some(Runtime::ordinary(catalog(),StructureCatalog::bake(version,[]).unwrap(),0));
    let dead=Mob::new(MobKind::Zombie,a.player.pos,1001);let mut dead=dead;dead.health=0.;
    let mut persistent=Mob::new(MobKind::Vindicator,a.player.pos+Vec3::new(2.,0.,0.),1003);
    persistent.mansion_post=Some(IVec3::new(8,230,8));assert_eq!(persistent.native_census_persistence(),pop::Persistence::Yes);
    let cache=ChunkPos::new(5,5);a.world.insert_chunk(crate::chunk::Chunk::new(cache));assert!(!a.streamer.is_active(cache));
    let cached=Mob::new(MobKind::Zombie,Vec3::new(80.5,231.,80.5),1005);
    a.mobs.extend([dead,persistent,cached]);let n=a.world.chunk_count();
    assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:0,local:0}));
    assert_eq!(a.legacy_shared_ceiling().map(|(allow,e)|(allow,pop::scaled_cap(70,e.count()))),Some((true,Some(6))));
    let mut results=Vec::new();
    // Static clock and no native polling intentionally isolate the actual
    // old surface producer. Same seed, same geometry, same starting bodies.
    for mode in 0..if cfg!(feature="qa-monster-mix-surface-distance"){3}else{2}{
        let shared=mode>0;
        a.mobs.truncate(3);a.spawner=Spawner::new(seed);
        let mut creepers=0;let mut others=0;
        for _ in 0..600{
            let before=a.ordinary_monster_counts().unwrap().global;
            let next=match mode{
                0=>a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,a.player.pos,-1.,0.05,12,false),
                1=>a.tick_partitioned_legacy_spawner_policy(-1.,0.05,false,true,false),
                _=>a.tick_partitioned_legacy_spawner(-1.,0.05,false)
            };
            if let Some(m)=next{
                assert!(matches!(m.kind,MobKind::Creeper|MobKind::Zombie|MobKind::Skeleton|MobKind::Spider|MobKind::Enderman));
                if shared{assert!(before<6&&a.streamer.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z)));}
                if mode==2{assert!(slime_spawn::scheduled_distance(m.pos.block_pos(),a.player.pos,a.world_spawn));}
                if m.kind==MobKind::Creeper{creepers+=1;}else{others+=1;}a.mobs.push(m);
            }
        }
        results.push((creepers,others,a.ordinary_monster_counts().unwrap().global));
        assert_eq!(a.world.chunk_count(),n);
    }
    let(old,new)=(results[0],results[1]);
    assert!(old.2>6,"fixture must show actual aggregate overflow: {old:?}");
    assert_eq!(new.2,6);assert!(new.0<=old.0);assert!(new.0+new.1<=old.0+old.1);
    #[cfg(feature="qa-monster-mix-surface-distance")]{
        let combined=results[2];
        println!("MONSTER_COMBINED_SMALL_OBSERVATION old_creepers={} old_other={} old_total={} combined_creepers={} combined_other={} combined_count={}",old.0,old.1,old.2,combined.0,combined.1,combined.2);
        assert_eq!(combined.2,6);assert!(combined.0<=old.0,"combined small fixture Creeper count increased");
        println!("MONSTER_COMBINED_CAP_OK actual_legacy_ceiling=6 no_near=1 no_increase=1");
    }
    assert_eq!(a.legacy_shared_ceiling().map(|(allow,_)|allow),Some(false));
    // Unknown active body and old history must not fabricate a zero.
    let unknown=Mob::new(MobKind::Zombie,a.player.pos+Vec3::new(3.,0.,0.),1007);
    a.mobs.push(unknown);assert!(a.ordinary_monster_counts().is_none());assert!(a.legacy_shared_ceiling().is_none());a.mobs.pop();
    a.world.engine_occupation.as_mut().unwrap().invalidate(clock);assert!(a.legacy_shared_ceiling().is_none());
    a.slime_scheduler=None;assert!(a.legacy_shared_ceiling().is_none());
    println!("MONSTER_SHARED_CAP_OK source_cap=6 old_creepers={} old_other={} old_count={} new_creepers={} new_other={} new_count={} old_cap_retained=12 dead_persistent_cached_excluded=3 unknown_fallback=1 no_history_fallback=1 no_catalog_fallback=1 no_load=1",old.0,old.1,old.2,new.0,new.1,new.2);
}

#[cfg(all(test,feature="qa-monster-mix-surface-distance"))]
#[test]
fn monster_shared_distance_actual_legacy_surface(){
    use crate::{block::{STONE,GRASS},slime_population::EngineOccupation};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);a.mobs.clear();
    a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let player=Vec3::new(8.5,231.,8.5);let far=Vec3::new(1000.5,231.,1000.5);
    a.player=Player::new(player);a.world_spawn=far;
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),4);
    let positions:Vec<_>=a.streamer.active_positions().into_iter().collect();assert_eq!(positions.len(),81);
    for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{a.world.set_block_quiet(IVec3::new(x+dx,230,z+dz),STONE);}}}
    a.world.relight_positions(&positions);let n=a.world.chunk_count();
    let version=br#"{"id":"1.21.1"}"#;
    let rows=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":1,"minCount":4,"maxCount":4}]},"spawn_costs":{}}"#;
    let keys=["plains","forest","desert","snowy_taiga","jungle","savanna","ocean","deep_ocean","beach","river","dark_forest","swamp","lush_caves","dripstone_caves","deep_dark"];
    let catalog=Catalog::bake(version,keys.into_iter().map(|k|(format!("data/minecraft/worldgen/biome/{k}.json"),rows.to_vec()))).unwrap();
    let clock=Clock::from_parts(18_000,0,0,false).unwrap();a.native_clock=Some(clock);
    a.world.engine_occupation=EngineOccupation::restore(clock,true,0,&[]);
    a.slime_scheduler=Some(Runtime::ordinary(catalog,StructureCatalog::bake(version,[]).unwrap(),0));
    // Explicit boundary from the prior generic source audit: player
    // feet >24², <=128²; shared spawn block centre >=24².
    assert!(!slime_spawn::scheduled_distance(IVec3::new(32,231,8),player,far));
    assert!(slime_spawn::scheduled_distance(IVec3::new(33,231,8),player,far));
    assert!(slime_spawn::scheduled_distance(IVec3::new(136,231,8),player,far));
    assert!(!slime_spawn::scheduled_distance(IVec3::new(137,231,8),player,far));
    let mut old_count=0;let mut new_count=0;let mut old_creepers=0;let mut new_creepers=0;
    let mut old_near=0;let mut old_near_creepers=0;let mut same=0;let mut spawn_refused=0;
    for rng_seed in (1..=1023u64).step_by(2){
        a.world_spawn=far;a.spawner=Spawner::new(rng_seed);
        let old=a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,player,-1.,1.,12,false);
        a.spawner=Spawner::new(rng_seed);
        let new=a.tick_partitioned_legacy_spawner_policy(-1.,1.,false,false,true);
        a.spawner=Spawner::new(rng_seed);
        let combined=a.tick_partitioned_legacy_spawner(-1.,1.,false);
        assert_eq!(new.as_ref().map(|m|(m.id,m.kind,m.pos)),combined.as_ref().map(|m|(m.id,m.kind,m.pos)));
        if let Some(m)=old.as_ref(){
            old_count+=1;if m.kind==MobKind::Creeper{old_creepers+=1;}
            if slime_spawn::scheduled_distance(m.pos.block_pos(),player,far){
                // Same valid legacy body, no random draw inserted before it.
                let matched=new.as_ref().expect("valid prior surface candidate");
                assert_eq!((m.id,m.kind,m.pos),(matched.id,matched.kind,matched.pos));same+=1;
                a.world_spawn=m.pos;a.spawner=Spawner::new(rng_seed);
                if let Some(alternate)=a.tick_partitioned_legacy_spawner(-1.,1.,false){
                    assert_ne!(alternate.pos,m.pos);
                    assert!(slime_spawn::scheduled_distance(alternate.pos.block_pos(),player,a.world_spawn));
                }
                spawn_refused+=1;
            }else{
                old_near+=1;if m.kind==MobKind::Creeper{old_near_creepers+=1;}
            }
        }
        if let Some(m)=new.as_ref(){
            new_count+=1;if m.kind==MobKind::Creeper{new_creepers+=1;}
            assert!(slime_spawn::scheduled_distance(m.pos.block_pos(),player,far));
            assert_eq!(Some(m.kind),old.as_ref().map(|x|x.kind));
            assert!(a.streamer.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z)));
        }
    }
    assert!(same>0&&old_near_creepers>0&&spawn_refused>0);
    assert!(new_count<=old_count&&new_creepers<=old_creepers);
    // Daytime common passive route remains byte-identical in the real
    // producer despite its intentionally restrictive hostile policy.
    a.world_spawn=far;
    for cp in &positions{let(x,z)=cp.origin();for dx in 0..16{for dz in 0..16{a.world.set_block_quiet(IVec3::new(x+dx,230,z+dz),GRASS);}}}
    a.world.relight_positions(&positions);
    let mut passive_exact=0;
    for rng_seed in (1..=127u64).step_by(2){
        a.spawner=Spawner::new(rng_seed);
        let old=a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,player,1.,1.,12,true);
        a.spawner=Spawner::new(rng_seed);
        let new=a.tick_partitioned_legacy_spawner(1.,1.,true);
        assert_eq!(old.as_ref().map(|m|(m.id,m.kind,m.pos)),new.as_ref().map(|m|(m.id,m.kind,m.pos)));
        passive_exact+=usize::from(old.is_some());
    }
    assert!(passive_exact>0);
    a.slime_scheduler=None;assert!(a.legacy_partition_eligibility().is_none());
    a.spawner=Spawner::new(73);let old=a.spawner.tick_difficulty_passivos(&a.world,&a.mobs,player,-1.,1.,12,false);
    a.spawner=Spawner::new(73);let fallback=a.tick_partitioned_legacy_spawner(-1.,1.,false);
    assert_eq!(old.as_ref().map(|m|(m.id,m.kind,m.pos)),fallback.as_ref().map(|m|(m.id,m.kind,m.pos)));
    assert_eq!(a.world.chunk_count(),n);
    println!("MONSTER_SHARED_DISTANCE_OK draws=512 old_total={old_count} new_total={new_count} old_creepers={old_creepers} new_creepers={new_creepers} old_near={old_near} old_near_creepers={old_near_creepers} new_near=0 eligible_exact={same} shared_spawn_refused={spawn_refused} source_boundaries=4 passive_exact={passive_exact} fallback_exact=1 combined_exact=512 no_load=1");
}
