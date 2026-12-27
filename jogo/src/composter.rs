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
    // NeoForge 1.21.1 generated vanilla data-map: hay_block 0.85f.
    #[cfg(feature="qa-hay-interactions")] (crate::hay_native::ITEM,0.85),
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
/// Native player use result. Feedback is a descriptive event contract,
/// not an actual sound, particle, statistic or App dispatch.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlayerUse {Refused,PassToDefault,Success{debit:bool,raised:Option<bool>,item_used_stat:bool,level_event_1500:Option<u8>}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct HopperInput {changed:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct HopperOutput {changed:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ContainerKind {Input,Empty,Output}
fn existing_composter(world:&crate::world::World,at:IVec3)->bool{world.is_resident(at)&&world.get_block(at)==COMPOSTER}
impl State {
    pub fn comparator_signal(self)->u8{self.level}
    pub fn container(self)->ContainerKind{match self.level{0..=6=>ContainerKind::Input,7=>ContainerKind::Empty,_=>ContainerKind::Output}}
    /// Java 1.21.1 interaction with a held item. Creative is the infinite
    /// materials branch. A valid item at level 7 claims the interaction
    /// but does not draw RNG, spend an item, or emit insertion feedback.
    /// Level 8 and noncompostable items delegate to default block use.
    pub fn player_use_item(&mut self,world:&crate::world::World,at:IVec3,slot:&mut Option<ItemStack>,registry:&ItemRegistry,client:bool,creative:bool,roll:impl FnOnce()->f64)->PlayerUse{
        if !existing_composter(world,at){return PlayerUse::Refused;}
        let Some(stack)=*slot else{return PlayerUse::PassToDefault;};
        if !persistable_stack(stack,registry){return PlayerUse::Refused;}
        if self.level==8||chance(stack.item).is_none(){return PlayerUse::PassToDefault;}
        if client||self.level==7{return PlayerUse::Success{debit:false,raised:None,item_used_stat:false,level_event_1500:None};}
        let Attempt::Accepted{raised}=self.attempt(stack.item,roll) else{return PlayerUse::Refused;};
        if !creative{*slot=if stack.count==1{None}else{Some(ItemStack{count:stack.count-1,..stack})};}
        PlayerUse::Success{debit:!creative,raised:Some(raised),item_used_stat:true,level_event_1500:Some(u8::from(raised))}
    }
}
/// Java draw order is offset X/Y/Z (nextFloat), then velocity X/Z
/// (nextDouble). A caller-provided sample deliberately does not claim
/// that TechCraft has reproduced the Java RNG sequence.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct ExtractRolls{pub offset:[f32;3],pub motion:[f64;2]}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum ManualExtract {Refused,Pass,Success{spawned:bool,block_change:bool,empty_sound:bool}}
impl State {
    /// Native drop transaction from a ready composter. Java emits the
    /// empty BLOCK_CHANGE and COMPOSTER_EMPTY sound (volume/pitch 1),
    /// server spawns one bone meal; client doesn't draw/spawn. The native
    /// drop's speed is blocks/second, Java specifies blocks/tick.
    /// This is an adapter, not an audio/comparator/App integration.
    pub fn player_use_empty(&mut self,world:&crate::world::World,at:IVec3,registry:&ItemRegistry,drops:&mut Vec<crate::drops::DroppedItem>,client:bool,roll:impl FnOnce()->ExtractRolls)->ManualExtract{
        use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive,ground_state_valid},math::Vec3};
        if !existing_composter(world,at){return ManualExtract::Refused;}
        if self.level!=8{return ManualExtract::Pass;}
        if client{*self=State::default();return ManualExtract::Success{spawned:false,block_change:true,empty_sound:true};}
        // QA native capacity and malformed drop protection (Java itself
        // is not constrained to this explicit TechCraft archive limit).
        if drops.len()>=DROP_ARCHIVE_LIMIT||validate_archive(drops,registry).is_err(){return ManualExtract::Refused;}
        let stack=ItemStack::new(registry,ITEM_BONE_MEAL,1);
        if !persistable_stack(stack,registry){return ManualExtract::Refused;}
        let r=roll();if r.offset.iter().any(|v|!(0.0..1.0).contains(v))||r.motion.iter().any(|v|!(0.0..1.0).contains(v)){return ManualExtract::Refused;}
        // Offset arithmetic is exactly Java float until promoted to
        // double for world coordinates. Native entity Vec3 stores f32.
        let offset=|v:f32|f64::from((v-0.5f32)*0.7f32);
        let pos=Vec3::new((f64::from(at.x)+0.5+offset(r.offset[0]))as f32,(f64::from(at.y)+1.01+offset(r.offset[1]))as f32,(f64::from(at.z)+0.5+offset(r.offset[2]))as f32);
        let vel=Vec3::new(((r.motion[0]*0.2-0.1)*20.)as f32,4.,((r.motion[1]*0.2-0.1)*20.)as f32);
        let drop=DroppedItem::new(stack,pos,vel); // default pickup delay 10 ticks = 0.5s
        if !ground_state_valid(drop.pos,drop.vel,drop.age,drop.pickup_delay)||drop.pickup_delay!=0.5{return ManualExtract::Refused;}
        drops.push(drop);*self=State::default();ManualExtract::Success{spawned:true,block_change:true,empty_sound:true}
    }
}

impl HopperInput {
    /// One already-selected Java input container view. This is not an
    /// automatic hopper tick/transfer scheduler; caller supplies source.
    pub fn transfer(&mut self,state:&mut State,world:&crate::world::World,at:IVec3,face:IVec3,source:&mut Option<ItemStack>,registry:&ItemRegistry,roll:impl FnOnce()->f64)->Attempt{
        if self.changed||state.container()!=ContainerKind::Input||!source.is_some_and(|s|input_face_eligible(face,false,s.item)){return Attempt::Refused;}
        let result=state.insert_item(world,at,source,registry,roll);
        if matches!(result,Attempt::Accepted{..}){self.changed=true;}
        result
    }
}
impl HopperOutput {
    /// Output slot 0 exposes exactly one bone meal from DOWN at level 8.
    /// Extraction resets state without manual-drop or manual sound.
    /// The destination is a real inventory slot, validated before reset.
    pub fn transfer(&mut self,state:&mut State,world:&crate::world::World,at:IVec3,face:IVec3,destination:&mut Option<ItemStack>,registry:&ItemRegistry)->bool{
        if self.changed||state.container()!=ContainerKind::Output||face!=IVec3::new(0,-1,0)||!existing_composter(world,at){return false;}
        let output=ItemStack::new(registry,ITEM_BONE_MEAL,1);
        if !persistable_stack(output,registry){return false;}
        let result=match *destination{
            None=>output,
            Some(s) if persistable_stack(s,registry)&&s.can_merge(&output,registry)&&s.count<registry.max_stack(s.item)=>ItemStack{count:s.count+1,..s},
            _=>return false,
        };
        *destination=Some(result);*state=State::default();self.changed=true;true
    }
}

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
        assert_eq!(counts,[21,4,18,7+usize::from(cfg!(feature="qa-hay-interactions")),2]);
        for id in [ITEM_STONE,ITEM_POISONOUS_POTATO,ITEM_DEAD_BUSH,ITEM_RAW_PORK,ITEM_COD,ITEM_BONE_MEAL,ITEM_TALL_GRASS]{
            let mut s=State::default();assert_eq!(s.attempt(id,||panic!("rejected item drew RNG")),Attempt::Refused);assert_eq!(s.level(),0);
        }
        println!("COMPOSTER_CORE_RATES_OK items={} groups=21/4/18/{}/2 first_no_rng={} boundaries={boundaries} refused=7",CHANCES.len(),counts[3],CHANCES.len());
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
    #[test]
    fn composter_java_player_interaction_at_all_levels(){
        let registry=ItemRegistry::new();let mut world=crate::world::World::new(17);let at=IVec3::new(1,8,1);world.set_block_quiet(at,COMPOSTER);
        let canonical=ItemStack::new(&registry,ITEM_SEEDS,3);
        for level in 0..=8{let base=State::checked(level,if level==7{20}else{0}).unwrap();assert_eq!(base.comparator_signal(),level);assert_eq!(base.container(),if level<7{ContainerKind::Input}else if level==7{ContainerKind::Empty}else{ContainerKind::Output});
            let mut s=base;let mut slot=Some(canonical);let result=s.player_use_item(&world,at,&mut slot,&registry,true,false,||panic!("client RNG"));
            assert_eq!(result,if level==8{PlayerUse::PassToDefault}else{PlayerUse::Success{debit:false,raised:None,item_used_stat:false,level_event_1500:None}});assert_eq!(s,base);assert_eq!(slot,Some(canonical));
            for creative in [false,true]{let mut s=base;let mut slot=Some(canonical);let result=s.player_use_item(&world,at,&mut slot,&registry,false,creative,||{assert!((1..=6).contains(&level));0.99});
                if level==8{assert_eq!(result,PlayerUse::PassToDefault);assert_eq!(s,base);assert_eq!(slot,Some(canonical));}
                else if level==7{assert_eq!(result,PlayerUse::Success{debit:false,raised:None,item_used_stat:false,level_event_1500:None});assert_eq!(s,base);assert_eq!(slot,Some(canonical));}
                else{let raised=level==0;assert_eq!(result,PlayerUse::Success{debit:!creative,raised:Some(raised),item_used_stat:true,level_event_1500:Some(u8::from(raised))});assert_eq!(s.level(),level+u8::from(raised));assert_eq!(slot.unwrap().count,if creative{3}else{2});}
            }
            let mut s=base;let mut stone=Some(ItemStack::new(&registry,ITEM_STONE,1));let before=stone;assert_eq!(s.player_use_item(&world,at,&mut stone,&registry,false,false,||panic!("noncompostable RNG")),PlayerUse::PassToDefault);assert_eq!(stone,before);assert_eq!(s,base);
        }
        let mut s=State::checked(6,0).unwrap();let mut cake=Some(ItemStack::new(&registry,ITEM_CAKE,1));assert_eq!(s.player_use_item(&world,at,&mut cake,&registry,false,false,||0.99999),PlayerUse::Success{debit:true,raised:Some(true),item_used_stat:true,level_event_1500:Some(1)});assert_eq!(cake,None);assert_eq!(s.pending_ticks(),20);
        let mut invalid=Some(ItemStack{count:0,..canonical});let before=s;assert_eq!(s.player_use_item(&world,at,&mut invalid,&registry,false,false,||panic!()),PlayerUse::Refused);assert_eq!(s,before);
        println!("COMPOSTER_PLAYER_USE_OK levels=9 client_no_effect=9 survival_creative=18 level7_no_debit=2 invalid_default=9 event_and_stat=1 mature20=1");
    }
    #[test]
    fn composter_java_hopper_views_one_slot_direction_and_reset(){
        let registry=ItemRegistry::new();let mut world=crate::world::World::new(17);let at=IVec3::new(1,8,1);world.set_block_quiet(at,COMPOSTER);
        let up=IVec3::new(0,1,0);let down=IVec3::new(0,-1,0);let side=IVec3::new(1,0,0);
        let mut s=State::checked(1,0).unwrap();let mut source=Some(ItemStack::new(&registry,ITEM_SEEDS,3));let mut input=HopperInput::default();
        assert_eq!(input.transfer(&mut s,&world,at,side,&mut source,&registry,||panic!()),Attempt::Refused);
        assert_eq!(input.transfer(&mut s,&world,at,up,&mut source,&registry,||0.99),Attempt::Accepted{raised:false});assert_eq!(source.unwrap().count,2);assert_eq!(s.level(),1);
        assert_eq!(input.transfer(&mut s,&world,at,up,&mut source,&registry,||panic!("one container mutation")),Attempt::Refused);assert_eq!(source.unwrap().count,2);
        let mut other=HopperInput::default();assert_eq!(other.transfer(&mut s,&world,at,up,&mut source,&registry,||0.),Attempt::Accepted{raised:true});assert_eq!(s.level(),2);assert_eq!(source.unwrap().count,1);
        let mut ready=State::checked(8,0).unwrap();let mut output=HopperOutput::default();let mut dest=Some(ItemStack::new(&registry,ITEM_BONE_MEAL,64));assert!(!output.transfer(&mut ready,&world,at,down,&mut dest,&registry));assert_eq!(ready.level(),8);assert_eq!(dest.unwrap().count,64);
        dest=Some(ItemStack::new(&registry,ITEM_STONE,1));assert!(!output.transfer(&mut ready,&world,at,down,&mut dest,&registry));assert_eq!(ready.level(),8);
        dest=Some(ItemStack::new(&registry,ITEM_BONE_MEAL,63));for face in [up,side]{assert!(!output.transfer(&mut ready,&world,at,face,&mut dest,&registry));assert_eq!(ready.level(),8);}
        assert!(output.transfer(&mut ready,&world,at,down,&mut dest,&registry));assert_eq!(ready.level(),0);assert_eq!(dest.unwrap().count,64);
        ready=State::checked(8,0).unwrap();dest=None;assert!(!output.transfer(&mut ready,&world,at,down,&mut dest,&registry));assert_eq!(dest,None);assert_eq!(ready.level(),8);
        let mut second=HopperOutput::default();assert!(second.transfer(&mut ready,&world,at,down,&mut dest,&registry));assert_eq!(dest.unwrap().item,ITEM_BONE_MEAL);assert_eq!(dest.unwrap().count,1);assert_eq!(ready.level(),0);
        println!("COMPOSTER_HOPPER_VIEW_OK top_attempts=2 spent=2 failed_roll_spent=1 one_mutation=2 down_output=2 full_refused=1 wrong_type_refused=1 side_refused=3 comparator_reset=1 no_scheduler=1");
    }

    #[test]
    fn composter_java_manual_ready_drop_native_and_no_duplication(){
        let registry=ItemRegistry::new();let mut world=crate::world::World::new(17);let at=IVec3::new(1,8,1);world.set_block_quiet(at,COMPOSTER);
        let mut drops=Vec::new();
        for level in 0..=7{let mut s=State::checked(level,if level==7{20}else{0}).unwrap();let before=s;assert_eq!(s.player_use_empty(&world,at,&registry,&mut drops,false,||panic!("not ready draw")),ManualExtract::Pass);assert_eq!(s,before);assert!(drops.is_empty());}
        let mut client=State::checked(8,0).unwrap();assert_eq!(client.player_use_empty(&world,at,&registry,&mut drops,true,||panic!("client draw")),ManualExtract::Success{spawned:false,block_change:true,empty_sound:true});assert_eq!(client.level(),0);assert!(drops.is_empty());
        let mut s=State::checked(8,0).unwrap();let before=s;
        for rolls in [ExtractRolls{offset:[f32::NAN,0.,0.],motion:[0.,0.]},ExtractRolls{offset:[0.,1.,0.],motion:[0.,0.]},ExtractRolls{offset:[0.,0.,0.],motion:[0.,1.]},ExtractRolls{offset:[0.,0.,0.],motion:[f64::NAN,0.]}]{assert_eq!(s.player_use_empty(&world,at,&registry,&mut drops,false,||rolls),ManualExtract::Refused);assert_eq!(s,before);assert!(drops.is_empty());}
        let rolls=ExtractRolls{offset:[0.,0.5,f32::from_bits(1f32.to_bits()-1)],motion:[0.,f64::from_bits(1f64.to_bits()-1)]};
        assert_eq!(s.player_use_empty(&world,at,&registry,&mut drops,false,||rolls),ManualExtract::Success{spawned:true,block_change:true,empty_sound:true});
        assert_eq!(s.level(),0);assert_eq!(s.comparator_signal(),0);assert_eq!(drops.len(),1);
        let drop=drops[0];assert_eq!(drop.stack,ItemStack::new(&registry,ITEM_BONE_MEAL,1));assert_eq!(drop.pos.x,(1.5+f64::from(-0.35f32))as f32);assert_eq!(drop.pos.y,9.01f32);assert!(drop.pos.z>=1.849&&drop.pos.z<=1.85);assert_eq!(drop.vel.x,-2.);assert_eq!(drop.vel.y,4.);assert!(drop.vel.z>1.999);assert_eq!(drop.pickup_delay,0.5);
        assert_eq!(s.player_use_empty(&world,at,&registry,&mut drops,false,||panic!("already emptied")),ManualExtract::Pass);assert_eq!(drops.len(),1);
        let mut full=vec![drop;crate::drops::DROP_ARCHIVE_LIMIT];let mut ready=State::checked(8,0).unwrap();assert_eq!(ready.player_use_empty(&world,at,&registry,&mut full,false,||panic!("capacity")),ManualExtract::Refused);assert_eq!(ready.level(),8);assert_eq!(full.len(),crate::drops::DROP_ARCHIVE_LIMIT);
        let mut invalid=vec![crate::drops::DroppedItem{stack:ItemStack{count:0,..drop.stack},..drop}];assert_eq!(ready.player_use_empty(&world,at,&registry,&mut invalid,false,||panic!("invalid prior record")),ManualExtract::Refused);assert_eq!(ready.level(),8);assert_eq!(invalid.len(),1);
        // Native ground-drop carrier already exists in ordinary DVXL; the
        // composter itself remains only semantic state, not a new save ID.
        world.set_drop_records(&drops,&registry).unwrap();let bytes=crate::save::world_to_bytes(&world);let reopen=crate::save::world_from_bytes(&bytes).unwrap();assert_eq!(reopen.drop_records(),drops.as_slice());assert_eq!(crate::save::world_to_bytes(&reopen),bytes);
        println!("COMPOSTER_MANUAL_DROP_OK levels_pass=8 client_no_spawn=1 native_bone_meal=1 random_order=xyz_xz pickup10=1 reset=1 duplicate=0 invalid_rolls=4 archive_refused=2 native_drop_reopen=1 no_state_save=1");
    }

}

