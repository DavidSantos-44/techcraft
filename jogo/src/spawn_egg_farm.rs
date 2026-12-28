//! Selected actual native farm spawn-egg routes. Source facts 52037582437,
//! 52037994507, 52038620627. Selected rabbit body retains its native
//! source-biome variant; rendering is a separate local-sheet stage.
use crate::{block::{self,BlockId},item::{Inventory,ItemStack},math::{Aabb,IVec3,Vec3},mobs::{Mob,MobKind},slime_spawn::NaturalDraws,survival::GameMode,world::World,spawn_egg::{self,Egg}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Site{Block{clicked:IVec3,face:IVec3},LiquidSource(IVec3),Offspring{parent:u64},#[cfg(feature="qa-spawn-egg-dispenser")] Dispenser{target:IVec3,face:IVec3}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Rejected{NotEgg,UnsupportedRabbit,Named,Unknown,UnsupportedStation,InvalidSite,Blocked,NoParent,Capacity,Duplicate,Random,StackChanged}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Receipt{pub id:u64,pub kind:MobKind,pub pos:Vec3,pub baby:bool,pub consumed:bool}
fn inside_world(w:&World,p:IVec3)->bool{
    (0..crate::chunk::WORLD_HEIGHT).contains(&p.y)&&w.is_resident(p)
}
fn resident_body(w:&World,bb:Aabb)->bool{
    let a=bb.min.block_pos();let b=(bb.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
    (a.y..=b.y).all(|y|(a.x..=b.x).all(|x|(a.z..=b.z).all(|z|inside_world(w,IVec3::new(x,y,z)))))
}
fn face_valid(d:IVec3)->bool{[(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)].contains(&(d.x,d.y,d.z))}
/// EntityType.getYOffset: initial body at target+1, negative sweep of
/// -1 or -2 through actual block shapes, and final position y+1+offset.
/// Source-positive simple collision geometry; unresolved chunks or
/// obstructed final AABB fail closed without consuming the egg.
fn aligned(w:&World,m:&mut Mob,target:IVec3,invert:bool)->Result<Vec3,Rejected>{
    if !inside_world(w,target){return Err(Rejected::Unknown)}
    m.pos=Vec3::new(target.x as f32+0.5,target.y as f32+1.,target.z as f32+0.5);
    let bb=m.aabb();
    let min_y=if invert{target.y-1}else{target.y};
    let mut dy:f32=if invert{-2.}else{-1.};
    for y in min_y..=target.y{
        let p=IVec3::new(target.x,y,target.z);if !inside_world(w,p){return Err(Rejected::Unknown)}
        for shape in w.collision_boxes(p){
            let overlaps=bb.max.x>shape.min.x+1e-6&&bb.min.x<shape.max.x-1e-6&&bb.max.z>shape.min.z+1e-6&&bb.min.z<shape.max.z-1e-6;
            if overlaps&&bb.min.y>=shape.max.y-1e-6{dy=dy.max(shape.max.y-bb.min.y);}
        }
    }
    m.pos.y+=dy;let bb=m.aabb();
    if !resident_body(w,bb){return Err(Rejected::Unknown)}
    if crate::physics::aabb_collides(w,bb){return Err(Rejected::Blocked)}
    Ok(m.pos)
}
fn bounded(draw:&mut impl NaturalDraws,n:u32)->Result<u32,Rejected>{let v=draw.bounded(n).ok_or(Rejected::Random)?;if v>=n{Err(Rejected::Random)}else{Ok(v)}}
fn unit(draw:&mut impl NaturalDraws)->Result<f32,Rejected>{let v=draw.unit().ok_or(Rejected::Random)?;if !(0.0..1.0).contains(&v){Err(Rejected::Random)}else{Ok(v)}}
pub(crate) fn sheep_color(draw:&mut impl NaturalDraws)->Result<crate::dye_palette::DyeColor,Rejected>{
    use crate::dye_palette::DyeColor::*;
    let n=bounded(draw,100)?;
    Ok(match n{0..=4=>Black,5..=9=>Gray,10..=14=>LightGray,15..=17=>Brown,_=>if bounded(draw,500)?==0{Pink}else{White}})
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub(crate) enum RabbitVariant{Brown,White,Black,WhiteSplotched,Gold,Salt}
impl RabbitVariant{
    pub(crate) fn from_byte(v:u8)->Option<Self>{[Self::Brown,Self::White,Self::Black,Self::WhiteSplotched,Self::Gold,Self::Salt].get(v as usize).copied()}
    pub(crate) fn local_key(self)->&'static str{match self{
        Self::Brown=>"brown",Self::White=>"white",Self::Black=>"black",Self::WhiteSplotched=>"white_splotched",Self::Gold=>"gold",Self::Salt=>"salt"}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum RabbitBiome{White,Gold,Other}
fn rabbit_biome(w:&World,p:Vec3)->Result<RabbitBiome,Rejected>{
    if w.dimension!=crate::dimension::Dimension::Overworld{return Ok(RabbitBiome::Other)}
    use crate::biome::Biome;let c=p.block_pos();
    Ok(match crate::biome::biome_at(w.seed,c.x,c.z){
        Biome::Desert=>RabbitBiome::Gold,Biome::SnowyTaiga=>RabbitBiome::White,
        // Native Mountains is aggregated and does not identify the source
        // white-rabbit biome tag. Do not silently assign snow or other.
        Biome::Mountains=>return Err(Rejected::Unknown),_=>RabbitBiome::Other})
}
fn rabbit_variant(b:RabbitBiome,draw:&mut impl NaturalDraws)->Result<RabbitVariant,Rejected>{
    use RabbitVariant::*;let n=bounded(draw,100)?;
    Ok(match b{RabbitBiome::White=>if n<80{White}else{WhiteSplotched},RabbitBiome::Gold=>Gold,
        RabbitBiome::Other=>if n<50{Brown}else if n<90{Salt}else{Black}})
}
fn rabbit_offspring(b:RabbitBiome,parent:RabbitVariant,draw:&mut impl NaturalDraws)->Result<RabbitVariant,Rejected>{
    let fresh=rabbit_variant(b,draw)?;
    if bounded(draw,20)?==0{return Ok(fresh)}
    // Source chooses either parent with nextBoolean even for the same
    // parent in the spawn-egg interaction; preserve that consumed draw.
    let _=bounded(draw,2)?;Ok(parent)
}
fn supported(egg:Egg)->bool{
    #[cfg(feature="qa-ocelot-egg-native")] if egg.item==spawn_egg::OCELOT{return true}
    #[cfg(feature="qa-parrot-egg-native")] if egg.item==spawn_egg::PARROT{return true}
    #[cfg(feature="qa-spawn-egg-mooshroom")] if egg.item==spawn_egg::MOOSHROOM{return true}
    #[cfg(feature="qa-spawn-egg-polar-bear")] if egg.item==spawn_egg::POLAR_BEAR{return true}
    #[cfg(feature="qa-spawn-egg-goat-native")] if egg.item==spawn_egg::GOAT{return true}
    matches!(egg.kind,MobKind::Chicken|MobKind::Cow|MobKind::Pig|MobKind::Sheep|MobKind::Rabbit)
}
fn matches_source_type(egg:Egg,kind:MobKind)->bool{
    #[cfg(feature="qa-spawn-egg-mooshroom")] if egg.item==spawn_egg::MOOSHROOM{return kind.is_mooshroom()}
    egg.kind==kind
}
#[cfg(feature="qa-spawn-egg-mooshroom")]
fn mooshroom_offspring(parent:MobKind,draw:&mut impl NaturalDraws)->Result<MobKind,Rejected>{
    if !parent.is_mooshroom(){return Err(Rejected::NoParent)}
    if bounded(draw,crate::mooshroom::MUTATION_CHANCE)?==0{return Ok(if parent==MobKind::MooshroomRed{MobKind::MooshroomBrown}else{MobKind::MooshroomRed})}
    let _=bounded(draw,2)?;Ok(parent)
}
pub(crate) fn station(_w:&World,id:BlockId)->bool{
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if id==block::EGG_CONFIGURED_SPAWNER{return true}
    if matches!(id,block::BLAZE_SPAWNER|block::CAVE_SPIDER_SPAWNER|crate::bastiao::MAGMA_CUBE_SPAWNER){return true}
    #[cfg(feature="qa-masmorra")] if id==crate::masmorra::GERADOR{return true}
    false
}
pub(crate) fn plain(s:ItemStack)->bool{
    s.count>0&&s.durability.is_none()&&s.enchants.is_empty()&&s.name.is_none()&&s.trim.is_none()
        &&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
}
/// Actual body transaction. Body, source geometry and food/offspring state
/// are prepared before the stack and vector change. Eggs never use the
/// natural spawn cap/placement; the explicit engine capacity is a bound.
fn prepare_body(w:&World,mobs:&[Mob],stack:ItemStack,site:Site,id:u64,now:u64,
    cap:usize,draw:&mut impl NaturalDraws)->Result<Mob,Rejected>{
    let egg=spawn_egg::by_item(stack.item).ok_or(Rejected::NotEgg)?;
    if !supported(egg){return Err(Rejected::UnsupportedRabbit)}
    #[cfg(feature="qa-ocelot-egg-native")] if egg.item==spawn_egg::OCELOT{
        if matches!(site,Site::Offspring{..}){return Err(Rejected::NoParent)}
        #[cfg(feature="qa-spawn-egg-dispenser")] if matches!(site,Site::Dispenser{..}){return Err(Rejected::InvalidSite)}
        if w.ocelot_records().iter().any(|r|r.body.id==id){return Err(Rejected::Duplicate)}
    }
    // Adult direct spawn only: no unverified offspring or machine path.
    #[cfg(feature="qa-parrot-egg-native")] if egg.item==spawn_egg::PARROT{
        if matches!(site,Site::Offspring{..}){return Err(Rejected::NoParent)}
        #[cfg(feature="qa-spawn-egg-dispenser")] if matches!(site,Site::Dispenser{..}){return Err(Rejected::InvalidSite)}
        if w.parrot_records().iter().any(|r|r.body.id==id){return Err(Rejected::Duplicate)}
    }
    if !plain(stack){return Err(Rejected::Named)}
    #[cfg(feature="qa-item-components-live")] if !stack.components.is_empty(){return Err(Rejected::Named)}
    if mobs.len()>=cap{return Err(Rejected::Capacity)}
    if id==0||id&1==0||id>u64::MAX>>1||mobs.iter().any(|m|m.id==id)||w.farm_records().iter().any(|m|m.id==id){return Err(Rejected::Duplicate)}
    let offspring=if let Site::Offspring{parent}=site{
        let Some(p)=mobs.iter().find(|m|m.id==parent&&m.health>0.&&m.eco_id.is_none()&&matches_source_type(egg,m.kind))else{return Err(Rejected::NoParent)};
        if !w.is_resident(p.pos.block_pos()){return Err(Rejected::Unknown)}Some(*p)
    }else{None};
    if let Site::Block{clicked,face}=site{
        if !face_valid(face){return Err(Rejected::InvalidSite)}
        if !inside_world(w,clicked){return Err(Rejected::Unknown)}
        let b=w.get_block(clicked);if b==block::AIR{return Err(Rejected::InvalidSite)}
        if station(w,b){return Err(Rejected::UnsupportedStation)}
    }
    if let Site::LiquidSource(at)=site{
        if !inside_world(w,at){return Err(Rejected::Unknown)}
        if !matches!(w.get_block(at),block::WATER|block::LAVA){return Err(Rejected::InvalidSite)}
    }
    let kind=egg.kind;
    #[cfg(feature="qa-spawn-egg-mooshroom")]
    let kind=if egg.item==spawn_egg::MOOSHROOM{if let Some(parent)=offspring{mooshroom_offspring(parent.kind,draw)?}else{MobKind::MooshroomRed}}else{kind};
    let mut m=Mob::new(kind,Vec3::ZERO,id);
    if m.kind==MobKind::Chicken{m.restore_egg_remaining(f64::from(6000+bounded(draw,6000)?)/20.);}
    if offspring.is_some(){m.breeding=crate::breeding::AnimalAge::Juvenile{until:now.saturating_add(crate::breeding::GROW_TICKS)};}
    #[cfg(feature="qa-parrot-egg-native")] let bird=m.kind==MobKind::Parrot;
    #[cfg(not(feature="qa-parrot-egg-native"))] let bird=false;
    #[cfg(feature="qa-ocelot-egg-native")] let selected=m.kind==MobKind::Ocelot;
    #[cfg(not(feature="qa-ocelot-egg-native"))] let selected=false;
    if !bird&&!selected&&!m.select_source_farm_dimensions(){return Err(Rejected::InvalidSite)}
    match site{
        Site::Block{clicked,face}=>{
            let target=if w.collision_boxes(clicked).is_empty(){clicked}else{clicked+face};
            aligned(w,&mut m,target,target!=clicked&&face==IVec3::new(0,1,0))?;
            m.yaw=(unit(draw)?*std::f32::consts::TAU+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
        },
        Site::LiquidSource(at)=>{
            m.pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
            if !resident_body(w,m.aabb()){return Err(Rejected::Unknown)}
            if crate::physics::aabb_collides(w,m.aabb()){return Err(Rejected::Blocked)}
            m.yaw=(unit(draw)?*std::f32::consts::TAU+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
        },
        #[cfg(feature="qa-spawn-egg-dispenser")]
        Site::Dispenser{target,face}=>{
            if !face_valid(face)||!inside_world(w,target){return Err(Rejected::Unknown)}
            // Source EntityType.spawn alignment only if face is not UP;
            // second boolean false. Positive known-clear body only.
            if face==IVec3::new(0,1,0){m.pos=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5);if !resident_body(w,m.aabb()){return Err(Rejected::Unknown)}if crate::physics::aabb_collides(w,m.aabb()){return Err(Rejected::Blocked)}}
            else{aligned(w,&mut m,target,false)?;}
            m.yaw=(unit(draw)?*std::f32::consts::TAU+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
        },
        Site::Offspring{..}=>{m.pos=offspring.unwrap().pos;m.yaw=0.;if !resident_body(w,m.aabb()){return Err(Rejected::Unknown)}}
    }
    #[cfg(feature="qa-ocelot-egg-native")] if selected{let mut body=Mob::new_selected_ocelot(m.pos,id).ok_or(Rejected::InvalidSite)?;body.yaw=m.yaw;return Ok(body)}
    #[cfg(feature="qa-parrot-egg-native")]
    if bird{let mut b=Mob::new_selected_parrot(m.pos,id,|n|draw.bounded(n)).ok_or(Rejected::Random)?;b.yaw=m.yaw;return Ok(b);}
    if m.kind==MobKind::Sheep{m.restore_wool_color(match offspring{Some(p)=>p.wool_color(),None=>sheep_color(draw)?});}
    #[cfg(feature="qa-spawn-egg-goat-native")]
    if m.kind==MobKind::Goat{
        use crate::goat_egg_traits::Traits;
        let t=if let Some(p)=offspring{Traits::same_parent_child(p.goat_parent_traits(),draw)}else{Traits::adult(draw)}.ok_or(Rejected::Random)?;
        if !m.mark_goat_source(t){return Err(Rejected::InvalidSite)}m.farm_kept=true;return Ok(m);
    }
    if m.kind==MobKind::Rabbit{
        let b=rabbit_biome(w,m.pos)?;
        let v=if let Some(parent)=offspring{rabbit_offspring(b,parent.egg_rabbit_variant().ok_or(Rejected::UnsupportedRabbit)?,draw)?}else{rabbit_variant(b,draw)?};
        if !m.mark_egg_rabbit(v){return Err(Rejected::InvalidSite)}
    }else if !m.mark_egg_spawned(){return Err(Rejected::InvalidSite)}
    // Existing native farm carrier is persisted. Single source spawn is
    // adult; only same-type interaction creates offspring.
    m.farm_kept=true;Ok(m)
}
pub(crate) fn use_egg(w:&World,mobs:&mut Vec<Mob>,inventory:&mut Inventory,mode:GameMode,site:Site,id:u64,now:u64,
    cap:usize,draw:&mut impl NaturalDraws)->Result<Receipt,Rejected>{
    #[cfg(feature="qa-spawn-egg-dispenser")] if matches!(site,Site::Dispenser{..}){return Err(Rejected::InvalidSite)}
    let selected=inventory.selected;let stack=inventory.held().ok_or(Rejected::NotEgg)?;
    let m=prepare_body(w,mobs,stack,site,id,now,cap,draw)?;
    if inventory.held()!=Some(stack){return Err(Rejected::StackChanged)}
    let consumed=!mode.is_creative();if consumed&&!inventory.consume_from(selected,1){return Err(Rejected::StackChanged)}
    let receipt=Receipt{id:m.id,kind:m.kind,pos:m.pos,baby:m.is_juvenile(),consumed};mobs.push(m);Ok(receipt)
}

/// Selected direct Creeper egg endpoint. The actual block alignment and
/// fluid-source route are shared with existing direct eggs. Source
/// EntityType.create draws yaw before generic Mob.finalizeSpawn; audit
/// 52042274763 lists only the permanent FOLLOW_RANGE triangle and handed
/// draw in that finalizer, with no spawn-reason branch. Creeper inherits
/// it. No natural placement, category cap, cage/dispenser or offspring.
#[cfg(feature="qa-creeper-egg-direct")]
pub(crate) fn use_creeper_egg(w:&World,mobs:&mut Vec<Mob>,inventory:&mut Inventory,mode:GameMode,site:Site,id:u64,
    cap:usize,draw:&mut impl crate::creeper_finalize::FinalizeDraws)->Result<Receipt,Rejected>{
    if w.seed!=crate::save::spawn_egg_profile::SEED||w.dimension!=crate::dimension::Dimension::Overworld{return Err(Rejected::Unknown)}
    let selected=inventory.selected;let stack=inventory.held().ok_or(Rejected::NotEgg)?;
    if stack.item!=spawn_egg::CREEPER{return Err(Rejected::NotEgg)}
    if !plain(stack){return Err(Rejected::Named)}
    #[cfg(feature="qa-item-components-live")] if !stack.components.is_empty(){return Err(Rejected::Named)}
    if mobs.len()>=cap{return Err(Rejected::Capacity)}
    if id==0||id&1==0||id>u64::MAX>>1||mobs.iter().any(|m|m.id==id)||w.farm_records().iter().any(|m|m.id==id){return Err(Rejected::Duplicate)}
    let mut m=Mob::new(MobKind::Creeper,Vec3::ZERO,id);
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
    if !crate::creeper_finalize::apply(&mut m,draw)||!m.mark_creeper_egg_body(){return Err(Rejected::Random)}
    if inventory.held()!=Some(stack){return Err(Rejected::StackChanged)}
    let consumed=!mode.is_creative();if consumed&&!inventory.consume_from(selected,1){return Err(Rejected::StackChanged)}
    let receipt=Receipt{id:m.id,kind:m.kind,pos:m.pos,baby:false,consumed};mobs.push(m);Ok(receipt)
}

/// Native dispenser endpoint. Slot choice and one-item debit remain in the
/// real scheduled redstone machine transaction; this endpoint only admits
/// the body when the concrete source/facing/slot are still present.
#[cfg(feature="qa-spawn-egg-dispenser")]
pub(crate) fn dispenser_body(w:&World,mobs:&mut Vec<Mob>,p:IVec3,slot:usize,one:ItemStack,id:u64,now:u64,cap:usize,draw:&mut impl NaturalDraws)->Result<Receipt,Rejected>{
    let s=crate::dispenser::state(w.get_block(p)).filter(|s|s.kind==crate::dispenser::Kind::Dispenser).ok_or(Rejected::InvalidSite)?;
    if !w.is_resident(p)||one.count!=1||w.dispensers.inventories.get(&p).and_then(|i|i.one(slot))!=Some(one){return Err(Rejected::StackChanged)}
    let face=crate::observer::offset(s.facing);let target=p+face;let m=prepare_body(w,mobs,one,Site::Dispenser{target,face},id,now,cap,draw)?;
    if w.dispensers.inventories.get(&p).and_then(|i|i.one(slot))!=Some(one){return Err(Rejected::StackChanged)}
    let receipt=Receipt{id:m.id,kind:m.kind,pos:m.pos,baby:false,consumed:false};mobs.push(m);Ok(receipt)
}

/// Selected positive, default spawner animal route. Source global RNG
/// seed parity is not claimed. Collision and raw brightness are native.
#[cfg(feature="qa-spawn-egg-spawner-native")]
pub(crate) fn configured_spawner_attempt(w:&World,p:IVec3,mobs:&mut Vec<Mob>,egg:Egg,pos:[f64;3],sequence:&mut u64,cap:usize,draw:&mut impl NaturalDraws)->crate::egg_spawner_clock::Attempt{
    configured_spawner_attempt_sky(w,p,mobs,egg,pos,sequence,cap,0,draw)
}
#[cfg(feature="qa-spawn-egg-spawner-native")]
pub(crate) fn configured_spawner_attempt_sky(w:&World,p:IVec3,mobs:&mut Vec<Mob>,egg:Egg,pos:[f64;3],sequence:&mut u64,cap:usize,sky_darken:u8,draw:&mut impl NaturalDraws)->crate::egg_spawner_clock::Attempt{
    use crate::egg_spawner_clock::{Attempt,NEARBY,SPAWN_RANGE};
    #[cfg(feature="qa-ocelot-egg-native")] if egg.item==spawn_egg::OCELOT{return Attempt::Skipped}
    #[cfg(feature="qa-creeper-egg-direct")] if egg.item==spawn_egg::CREEPER{return Attempt::Skipped}
    #[cfg(feature="qa-parrot-egg-native")] if egg.item==spawn_egg::PARROT{return Attempt::Skipped}
    #[cfg(all(feature="qa-spawn-egg-polar-bear",not(feature="qa-spawn-egg-extended-stations")))] if egg.item==spawn_egg::POLAR_BEAR{return Attempt::Skipped}
    #[cfg(all(feature="qa-spawn-egg-goat-native",not(feature="qa-spawn-egg-extended-stations")))] if egg.item==spawn_egg::GOAT{return Attempt::Skipped}
    #[cfg(all(feature="qa-spawn-egg-mooshroom",not(feature="qa-mycelium-mooshroom-station")))] if egg.item==spawn_egg::MOOSHROOM{return Attempt::Skipped}
    if sky_darken>15||!pos.iter().all(|v|v.is_finite()&&v.abs()<30_000_000.)||mobs.len()>=cap{return Attempt::Skipped}
    let pos=Vec3::new(pos[0]as f32,pos[1]as f32,pos[2]as f32);let cell=pos.block_pos();let support=cell+IVec3::new(0,-1,0);
    if !inside_world(w,cell)||!inside_world(w,support){return Attempt::Skipped}
    let ground=w.get_block(support);
    // Source Animal.checkAnimalSpawnRules: grass and raw brightness >8.
    // Rabbit uses its distinct rabbits_spawnable_on source tag.
    let substrate=if egg.kind==MobKind::Rabbit{matches!(ground,block::GRASS|block::SAND|block::SNOW_BLOCK|block::SNOW_LAYER)}else{ground==block::GRASS};
    #[cfg(feature="qa-spawn-egg-extended-stations")]
    let substrate=match egg.kind{
        // Exact Java tags and brightness audit 52047607267/52047706040.
        MobKind::Goat=>matches!(ground,block::GRASS|block::STONE|block::SNOW_LAYER|block::SNOW_BLOCK|crate::estruturas_restantes::PACKED_ICE|block::GRAVEL),
        MobKind::PolarBear=>{
            // Source frozen_ocean/deep_frozen_ocean use ice instead.
            // Native Ocean labels aggregate climates: don't infer that
            // alternate tag from temperature/ice or admit unknown water.
            !matches!(crate::biome::biome_at(w.seed,cell.x,cell.z),crate::biome::Biome::Ocean|crate::biome::Biome::DeepOcean)&&ground==block::GRASS
        },
        _=>substrate
    };
    #[cfg(feature="qa-mycelium-mooshroom-station")]
    let substrate=if egg.kind.is_mooshroom(){crate::mycelium_native::snowy(ground).is_some()}else{substrate};
    let (sky,light)=w.get_light(cell);if !substrate||sky.saturating_sub(sky_darken).max(light)<=8{return Attempt::Skipped}
    let Some(next)=sequence.checked_add(1).filter(|&v|v<(1u64<<45))else{return Attempt::Reset};
    let id=0x0000_6900_0000_0001u64+(next<<1);
    if mobs.iter().any(|m|m.id==id)||w.farm_records().iter().any(|r|r.id==id){return Attempt::Reset}
    let mut m=Mob::new(egg.kind,pos,id);if !m.select_source_farm_dimensions(){return Attempt::Skipped}
    let a=m.aabb();if !resident_body(w,a)||crate::physics::aabb_collides(w,a){return Attempt::Skipped}
    let lo=a.min.block_pos();let hi=(a.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
    if (lo.y..=hi.y).any(|y|(lo.x..=hi.x).any(|x|(lo.z..=hi.z).any(|z|block::is_fluid(w.get_block(IVec3::new(x,y,z)))))){return Attempt::Skipped}
    let region=Aabb{min:Vec3::new(p.x as f32,p.y as f32,p.z as f32)-Vec3::new(SPAWN_RANGE as f32,SPAWN_RANGE as f32,SPAWN_RANGE as f32),
        max:Vec3::new(p.x as f32+1.,p.y as f32+1.,p.z as f32+1.)+Vec3::new(SPAWN_RANGE as f32,SPAWN_RANGE as f32,SPAWN_RANGE as f32)};
    if mobs.iter().filter(|m|m.health>0.&&(m.kind==egg.kind||(m.kind.is_mooshroom()&&egg.kind.is_mooshroom()))&&m.aabb().intersects(region)).take(NEARBY).count()>=NEARBY{return Attempt::Reset}
    if mobs.iter().any(|b|b.health>0.&&b.aabb().intersects(a)){return Attempt::Skipped}
    if m.kind==MobKind::Chicken{let Ok(n)=bounded(draw,6000)else{return Attempt::Reset};m.restore_egg_remaining(f64::from(6000+n)/20.);}
    let Ok(yaw)=unit(draw)else{return Attempt::Reset};m.yaw=(yaw*std::f32::consts::TAU+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI;
    if m.kind==MobKind::Sheep{let Ok(color)=sheep_color(draw)else{return Attempt::Reset};m.restore_wool_color(color);}
    #[cfg(feature="qa-spawn-egg-extended-stations")]
    if m.kind==MobKind::Goat{
        let Some(t)=crate::goat_egg_traits::Traits::adult(draw)else{return Attempt::Reset};
        if !m.mark_goat_source(t){return Attempt::Skipped}
        m.farm_kept=true;#[cfg(feature="qa-masmorra")] {m.de_gerador=true;}*sequence=next;mobs.push(m);return Attempt::Spawned;
    }
    if m.kind==MobKind::Rabbit{let Ok(b)=rabbit_biome(w,m.pos)else{return Attempt::Skipped};let Ok(v)=rabbit_variant(b,draw)else{return Attempt::Reset};if !m.mark_egg_rabbit(v){return Attempt::Skipped}}
    else if !m.mark_egg_spawned(){return Attempt::Skipped}
    m.farm_kept=true;#[cfg(feature="qa-masmorra")] {m.de_gerador=true;}*sequence=next;mobs.push(m);Attempt::Spawned
}

/// Resolve the actual crosshair route before any native transaction.
/// Entity target must be the first visible body and inside entity reach.
/// A solid hit wins over item-in-air fluid ray (Java client block useOn).
pub(crate) fn ray_site(w:&World,mobs:&[Mob],mode:GameMode,eye:Vec3,dir:Vec3)->Result<Site,Rejected>{
    if ![eye.x,eye.y,eye.z,dir.x,dir.y,dir.z].into_iter().all(f32::is_finite)||dir.length()<1e-6{return Err(Rejected::InvalidSite)}
    let dir=dir.normalized();let block_reach=if mode.is_creative(){5.}else{4.5};let entity_reach=if mode.is_creative(){5.}else{3.};
    let block=crate::raycast::raycast_selection(w,eye,dir,block_reach);
    let unknown=crate::raycast::spawn_egg_unknown_distance(w,eye,dir,block_reach).unwrap_or(f32::INFINITY);
    let limit=block.map_or(entity_reach,|h|h.distance.min(entity_reach)).min(unknown);
    if let Some((_,id))=mobs.iter().filter(|m|m.health>0.).filter_map(|m|crate::endgame::ray_hit_aabb(m.aabb(),eye,dir,limit).map(|d|(d,m.id))).min_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))){return Ok(Site::Offspring{parent:id});}
    if let Some(h)=block{if h.distance>=unknown{return Err(Rejected::Unknown)}return Ok(Site::Block{clicked:h.block,face:h.normal});}
    if let Some(h)=crate::raycast::raycast_fluid_source(w,eye,dir,block_reach){if h.distance>=unknown{return Err(Rejected::Unknown)}return Ok(Site::LiquidSource(h.block));}
    Err(if unknown.is_finite(){Rejected::Unknown}else{Rejected::InvalidSite})
}

#[cfg(test)]
mod tests{
    use super::*;use crate::{item::ItemRegistry,mobs::MobKind,dye_palette::DyeColor};
    struct Script{ints:std::collections::VecDeque<(u32,u32)>,floats:std::collections::VecDeque<f32>}
    impl Script{fn new(i:&[(u32,u32)],f:&[f32])->Self{Self{ints:i.iter().copied().collect(),floats:f.iter().copied().collect()}}}
    impl NaturalDraws for Script{
        fn bounded(&mut self,n:u32)->Option<u32>{let(b,v)=self.ints.pop_front()?;assert_eq!(b,n);Some(v)}
        fn unit(&mut self)->Option<f32>{self.floats.pop_front()}
    }
    #[cfg(feature="qa-parrot-egg-native")]
    #[test]fn parrot_egg_adult_native_variants_and_atomic_refusals(){
        let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let at=IVec3::new(8,220,8);w.set_block_quiet(at,block::GRASS);
        let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::PARROT,5));let mut mobs=Vec::new();
        let site=Site::Block{clicked:at,face:IVec3::new(0,1,0)};
        for v in 0..5{
            let id=0x0000_6800_0000_0001+2*(v as u64+1);
            let mut d=Script::new(&[(5,v)],&[0.25]);let r=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,site,id,0,256,&mut d).unwrap();
            assert_eq!(r.kind,MobKind::Parrot);assert_eq!(r.pos,Vec3::new(8.5,221.,8.5));assert!(!r.baby);assert!(r.consumed);
            assert_eq!(mobs.last().unwrap().parrot_variant as u32,v);assert!(!mobs.last().unwrap().farm_kept);assert!(d.ints.is_empty()&&d.floats.is_empty());
        }
        assert!(inv.held().is_none());inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::PARROT,1));
        let before=inv.held();let id=mobs[0].id;
        assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:id},0x0000_6800_0000_0015,0,256,&mut Script::new(&[],&[])),Err(Rejected::NoParent));
        assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,site,id,0,256,&mut Script::new(&[],&[])),Err(Rejected::Duplicate));
        assert_eq!(inv.held(),before);assert_eq!(mobs.len(),5);
        assert!(crate::parrot_archive::can_snapshot(w.dimension,&mobs));let rows=crate::parrot_archive::snapshot(&mobs);assert!(w.set_parrot_records(&rows));
        let pos=Vec3::new(8.5,224.,8.5);let mut st=crate::survival::SurvivalState::new();st.inventory=inv;st.use_counter=5;
        let player=crate::save::PlayerSave::new(pos,0.,0.,pos,st);
        let raw=crate::save::game_to_bytes(&w,Some(&player),&std::collections::HashMap::new());let g=crate::save::game_from_bytes(&raw).unwrap();assert_eq!(g.world.parrot_records(),rows);assert_eq!(g.player.unwrap().survival.inventory.held(),before);
        println!("PARROT_EGG_NATIVE_OK five_variants=1 exact_native_carrier=1 no_farm_duplicate=1 refused_atomic=1 cold_SEG1=1");
    }
    #[cfg(feature="qa-ocelot-egg-native")]
    #[test]fn ocelot_egg_adult_exact_native_body_and_atomic_refusals(){
        let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let at=IVec3::new(8,220,8);w.set_block_quiet(at,block::GRASS);let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::OCELOT,3));let mut mobs=Vec::new();
        let site=Site::Block{clicked:at,face:IVec3::new(0,1,0)};let id=0x0000_6800_0000_0003;
        let r=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,site,id,0,256,&mut Script::new(&[],&[0.25])).unwrap();
        assert_eq!(r.kind,MobKind::Ocelot);assert_eq!(r.pos,Vec3::new(8.5,221.,8.5));assert!(!r.baby&&r.consumed);assert!(!mobs[0].ocelot_trusting&&!mobs[0].farm_kept);assert_eq!(mobs[0].health,10.);
        let before=inv.held();assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:id},id+2,0,256,&mut Script::new(&[],&[])),Err(Rejected::NoParent));
        assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,site,id,0,256,&mut Script::new(&[],&[])),Err(Rejected::Duplicate));assert_eq!(inv.held(),before);assert_eq!(mobs.len(),1);
        let r=use_egg(&w,&mut mobs,&mut inv,GameMode::Creative,site,id+2,0,256,&mut Script::new(&[],&[0.75])).unwrap();assert!(!r.consumed);assert_eq!(inv.held(),before);
        assert!(crate::ocelot_record::can_snapshot(w.dimension,&mobs));let rows=crate::ocelot_record::snapshot(&mobs);assert!(w.set_ocelot_records(&rows));
        let pos=Vec3::new(8.5,224.,8.5);let mut st=crate::survival::SurvivalState::new();st.inventory=inv;st.use_counter=2;
        let player=crate::save::PlayerSave::new(pos,0.,0.,pos,st);
        let raw=crate::save::game_to_bytes(&w,Some(&player),&std::collections::HashMap::new());let g=crate::save::game_from_bytes(&raw).unwrap();assert_eq!(g.world.ocelot_records(),rows);assert_eq!(g.player.unwrap().survival.inventory.held(),before);
        println!("OCELOT_EGG_NATIVE_OK adult=1 creative_no_debit=1 no_farm_duplicate=1 refused_atomic=1 cold_SEG1=1");
    }
    #[cfg(feature="qa-spawn-egg-mooshroom")]
    #[test]fn spawn_egg_mooshroom_default_and_same_type_mutation_native_cold(){
        use crate::item::ItemRegistry;
        assert_eq!(mooshroom_offspring(MobKind::MooshroomRed,&mut Script::new(&[(1024,0)],&[])),Ok(MobKind::MooshroomBrown));
        assert_eq!(mooshroom_offspring(MobKind::MooshroomBrown,&mut Script::new(&[(1024,0)],&[])),Ok(MobKind::MooshroomRed));
        assert_eq!(mooshroom_offspring(MobKind::MooshroomBrown,&mut Script::new(&[(1024,1023),(2,1)],&[])),Ok(MobKind::MooshroomBrown));
        let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let at=IVec3::new(8,220,8);w.set_block_quiet(at,block::GRASS);let reg=ItemRegistry::new();let mut inv=Inventory::new();
        inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::MOOSHROOM,3));let mut mobs=Vec::new();
        let adult=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:at,face:IVec3::new(0,1,0)},41,0,256,&mut Script::new(&[],&[0.25])).unwrap();
        assert_eq!(adult.kind,MobKind::MooshroomRed);assert!(!adult.baby);assert_eq!(inv.held().unwrap().count,2);
        let baby=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:41},43,0,256,&mut Script::new(&[(1024,0)],&[])).unwrap();
        assert_eq!(baby.kind,MobKind::MooshroomBrown);assert!(baby.baby);
        let next=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:43},45,0,256,&mut Script::new(&[(1024,1023),(2,1)],&[])).unwrap();
        assert_eq!(next.kind,MobKind::MooshroomBrown);assert!(next.baby);assert!(inv.held().is_none());
        let rows=crate::farm_save::snapshot(&mobs,0);assert!(rows.iter().all(|v|v.extra==Some(crate::farm_save::FarmExtra::SpawnEgg)));
        w.set_farm_records(&rows).unwrap();let bytes=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());let game=crate::save::game_from_bytes(&bytes).unwrap();assert_eq!(game.world.farm_records(),rows);
        let mut loaded=Vec::new();crate::farm_save::restore(&mut loaded,&rows,0);assert_eq!(loaded.iter().map(|m|m.kind).collect::<Vec<_>>(),vec![MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::MooshroomBrown]);assert_eq!(loaded[1].aabb(),mobs[1].aabb());
        println!("SPAWN_EGG_MOOSHROOM_OK native_red_default=1 mutation_1_1024=1 brown_same_entity=1 actual_baby=2 cold_variant_age_geometry=1");
    }
    #[cfg(feature="qa-spawn-egg-polar-bear")]
    #[test]fn spawn_egg_polar_bear_native_body_age_and_cold(){
        let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let at=IVec3::new(8,220,8);w.set_block_quiet(at,block::GRASS);
        let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::POLAR_BEAR,3));let mut mobs=Vec::new();
        let adult=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:at,face:IVec3::new(0,1,0)},61,0,256,&mut Script::new(&[],&[0.25])).unwrap();
        assert_eq!(adult.kind,MobKind::PolarBear);assert!(!adult.baby);assert_eq!(mobs[0].def().half_width,0.7);assert_eq!(mobs[0].def().height,1.4);assert_eq!(mobs[0].health,30.);
        let baby=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:61},63,0,256,&mut Script::new(&[],&[])).unwrap();
        assert!(baby.baby);assert_eq!(mobs[1].def().half_width,0.35);assert_eq!(mobs[1].def().height,0.7);assert_eq!(mobs[1].visual_scale(),0.5);assert_eq!(inv.held().unwrap().count,1);
        assert!(!crate::breeding::accepts_food(MobKind::PolarBear,crate::item::ITEM_SALMON));
        let rows=crate::farm_save::snapshot(&mobs,0);assert!(rows.iter().all(|v|v.extra==Some(crate::farm_save::FarmExtra::SpawnEgg)));
        w.set_farm_records(&rows).unwrap();let raw=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());let game=crate::save::game_from_bytes(&raw).unwrap();assert_eq!(game.world.farm_records(),rows);
        let mut restored=Vec::new();crate::farm_save::restore(&mut restored,&rows,0);
        assert_eq!(restored[0].aabb(),mobs[0].aabb());assert_eq!(restored[1].aabb(),mobs[1].aabb());
        assert!(crate::breeding::advance_with_birth_events(&mut restored,&w,23999,false,|_,_|panic!("not a food breed")));
        assert!(!crate::breeding::advance_with_birth_events(&mut restored,&w,24000,false,|_,_|panic!("not a food breed")));
        assert_eq!(restored[1].def().half_width,0.7);assert_eq!(restored[1].def().height,1.4);
        assert!(!restored[1].is_juvenile()&&restored[1].egg_spawned());
        println!("SPAWN_EGG_POLAR_BEAR_OK actual_native_adult=1 same_type_child=1 authoritative_age_dimensions=1 cold_origin=1 maturity24000=1");
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    #[test]fn spawn_egg_goat_source_native_body_model_memory_and_cold(){
        use crate::{goat_egg_traits::Traits,mob_model::{self,MobModelParams,PartTex}};
        struct GDraw{script:Script,doubles:std::collections::VecDeque<f64>}
        impl NaturalDraws for GDraw{
            fn bounded(&mut self,n:u32)->Option<u32>{self.script.bounded(n)}
            fn unit(&mut self)->Option<f32>{self.script.unit()}
            fn source_double(&mut self)->Option<f64>{self.doubles.pop_front()}
        }
        let mut w=World::new(98765);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        for x in 5..=12{for z in 5..=12{w.set_block_quiet(IVec3::new(x,220,z),block::GRASS);}}
        let at=IVec3::new(8,220,8);let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::GOAT,4));let mut mobs=Vec::new();
        let mut d=GDraw{script:Script::new(&[(601,0),(5401,0),(2,1)],&[0.25,0.05]),doubles:[0.01].into()};
        let a=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:at,face:IVec3::new(0,1,0)},81,0,256,&mut d).unwrap();assert!(!a.baby);
        let initial=Traits{horns:2,screaming:true,baby:false,long_jump:600,ram:600};
        assert_eq!(mobs[0].goat_source_traits_for_age(false),Some(initial));assert_eq!(mobs[0].goat_horns(),1);assert_eq!(mobs[0].def().damage,2.);
        assert!(d.script.ints.is_empty()&&d.script.floats.is_empty()&&d.doubles.is_empty());
        let horns=|m:&Mob|mob_model::live_mob_parts(m,&MobModelParams::idle()).into_iter().filter(|p|matches!(p.tex,PartTex::Tile{side,..} if side==crate::texture::TILE_GOAT_HORN)).collect::<Vec<_>>();
        let h=horns(&mobs[0]);assert_eq!(h.len(),2);assert!(h.iter().all(|p|p.min.x+p.max.x>0.));
        let mut d=GDraw{script:Script::new(&[(601,1),(5401,1),(2,0)],&[]),doubles:Default::default()};
        let child=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:81},83,0,256,&mut d).unwrap();assert!(child.baby);
        assert!(mobs[1].goat_screaming());assert_eq!(mobs[1].goat_source_horn_mask(),Some(0));assert!(horns(&mobs[1]).is_empty());assert_eq!(mobs[1].def().damage,1.);assert_eq!(mobs[1].def().half_width,0.225);assert_eq!(mobs[1].def().height,0.65);
        assert_eq!(inv.held().unwrap().count,2);
        for m in &mut mobs{m.complete_selected_goat_memory(17);}
        let rows=crate::farm_save::snapshot(&mobs,17);assert!(rows.iter().all(|r|matches!(r.extra,Some(crate::farm_save::FarmExtra::GoatSource{..}))));
        w.set_farm_records(&rows).unwrap();let raw=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());let game=crate::save::game_from_bytes(&raw).unwrap();assert_eq!(game.world.farm_records(),rows);
        let mut restored=Vec::new();crate::farm_save::restore(&mut restored,&rows,17);
        assert_eq!(restored[0].goat_source_traits_for_age(false).unwrap().ram,583);assert_eq!(restored[0].goat_source_traits_for_age(false).unwrap().long_jump,583);
        assert_eq!(horns(&restored[0]),h);assert_eq!(restored[1].aabb(),mobs[1].aabb());
        assert!(!crate::breeding::advance_with_birth_events(&mut restored,&w,24000,false,|_,_|panic!("no birth")));
        assert_eq!(restored[1].goat_source_horn_mask(),Some(3));assert_eq!(horns(&restored[1]).len(),4);assert_eq!(restored[1].def().damage,2.);
        // Existing food-birth transaction uses selected source child
        // state when either genuine adult is from the source cohort.
        restored[1].pos=restored[0].pos+Vec3::new(0.2,0.,0.);
        for m in &mut restored{assert!(crate::breeding::feed(m,crate::item::ITEM_WHEAT,24001));}
        let mut births=0;
        crate::breeding::advance_with_birth_events(&mut restored,&w,24001+crate::breeding::COURTSHIP_TICKS,true,|_,k|{assert_eq!(k,MobKind::Goat);births+=1;});
        assert_eq!(births,1);let baby=restored.last().unwrap();assert!(baby.is_juvenile());assert!(baby.goat_screaming());assert_eq!(baby.goat_source_horn_mask(),Some(0));assert!(baby.egg_spawned());
        assert!(crate::farm_save::encode(&crate::farm_save::snapshot(&restored,24001+crate::breeding::COURTSHIP_TICKS)).is_ok());
        println!("SPAWN_EGG_GOAT_NATIVE_OK actual_adult=1 same_parent_child=1 both_horn_segments=1 selected_age_damage=1 completed_memory=17 cold=1 food_child=1");
    }
    #[test]fn spawn_egg_farm_rabbit_source_variant_and_cold_body(){
        use RabbitVariant::*;let mut counts=[0;6];
        for n in 0..100{let v=rabbit_variant(RabbitBiome::Other,&mut Script::new(&[(100,n)],&[])).unwrap();counts[v as usize]+=1;}
        assert_eq!(counts,[50,0,10,0,0,40]);
        let mut counts=[0;6];for n in 0..100{let v=rabbit_variant(RabbitBiome::White,&mut Script::new(&[(100,n)],&[])).unwrap();counts[v as usize]+=1;}
        assert_eq!(counts,[0,80,0,20,0,0]);assert_eq!(rabbit_variant(RabbitBiome::Gold,&mut Script::new(&[(100,99)],&[])),Ok(Gold));
        assert_eq!(rabbit_offspring(RabbitBiome::White,Salt,&mut Script::new(&[(100,99),(20,0)],&[])),Ok(WhiteSplotched));
        assert_eq!(rabbit_offspring(RabbitBiome::White,Salt,&mut Script::new(&[(100,99),(20,1),(2,1)],&[])),Ok(Salt));
        let mut w=(1..=64).map(World::new).find(|w|rabbit_biome(w,Vec3::new(5.5,101.,5.5))==Ok(RabbitBiome::Other)).expect("native non-snow/non-desert source biome fixture");
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));let p=IVec3::new(5,100,5);w.set_block_quiet(p,block::STONE);
        let items=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&items,spawn_egg::RABBIT,2));let mut mobs=Vec::new();
        let receipt=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:p,face:IVec3::new(0,1,0)},901,0,256,&mut Script::new(&[(100,57)],&[0.25])).unwrap();
        assert_eq!(receipt.kind,MobKind::Rabbit);assert_eq!(mobs[0].egg_rabbit_variant(),Some(Salt));
        let child=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:901},903,0,256,&mut Script::new(&[(100,93),(20,1),(2,0)],&[])).unwrap();
        assert!(child.baby);assert_eq!(mobs[1].egg_rabbit_variant(),Some(Salt));assert!(inv.held().is_none());
        let rows=crate::farm_save::snapshot(&mobs,0);let raw=crate::farm_save::encode(&rows).unwrap();let(cold,n)=crate::farm_save::decode(&raw).unwrap();assert_eq!(n,raw.len());assert_eq!(cold,rows);let mut restored=Vec::new();crate::farm_save::restore(&mut restored,&cold,5);
        assert_eq!(restored[0].egg_rabbit_variant(),Some(Salt));assert_eq!(restored[1].egg_rabbit_variant(),Some(Salt));assert_eq!(restored[1].aabb(),mobs[1].aabb());assert_eq!(Salt.local_key(),"salt");
        println!("SPAWN_EGG_RABBIT_VARIANT_OK source100=200 source_gold=1 parent_random=1 actual_native_adult_baby=2 cold_variant=2");
    }
    #[cfg(feature="qa-spawn-egg-dispenser")]
    #[test]fn spawn_egg_dispenser_actual_state_six_faces(){
        use crate::dispenser::{self,Kind,State};let items=ItemRegistry::new();let mut w=World::new(44);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));let p=IVec3::new(8,220,8);let one=ItemStack::new(&items,spawn_egg::PIG,1);
        for facing in 0..6{let block=dispenser::block(State{kind:Kind::Dispenser,facing,triggered:false});w.set_block_quiet(p,block);w.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(one);
            let mut mobs=Vec::new();let rr=dispenser_body(&w,&mut mobs,p,0,one,11+u64::from(facing)*2,0,256,&mut Script::new(&[],&[0.25])).unwrap();
            let q=p+crate::observer::offset(facing);assert_eq!(rr.pos,Vec3::new(q.x as f32+0.5,q.y as f32,q.z as f32+0.5));assert!(!rr.baby);
            assert_eq!(w.dispensers.inventories.get(&p).unwrap().one(0),Some(one)); // owner is actual redstone caller
            w.dispensers.inventories.get_mut(&p).unwrap().consume(0);assert!(w.dispensers.inventories.get(&p).unwrap().one(0).is_none());
        }
        println!("SPAWN_EGG_DISPENSER_BODY_OK six_native_faces=1 real_source_slot=1 owner_debit_once=1");
    }
    #[test]fn spawn_egg_farm_station_ids_not_coal_generator(){
        let w=World::new(3);assert!(station(&w,block::BLAZE_SPAWNER));assert!(station(&w,block::CAVE_SPIDER_SPAWNER));assert!(station(&w,crate::bastiao::MAGMA_CUBE_SPAWNER));
        #[cfg(feature="qa-masmorra")] assert!(station(&w,crate::masmorra::GERADOR));
        assert!(!station(&w,block::GENERATOR));assert!(!station(&w,block::STONE));
        println!("SPAWN_EGG_STATION_ID_OK canonical_spawners=1 coal_generator_not_spawner=1");
    }
    #[test]fn spawn_egg_farm_actual_crosshair_order(){
        let mut w=World::new(31);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let eye=Vec3::new(3.5,222.5,6.5);let dir=Vec3::new(1.,0.,0.);let wall=IVec3::new(6,222,6);
        let mut cow=Mob::new(MobKind::Cow,Vec3::new(6.5,222.,6.5),51);assert!(cow.mark_egg_spawned());
        w.set_block_quiet(wall,block::STONE);
        assert_eq!(ray_site(&w,&[cow],GameMode::Survival,eye,dir),Ok(Site::Block{clicked:wall,face:IVec3::new(-1,0,0)}));
        w.set_block_quiet(wall,block::AIR);
        assert_eq!(ray_site(&w,&[cow],GameMode::Survival,eye,dir),Ok(Site::Offspring{parent:51}));
        cow.pos.x=7.5;
        assert_eq!(ray_site(&w,&[cow],GameMode::Survival,eye,dir),Err(Rejected::InvalidSite));
        assert_eq!(ray_site(&w,&[cow],GameMode::Creative,eye,dir),Ok(Site::Offspring{parent:51}));
        w.set_block_quiet(wall,block::WATER);
        assert_eq!(ray_site(&w,&[],GameMode::Survival,eye,dir),Ok(Site::LiquidSource(wall)));
        w.set_block_quiet(IVec3::new(7,222,6),block::STONE);
        assert_eq!(ray_site(&w,&[],GameMode::Survival,eye,dir),Ok(Site::Block{clicked:IVec3::new(7,222,6),face:IVec3::new(-1,0,0)}));
        assert_eq!(ray_site(&w,&[],GameMode::Creative,Vec3::new(14.5,222.5,6.5),dir),Err(Rejected::Unknown));
        println!("SPAWN_EGG_CROSSHAIR_OK wall_precedes_body=1 entity_reach=3/5 source_fluid=1 clicked_block_precedes_fluid=1 unknown_refused=1");
    }
    #[test]fn spawn_egg_farm_actual_block_slab_water_and_same_parent(){
        let items=ItemRegistry::new();let mut inv=Inventory::new();let mut mobs=Vec::new();let mut w=World::new(123);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let full=IVec3::new(6,219,6);let slab=IVec3::new(9,219,6);let water=IVec3::new(12,220,6);
        w.set_block_quiet(full,block::STONE);w.set_block_quiet(slab,block::STONE_SLAB_BOTTOM);w.set_block_quiet(water,block::WATER);
        inv.slots[0]=Some(ItemStack::new(&items,spawn_egg::COW,3));let mut d=Script::new(&[],&[0.25]);
        let a=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:full,face:IVec3::new(0,1,0)},101,50,256,&mut d).unwrap();
        assert_eq!(a.pos,Vec3::new(6.5,220.,6.5));assert!(a.consumed&&!a.baby);assert_eq!(inv.held().unwrap().count,2);
        let mut d=Script::new(&[],&[0.75]);let b=use_egg(&w,&mut mobs,&mut inv,GameMode::Creative,Site::Block{clicked:slab,face:IVec3::new(0,1,0)},103,50,256,&mut d).unwrap();
        assert_eq!(b.pos,Vec3::new(9.5,219.5,6.5));assert!(!b.consumed);assert_eq!(inv.held().unwrap().count,2);
        let mut d=Script::new(&[],&[0.5]);let c=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::LiquidSource(water),105,50,256,&mut d).unwrap();
        assert_eq!(c.pos,Vec3::new(12.5,220.,6.5));assert_eq!(inv.held().unwrap().count,1);
        let mut d=Script::new(&[],&[]);let b=use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:101},107,50,256,&mut d).unwrap();
        assert_eq!(b.pos,a.pos);assert!(b.baby);assert_eq!(mobs.last().unwrap().breeding,crate::breeding::AnimalAge::Juvenile{until:50+crate::breeding::GROW_TICKS});assert!(inv.held().is_none());
        assert!(mobs.iter().all(|m|m.farm_kept&&m.source_farm_dimensions_selected()));
        let f=crate::farm_save::snapshot(&mobs,50);assert_eq!(f.len(),4);
        assert_eq!(f.iter().find(|r|r.id==107).unwrap().juvenile_ticks,24000);
        println!("SPAWN_EGG_FARM_CORE_OK actual_full=1 slab=1 water_source=1 same_parent_baby=1 creative_no_cost=1 survival_once=1 native_farm=4");
    }
    #[test]fn spawn_egg_farm_source_color_chicken_and_refusal_atomic(){
        let items=ItemRegistry::new();let mut inv=Inventory::new();let mut mobs=Vec::new();let mut w=World::new(51);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        let p=IVec3::new(8,219,8);w.set_block_quiet(p,block::STONE);
        inv.slots[0]=Some(ItemStack::new(&items,spawn_egg::CHICKEN,2));let mut d=Script::new(&[(6000,5999)],&[0.125]);
        use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:p,face:IVec3::new(0,1,0)},201,0,256,&mut d).unwrap();
        assert_eq!(mobs[0].egg_remaining_secs(),Some(599.95));
        inv.slots[0]=Some(ItemStack::new(&items,spawn_egg::SHEEP,2));let mut d=Script::new(&[(100,99),(500,0)],&[0.5]);
        use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:p,face:IVec3::new(0,1,0)},203,0,256,&mut d).unwrap();
        assert_eq!(mobs[1].wool_color(),DyeColor::Pink);
        let before=inv.held();let count=mobs.len();let mut d=Script::new(&[],&[]);
        assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Offspring{parent:201},205,0,256,&mut d),Err(Rejected::NoParent));
        assert_eq!(inv.held(),before);assert_eq!(mobs.len(),count);
        w.set_block_quiet(p,block::BLAZE_SPAWNER);assert_eq!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:p,face:IVec3::new(0,1,0)},205,0,256,&mut d),Err(Rejected::UnsupportedStation));
        assert_eq!(inv.held(),before);assert_eq!(mobs.len(),count);
        for(n,color)in[(0,DyeColor::Black),(5,DyeColor::Gray),(10,DyeColor::LightGray),(15,DyeColor::Brown)]{assert_eq!(sheep_color(&mut Script::new(&[(100,n)],&[])),Ok(color));}
        println!("SPAWN_EGG_FARM_SOURCE_INIT_OK chicken_ticks=11999 sheep_source_draws=1 refusals_atomic=1");
    }
}

#[cfg(all(test,feature="qa-mycelium-mooshroom-station"))]
#[test]
fn spawn_egg_mycelium_station_source_tag_light_and_same_class(){
    use crate::{chunk::{Chunk,ChunkPos},mycelium_native as m,egg_spawner_clock::Attempt};
    let cp=ChunkPos::new(0,0);let mut w=World::new(73);w.insert_chunk(Chunk::new(cp));let anchor=IVec3::new(8,220,8);let p=IVec3::new(10,219,8);
    w.set_block_quiet(anchor,block::EGG_CONFIGURED_SPAWNER);
    let egg=spawn_egg::by_item(spawn_egg::MOOSHROOM).unwrap();let mut mobs=Vec::new();let mut seq=0;
    let mut d=crate::slime_spawn::SchedulerRandom::for_chunk(73,3,cp);
    let pos=[10.5,220.,8.5];
    w.set_block_quiet(p,block::GRASS);w.relight_area(cp);
    assert_eq!(configured_spawner_attempt_sky(&w,anchor,&mut mobs,egg,pos,&mut seq,256,0,&mut d),Attempt::Skipped);
    w.set_block_quiet(p,m::DRY);w.relight_area(cp);
    assert_eq!(configured_spawner_attempt_sky(&w,anchor,&mut mobs,egg,pos,&mut seq,256,15,&mut d),Attempt::Skipped);
    assert_eq!(configured_spawner_attempt_sky(&w,anchor,&mut mobs,egg,pos,&mut seq,256,0,&mut d),Attempt::Spawned);
    assert_eq!(mobs[0].kind,MobKind::MooshroomRed);assert!(mobs[0].egg_spawned());assert_eq!(seq,1);
    mobs.clear();
    for n in 0..6{mobs.push(Mob::new(if n%2==0{MobKind::MooshroomBrown}else{MobKind::MooshroomRed},Vec3::new(5.5+n as f32,220.,6.5),301+n*2));}
    assert_eq!(configured_spawner_attempt_sky(&w,anchor,&mut mobs,egg,pos,&mut seq,256,0,&mut d),Attempt::Reset);assert_eq!(seq,1);
    println!("MYCELIUM_MOOSHROOM_STATION_OK grass_refused=1 dark_refused=1 red_native=1 shared_red_brown_cap6=1");
}

#[cfg(all(test,feature="qa-creeper-egg-direct"))]
#[test]
fn creeper_egg_direct_source_transaction(){
    use crate::{creeper_finalize,creeper_native_archive,slime_spawn::SchedulerRandom,chunk::{Chunk,ChunkPos},item::ItemRegistry,slime_population::Persistence};
    let reg=ItemRegistry::new();let cp=ChunkPos::new(0,0);let mut w=World::new(crate::save::spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(cp));
    let plate=IVec3::new(5,150,5);w.set_block_quiet(plate,block::STONE_SLAB_BOTTOM);
    let water=IVec3::new(7,150,5);w.set_block_quiet(water,block::WATER);
    let cage=IVec3::new(9,150,5);w.set_block_quiet(cage,block::BLAZE_SPAWNER);
    let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,spawn_egg::CREEPER,3));
    let mut mobs=Vec::new();let mut draw=SchedulerRandom::direct_reference_seed(991);let mut expected=SchedulerRandom::direct_reference_seed(991);
    let (yaw,t)=creeper_finalize::sample(None,&mut expected).unwrap();
    let r=use_creeper_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Block{clicked:plate,face:IVec3::new(0,1,0)},81,256,&mut draw).unwrap();
    assert!(r.consumed&&!r.baby);assert_eq!(r.pos,Vec3::new(5.5,150.5,5.5));assert_eq!(inv.held().unwrap().count,2);
    assert_eq!(mobs[0].native_creeper_traits(),Some(t));assert_eq!(mobs[0].yaw,(std::f32::consts::PI-yaw.to_radians()).rem_euclid(std::f32::consts::TAU));
    assert!(mobs[0].creeper_egg_body());assert!(!creeper_native_archive::confirmed(&mobs[0]));assert_eq!(mobs[0].native_census_persistence(),Persistence::Unknown);
    assert_eq!(draw.bounded(997),expected.bounded(997));
    let r=use_creeper_egg(&w,&mut mobs,&mut inv,GameMode::Creative,Site::LiquidSource(water),83,256,&mut draw).unwrap();
    assert!(!r.consumed&&!r.baby);assert_eq!(r.pos,Vec3::new(7.5,150.,5.5));assert_eq!(inv.held().unwrap().count,2);
    let old=inv.held();
    for (site,id,want) in [(Site::Offspring{parent:81},85,Rejected::NoParent),(Site::Block{clicked:cage,face:IVec3::new(0,1,0)},87,Rejected::UnsupportedStation),
        (Site::Block{clicked:plate,face:IVec3::new(0,1,0)},81,Rejected::Duplicate)]{
        assert_eq!(use_creeper_egg(&w,&mut mobs,&mut inv,GameMode::Survival,site,id,256,&mut draw),Err(want));
        assert_eq!(inv.held(),old);assert_eq!(mobs.len(),2);
    }
    assert!(use_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::LiquidSource(water),89,0,256,&mut draw).is_err());
    #[cfg(feature="qa-spawn-egg-dispenser")]
    assert_eq!(use_creeper_egg(&w,&mut mobs,&mut inv,GameMode::Survival,Site::Dispenser{target:water,face:IVec3::new(0,1,0)},91,256,&mut draw),Err(Rejected::InvalidSite));
    assert_eq!(inv.held(),old);assert_eq!(mobs.len(),2);assert!(crate::farm_save::snapshot(&mobs,0).is_empty());
    assert_eq!(creeper_native_archive::snapshot(w.dimension,&mobs).unwrap().iter().filter(|r|r.egg).count(),2);
    println!("CREEPER_EGG_DIRECT_OK slab_align=1 source_water=1 survival_debit=1 creative_no_debit=1 exact_native_draws=1 no_natural=1 no_farm=1 offspring_cage_dispenser_refused=3 duplicate_refused=1");
}


#[cfg(all(test,feature="qa-endermite-egg-preflight"))]
#[path="endermite_egg_preflight.rs"] mod endermite_egg_preflight;
