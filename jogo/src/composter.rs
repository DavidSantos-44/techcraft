//! Isolated Java 1.21.1 composter state solver.
//! No normal registration, save format, world scheduling or automatic
//! insertion/extraction. The reserved block IDs are not yet placed.
//!
//! Primary evidence: NeoForge 1.21.1 ComposterBlock.java.patch retains
//! vanilla's entry bound, first-item fast path, float-to-double random
//! comparison, and 20-tick scheduled update. The documented vanilla
//! data-map replacement supplies original chances. See TESTE-COMPOSTEIRA.md.
use crate::{block::{BlockId,COMPOSTER},item::*};

pub const FIRST_FILLED_ID:u16=982;
pub const LAST_FILLED_ID:u16=989;
pub const WAIT_TICKS:u8=20;

// Explicit item identity only. Ambiguous visual aliases are not admitted.
pub const CHANCES:&[(ItemId,f32)]=&[
    (ITEM_LEAVES,0.3),(ITEM_SPRUCE_LEAVES,0.3),(ITEM_JUNGLE_LEAVES,0.3),
    (ITEM_ACACIA_LEAVES,0.3),(ITEM_DARK_OAK_LEAVES,0.3),
    (ITEM_SAPLING,0.3),(ITEM_SEEDS,0.3),(ITEM_BEETROOT_SEEDS,0.3),
    (ITEM_MELON_SEEDS,0.3),(ITEM_PUMPKIN_SEEDS,0.3),
    (ITEM_SWEET_BERRIES,0.3),(ITEM_GLOW_BERRIES,0.3),
    (ITEM_CACTUS,0.5),(ITEM_SUGAR_CANE,0.5),(ITEM_MELON_SLICE,0.5),
    (ITEM_WHEAT,0.65),(ITEM_APPLE,0.65),(ITEM_BEETROOT,0.65),
    (ITEM_CARROT,0.65),(ITEM_POTATO,0.65),(ITEM_PUMPKIN,0.65),
    (ITEM_CARVED_PUMPKIN,0.65),(ITEM_MELON_BLOCK,0.65),
    (ITEM_BROWN_MUSHROOM,0.65),(ITEM_RED_MUSHROOM,0.65),(ITEM_FLOWER,0.65),
    (ITEM_INFERNAL_FUNGUS,0.65),
    (ITEM_NETHER_WART,0.65),(crate::dye_palette::COCOA_BEANS_ITEM,0.65),
    (ITEM_BREAD,0.85),(ITEM_BAKED_POTATO,0.85),(ITEM_COOKIE,0.85),(ITEM_CRIMSON_LEAVES,0.85),
    (ITEM_CAKE,1.0),(ITEM_PUMPKIN_PIE,1.0),
];

pub fn chance(item:ItemId)->Option<f32>{
    CHANCES.iter().find_map(|&(id,p)|(id==item).then_some(p))
}
pub fn block_for_level(level:u8)->Option<BlockId>{
    match level{0=>Some(COMPOSTER),1..=8=>Some(BlockId(FIRST_FILLED_ID+u16::from(level)-1)),_=>None}
}
pub fn level_of(id:BlockId)->Option<u8>{
    match id.0{v if v==COMPOSTER.0=>Some(0),FIRST_FILLED_ID..=LAST_FILLED_ID=>Some((id.0-FIRST_FILLED_ID+1)as u8),_=>None}
}

/// Internal solver state, not a save record. The state 7 owns a single
/// maturation countdown; any other state owns no pending tick.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{level:u8,remaining:u8}
impl Default for State{fn default()->Self{Self{level:0,remaining:0}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Attempt{Refused,Accepted{raised:bool}}
impl State{
    pub fn checked(level:u8,remaining:u8)->Option<Self>{
        if level>8||if level==7{!(1..=WAIT_TICKS).contains(&remaining)}else{remaining!=0}{return None;}
        Some(Self{level,remaining})
    }
    pub fn level(self)->u8{self.level}
    pub fn pending_ticks(self)->u8{self.remaining}
    pub fn block(self)->BlockId{block_for_level(self.level).expect("validated state")}
    /// Inclusion and RNG are separate. First valid item advances without
    /// drawing RNG. Subsequent chances use the Java float promoted to
    /// double and strict less-than. The caller owns item consumption.
    pub fn attempt(&mut self,item:ItemId,roll:impl FnOnce()->f64)->Attempt{
        if self.level>=7{return Attempt::Refused;}
        let Some(p)=chance(item)else{return Attempt::Refused;};
        let raised=if self.level==0{true}else{
            let value=roll();assert!((0.0..1.0).contains(&value),"invalid unit random sample");
            value<f64::from(p)
        };
        if raised{
            self.level+=1;
            if self.level==7{self.remaining=WAIT_TICKS;}
        }
        Attempt::Accepted{raised}
    }
    /// Explicit one-game-tick step, no wall-clock catch up or unloaded
    /// chunk assumptions. Only the caller may decide when to schedule it.
    pub fn tick(&mut self)->bool{
        if self.level!=7{return false;}
        self.remaining-=1;
        if self.remaining!=0{return false;}
        self.level=8;true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn composter_java_chances_and_first_item_short_circuit(){
        let items=ItemRegistry::new();let mut ids=std::collections::HashSet::new();
        let mut counts=[0;5];
        let mut boundaries=0;
        for &(id,p) in CHANCES{
            assert!(ids.insert(id));assert!(items.get(id).is_some(),"missing item {:?}",id);
            let bucket=match (p*100.).round()as i32{30=>0,50=>1,65=>2,85=>3,100=>4,_=>panic!()};
            counts[bucket]+=1;
            let mut empty=State::default();
            assert_eq!(empty.attempt(id,||panic!("first item drew RNG")),Attempt::Accepted{raised:true});
            assert_eq!(empty.level(),1);
            let threshold=f64::from(p);
            let below=f64::from_bits(threshold.to_bits()-1);
            let mut s=State::checked(1,0).unwrap();
            assert_eq!(s.attempt(id,||below),Attempt::Accepted{raised:true});assert_eq!(s.level(),2);boundaries+=1;
            if threshold<1.0{
                let mut s=State::checked(1,0).unwrap();
                assert_eq!(s.attempt(id,||threshold),Attempt::Accepted{raised:false});assert_eq!(s.level(),1);boundaries+=1;
            }
        }
        assert_eq!(counts,[12,3,14,4,2]);
        for id in [ITEM_STONE,ITEM_POISONOUS_POTATO,ITEM_DEAD_BUSH,ITEM_RAW_PORK,ITEM_COD,ITEM_BONE_MEAL,ITEM_TALL_GRASS]{
            let mut s=State::default();assert_eq!(s.attempt(id,||panic!("rejected item drew RNG")),Attempt::Refused);assert_eq!(s.level(),0);
        }
        println!("COMPOSTER_CORE_RATES_OK items={} groups=12/3/14/4/2 first_no_rng=35 boundaries={boundaries} refused=7",CHANCES.len());
    }
    #[test]
    fn composter_java_twenty_ticks_and_reserved_ids(){
        let registry=crate::block::BlockRegistry::new();
        for level in 0..=8{
            let block=block_for_level(level).unwrap();assert_eq!(level_of(block),Some(level));
            // No registry/serialization activation: IDs remain reserved,
            // while the original empty composter remains untouched.
            if level>0{assert_eq!(registry.get(block),registry.get(crate::block::AIR));}
        }
        assert!(block_for_level(9).is_none());
        for level in 0..=9{for remaining in 0..=21{
            let valid=level<=8&&if level==7{(1..=20).contains(&remaining)}else{remaining==0};
            assert_eq!(State::checked(level,remaining).is_some(),valid);
        }}
        let mut s=State::default();
        for expected in 1..=7{
            assert_eq!(s.attempt(ITEM_CAKE,||0.99999),Attempt::Accepted{raised:true});assert_eq!(s.level(),expected);
        }
        assert_eq!(s.pending_ticks(),20);
        for remaining in (1..20).rev(){
            assert_eq!(s.attempt(ITEM_CAKE,||panic!("maturation drew RNG")),Attempt::Refused);
            assert!(!s.tick());assert_eq!(s.pending_ticks(),remaining);assert_eq!(s.level(),7);
        }
        assert!(s.tick());assert_eq!((s.level(),s.pending_ticks(),s.block()),(8,0,BlockId(989)));
        assert_eq!(s.attempt(ITEM_CAKE,||panic!("ready drew RNG")),Attempt::Refused);
        for _ in 0..100{assert!(!s.tick());}
        println!("COMPOSTER_CORE_TICKS_OK levels=9 reserved=8 wait=20 no_early=19 single_ready=1 checked=220 ordinary_registry_unchanged=1");
    }
}

/// V114 is a test-only native codec proof; even a non-test application
/// compiled with the core feature has no permission to use reserved IDs.
pub(crate) fn native_qa_enabled()->bool{cfg!(test)}

#[cfg(test)]
pub(crate) fn store_qa(world:&mut crate::world::World,pos:crate::math::IVec3,state:State){
    assert!(native_qa_enabled()&&(0..crate::chunk::WORLD_HEIGHT).contains(&pos.y));
    world.set_block_quiet(pos,state.block());
    if state.level()==7{world.qa_composters_pending.insert(pos,state.pending_ticks());}
    else{world.qa_composters_pending.remove(&pos);}
}
#[cfg(test)]
pub(crate) fn load_qa(world:&crate::world::World,pos:crate::math::IVec3)->Option<State>{
    State::checked(level_of(world.get_block(pos))?,world.qa_composters_pending.get(&pos).copied().unwrap_or(0))
}
