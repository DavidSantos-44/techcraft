//! Transient beacon screen transaction, independent of pixel layout.
//! Candidate reference: Java 1.21.1 BeaconScreen/BeaconScreenHandler,
//! local GUI audit still pending. No artwork or Mojang implementation.
use crate::{
    alchemy::EffectKind,
    beacon::{beacon_level,is_beacon_payment,pay_selection_slot,primary_min_level,BeaconSecondary,BeaconSelection,BeaconState},
    block::BEACON, dimension::Dimension,
    item::{persistable_stack,Inventory,ItemRegistry,ItemStack},
    math::IVec3,world::World,
};

#[derive(Debug,PartialEq)]
pub struct BeaconSession{
    seed:u64,
    dimension:Dimension,
    position:IVec3,
    draft:Option<BeaconSelection>,
    payment:Option<ItemStack>,
    closed:bool,
}
fn payment_valid(stack:ItemStack,r:&ItemRegistry)->bool{
    is_beacon_payment(stack.item)&&persistable_stack(stack,r)
}
impl BeaconSession{
    pub fn open(world:&World,position:IVec3,state:Option<BeaconState>)->Option<Self>{
        if !world.is_resident(position)||world.get_block(position)!=BEACON{return None;}
        Some(Self{seed:world.seed,dimension:world.dimension,position,
            draft:state.and_then(BeaconState::selection),payment:None,closed:false})
    }
    pub fn position(&self)->IVec3{self.position}
    pub fn draft(&self)->Option<BeaconSelection>{self.draft}
    pub fn payment(&self)->Option<ItemStack>{self.payment}
    pub fn active(&self)->bool{!self.closed}
    fn same_world(&self,world:&World)->bool{
        !self.closed&&self.seed==world.seed&&self.dimension==world.dimension
            &&world.is_resident(self.position)&&world.get_block(self.position)==BEACON
    }
    pub fn select_primary(&mut self,world:&World,primary:EffectKind)->bool{
        if !self.same_world(world){return false;}
        let level=beacon_level(world,self.position);
        if !primary_min_level(primary).is_some_and(|min|level>=min){return false;}
        let secondary=self.draft.map_or(BeaconSecondary::None,|draft|draft.secondary);
        self.draft=Some(BeaconSelection{primary,secondary:if level==4{secondary}else{BeaconSecondary::None}});
        true
    }
    pub fn select_secondary(&mut self,world:&World,secondary:BeaconSecondary)->bool{
        if !self.same_world(world){return false;}
        let Some(mut draft)=self.draft else{return false;};
        draft.secondary=secondary;
        if !draft.valid_at(beacon_level(world,self.position)){return false;}
        self.draft=Some(draft);true
    }
    /// Payment capacity is exactly one. For either click, an empty slot
    /// accepts only one item; a full slot can be picked up or exchanged
    /// for a single different valid item, never a full stack.
    pub fn click_payment(&mut self,cursor:&mut Option<ItemStack>,r:&ItemRegistry)->bool{
        if self.closed{return false;}
        match (self.payment,*cursor){
            (None,Some(mut held)) if payment_valid(held,r)=>{
                self.payment=Some(ItemStack{count:1,..held});held.count-=1;
                *cursor=(held.count!=0).then_some(held);true
            }
            (Some(stack),None)=>{*cursor=Some(stack);self.payment=None;true}
            (Some(old),Some(new)) if new.count==1&&payment_valid(new,r)&&old!=new=>{
                self.payment=Some(new);*cursor=Some(old);true
            }
            _=>false
        }
    }
    pub fn shift_from_inventory(&mut self,inv:&mut Inventory,slot:usize,r:&ItemRegistry)->bool{
        if self.closed||self.payment.is_some(){return false;}
        let Some(stack)=inv.slots.get(slot).copied().flatten().filter(|s|payment_valid(*s,r)) else{return false;};
        if !inv.consume_from(slot,1){return false;}
        self.payment=Some(ItemStack{count:1,..stack});true
    }
    pub fn shift_to_inventory(&mut self,inv:&mut Inventory,r:&ItemRegistry)->bool{
        if self.closed{return false;}
        let Some(stack)=self.payment else{return false;};
        if inv.room_for(&stack,r)<1{return false;}
        debug_assert_eq!(stack.count,1);
        if inv.add(stack,r).is_some(){return false;}
        self.payment=None;true
    }
    /// Q and Ctrl+Q have the same result on a single-item slot. No
    /// implicit fall-through to another slot if this one is empty.
    pub fn drop_payment(&mut self,cursor_empty:bool)->Option<ItemStack>{
        if self.closed||!cursor_empty{return None;}
        self.payment.take()
    }
    /// No modification of permanent beacon state until confirmation.
    /// The screen supplies the latest world, never a stale level.
    pub fn can_confirm(&self,world:&World)->bool{
        self.same_world(world)&&self.payment.is_some_and(|s|s.count==1&&is_beacon_payment(s.item))
            &&self.draft.is_some_and(|s|s.valid_at(beacon_level(world,self.position)))
    }
    pub fn confirm(&mut self,world:&World)->Option<BeaconState>{
        if !self.can_confirm(world){return None;}
        let state=pay_selection_slot(world,self.position,self.draft?,&mut self.payment)?;
        self.closed=true;self.draft=None;Some(state)
    }
    /// Closing is idempotent; the caller puts the one leftover stack in
    /// inventory or drops it at the player if the inventory is full.
    pub fn close(&mut self)->Option<ItemStack>{
        self.closed=true;self.draft=None;self.payment.take()
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{IRON_BLOCK,STONE},item::{ITEM_IRON_INGOT,ITEM_GOLD_INGOT,ITEM_STONE,ItemName}};
    fn pyramid()->(World,IVec3){
        let mut w=World::new(83);let p=IVec3::new(8,190,8);
        for depth in 1..=4{for dx in -depth..=depth{for dz in -depth..=depth{
            w.set_block_quiet(p+IVec3::new(dx,-depth,dz),IRON_BLOCK);
        }}}
        w.set_block_quiet(p,BEACON);
        for y in p.y+1..crate::chunk::WORLD_HEIGHT{w.set_block_quiet(IVec3::new(p.x,y,p.z),crate::block::AIR);}
        assert_eq!(beacon_level(&w,p),4);(w,p)
    }
    #[test]
    fn beacon_session_confirm_atomic_after_level_change(){
        let(mut w,p)=pyramid();let r=ItemRegistry::new();
        let mut s=BeaconSession::open(&w,p,None).unwrap();
        let(mut cursor,mut inv)=(Some(ItemStack::new(&r,ITEM_IRON_INGOT,3)),Inventory::new());
        assert!(s.click_payment(&mut cursor,&r));assert_eq!(cursor.unwrap().count,2);
        assert_eq!(s.payment().unwrap().count,1);
        assert!(!s.select_primary(&w,EffectKind::Regeneration));assert!(!s.can_confirm(&w));
        assert!(s.select_primary(&w,EffectKind::Leaping));assert!(s.select_secondary(&w,BeaconSecondary::Upgrade));
        assert!(s.can_confirm(&w));
        let base=p+IVec3::new(4,-4,4);w.set_block_quiet(base,STONE);
        assert!(s.confirm(&w).is_none());assert_eq!(s.payment().unwrap().count,1);
        assert!(s.active());
        assert!(!s.select_secondary(&w,BeaconSecondary::Regeneration));
        w.set_block_quiet(base,IRON_BLOCK);
        assert_eq!(s.confirm(&w).unwrap().selection(),Some(BeaconSelection{primary:EffectKind::Leaping,secondary:BeaconSecondary::Upgrade}));
        assert!(!s.active());assert!(s.payment().is_none());assert!(s.confirm(&w).is_none());assert!(s.close().is_none());
        assert!(!s.shift_from_inventory(&mut inv,0,&r));
        println!("BEACON_SESSION_CONFIRM_OK cost=1 stale_level=1 invalid_effect=1 no_repeat=1");
    }
    #[test]
    fn beacon_session_capacity_q_shift_and_cancel_preserve_metadata(){
        let(w,p)=pyramid();let r=ItemRegistry::new();
        let mut s=BeaconSession::open(&w,p,None).unwrap();
        let mut inv=Inventory::new();
        let mut named=ItemStack::new(&r,ITEM_IRON_INGOT,3);named.name=ItemName::new("QA payment");
        inv.slots[7]=Some(named);
        assert!(s.shift_from_inventory(&mut inv,7,&r));assert_eq!(inv.slots[7].unwrap().count,2);
        let one=ItemStack{count:1,..named};assert_eq!(s.payment(),Some(one));
        assert!(!s.shift_from_inventory(&mut inv,7,&r));
        let mut invalid=Some(ItemStack::new(&r,ITEM_STONE,1));assert!(!s.click_payment(&mut invalid,&r));
        let mut too_many=Some(ItemStack::new(&r,ITEM_GOLD_INGOT,2));assert!(!s.click_payment(&mut too_many,&r));
        let mut different=Some(ItemStack::new(&r,ITEM_GOLD_INGOT,1));assert!(s.click_payment(&mut different,&r));assert_eq!(different,Some(one));
        assert!(s.drop_payment(false).is_none());assert_eq!(s.drop_payment(true).unwrap().item,ITEM_GOLD_INGOT);
        assert!(s.drop_payment(true).is_none());assert!(s.click_payment(&mut different,&r));
        assert!(s.shift_to_inventory(&mut inv,&r));assert_eq!(inv.slots[7],Some(named));
        assert!(s.shift_from_inventory(&mut inv,7,&r));
        inv.slots.fill(Some(ItemStack::new(&r,ITEM_STONE,64)));
        inv.slots[7]=Some(ItemStack{count:64,..named});
        assert!(!s.shift_to_inventory(&mut inv,&r));assert_eq!(s.payment(),Some(one));
        assert_eq!(s.close(),Some(one));assert!(s.close().is_none());assert!(!s.active());
        assert_eq!(inv.slots[7],Some(ItemStack{count:64,..named}));
        println!("BEACON_SESSION_SLOT_OK capacity=1 q=1 occupied_cursor=1 shift=2 cancel=1 full_preserved=1 metadata=1");
    }
    #[test]
    fn beacon_session_scope_and_replacement_refuse_before_payment(){
        let(mut w,p)=pyramid();let r=ItemRegistry::new();let mut s=BeaconSession::open(&w,p,None).unwrap();
        let mut cursor=Some(ItemStack::new(&r,ITEM_IRON_INGOT,1));assert!(s.click_payment(&mut cursor,&r));
        assert!(s.select_primary(&w,EffectKind::Haste));
        let mut other=World::new_dimension(w.seed,Dimension::Infernal);other.set_block_quiet(p,BEACON);
        assert!(s.confirm(&other).is_none());assert_eq!(s.payment().unwrap().count,1);
        w.set_block_quiet(p,STONE);assert!(s.confirm(&w).is_none());
        assert_eq!(s.close().unwrap().count,1);
        println!("BEACON_SESSION_SCOPE_OK wrong_dimension=1 replacement=1 returned=1");
    }
}
