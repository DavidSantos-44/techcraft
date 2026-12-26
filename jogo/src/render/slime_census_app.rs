//! Actual active carrier census for the single-player OW adapter. Source
//! evidence (official Java 1.21.1 server): NaturalSpawner excludes
//! persistenceRequired/requiresCustomPersistence; latter is isPassenger.
//! TrialSpawner.spawnMob explicitly marks Mob persistent. Wither summon,
//! normal/infected silverfish and Warden summon do not mark persistence;
//! these engine carriers have no name/equipment/passenger transition.
use super::*;
#[cfg(test)] use crate::block::AIR;
use crate::slime_population::{self as pop,Counts,ExternalBody,Persistence};
impl App{
    pub(in crate::render) fn ordinary_monster_counts(&self)->Option<Counts>{
        let world=&self.world;let streamer=&self.streamer;
        let eligible=pop::engine_eligible(world,streamer,self.player.pos)?;
        let counts=pop::engine_mob_counts(world,streamer,&eligible,&self.mobs,|m|{
            // The provisional Breeze is a MobKind::Spider carrier;
            // source ownership, not its visual/ID, supplies persistence.
            #[cfg(feature="qa-camaras")]
            if world.camaras.owns_trial_census_member(m.id){return Persistence::Yes;}
            m.native_census_persistence()
        })?;
        let wither=self.wither.iter().map(|m|ExternalBody{pos:m.pos,health:m.health,evidence:Persistence::No});
        #[cfg(feature="qa-cidade-ancestral")]
        let guard=world.cidade.guardiao.iter().map(|m|ExternalBody{pos:m.pos,health:m.vida,evidence:Persistence::No});
        #[cfg(not(feature="qa-cidade-ancestral"))]
        let guard=std::iter::empty();
        #[cfg(feature="qa-masmorra")]
        let fish=world.masmorra.peixes.iter().map(|m|ExternalBody{pos:m.pos,health:m.vida,evidence:Persistence::No});
        #[cfg(not(feature="qa-masmorra"))]
        let fish=std::iter::empty();
        let phantoms=self.phantom_qa.iter().flat_map(|e|e.census_bodies(world));
        // Final carriers should not exist in ordinary OW; refuse even if
        // an unexpected active live one has slipped through a malformed state.
        let dragon=self.endgame.boss.iter().map(|m|ExternalBody{pos:m.pos,health:m.health,evidence:Persistence::Unknown});
        let shulkers=self.endgame.shulkers.guards.iter().map(|m|ExternalBody{
            pos:Vec3::new(m.pos.x as f32+0.5,m.pos.y as f32,m.pos.z as f32+0.5),health:m.health,evidence:Persistence::Unknown});
        pop::external_census(world,streamer,&eligible,counts,wither.chain(guard).chain(fish).chain(phantoms).chain(dragon).chain(shulkers))
    }
}

#[cfg(all(test,feature="qa-cidade-ancestral",feature="qa-masmorra",feature="qa-camaras"))]
#[test]
fn slime_census_app_actual_external_and_trial_carriers(){
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();
    a.player=Player::new(Vec3::new(8.5,200.,8.5));a.streamer=ChunkStreamer::new(StreamConfig::default());
    a.streamer.prime(&mut a.world,ChunkPos::new(0,0),1);
    assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:0,local:0}));
    // Genuine Wither T and native summon, not a fake Mob alias.
    for x in 5..=7{a.world.set_block_quiet(IVec3::new(x,200,6),crate::block::SOUL_SAND);
        a.world.set_block_quiet(IVec3::new(x,201,6),crate::block::WITHER_SKULL);}
    a.world.set_block_quiet(IVec3::new(6,199,6),crate::block::SOUL_SAND);
    a.try_summon_wither(IVec3::new(6,201,6));assert!(a.wither.is_some());
    assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:1,local:1}));
    // Actual native silverfish release and Warden placement geometry.
    assert!(a.world.masmorra.liberar(IVec3::new(8,200,4)));
    for x in 10..=12{for z in 8..=10{
        a.world.set_block_quiet(IVec3::new(x,199,z),STONE);
        for y in 200..203{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    a.world.cidade.guardiao=crate::cidade_ancestral::guardiao::Guardiao::nascer(&a.world,IVec3::new(8,200,8));
    assert!(a.world.cidade.guardiao.is_some());
    assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:3,local:3}));
    // Unclassified generic monster cannot be silently treated as zero.
    let mut unknown=Mob::new(MobKind::Zombie,a.player.pos,99);
    a.mobs.push(unknown);assert!(a.ordinary_monster_counts().is_none());a.mobs.clear();
    // An active unexpected End carrier is unknown, not zero.
    let mut dragon=crate::endgame::DragonBoss::new();dragon.pos=a.player.pos;
    a.endgame.boss=Some(dragon);assert!(a.ordinary_monster_counts().is_none());a.endgame.boss=None;
    // Real active room spawn enters the exact arena ID list. It is a
    // persistent trial monster, not a second independent external entity.
    let(cp,y,mirror)=crate::camara_desafio::plano(a.world.seed,0,0);
    a.player=Player::new(Vec3::new((cp.x*16+8)as f32+0.5,(y+2)as f32,(cp.z*16+5)as f32+0.5));
    a.streamer.prime(&mut a.world,cp,0);
    let marker=IVec3::new(cp.x*16+if mirror{7}else{8},y+1,cp.z*16+5);
    a.world.set_block_quiet(marker,crate::camara_desafio::MATRIZ);
    for _ in 0..70{
        crate::camara_desafio::combate::tick(&mut a.world,&mut a.player,&mut a.survival,&mut a.mobs,&mut a.redstone,0.05);
        if !a.mobs.is_empty(){break;}
    }
    assert!(!a.mobs.is_empty());assert!(a.mobs.iter().all(|m|a.world.camaras.owns_trial_census_member(m.id)));
    let result=a.ordinary_monster_counts().unwrap();assert_eq!(result.global,3);
    // A cached unclassified row outside active simulation does not count.
    let cache=ChunkPos::new(-12,-12);a.world.insert_chunk(crate::chunk::Chunk::new(cache));unknown.pos=Vec3::new(-190.,200.,-190.);a.mobs.push(unknown);
    assert_eq!(a.ordinary_monster_counts(),Some(result));
    println!("SLIME_CENSUS_CARRIERS_APP_OK wither=1 warden=1 silverfish=1 trial_persistent=1 wrong_dim_refused=1 generic_refused=1 cached_excluded=1");
}

// The existing source-backed group permit is now reachable from the real
// App. The eventual tick scheduler supplies candidate positions and RNG;
// this stage does not yet silently enable spawning in normal worlds.
#[cfg(feature="qa-slime-weighted-admission")]
impl App{
    pub(in crate::render) fn admit_weighted_slime_group(&mut self,catalog:&crate::slime_biome_catalog::Catalog,
        sites:&[IVec3],rng:&mut impl crate::slime_spawn::NaturalDraws)->Option<usize>{
        use crate::{slime_biome_projection::{self as proj,ProjectionChunk,Choice},slime_spawn::SiteInput};
        if self.screen!=ShellScreen::Playing||self.settings.difficulty==crate::shell::Difficulty::Peaceful
            ||sites.is_empty()||sites.len()>12{return None;}
        let clock=self.native_clock?;
        let occupation=self.world.engine_occupation.as_ref()?;
        if !occupation.known()||occupation.sampled_ticks()!=clock.simulated_ticks(){return None;}
        let eligible=pop::engine_eligible(&self.world,&self.streamer,self.player.pos)?;
        let cp=ChunkPos::from_world(sites[0].x,sites[0].z);
        if !eligible.contains(cp){return None;}
        let counts=self.ordinary_monster_counts()?;
        // The category limit is 70; Peaceful rejects above, rather
        // than substituting the legacy difficulty's much smaller cap.
        let mut population=pop::Population::new(eligible,70,counts.global,counts.local)?;
        if counts.global>=population.cap()||counts.local>=70{return Some(0);}
        let projection=ProjectionChunk::capture(&self.world,cp).ok()?;
        // Nonmatching, missing, costed, unsupported or structure rows
        // produce zero, not an alternative slime-biased draw.
        let Choice::SlimeGroup{kind,count,..}=proj::choose_group(projection.at(&self.world,sites[0]),catalog,|n|rng.bounded(n).unwrap_or(n))else{return Some(0);};
        let mut permit=population.begin(cp,count)?;
        let rain=if matches!(self.weather.kind,crate::weather::WeatherKind::Rain|crate::weather::WeatherKind::Thunder){self.weather.intensity}else{0.};
        let thunder=if self.weather.kind==crate::weather::WeatherKind::Thunder{rain}else{0.};
        let sky_darken=crate::phantom_attempt::java_overworld_sky_darken(clock.day_ticks(),rain,thunder)?;
        let inhabited=occupation.at(cp,&self.world,&self.streamer)?;
        let effective=crate::phantom_attempt::java_regional_difficulty_at(self.settings.difficulty,clock.day_ticks(),Some(inhabited));
        let mut committed=0;
        // This cohort restricts a group to the same proven chunk/biome;
        // no silent crossing to unknown structure/cost volumes.
        for (ordinal,&at) in sites.iter().enumerate(){
            if committed>=usize::from(count){break;}
            if projection.at(&self.world,at)!=Ok(kind){continue;}
            let k=self.world.seed^clock.simulated_ticks().rotate_left(13)^(at.x as i64 as u64).rotate_left(7)^(at.z as i64 as u64).rotate_left(37)^(ordinal as u64).wrapping_mul(0x9e3779b97f4a7c15);
            let mut seed=k.wrapping_mul(0xbf58476d1ce4e5b9);seed^=seed>>31;
            let i=SiteInput{at,player:self.player.pos,spawn:self.spawn,moon_phase:clock.phase(),sky_darken,hostile_cap:70,size:1,mob_seed:seed,surface_coin:0.,moon_draw:0.,light_draw:0,underground_draw:0};
            // Named legacy fields are not used: the native path consumes
            // the actual ordered nature and size stream.
            if permit.try_native(&self.world,&mut self.mobs,i,kind,effective,rng).is_some(){committed+=1;}
        }
        Some(committed)
    }
}

#[cfg(all(test,feature="qa-slime-weighted-admission"))]
#[test]
fn slime_weighted_admission_real_app_group_no_bias(){
    use crate::{slime_biome_projection::ProjectionChunk,slime_biome_catalog::Catalog,slime_spawn::{self,NaturalDraws},native_world_clock::Clock};
    let seed=73;let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(seed);a.mobs.clear();
    let (cp,kind,sites)=(-15..0).flat_map(|z|(-15..0).map(move|x|ChunkPos::new(x,z)))
      .filter(|cp|slime_spawn::slime_chunk(seed,cp.x,cp.z))
      .find_map(|cp|{
        a.world.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));
        let pr=ProjectionChunk::capture(&a.world,cp).ok()?;
        let (x,z)=cp.origin();let cells=[IVec3::new(x+4,100,z+5),IVec3::new(x+10,100,z+5)];
        let kind=pr.at(&a.world,cells[0]).ok()?;
        (pr.at(&a.world,cells[1])==Ok(kind)).then_some((cp,kind,cells))
      }).expect("real projected slime chunk");
    for p in sites{for dz in -2..=2{for dx in -2..=2{for dy in -1..=3{
        a.world.set_block_quiet(p+IVec3::new(dx,dy,dz),if dy==-1{STONE}else{AIR});
    }}}}
    let target=Vec3::new(sites[0].x as f32+0.5,100.,sites[0].z as f32+0.5);
    a.player=Player::new(target+Vec3::new(-35.,0.,0.));a.spawn=target+Vec3::new(0.,0.,35.);
    a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    let p=a.player.pos.block_pos();let center=ChunkPos::from_world(p.x,p.z);
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,center,3);
    let clock=Clock::fresh();a.native_clock=Some(clock);a.world.engine_occupation=Some(pop::EngineOccupation::new(clock).unwrap());
    let json=br#"{"spawners":{"monster":[{"type":"minecraft:qa_other","weight":7,"minCount":1,"maxCount":1},{"type":"minecraft:slime","weight":3,"minCount":2,"maxCount":2}]},"spawn_costs":{}}"#;
    let cat=Catalog::bake(br#"{"id":"1.21.1"}"#,[(format!("data/minecraft/worldgen/biome/{}.json",kind.local_key()),json.to_vec())]).unwrap();
    struct Draw{first:u32,calls:Vec<u32>}
    impl NaturalDraws for Draw{
        fn unit(&mut self)->Option<f32>{self.calls.push(0);Some(0.99)}
        fn bounded(&mut self,n:u32)->Option<u32>{self.calls.push(n);Some(if self.calls.len()==1{self.first}else{0})}
    }
    let mut other=Draw{first:0,calls:vec![]};assert_eq!(a.admit_weighted_slime_group(&cat,&sites,&mut other),Some(0));assert_eq!(other.calls,[10]);assert!(a.mobs.is_empty());
    let mut success=Draw{first:7,calls:vec![]};
    assert_eq!(a.admit_weighted_slime_group(&cat,&sites,&mut success),Some(2));assert_eq!(success.calls,[10,1,10,3,0,10,3,0]);
    assert_eq!(a.mobs.len(),2);assert!(a.mobs.iter().all(|m|m.kind==MobKind::Slime&&m.slime_size()==Some(1)));
    assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:2,local:2}));
    let before=a.mobs.len();assert_eq!(a.admit_weighted_slime_group(&cat,&sites,&mut Draw{first:7,calls:vec![]}),Some(0));assert_eq!(a.mobs.len(),before);
    assert!(a.streamer.is_active(cp));
    #[cfg(feature="qa-slime-origin-native")]
    {
        // Save actual admitted App bodies. Historical V100 cannot
        // prove provenance; SOP1 must bind the exact resident bodies.
        a.world.native_clock=a.native_clock;
        assert!(a.world.set_qa_slimes(&a.mobs));
        let bytes=crate::save::world_to_bytes(&a.world);
        let mut loaded=crate::save::game_from_bytes(&bytes).unwrap();
        let mut restored=Vec::new();
        assert!(crate::slime::restore(&mut restored,&loaded.world.take_slime_records()));
        a.world=loaded.world;a.mobs=restored;
        a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,center,3);
        assert_eq!(a.ordinary_monster_counts(),Some(Counts{global:2,local:2}));
        assert!(a.mobs.iter().all(Mob::slime_origin_known));
        println!("SLIME_ORIGIN_REAL_APP_OK spawned=2 cold_census=2 exact_source=1");
    }
    println!("SLIME_WEIGHTED_REAL_APP_OK actual_group=2 unsupported_no_reroll=1 actual_census=2 ordered_draws=8 no_duplicate=1");
}

#[cfg(all(test,feature="qa-endermite-ordinary"))]
#[test]
fn slime_census_ordinary_endermite_archive_and_name(){
    use crate::{endermite_ordinary,slime_population::Persistence,item::ItemName};
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();a.player=Player::new(Vec3::new(8.5,150.,8.5));
    let cp=ChunkPos::new(0,0);a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,cp,1);
    let mut first=Mob::new(MobKind::Endermite,a.player.pos+Vec3::new(1.,0.,0.),871);
    let mut named=Mob::new(MobKind::Endermite,a.player.pos+Vec3::new(2.,0.,0.),873);
    named.endermite_lifetime.name=ItemName::new("Nome");
    assert_eq!(first.native_census_persistence(),Persistence::Unknown);assert_eq!(named.native_census_persistence(),Persistence::Unknown);
    first.mark_ordinary_endermite();named.mark_ordinary_endermite();
    assert_eq!(first.native_census_persistence(),Persistence::No);assert_eq!(named.native_census_persistence(),Persistence::Yes);
    a.mobs=vec![first,named];assert_eq!(a.ordinary_monster_counts(),Some(crate::slime_population::Counts{global:1,local:1}));
    let rows=endermite_ordinary::snapshot(&a.mobs);a.mobs.clear();assert!(endermite_ordinary::restore(Dimension::Overworld,&mut a.mobs,&rows));
    assert_eq!(a.ordinary_monster_counts(),Some(crate::slime_population::Counts{global:1,local:1}));
    let mut signed=Mob::new(MobKind::Endermite,a.player.pos,crate::endermite_native::ID);signed.id=crate::endermite_native::ID;signed.mark_ordinary_endermite();
    assert_eq!(signed.native_census_persistence(),Persistence::Unknown);
    println!("SLIME_CENSUS_EMD1_COEXISTENCE_OK unnamed_counted=1 named_persistent=1 validated_restore=1 generic_unknown=1 signed_unknown=1");
}
