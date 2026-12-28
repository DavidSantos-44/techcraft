//! Inert direct-egg prerequisite: source selection and actual engine
//! geometry only. No registered item, finalizeSpawn, debit or App insertion.
use super::*;
use crate::{endermite_native::{ID,LIFETIME,Life},endermite_ordinary,spawn_egg::source_catalog::{self,SourceEgg},
    item::{ItemId,ItemRegistry},dimension::Dimension,slime_population::Persistence};
const RESERVED:ItemId=ItemId(5012);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Selection{source:SourceEgg,reservation:ItemId}
impl Selection{
    fn exact(key:&str,items:&ItemRegistry)->Option<Self>{
        let source=source_catalog::find(key)?;
        if source.key!="endermite_spawn_egg"||source.creative!=Some(20)||source.tint!=[1447446,7237230]
            ||items.get(RESERVED).is_some()||spawn_egg::catalog_by_item(RESERVED).is_some(){return None}
        Some(Self{source,reservation:RESERVED})
    }
    // The result is a scratch native body, not a carrier admission. In
    // particular do not call mark_ordinary_endermite or mark_egg_spawned.
    fn geometry(self,w:&World,mobs:&[Mob],site:Site,id:u64)->Result<Mob,Rejected>{
        if w.seed!=crate::save::spawn_egg_profile::SEED||w.dimension!=Dimension::Overworld{return Err(Rejected::Unknown)}
        if id==0||id&1==0||id>u64::MAX>>1||id==ID||mobs.iter().any(|m|m.id==id)
            ||w.farm_records().iter().any(|m|m.id==id)||w.ordinary_endermite_records().iter().any(|r|r.body.id==id){return Err(Rejected::Duplicate)}
        if mobs.iter().filter(|m|m.kind==MobKind::Endermite&&m.health>0.).count()>=endermite_ordinary::CAP{return Err(Rejected::Capacity)}
        let mut m=Mob::new(MobKind::Endermite,Vec3::ZERO,id);
        match site{
            Site::Block{clicked,face}=>{
                if !face_valid(face)||!inside_world(w,clicked){return Err(Rejected::Unknown)}
                let b=w.get_block(clicked);if b==block::AIR{return Err(Rejected::InvalidSite)}
                if station(w,b){return Err(Rejected::UnsupportedStation)}
                let target=if w.collision_boxes(clicked).is_empty(){clicked}else{clicked+face};
                aligned(w,&mut m,target,target!=clicked&&face==IVec3::new(0,1,0))?;
            },
            Site::LiquidSource(at)=>{
                if !inside_world(w,at){return Err(Rejected::Unknown)}
                if !matches!(w.get_block(at),block::WATER|block::LAVA){return Err(Rejected::InvalidSite)}
                m.pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
                if !resident_body(w,m.aabb()){return Err(Rejected::Unknown)}
                if crate::physics::aabb_collides(w,m.aabb()){return Err(Rejected::Blocked)}
            },
            Site::Offspring{..}=>return Err(Rejected::NoParent),
            #[cfg(feature="qa-spawn-egg-dispenser")] Site::Dispenser{..}=>return Err(Rejected::InvalidSite),
        }
        Ok(m)
    }
}

#[test]
fn endermite_egg_preflight_actual_rays_body_life_refusals(){
    use crate::{chunk::{Chunk,ChunkPos},hud::{CreativeOffer,CreativeTab,creative_tab_offers},mobs::update_mobs};
    let reg=ItemRegistry::new();
    let selected=Selection::exact("item.minecraft.endermite_spawn_egg",&reg).unwrap();
    assert!(Selection::exact("creeper_spawn_egg",&reg).is_none());
    assert_eq!(selected.reservation,RESERVED);
    assert!(reg.ids().all(|i|i!=RESERVED));
    assert!(spawn_egg::by_item(RESERVED).is_none());
    assert!(!creative_tab_offers(&reg,CreativeTab::SpawnEggs,"",&str::trim).contains(&CreativeOffer::Item(RESERVED)));
    let mut w=World::new(crate::save::spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let full=IVec3::new(5,150,5);let slab=IVec3::new(7,150,5);let water=IVec3::new(9,150,5);let cage=IVec3::new(11,150,5);
    for (at,b) in [(full,block::STONE),(slab,block::STONE_SLAB_BOTTOM),(water,block::WATER),(cage,block::BLAZE_SPAWNER)]{w.set_block_quiet(at,b);}
    let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,1));
    let old=inv.clone();let mobs=Vec::new();let before_chunks=w.chunk_count();
    let down=Vec3::new(0.,-1.,0.);
    let ray=|at:IVec3,mode|ray_site(&w,&mobs,mode,Vec3::new(at.x as f32+0.5,152.5,at.z as f32+0.5),down);
    let ground=ray(full,GameMode::Survival).unwrap();assert_eq!(ground,Site::Block{clicked:full,face:IVec3::new(0,1,0)});
    let slab_site=ray(slab,GameMode::Creative).unwrap();
    let liquid=ray(water,GameMode::Survival).unwrap();assert_eq!(liquid,Site::LiquidSource(water));
    let a=selected.geometry(&w,&mobs,ground,81).unwrap();
    let b=selected.geometry(&w,&mobs,slab_site,83).unwrap();
    let c=selected.geometry(&w,&mobs,liquid,85).unwrap();
    assert_eq!([a.pos,b.pos,c.pos],[Vec3::new(5.5,151.,5.5),Vec3::new(7.5,150.5,5.5),Vec3::new(9.5,150.,5.5)]);
    for m in [a,b,c]{
        assert_eq!(m.kind,MobKind::Endermite);assert_eq!(m.health,8.);
        let size=m.aabb().max-m.aabb().min;
        assert!((size.x-0.4).abs()<0.0001&&(size.y-0.3).abs()<0.0001&&(size.z-0.4).abs()<0.0001);
        assert_eq!(m.endermite_lifetime,Life::default());
        assert!(!m.farm_kept&&!m.egg_spawned());assert_eq!(m.native_census_persistence(),Persistence::Unknown);
    }
    let blocked=ray(cage,GameMode::Creative).unwrap();
    assert!(matches!(selected.geometry(&w,&mobs,blocked,87),Err(Rejected::UnsupportedStation)));
    let hit=ray_site(&w,&[a],GameMode::Creative,Vec3::new(5.5,152.5,5.5),down).unwrap();
    assert_eq!(hit,Site::Offspring{parent:81});
    assert!(matches!(selected.geometry(&w,&[a],hit,87),Err(Rejected::NoParent)));
    assert!(matches!(selected.geometry(&w,&[a],ground,81),Err(Rejected::Duplicate)));
    assert!(matches!(selected.geometry(&w,&mobs,ground,ID),Err(Rejected::Duplicate)));
    assert!(matches!(selected.geometry(&w,&mobs,Site::Block{clicked:IVec3::new(16,150,5),face:IVec3::new(0,1,0)},89),Err(Rejected::Unknown)));
    #[cfg(feature="qa-spawn-egg-dispenser")] assert!(matches!(selected.geometry(&w,&mobs,Site::Dispenser{target:full,face:IVec3::new(0,1,0)},87),Err(Rejected::InvalidSite)));
    assert!(mobs.is_empty());assert_eq!(w.chunk_count(),before_chunks);assert_eq!(inv,old);
    assert!(w.ordinary_endermite_records().is_empty());
    // Scratch lifetime proof through the existing actual body producer.
    let mut scratch=vec![a];scratch[0].endermite_lifetime.ticks=LIFETIME-2;
    let observer=Vec3::new(3.5,151.,3.5);
    let _=update_mobs(&mut scratch,&w,observer,false,-1.,0.05);
    assert_eq!(scratch.len(),1);assert_eq!(scratch[0].id,81);assert_eq!(scratch[0].endermite_lifetime.ticks,LIFETIME-1);
    let _=update_mobs(&mut scratch,&w,observer,false,-1.,0.05);assert!(scratch.is_empty());
    println!("ENDERMITE_EGG_PREFLIGHT_OK source_order20=1 reserved5012_unregistered=1 actual_rays=3 actual_body=3 engine_geometry=1 lifetime_actual=2400 refusal=6 no_insert=1 no_debit=1 no_chunk_load=1");
}

#[test]
fn endermite_egg_preflight_emd1_seg1_origin_blocker(){
    use crate::{save::{self,PlayerSave},survival::SurvivalState};
    let reg=ItemRegistry::new();let mut w=World::new(crate::save::spawn_egg_profile::SEED);
    let at=Vec3::new(5.5,151.,5.5);
    let mut body=Mob::new(MobKind::Endermite,at,81);
    body.endermite_lifetime=Life{ticks:2388,phase:0.012,name:None};
    assert_eq!(body.native_census_persistence(),Persistence::Unknown);
    let rows=endermite_ordinary::snapshot(&[body]);assert!(w.set_ordinary_endermite_records(&rows));
    let mut p=PlayerSave::new(at,0.,0.,at,SurvivalState::new());
    let bytes=save::game_to_bytes(&w,Some(&p),&std::collections::HashMap::new());
    assert_eq!(save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"EMD1")));
    let cold=save::game_from_bytes(&bytes).unwrap();assert_eq!(cold.world.ordinary_endermite_records(),rows);
    let mut scratch=Vec::new();
    assert!(endermite_ordinary::restore(Dimension::Overworld,&mut scratch,cold.world.ordinary_endermite_records()));
    assert_eq!(scratch[0].id,81);assert_eq!(scratch[0].endermite_lifetime,body.endermite_lifetime);
    // Existing reader necessarily elevates the untagged row to ordinary
    // positive census. That cannot serve as a signed direct-egg identity.
    assert_eq!(scratch[0].native_census_persistence(),Persistence::No);
    assert!(!endermite_ordinary::restore(Dimension::Overworld,&mut scratch,cold.world.ordinary_endermite_records()));
    assert_eq!(save::game_to_bytes(&cold.world,cold.player.as_ref(),&std::collections::HashMap::new()),bytes);
    // Actual existing signed item, not an invented Endermite egg. A mixed
    // EMD1+SEG1 body is rejected by the exact current outer whitelist.
    p.survival.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,1));
    let mixed=save::game_to_bytes(&w,Some(&p),&std::collections::HashMap::new());
    assert!(mixed.is_empty());
    let clean=World::new(w.seed);
    let seg=save::game_to_bytes(&clean,Some(&p),&std::collections::HashMap::new());
    assert_eq!(save::save_version_of(&seg),Some(crate::save::spawn_egg_profile::VERSION));
    let c=save::game_from_bytes(&seg).unwrap();assert_eq!(c.player.unwrap().survival.inventory.slots[0],p.survival.inventory.slots[0]);
    assert!(c.world.ordinary_endermite_records().is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_ENDERMITE_NATIVE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("ENDERMITE_EGG_EMD1_SEG1_BLOCKER_OK legacy_ordinary_cold=1 untagged_promotes_on_restore=1 mixed_rejected=1 existing_SEG1_ok=1 no_egg_registration=1");
}
