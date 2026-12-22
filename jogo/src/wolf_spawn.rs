//! Java 1.21.1 wolf CREATURE table slice for genuinely equivalent biomes.
//! Data from generated vanilla biome JSON (forest, snowy_taiga) and
//! wolves_spawnable_on tag. No scheduler, placement RNG, light threshold, or
//! ordinary-world activation: these remain uncalibrated.
//! Transaction below is a conservative *QA fixture* for four explicit sites
//! already eligible according to an external reference, not vanilla spawn attempts.
use crate::{biome::{self,Biome},block::{BlockId,GRASS,SNOW_BLOCK,SNOW_LAYER},math::{IVec3,Vec3},
    mobs::{Mob,MobKind},wolf_variant::WolfVariant,world::World};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct WolfOffer{pub variant:WolfVariant,pub weight:u8,pub total:u8,pub first:u8,pub group:u8}
pub fn offer(biome:Biome)->Option<WolfOffer>{
    let variant=WolfVariant::natural(biome)?;
    // In both tables sheep=12,pig=10,chicken=10,cow=8 precede wolf.
    // Snowy taiga still includes rabbit=4 and fox=8 in the denominator even
    // if a species is currently unavailable in TechCraft. Never reweight.
    let(weight,total)=match biome{Biome::Forest=>(5,45),Biome::SnowyTaiga=>(8,60),_=>return None};
    Some(WolfOffer{variant,weight,total,first:40,group:4})
}
/// Caller passes an already unbiased roll from [0,total).
/// Invalid / unsupported roll doesn't modulo into a chance at a wolf.
pub fn selected(biome:Biome,roll:u8)->Option<WolfOffer>{
    let o=offer(biome)?;
    (roll<o.total&&(o.first..o.first+o.weight).contains(&roll)).then_some(o)
}
/// Exact represented subset of wolves_spawnable_on. Coarse dirt and podzol
/// are in Java's tag but lack distinct IDs in this branch; do not alias dirt.
pub fn represented_surface(block:BlockId)->bool{matches!(block,GRASS|SNOW_BLOCK|SNOW_LAYER)}

#[derive(Clone,Copy,Debug)]
pub struct Site{pub pos:Vec3,pub seed:u64,pub id:u64,pub reference_eligible:bool}
/// Four explicitly chosen sites only. Returns false without mutation for
/// any unsupported biome, insufficient budget, unknown eligibility, missing
/// chunk, collision, or ID conflict. The caller's budget is not a Java mobcap formula.
pub fn place_pack_qa(world:&World,mobs:&mut Vec<Mob>,biome:Biome,roll:u8,sites:[Site;4],available_slots:usize)->bool{
    let Some(o)=selected(biome,roll)else{return false;};
    if world.dimension!=crate::dimension::Dimension::Overworld||available_slots<usize::from(o.group){return false;}
    let saved=world.wolf_records();let farm=world.farm_records();let squid=world.squid_records();
    if mobs.iter().filter(|m|m.kind==MobKind::Wolf&&m.health>0.).count()+saved.len()+4>crate::wolf::CAP{return false;}
    let mut new:Vec<Mob>=Vec::with_capacity(4);
    for s in sites{
        if !s.reference_eligible||s.seed==0||s.id==0||!s.pos.x.is_finite()||!s.pos.y.is_finite()||!s.pos.z.is_finite()
            ||s.pos.x.abs()>=30_000_000.||s.pos.z.abs()>=30_000_000.
            ||!(1.0..(crate::chunk::WORLD_HEIGHT-1)as f32).contains(&s.pos.y){return false;}
        let cell=s.pos.block_pos();
        if biome::biome_at(world.seed,cell.x,cell.z)!=biome
            ||!world.is_resident(cell)||!world.is_resident(cell+IVec3::new(0,-1,0))
            ||!represented_surface(world.get_block(cell+IVec3::new(0,-1,0)))
            ||saved.iter().any(|m|m.id==s.id)||farm.iter().any(|m|m.id==s.id)||squid.iter().any(|m|m.id==s.id)
            ||mobs.iter().chain(new.iter()).any(|m|m.id==s.id){return false;}
        let mut m=Mob::new_wolf_variant(s.pos,s.seed,o.variant);m.id=s.id;
        let bb=m.aabb();
        // Existing engine support check; the QA transaction cannot float a
        // wolf above a thin layer. This is not a Java spawn placement rule.
        let down=Vec3::new(0.,0.1,0.);
        if !crate::physics::aabb_collides(world,crate::math::Aabb{min:bb.min-down,max:bb.max-down}){return false;}
        // QA safe-site envelope: check every cell touched by bounding box.
        // Do not guess light/pack-random-walk behaviour here.
        let lo=(bb.min+Vec3::new(0.001,0.001,0.001)).block_pos();
        let hi=(bb.max-Vec3::new(0.001,0.001,0.001)).block_pos();
        if (lo.x..=hi.x).any(|x|(lo.y..=hi.y).any(|y|(lo.z..=hi.z).any(|z|{
            let p=IVec3::new(x,y,z);!world.is_resident(p)||!world.get_block(p).is_air()
        })))||crate::physics::aabb_collides(world,bb)
            ||mobs.iter().chain(new.iter()).any(|x|x.health>0.&&x.aabb().intersects(bb)){return false;}
        new.push(m);
    }
    mobs.extend(new);true
}
