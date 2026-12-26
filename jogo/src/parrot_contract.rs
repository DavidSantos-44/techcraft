//! Native single-player parrot factual state and held-item transaction.
//! Java 1.21.1 factual source gates 51989522638, 51989698755 and
//! 51989850200: no music/audio, no source assets or biome tables.
//! This slice is intentionally not a MobKind, save codec, flight
//! scheduler, shoulder transfer, model or default-world activation.
use crate::item::{self,Inventory,ItemId,ItemRegistry,ItemStack,HOTBAR_SLOTS,
    ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,
    ITEM_TORCHFLOWER_SEEDS,ITEM_PITCHER_POD,ITEM_COOKIE};

pub const MAX_HEALTH:f32=6.;
pub const MOVEMENT_ATTRIBUTE:f64=0.20000000298023224;
pub const FLYING_ATTRIBUTE:f64=0.4000000059604645;
pub const ATTACK_ATTRIBUTE:f64=3.;
pub const COOKIE_POISON_TICKS:u16=900;
pub const SHOULDER_DELAY:u16=100;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Variant{RedBlue=0,Blue=1,Green=2,YellowBlue=3,Gray=4}
impl Variant{
    pub fn decode(n:u8)->Option<Self>{Some(match n{0=>Self::RedBlue,1=>Self::Blue,2=>Self::Green,3=>Self::YellowBlue,4=>Self::Gray,_=>return None})}
    pub fn initial(mut bounded:impl FnMut(u32)->Option<u32>)->Option<Self>{
        let n=bounded(5)?;if n>=5{return None;}Self::decode(n as u8)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Habitat{Jungle,BambooJungle}
impl Habitat{
    // Factual scalar projection for the parrot outcome only. The shared
    // scheduler must retain the full other-species group RNG and cost rules.
    pub fn weights(self)->(u32,std::ops::Range<u32>){
        (match self{Self::Jungle=>91,Self::BambooJungle=>170},50..90)
    }
    pub fn selected(self,pick:u32)->bool{let(n,r)=self.weights();pick<n&&r.contains(&pick)}
    pub fn group_for_pick(self,pick:u32,mut bounded:impl FnMut(u32)->Option<u32>)->Option<u8>{
        if !self.selected(pick){return None;}let n=bounded(2)?;if n>=2{return None;}Some(1+n as u8)
    }
}
pub fn tame_food(id:ItemId)->bool{matches!(id,ITEM_SEEDS|ITEM_MELON_SEEDS|ITEM_PUMPKIN_SEEDS|ITEM_BEETROOT_SEEDS|ITEM_TORCHFLOWER_SEEDS|ITEM_PITCHER_POD)}
pub const fn can_breed()->bool{false}
pub const fn shoulder_delay_elapsed(ticks:u16)->bool{ticks>SHOULDER_DELAY}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Parrot{
    pub id:u64,pub variant:Variant,pub health:f32,pub tamed:bool,pub ordered_sit:bool,
    pub poison_ticks:u16,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct UseContext{
    pub creative:bool,
    /// The App must verify single-player owner identity before forwarding.
    pub owned_by_actor:bool,
    pub grounded:bool,
    /// Actual engine invulnerability flag; the resulting damage request
    /// must still be handled by the real damage admission.
    pub invulnerable:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum UseResult{
    TameAttempt{success:bool,debited:bool},
    Cookie{poison_ticks:u16,request_lethal_damage:bool,debited:bool},
    Sit{ordered:bool},
    Pass,
    Refused,
}
impl Parrot{
    pub fn new(id:u64,variant:Variant)->Option<Self>{
        (id!=0).then_some(Self{id,variant,health:MAX_HEALTH,tamed:false,ordered_sit:false,poison_ticks:0})
    }
    fn valid(self)->bool{
        self.id!=0&&self.health.is_finite()&&(0.0..=MAX_HEALTH).contains(&self.health)&&self.poison_ticks<=COOKIE_POISON_TICKS
        &&(!self.ordered_sit||self.tamed)
    }
    /// Mutate the real selected-slot inventory and this selected record
    /// together. A malformed stack/draw never causes a debit. No duplicate
    /// item or artificial mob effect event. The future App must apply the
    /// returned lethal damage request through ordinary combat.
    pub fn interact(&mut self,inv:&mut Inventory,items:&ItemRegistry,ctx:UseContext,mut bounded:impl FnMut(u32)->Option<u32>)->UseResult{
        if !self.valid()||self.health==0.||inv.selected>=HOTBAR_SLOTS{return UseResult::Refused;}
        let selected=inv.selected;let held=inv.slots[selected];
        if held.is_some_and(|x|!item::persistable_stack(x,items)){return UseResult::Refused;}
        let debit=|inv:&mut Inventory,x:ItemStack|{
            if ctx.creative{return false;}
            inv.slots[selected]=if x.count==1{None}else{Some(ItemStack{count:x.count-1,..x})};true
        };
        if let Some(x)=held{
            if !self.tamed&&tame_food(x.item){
                let Some(draw)=bounded(10).filter(|n|*n<10)else{return UseResult::Refused;};
                let success=draw==0;
                let debited=debit(inv,x);
                if success{self.tamed=true;}
                return UseResult::TameAttempt{success,debited};
            }
            if x.item==ITEM_COOKIE{
                let debited=debit(inv,x);
                self.poison_ticks=COOKIE_POISON_TICKS;
                return UseResult::Cookie{poison_ticks:COOKIE_POISON_TICKS,request_lethal_damage:ctx.creative||!ctx.invulnerable,debited};
            }
        }
        if self.tamed&&ctx.owned_by_actor&&ctx.grounded{
            self.ordered_sit=!self.ordered_sit;
            return UseResult::Sit{ordered:self.ordered_sit};
        }
        UseResult::Pass
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn ctx()->UseContext{UseContext{creative:false,owned_by_actor:true,grounded:true,invulnerable:false}}
    #[test]
    fn parrot_exact_variant_weights_and_shoulder_facts(){
        let mut n=0;
        for i in 0..5{let v=Variant::initial(|b|{assert_eq!(b,5);Some(i)}).unwrap();assert_eq!(v as u32,i);}
        assert!(Variant::initial(|_|Some(5)).is_none());assert!(Variant::decode(255).is_none());
        for (habitat,total) in [(Habitat::Jungle,91),(Habitat::BambooJungle,170)]{
            assert_eq!(habitat.weights(),(total,50..90));
            for pick in 0..total{
                if (50..90).contains(&pick){
                    for d in 0..2{assert_eq!(habitat.group_for_pick(pick,|b|{assert_eq!(b,2);Some(d)}),Some(1+d as u8));n+=1;}
                }else{assert_eq!(habitat.group_for_pick(pick,|_|panic!("do not reroll another species")),None);}
            }
        }
        assert!(!can_breed());assert!(!shoulder_delay_elapsed(100));assert!(shoulder_delay_elapsed(101));
        assert_eq!(MAX_HEALTH,6.);assert_eq!(ATTACK_ATTRIBUTE,3.);
        println!("PARROT_WEIGHT_VARIANT_OK five=1 two_habitats=1 exact_group_cases={n} shoulder_gt100=1 no_breeding=1");
    }
    #[test]
    fn parrot_actual_held_tame_cookie_and_owner_sit_transactions(){
        let reg=ItemRegistry::new();let foods=[ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_TORCHFLOWER_SEEDS,ITEM_PITCHER_POD];
        for id in foods{
            assert!(reg.get(id).is_some(),"food must be registered");
            for d in 0..10{
                let mut p=Parrot::new(5,Variant::Gray).unwrap();let mut inv=Inventory::new();
                inv.set_selected(3);inv.slots[3]=Some(ItemStack::new(&reg,id,2));
                inv.slots[4]=Some(ItemStack::new(&reg,ITEM_COOKIE,1));
                let out=p.interact(&mut inv,&reg,ctx(),|b|{assert_eq!(b,10);Some(d)});
                assert_eq!(out,UseResult::TameAttempt{success:d==0,debited:true});
                assert_eq!(inv.slots[3].unwrap().count,1);assert_eq!(inv.slots[4].unwrap().count,1);
                assert_eq!(p.tamed,d==0);
            }
        }
        let mut p=Parrot::new(9,Variant::RedBlue).unwrap();let mut inv=Inventory::new();
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SEEDS,1));let before=inv.clone();let state=p;
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|Some(10)),UseResult::Refused);
        assert_eq!(inv,before);assert_eq!(p,state);
        assert_eq!(p.interact(&mut inv,&reg,UseContext{creative:true,..ctx()},|_|Some(0)),UseResult::TameAttempt{success:true,debited:false});
        assert_eq!(inv,before);assert!(p.tamed);
        // Seeds cannot breed a tamed parrot. Owner grounded only toggles sit.
        assert_eq!(p.interact(&mut inv,&reg,UseContext{owned_by_actor:false,..ctx()},|_|panic!("no tame draw")),UseResult::Pass);
        assert_eq!(p.interact(&mut inv,&reg,UseContext{grounded:false,..ctx()},|_|panic!("no tame draw")),UseResult::Pass);
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("no tame draw")),UseResult::Sit{ordered:true});
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("no tame draw")),UseResult::Sit{ordered:false});assert_eq!(inv,before);
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKIE,2));
        assert_eq!(p.interact(&mut inv,&reg,UseContext{invulnerable:true,..ctx()},|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:false,debited:true});assert_eq!(inv.slots[0].unwrap().count,1);
        assert_eq!(p.interact(&mut inv,&reg,ctx(),|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:true,debited:true});assert_eq!(inv.slots[0],None);
        inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKIE,1));
        assert_eq!(p.interact(&mut inv,&reg,UseContext{creative:true,invulnerable:true,..ctx()},|_|panic!("cookie has no tame draw")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:true,debited:false});assert_eq!(inv.slots[0].unwrap().count,1);
        assert_eq!(p.poison_ticks,900);
        println!("PARROT_HELD_CORE_OK six_foods=1 draws60=1 exact_debit=1 invalid_atomic=1 creative_unchanged=1 owner_sit=1 cookie900=1 lethal_request_only=1 no_runtime_activation=1");
    }
}

// Actual resident source spawn-site slice. Source facts (51995013181):
// ON_GROUND, MOTION_BLOCKING, brightness >8, factual block tag. This
// adapter admits only mapped Jungle, open air and represented tag blocks
// with full support; bamboo jungle and full placement parity are separate.
#[cfg(feature="qa-parrot-spawn-site")]
pub(crate) mod spawn_site{
    use super::{Habitat,Variant};
    use crate::{block::{self,BlockId},chunk::WORLD_HEIGHT,math::{IVec3,Vec3},world::World,mobs::{Mob,MobKind},vehicle,dimension::Dimension,biome::{self,Biome}};
    pub fn tagged_support(id:BlockId)->bool{
        use crate::block::*;
        matches!(id,AIR|GRASS|LOG|OAK_LOG_X|OAK_LOG_Z|STRIPPED_OAK_X|STRIPPED_OAK_Y|STRIPPED_OAK_Z|
            LEAVES|SPRUCE_LOG|SPRUCE_LEAVES|JUNGLE_LOG|JUNGLE_LEAVES|ACACIA_LOG|ACACIA_LEAVES|
            DARK_OAK_LOG|DARK_OAK_LEAVES|CRIMSON_STEM)
            ||id==crate::betula::LOG||id==crate::betula::LEAVES
    }
    fn motion_top(w:&World,at:IVec3)->Option<i32>{
        if !w.is_resident(at){return None;}
        (0..WORLD_HEIGHT).rev().find(|&y|{
            let id=w.get_block(IVec3::new(at.x,y,at.z));
            w.registry.get(id).solid||block::fluid_info(id).is_some()
        })
    }
    pub fn site(w:&World,at:IVec3,sky_darken:u8,mut active:impl FnMut(IVec3)->bool)->Option<Vec3>{
        if w.dimension!=Dimension::Overworld||sky_darken>15||at.y<=0||at.y>=WORLD_HEIGHT-1
            ||biome::biome_at(w.seed,at.x,at.z)!=Biome::Jungle{return None;}
        let below=at+IVec3::new(0,-1,0);
        if !w.is_resident(at)||!w.is_resident(below)||!active(at)||!active(below){return None;}
        let id=w.get_block(below);
        // The tag alone includes air. The source placement is ON_GROUND,
        // so an air tag cannot substitute for actual supporting geometry.
        if !tagged_support(id)||!w.is_solid(below)||w.get_block(at)!=block::AIR{return None;}
        if motion_top(w,at)?!=at.y-1{return None;}
        let(sky,block)=w.get_light(at);let raw=sky.saturating_sub(sky_darken).max(block);
        if raw<=8{return None;}
        let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
        if vehicle::blocked(w,vehicle::body(pos,0.25,0.9),true){return None;}
        Some(pos)
    }
    pub fn admit(w:&World,at:IVec3,sky_darken:u8,id:u64,pick:u32,remaining:u32,active:impl FnMut(IVec3)->bool,
        mobs:&mut Vec<Mob>,mut bounded:impl FnMut(u32)->Option<u32>)->Option<Variant>{
        // The shared scheduler supplies the one already chosen weighted
        // outcome and a real remaining creature-cap receipt. No reroll,
        // no standalone claim of a global cap or group scheduler.
        if remaining==0||!Habitat::Jungle.selected(pick)||mobs.iter().any(|m|m.id==id){return None;}
        let pos=site(w,at,sky_darken,active)?;
        let body=vehicle::body(pos,0.25,0.9);
        if mobs.iter().any(|m|m.health>0.&&body.intersects(m.aabb())){return None;}
        let parrot=Mob::new_selected_parrot(pos,id,|n|bounded(n))?;
        let v=parrot.parrot_variant;mobs.push(parrot);Some(v)
    }
}
#[cfg(all(test,feature="qa-parrot-spawn-site"))]
#[test]
fn parrot_actual_jungle_spawn_source_placement_and_refusal(){
    use crate::{world::World,math::IVec3,chunk::ChunkPos,block::{self,AIR,GRASS,DIRT,JUNGLE_LOG,JUNGLE_LEAVES,TALL_GRASS},biome::{self,Biome}};
    let seed=73;
    let (x,z)=(-64..=64).flat_map(|z|(-64..=64).map(move|x|(x*32,z*32)))
        .find(|&(x,z)|biome::biome_at(seed,x,z)==Biome::Jungle).expect("actual generated Jungle");
    let mut w=World::new(seed);let cp=ChunkPos::from_world(x,z);w.generate_area(cp,1);
    let at=IVec3::new(x,220,z);let below=at+IVec3::new(0,-1,0);
    for y in 220..crate::chunk::WORLD_HEIGHT{w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    let mut checked=0;
    for b in [GRASS,JUNGLE_LOG,JUNGLE_LEAVES]{
        w.set_block_quiet(below,b);w.relight_chunk(cp);
        let pos=spawn_site::site(&w,at,0,|_|true).expect("valid mapped ground");
        assert_eq!(pos.block_pos(),at);checked+=1;
    }
    w.set_block_quiet(below,GRASS);w.relight_chunk(cp);
    assert_eq!(w.get_light(at).0,15);
    assert!(spawn_site::site(&w,at,6,|_|true).is_some());
    assert!(spawn_site::site(&w,at,7,|_|true).is_none());
    let mut mobs=Vec::new();let mut calls=0;
    assert!(spawn_site::admit(&w,at,0,915001,50,0,|_|true,&mut mobs,|_|panic!("cap")).is_none());
    assert!(spawn_site::admit(&w,at,0,915001,49,1,|_|true,&mut mobs,|_|panic!("other species")).is_none());
    assert_eq!(spawn_site::admit(&w,at,0,915001,50,1,|_|true,&mut mobs,|n|{calls+=1;assert_eq!(n,5);Some(4)}),Some(Variant::Gray));
    assert_eq!(calls,1);assert_eq!(mobs.len(),1);
    assert!(spawn_site::admit(&w,at,0,915003,50,1,|_|true,&mut mobs,|_|panic!("body collision")).is_none());
    let chunks=w.chunk_count();
    for b in [AIR,DIRT]{w.set_block_quiet(below,b);w.relight_chunk(cp);assert!(spawn_site::site(&w,at,0,|_|true).is_none());}
    w.set_block_quiet(below,GRASS);w.relight_chunk(cp);
    assert!(spawn_site::site(&w,at,0,|_|false).is_none());
    w.set_block_quiet(at,TALL_GRASS);assert!(spawn_site::site(&w,at,0,|_|true).is_none()); // explicit open-air subset
    assert_eq!(w.chunk_count(),chunks);assert!(!spawn_site::tagged_support(block::CRIMSON_LEAVES));
    println!("PARROT_SPAWN_SITE_OK actual_jungle=1 support_states={checked} brightness9_8=1 cap_no_draw=1 weighted_no_reroll=1 native_body=1 collision=1 air_tag_not_ground=1 no_load=1");
}
