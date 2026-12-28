//! STORE-ONLY isolated adult skeleton horse spawn-egg body kernel.
//! Reference: 52038620627 (SkeletonHorse createAttributes/randomizeAttributes,
//! source adult dimensions, AbstractHorse finalize/group), d3276e53 catalog.
//! No registered item, App input, inventory debit, machine, trap clock,
//! offspring, ordinary world or public release. Only flat top positive site.
use super::*;
use crate::{equine_cargo::{Species,Variant},horse_breeding::{self as source,Archive,Attributes,Life,Phenotype,Record},math::Aabb};
pub(super) const PROSPECTIVE_ITEM:ItemId=ItemId(5011);
pub(super) const SOURCE_KEY:&str="skeleton_horse_spawn_egg";
pub(super) const SOURCE_TINT:[u32;2]=[6842447,15066584];
pub(super) const SOURCE_ORDER:usize=53;
const HALF_WIDTH:f32=1.396484375_f32*0.5;
const BODY_HEIGHT:f32=1.6;
const SPEED:f64=0.20000000298023224;

fn positive_top(w:&World,clicked:IVec3,face:IVec3)->Option<Vec3>{
    if w.dimension!=Dimension::Overworld||face!=IVec3::new(0,1,0)||!w.is_resident(clicked)
        ||crate::spawn_egg_farm::station(w,w.get_block(clicked)){return None}
    let lo=Vec3::new(clicked.x as f32,clicked.y as f32,clicked.z as f32);
    let boxes=w.collision_boxes(clicked);
    if boxes.len()!=1||boxes[0].min!=lo||boxes[0].max!=lo+Vec3::new(1.,1.,1.){return None}
    let pos=lo+Vec3::new(0.5,1.,0.5);
    // Source selected top-face single entity: spawn at target+1, downward
    // collision offset; known-clear sweep to full cube support only.
    // Obstructed/unknown/side/fluid/complex terrain is deferred rather
    // than claiming complete EntityType.getYOffset parity.
    let low=vehicle::body(pos,HALF_WIDTH,BODY_HEIGHT);
    let swept=Aabb{min:low.min,max:low.max+Vec3::new(0.,1.,0.)};
    if (low.min.y<0.)||(swept.max.y>=crate::chunk::WORLD_HEIGHT as f32)||vehicle::blocked(w,swept,true){return None}
    let a=swept.min.block_pos();let b=(swept.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
    if (a.y..=b.y).any(|y|(a.x..=b.x).any(|x|(a.z..=b.z).any(|z|crate::block::is_fluid(w.get_block(IVec3::new(x,y,z)))))){return None}
    Some(pos)
}
impl HorseFleet{
    /// Physical native body only, existing owner archives. The eventual
    /// signed App transaction must validate held egg and allocate an ID
    /// from a persisted egg counter before calling; no exposed item yet.
    pub(crate) fn admit_selected_skeleton_egg(&mut self,w:&World,clicked:IVec3,face:IVec3,id:HorseId,
        yaw_draw:impl FnOnce()->Option<f32>,jump_draw:impl FnMut()->f64)->Option<HorseRecord>{
        self.admit_selected_undead_egg(w,clicked,face,id,Species::Skeleton,yaw_draw,jump_draw)
    }

    // Shared existing body arithmetic: only the Skeleton wrapper is an
    // App endpoint. Zombie is exercised by a disposable diagnostic test,
    // and must not be routed from items before unified signed origin proof.
    fn admit_selected_undead_egg(&mut self,w:&World,clicked:IVec3,face:IVec3,id:HorseId,species:Species,
        yaw_draw:impl FnOnce()->Option<f32>,jump_draw:impl FnMut()->f64)->Option<HorseRecord>{
        if !matches!(species,Species::Skeleton|Species::Zombie){return None}
        if id==0||self.rows.len()>=CAP||self.rows.iter().any(|r|r.id==id)
            ||self.equine_variants.contains_key(&id)||self.native_life.as_ref().is_some_and(|a|a.records.iter().any(|r|r.id==id))
            ||!validate_records(&self.rows)||self.native_life.as_ref().is_some_and(|a|!a.valid(&self.rows)){return None}
        let pos=positive_top(w,clicked,face)?;
        let u=yaw_draw()?;if !(0.0..1.0).contains(&u){return None}
        let yaw=(u*std::f32::consts::TAU+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
        let jump_strength=source::generate_jump(jump_draw)?;
        let body=HorseRecord{id,pos,yaw,temper:0,tamed:false,saddled:false,health:15.,armor:None};
        let row=Record{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength,movement_speed:SPEED}};
        let variant=Variant::bind(&body,species).ok()?;
        // Detached candidate validation prevents any partial live state if
        // the body, native attribute or variant cannot be admitted.
        let mut proposed=self.rows.clone();proposed.try_reserve(1).ok()?;proposed.push(body);
        let mut archive=self.native_life.clone().unwrap_or(Archive{records:Vec::new(),phase:0.});
        let index=archive.records.binary_search_by_key(&id,|r|r.id).err()?;
        archive.records.try_reserve(1).ok()?;archive.records.insert(index,row);
        if !validate_records(&proposed)||!archive.valid(&proposed){return None}
        self.rows=proposed;self.native_life=Some(archive);self.equine_variants.insert(id,variant);
        Some(body)
    }
}
#[test]
fn skeleton_egg_core_native_body_exact_attributes_refusal_cold_eqc1(){
    let reg=ItemRegistry::new();#[cfg(not(feature="qa-skeleton-egg-app"))] {assert!(reg.get(PROSPECTIVE_ITEM).is_none());assert_eq!(reg.ids().filter(|id|*id==PROSPECTIVE_ITEM).count(),0);}
    #[cfg(feature="qa-skeleton-egg-app")] {assert_eq!(reg.ids().filter(|id|*id==PROSPECTIVE_ITEM).count(),1);assert_eq!(reg.get(PROSPECTIVE_ITEM).unwrap().name,"ovo gerador de cavalo-esqueleto");}
    let fact=crate::spawn_egg::source_catalog::SOURCE_EGGS.iter().find(|e|e.key==SOURCE_KEY).unwrap();assert_eq!(fact.tint,SOURCE_TINT);assert_eq!(fact.creative,Some(SOURCE_ORDER as u8));
    let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    let at=IVec3::new(8,219,8);w.set_block_quiet(at,GRASS);let up=IVec3::new(0,1,0);
    let mut f=HorseFleet::new(98765);
    let mut draws=[0.25,0.5,0.75].into_iter();
    let body=f.admit_selected_skeleton_egg(&w,at,up,101,||Some(0.25),||draws.next().unwrap()).unwrap();
    assert!(draws.next().is_none());assert_eq!(body.pos,Vec3::new(8.5,220.,8.5));assert!(!body.tamed&&!body.saddled&&body.armor.is_none());assert_eq!(body.health,15.);
    assert_eq!(f.equine(101).unwrap().species(),Species::Skeleton);let native=f.native_record(101).unwrap();
    assert_eq!(native.life,Life::default());assert_eq!(native.attributes.health,15.);assert_eq!(native.attributes.movement_speed,SPEED);
    let mut doubles=[0.25,0.5,0.75].into_iter();assert_eq!(native.attributes.jump_strength,source::generate_jump(||doubles.next().unwrap()).unwrap());
    assert_eq!(f.body_for(&body),vehicle::body(body.pos,HALF_WIDTH,BODY_HEIGHT));
    let original=f.records().to_vec();let before=f.native_archive();let variants=f.equine_archive(&reg).unwrap();
    assert!(f.admit_selected_skeleton_egg(&w,at,up,101,||panic!("duplicate"),||panic!("duplicate")).is_none());
    assert!(f.admit_selected_skeleton_egg(&w,at,IVec3::new(1,0,0),102,||panic!("side"),||panic!("side")).is_none());
    assert!(f.admit_selected_skeleton_egg(&w,at,up,102,||Some(1.),||panic!("bad yaw")).is_none());
    w.set_block_quiet(IVec3::new(9,220,8),crate::block::STONE);
    assert!(f.admit_selected_skeleton_egg(&w,at,up,102,||panic!("sweep obstruction"),||panic!("obstruction")).is_none());
    assert_eq!(f.records(),original);assert_eq!(f.native_archive(),before);assert_eq!(f.equine_archive(&reg).unwrap(),variants);
    #[cfg(feature="qa-skeleton-trap-links")] assert!(f.trap_mounts.is_empty());
    #[cfg(feature="qa-skeleton-trap-profile")] assert!(f.trap_motion.is_empty());
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&variants,&reg));
    let bytes=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());let cold=crate::save::game_from_bytes(&bytes).unwrap();
    assert_eq!(cold.world.horse_records(),original);assert_eq!(cold.world.equine_archive(),variants);
    let mut loaded=HorseFleet::new(98765);assert!(loaded.restore(cold.world.horse_records()));assert!(loaded.restore_native(cold.world.horse_life_archive().cloned()));assert!(loaded.restore_equine_archive(cold.world.equine_archive(),&reg));
    assert_eq!(loaded.records(),original);assert_eq!(loaded.native_archive(),before);assert_eq!(loaded.equine_archive(&reg).unwrap(),variants);
    println!("SKELETON_EGG_CORE_OK native_body=1 source_attributes=1 adult=1 trap_unarmed=1 obstruction_refused=1 cold_EQC1=1 typed_registration={}",usize::from(cfg!(feature="qa-skeleton-egg-app")));
}

#[cfg(all(test,feature="qa-zombie-horse-egg-preflight"))]
#[path="zombie_horse_egg_preflight.rs"] mod zombie_horse_egg_preflight;
