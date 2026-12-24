//! Isolated Java 1.21.1 composter state solver.
//! No normal registration, save format, world scheduling or automatic
//! hopper integration/extraction. State levels are semantic, not BlockIds.
//!
//! Primary evidence: NeoForge 1.21.1 ComposterBlock.java.patch retains
//! vanilla's entry bound, first-item fast path, float-to-double random
//! comparison, and 20-tick scheduled update. The documented vanilla
//! data-map replacement supplies original chances. See TESTE-COMPOSTEIRA.md.
use crate::{block::COMPOSTER,item::*};
use crate::math::IVec3;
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
    // Explicit additional G31 identities from the 1.21.1 generated data map.
    (crate::betula::ITEM_LEAVES,0.3),(crate::betula::ITEM_SAPLING,0.3),
    (ITEM_MOSS_CARPET,0.3),(ITEM_HANGING_ROOTS,0.3),(ITEM_AZALEA_LEAVES,0.3),
    (ITEM_SMALL_DRIPLEAF,0.3),(ITEM_TORCHFLOWER_SEEDS,0.3),(ITEM_PITCHER_POD,0.3),(ITEM_SEAGRASS,0.3),
    (ITEM_FLOWERING_AZALEA_LEAVES,0.5),
    (ITEM_MOSS_BLOCK,0.65),(ITEM_AZALEA,0.65),(ITEM_BIG_DRIPLEAF,0.65),(ITEM_SPORE_BLOSSOM,0.65),
    (ITEM_FLOWERING_AZALEA,0.85),(ITEM_TORCHFLOWER,0.85),(ITEM_PITCHER_PLANT,0.85),
];

/// Admission predicate for an already selected vanilla InputContainer.
/// Does not choose container by block level, nor transfer from a hopper.
pub fn input_face_eligible(face:IVec3, already_changed:bool,item:ItemId)->bool {
    !already_changed && face==IVec3::new(0,1,0) && chance(item).is_some()
}
pub fn chance(item:ItemId)->Option<f32>{
    CHANCES.iter().find_map(|&(id,p)|(id==item).then_some(p))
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
    /// Inclusion and RNG are separate. First valid item advances without
    /// drawing RNG. Subsequent chances use the Java float promoted to
    /// double and strict less-than. The caller owns item consumption.
    pub fn attempt(&mut self,item:ItemId,roll:impl FnOnce()->f64)->Attempt{
        if self.level>=7{return Attempt::Refused;}
        let Some(p)=chance(item)else{return Attempt::Refused;};
        let raised=if self.level==0{true}else{
            let value=roll();if !(0.0..1.0).contains(&value) {return Attempt::Refused;}
            value<f64::from(p)
        };
        if raised{
            self.level+=1;
            if self.level==7{self.remaining=WAIT_TICKS;}
        }
        Attempt::Accepted{raised}
    }
    /// Verified entity insertion (not player use or a hopper scheduler).
    /// Existing resident block only; a valid item is spent regardless of
    /// whether the level increases. Refusal must leave both objects intact.
    pub fn insert_item(
        &mut self, world: &crate::world::World, at: IVec3,
        slot: &mut Option<ItemStack>, registry: &ItemRegistry,
        roll: impl FnOnce() -> f64,
    ) -> Attempt {
        if !world.is_resident(at) || world.get_block(at) != COMPOSTER { return Attempt::Refused; }
        let Some(stack) = *slot else { return Attempt::Refused; };
        if !persistable_stack(stack,registry) { return Attempt::Refused; }
        let result = self.attempt(stack.item,roll);
        if matches!(result,Attempt::Accepted{..}) {
            *slot = if stack.count == 1 { None }
                else { Some(ItemStack{count:stack.count-1,..stack}) };
        }
        result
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
    fn composter_java_input_container_face_only() {
        for face in [IVec3::new(0,1,0),IVec3::new(0,-1,0),IVec3::new(1,0,0),
                     IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)] {
            for &(item,_) in CHANCES {
                assert_eq!(input_face_eligible(face,false,item),face==IVec3::new(0,1,0));
                assert!(!input_face_eligible(face,true,item));
            }
            assert!(!input_face_eligible(face,false,ITEM_STONE));
        }
        println!("COMPOSTER_INPUT_FACE_OK faces=6 items=52 changed_refused=312 actual_hopper=0");
    }
    #[test]
    fn composter_java_existing_registry_and_rejected_random() {
        let registry = ItemRegistry::new();
        assert_eq!(COMPOSTER.0,180);
        assert_eq!(ITEM_COMPOSTER.0,424);
        assert_eq!(registry.get(ITEM_COMPOSTER).unwrap().places,Some(COMPOSTER));
        let recipes=crate::crafting::recipes();
        let recipe=recipes.iter().find(|r|r.output==ITEM_COMPOSTER).unwrap();
        let slab=Some(ITEM_WOOD_SLAB);
        assert_eq!((recipe.width,recipe.height,recipe.output_count),(3,3,1));
        assert_eq!(recipe.pattern,[slab,None,slab,slab,None,slab,slab,slab,slab]);
        let mut world=crate::world::World::new(17);
        let at=IVec3::new(1,8,1);
        world.set_block_quiet(at,COMPOSTER);
        let baseline=State::checked(1,0).unwrap();
        let named=ItemStack{name:ItemName::new("QA"),..ItemStack::new(&registry,ITEM_SEEDS,3)};
        for invalid in [f64::NAN,f64::INFINITY,f64::NEG_INFINITY,-1.0,1.0] {
            let mut state=baseline;
            let mut slot=Some(named);
            assert_eq!(state.insert_item(&world,at,&mut slot,&registry,||invalid),Attempt::Refused);
            assert_eq!(state,baseline);
            assert_eq!(slot,Some(named));
        }
        println!("COMPOSTER_G31_COMPAT_OK block=180 item=424 recipe=7 invalid_rolls=5 new_ids=0");
    }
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
        assert_eq!(counts,[21,4,18,7,2]);
        for id in [ITEM_STONE,ITEM_POISONOUS_POTATO,ITEM_DEAD_BUSH,ITEM_RAW_PORK,ITEM_COD,ITEM_BONE_MEAL,ITEM_TALL_GRASS]{
            let mut s=State::default();assert_eq!(s.attempt(id,||panic!("rejected item drew RNG")),Attempt::Refused);assert_eq!(s.level(),0);
        }
        println!("COMPOSTER_CORE_RATES_OK items={} groups=21/4/18/7/2 first_no_rng=52 boundaries={boundaries} refused=7",CHANCES.len());
    }
    #[test]
    fn composter_java_twenty_ticks_semantic_only(){
        let registry=crate::block::BlockRegistry::new();
        assert_ne!(registry.get(COMPOSTER),registry.get(crate::block::AIR));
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
        assert!(s.tick());assert_eq!((s.level(),s.pending_ticks()),(8,0));
        assert_eq!(s.attempt(ITEM_CAKE,||panic!("ready drew RNG")),Attempt::Refused);
        for _ in 0..100{assert!(!s.tick());}
        println!("COMPOSTER_CORE_TICKS_OK levels=9 new_ids=0 wait=20 no_early=19 single_ready=1 checked=220 ordinary_registry_unchanged=1");
    }
    #[test]
    fn composter_java_insert_spends_each_accepted_attempt(){
        let registry=ItemRegistry::new();
        let mut world=crate::world::World::new(17);
        let at=IVec3::new(1,8,1);
        world.set_block_quiet(at,COMPOSTER);
        let chunk_count=world.chunk_count();
        let mut state=State::default();
        let named=ItemStack{name:ItemName::new("Sementes QA"),..ItemStack::new(&registry,ITEM_SEEDS,3)};
        let mut inventory=Inventory::new();
        inventory.slots[4]=Some(named);
        inventory.slots[1]=Some(ItemStack::new(&registry,ITEM_STONE,10));
        inventory.set_selected(1);
        let control=inventory.slots[1];
        let slot=&mut inventory.slots[4];
        assert_eq!(state.insert_item(&world,at,slot,&registry,||panic!("first draw")),Attempt::Accepted{raised:true});
        assert_eq!(*slot,Some(ItemStack{count:2,..named}));
        assert_eq!(state.insert_item(&world,at,slot,&registry,||0.99),Attempt::Accepted{raised:false});
        assert_eq!(*slot,Some(ItemStack{count:1,..named}));
        assert_eq!(state.insert_item(&world,at,slot,&registry,||0.0),Attempt::Accepted{raised:true});
        assert_eq!(*slot,None);assert_eq!(state.level(),2);
        for expected in 3..=7{
            let mut food=Some(ItemStack::new(&registry,ITEM_CAKE,1));
            assert_eq!(state.insert_item(&world,at,&mut food,&registry,||0.99),Attempt::Accepted{raised:true});
            assert_eq!(food,None);assert_eq!(state.level(),expected);
        }
        let mut remaining=Some(named);
        for _ in 0..20 {
            assert_eq!(state.insert_item(&world,at,&mut remaining,&registry,||panic!("maturation draw")),Attempt::Refused);
            assert_eq!(remaining,Some(named));
            state.tick();
        }
        assert_eq!(state.level(),8);
        assert_eq!(state.insert_item(&world,at,&mut remaining,&registry,||panic!("ready draw")),Attempt::Refused);
        assert_eq!(remaining,Some(named));
        assert_eq!(inventory.slots[1],control);assert_eq!(inventory.selected,1);
        assert_eq!(world.get_block(at),COMPOSTER);assert_eq!(world.chunk_count(),chunk_count);
        println!("COMPOSTER_INSERT_OK spent=8 success=7 failed_roll=1 ticks=20 ready_refused=1 named_remainder=1 other_slot_unchanged=1 native_ids=0");
    }

    #[test]
    fn composter_java_insert_refuses_invalid_without_mutation(){
        let registry=ItemRegistry::new();
        let mut world=crate::world::World::new(17);
        let at=IVec3::new(1,8,1);
        world.set_block_quiet(at,COMPOSTER);
        let initial=world.chunk_count();
        let mut state=State::default();
        let valid=ItemStack::new(&registry,ITEM_SEEDS,3);
        for (p,original) in [
            (at,None),(at,Some(ItemStack{count:0,..valid})),
            (at,Some(ItemStack{count:65,..valid})),
            (at,Some(ItemStack::new(&registry,ITEM_STONE,1))),
            (at,Some(ItemStack{durability:Some(1),..valid})),
            (at+IVec3::new(0,1,0),Some(valid)),(IVec3::new(10000,8,10000),Some(valid))
        ]{
            let mut slot=original;
            assert_eq!(state.insert_item(&world,p,&mut slot,&registry,||panic!("rejected draw")),Attempt::Refused);
            assert_eq!(slot,original);assert_eq!(state,State::default());
        }
        assert_eq!(world.chunk_count(),initial);
        world.set_block_quiet(at,crate::block::AIR);
        let mut slot=Some(valid);
        assert_eq!(state.insert_item(&world,at,&mut slot,&registry,||panic!("removed draw")),Attempt::Refused);
        assert_eq!(slot,Some(valid));assert_eq!(state,State::default());
        println!("COMPOSTER_INSERT_REFUSED invalid=8 draws=0 spent=0 extra_chunks=0");
    }
}
