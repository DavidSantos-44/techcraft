//! Source-audited Java1.21.1 local hopper transfer contracts for a
//! vertical composter/chest fixture. Native KineticNodeState's five
//! slots, ChestState, ItemStack and Rack transactions. No App tick,
//! save adapter for extra slots, hopper chains, ground pickup or
//! ordinary tech scheduler changes.
//! Incompatible partial output hoppers refuse without state loss:
//! the source's transient OutputContainer can reset before failed fit.
use crate::{block::{COMPOSTER,HOPPER,CHEST},composter::{Attempt,HopperInput,HopperOutput},composter_rack::Rack,item::{ItemStack,ItemRegistry,ITEM_BONE_MEAL,persistable_stack},kinetic::KineticNodeState,math::IVec3,storage::ChestState,world::World};
pub const COOLDOWN:u32=8;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Report{pub pushed:bool,pub pulled:bool,pub raised:Option<bool>,pub incompatible_output:bool,pub powered:bool,pub cooling:bool}
fn valid_slots(slots:&[Option<ItemStack>],reg:&ItemRegistry)->bool{slots.iter().flatten().all(|&s|persistable_stack(s,reg))}
fn full(slots:&[Option<ItemStack>;5],reg:&ItemRegistry)->bool{slots.iter().all(|s|s.is_some_and(|s|s.count>=reg.max_stack(s.item)))}
fn spend(s:&mut Option<ItemStack>){let t=s.unwrap();*s=(t.count>1).then_some(ItemStack{count:t.count-1,..t});}
pub(crate) fn valid_node(n:&KineticNodeState,reg:&ItemRegistry)->bool{
    n.hopper_cooldown<=COOLDOWN&&n.input.is_none()&&n.output.is_none()&&n.belt_items.is_empty()
        &&valid_slots(&n.hopper_slots_qa(),reg)
}
/// Decrement at tick start, then active transfer when <=0 and enabled.
/// Powered still decrements; no new cooldown on blocked/failed transfer.
/// TechCraft stores nonnegative cooldown; Java initially -1 is equivalent
/// to active 0 at first admitted tick, not a signed serialization claim.
fn start(n:&mut KineticNodeState,powered:bool)->Option<Report>{
    n.hopper_cooldown=n.hopper_cooldown.saturating_sub(1);
    if n.hopper_cooldown>0{return Some(Report{cooling:true,powered,..Report::default()});}
    if powered{return Some(Report{powered:true,..Report::default()});}
    None
}
fn finish(n:&mut KineticNodeState,slots:[Option<ItemStack>;5],r:Report)->Report{
    if r.pushed||r.pulled{n.store_hopper_slots_qa(slots);n.hopper_cooldown=COOLDOWN;}
    r
}
// Java tests destination slots in supplied order and stops at the
// first accepted empty or compatible partial stack; do not globally
// prioritize merging later stacks over an earlier empty slot.
fn insert_one_ordered(dst:&mut [Option<ItemStack>],one:ItemStack,reg:&ItemRegistry)->bool{
    debug_assert_eq!(one.count,1);
    for slot in dst{
        match slot{
            None=>{*slot=Some(one);return true;},
            Some(s) if s.can_merge(&one,reg)&&s.count<reg.max_stack(s.item)=>{s.count+=1;return true;},
            _=>{}
        }
    }false
}
/// One item from chest into first compatible/native empty slot, source
/// ascending. Trial insertion is detached before source debit.
fn chest_to_hopper(chest:&mut ChestState,slots:&mut [Option<ItemStack>;5],reg:&ItemRegistry)->bool{
    for src in &mut chest.slots{
        let Some(s)=*src else{continue};let one=ItemStack{count:1,..s};let mut next=*slots;
        if insert_one_ordered(&mut next,one,reg){*slots=next;spend(src);return true;}
    }false
}
fn hopper_to_chest(slots:&mut [Option<ItemStack>;5],chest:&mut ChestState,reg:&ItemRegistry)->bool{
    for src in slots{
        let Some(s)=*src else{continue};let one=ItemStack{count:1,..s};let mut next=chest.slots;
        if insert_one_ordered(&mut next,one,reg){chest.slots=next;spend(src);return true;}
    }false
}
/// Known fixture: source chest directly above a DOWN hopper, composter
/// below. Active push THEN pull even if push succeeded, one per leg.
/// Existing source container suppresses ground fallback.
pub fn tick_in(rack:&mut Rack,w:&World,hopper:IVec3,node:&mut KineticNodeState,source:&mut ChestState,reg:&ItemRegistry,roll:impl FnOnce()->f64)->Option<Report>{
    let comp=hopper+IVec3::new(0,-1,0);let chest=hopper+IVec3::new(0,1,0);
    if !w.is_resident(hopper)||!w.is_resident(chest)||w.get_block(hopper)!=HOPPER||w.get_block(chest)!=CHEST||w.get_block(comp)!=COMPOSTER
        ||rack.analog(w,comp).is_none()||!valid_node(node,reg)||!valid_slots(&source.slots,reg){return None;}
    if let Some(r)=start(node,crate::redstone::power_at(w,hopper)>0){return Some(r);}
    let mut r=Report::default();let mut slots=node.hopper_slots_qa();let mut view=HopperInput::default();let mut roll=Some(roll);
    for src in &mut slots{
        if !src.is_some_and(|s|crate::composter::chance(s.item).is_some()){continue;}
        if let Attempt::Accepted{raised}=rack.hopper_in(w,comp,IVec3::new(0,1,0),&mut view,src,reg,||roll.take().expect("one source draw")()){
            r.pushed=true;r.raised=Some(raised);break;
        }
        // Valid item at non-input level; no further eligible slot fits.
        break;
    }
    if !full(&slots,reg){r.pulled=chest_to_hopper(source,&mut slots,reg);}
    Some(finish(node,slots,r))
}
/// Known fixture: composter directly above a DOWN hopper, sink chest
/// below. Before transient output remove, prove destination can fit.
/// Java1.21.1 incompatible partial destination can lose ready state;
/// this deliberately refuses the entire pull leg to avoid item loss.
pub fn tick_out(rack:&mut Rack,w:&World,hopper:IVec3,node:&mut KineticNodeState,sink:&mut ChestState,reg:&ItemRegistry)->Option<Report>{
    let comp=hopper+IVec3::new(0,1,0);let chest=hopper+IVec3::new(0,-1,0);
    if !w.is_resident(hopper)||!w.is_resident(chest)||w.get_block(hopper)!=HOPPER||w.get_block(chest)!=CHEST||w.get_block(comp)!=COMPOSTER
        ||rack.analog(w,comp).is_none()||!valid_node(node,reg)||!valid_slots(&sink.slots,reg){return None;}
    if let Some(r)=start(node,crate::redstone::power_at(w,hopper)>0){return Some(r);}
    let mut r=Report::default();let mut slots=node.hopper_slots_qa();
    r.pushed=hopper_to_chest(&mut slots,sink,reg);
    if !full(&slots,reg)&&rack.analog(w,comp)==Some(8){
        let output=ItemStack::new(reg,ITEM_BONE_MEAL,1);
        let i=slots.iter().position(|s|s.is_none_or(|s|s.can_merge(&output,reg)&&s.count<reg.max_stack(s.item)));
        if let Some(i)=i{let mut view=HopperOutput::default();r.pulled=rack.hopper_out(w,comp,IVec3::new(0,-1,0),&mut view,&mut slots[i],reg);}
        else{r.incompatible_output=true;}
    }
    Some(finish(node,slots,r))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,LEVER_ON},composter::{PlayerUse},composter_rack::SEED,item::{ITEM_STONE,ITEM_SEEDS,ITEM_WHEAT,ITEM_PUMPKIN_PIE,ItemName}};
    const P:IVec3=IVec3::new(5,150,5);
    fn world()->World{
        let mut w=World::new(SEED);for (p,id) in [(P,COMPOSTER),(P+IVec3::new(0,1,0),HOPPER),(P+IVec3::new(0,2,0),CHEST),(P+IVec3::new(0,-1,0),HOPPER),(P+IVec3::new(0,-2,0),CHEST)]{w.set_block_quiet(p,id);}w
    }
    #[test]fn composter_hopper_in_native_push_pull_failed_roll_and_cooldown(){
        let mut w=world();let reg=ItemRegistry::new();let mut rack=Rack::default();let h=P+IVec3::new(0,1,0);
        let named=ItemStack{name:ItemName::new("sementes QA"),..ItemStack::new(&reg,ITEM_SEEDS,3)};
        let mut n=KineticNodeState::default();n.store_hopper_slots_qa([Some(ItemStack::new(&reg,ITEM_STONE,1)),Some(named),None,None,Some(ItemStack::new(&reg,ITEM_WHEAT,2))]);
        let mut src=ChestState::new();src.slots[0]=Some(ItemStack::new(&reg,ITEM_WHEAT,2));
        let r=tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||panic!("first compost drew RNG")).unwrap();
        assert_eq!(r,Report{pushed:true,pulled:true,raised:Some(true),..Report::default()});
        assert_eq!(rack.analog(&w,P),Some(1));assert_eq!(n.hopper_cooldown,8);assert_eq!(n.hopper_slots_qa()[1],Some(ItemStack{count:2,..named}));
        // Destination first empty before later compatible stack.
        assert_eq!(n.hopper_slots_qa()[2].unwrap().count,1);assert_eq!(n.hopper_slots_qa()[4].unwrap().count,2);
        assert_eq!(src.slots[0].unwrap().count,1);
        for i in 1..8{assert!(tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||panic!("cooldown draw")).unwrap().cooling);assert_eq!(n.hopper_cooldown,8-i);}
        let r=tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||0.99).unwrap();assert_eq!(r.raised,Some(false));assert!(r.pushed&&r.pulled);
        assert_eq!(rack.analog(&w,P),Some(1));assert_eq!(n.hopper_slots_qa()[1],Some(ItemStack{count:1,..named}));assert!(src.is_empty());assert_eq!(n.hopper_slots_qa()[2].unwrap().count,2);assert_eq!(n.hopper_cooldown,8);
        // Powered countdown still expires, but does not transfer.
        let lever=h+IVec3::new(1,0,0);w.set_block_quiet(lever,LEVER_ON);assert!(crate::redstone::power_at(&w,h)>0);
        let before=n.hopper_slots_qa();for _ in 0..8{let r=tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||panic!("powered draw")).unwrap();assert!(r.powered&&!r.pushed&&!r.pulled);}
        assert_eq!(n.hopper_cooldown,0);assert_eq!(n.hopper_slots_qa(),before);
        w.set_block_quiet(lever,AIR);assert!(tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||0.).unwrap().pushed);assert_eq!(rack.analog(&w,P),Some(2));
        let before=n.clone();let c=src.clone();let s=rack.clone();w.set_block_quiet(h,AIR);assert!(tick_in(&mut rack,&w,h,&mut n,&mut src,&reg,||panic!()).is_none());assert_eq!(n,before);assert_eq!(src,c);assert_eq!(rack,s);
        println!("COMPOSTER_HOPPER_INPUT_TICK_OK push_pull_same_tick=2 first_empty_before_merge=1 first_no_draw=1 failure_spent=1 level_unchanged=1 cooldown8=1 powered_decrement=1 invalid_world_atomic=1 native_five_slots=1");
    }
    fn ready(rack:&mut Rack,w:&World,reg:&ItemRegistry){let mut s=Some(ItemStack::new(reg,ITEM_PUMPKIN_PIE,7));for _ in 0..7{assert!(matches!(rack.use_item(w,P,&mut s,reg,false,false,||0.),PlayerUse::Success{..}));}for _ in 0..20{rack.tick(w);}assert_eq!(rack.analog(w,P),Some(8));}
    #[test]fn composter_hopper_output_native_push_pull_and_loss_guard(){
        let w=world();let reg=ItemRegistry::new();let mut rack=Rack::default();let h=P+IVec3::new(0,-1,0);ready(&mut rack,&w,&reg);
        let mut n=KineticNodeState::default();n.hopper_buffer=Some(ItemStack::new(&reg,ITEM_STONE,1));
        let mut sink=ChestState::new();sink.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,3));
        let r=tick_out(&mut rack,&w,h,&mut n,&mut sink,&reg).unwrap();
        assert!(r.pushed&&r.pulled);assert_eq!(sink.slots[0].unwrap().count,1);assert_eq!(sink.slots[1].unwrap().count,3);
        assert_eq!(n.hopper_buffer.unwrap().item,ITEM_BONE_MEAL);assert_eq!(rack.analog(&w,P),Some(0));
        for _ in 0..7{assert!(tick_out(&mut rack,&w,h,&mut n,&mut sink,&reg).unwrap().cooling);}
        let r=tick_out(&mut rack,&w,h,&mut n,&mut sink,&reg).unwrap();assert!(r.pushed&&!r.pulled);assert_eq!(sink.slots[2].unwrap().item,ITEM_BONE_MEAL);assert!(n.hopper_buffer.is_none());
        ready(&mut rack,&w,&reg);
        // All five full: Java does not pull. Partial incompatible full
        // slots: source loss quirk intentionally refused pre-mutation.
        let stone=ItemStack::new(&reg,ITEM_STONE,64);sink.slots.fill(Some(stone));n.store_hopper_slots_qa([Some(stone);5]);n.hopper_cooldown=0;
        let before=n.clone();let s=sink.clone();let r=tick_out(&mut rack,&w,h,&mut n,&mut sink,&reg).unwrap();
        assert!(!r.pushed&&!r.pulled&&!r.incompatible_output);assert_eq!(rack.analog(&w,P),Some(8));assert_eq!(n,before);assert_eq!(sink,s);
        n.store_hopper_slots_qa([Some(ItemStack{count:63,..stone});5]);let before=n.clone();
        let r=tick_out(&mut rack,&w,h,&mut n,&mut sink,&reg).unwrap();
        assert_eq!(r,Report{incompatible_output:true,..Report::default()});assert_eq!(rack.analog(&w,P),Some(8));assert_eq!(n,before);assert_eq!(sink,s);
        println!("COMPOSTER_HOPPER_OUTPUT_TICK_OK push_pull_same_tick=1 chest_first_empty=1 meal_single=1 reset=1 cooldown8=1 full_ready_preserved=1 incompatible_partial_loss_refused=1 no_scheduler_save=1");
    }
}
