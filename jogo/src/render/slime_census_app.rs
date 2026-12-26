//! Actual active carrier census for the single-player OW adapter. Source
//! evidence (official Java 1.21.1 server): NaturalSpawner excludes
//! persistenceRequired/requiresCustomPersistence; latter is isPassenger.
//! TrialSpawner.spawnMob explicitly marks Mob persistent. Wither summon,
//! normal/infected silverfish and Warden summon do not mark persistence;
//! these engine carriers have no name/equipment/passenger transition.
use super::*;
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
