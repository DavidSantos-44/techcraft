//! Test-only identity adapter for inherited G43 empty map use. No native registration.
use crate::{cartography_core::{self as core,MapId,MapStore},item::{ItemId,ItemStack,ItemRegistry,ItemComponents,persistable_stack}};
use std::num::NonZeroU8;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct MapItemIds{pub(crate) filled:ItemId,pub(crate) empty:ItemId}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error{InvalidRegistry,InvalidMap,InvalidMaterial,Core(core::Error)}
impl From<core::Error> for Error{fn from(e:core::Error)->Self{Self::Core(e)}}
impl MapItemIds{
    fn good(self,reg:&ItemRegistry)->bool{
        self.filled!=self.empty&&[self.filled,self.empty].into_iter().all(|id|reg.get(id).is_some_and(|d|d.max_stack==64&&d.max_durability().is_none()&&d.places.is_none()&&d.food.is_none()))
    }
    fn empty_canonical(self,stack:ItemStack,reg:&ItemRegistry)->bool{
        stack.item==self.empty&&persistable_stack(stack,reg)&&stack==ItemStack::new(reg,self.empty,stack.count)
    }
    pub fn filled_stack(self,id:MapId,count:NonZeroU8,store:&MapStore,reg:&ItemRegistry)->Result<ItemStack,Error>{
        if !self.good(reg){return Err(Error::InvalidRegistry);}
        let stack=ItemStack::new(reg,self.filled,count.get());
        let payload=ItemComponents::map_for_id(id).and_then(ItemComponents::map_payload).ok_or(Error::InvalidMap)?;
        ItemComponents::restore_map(stack,payload,self.filled,reg,store).ok_or(Error::InvalidMap)
    }
}
/// Isolated ordinary empty-map interaction with actual Inventory and
/// selected/offhand stack. App must consume events and materialize any
/// pending ground drop; no registered item, sound, stat or DVXL sidecar.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum MapHand{Main,Off}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum MapDelivery{Hand,Inventory,Drop(ItemStack),DiscardCreative}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) enum EmptyMapUse{ClientSuccess,ServerConsume{map_id:MapId,delivery:MapDelivery}}
/// Caller owns client/server policy and the actual offhand stack. The
/// result ServerConsume also represents one use-stat and UI take-result
/// sound (volume/pitch 1); this adapter does not dispatch those effects.
pub(crate) fn use_empty_map(store:&mut MapStore,reg:&ItemRegistry,ids:MapItemIds,inv:&mut crate::item::Inventory,offhand:&mut Option<ItemStack>,hand:MapHand,client:bool,creative:bool,x:i32,z:i32,dimension:crate::dimension::Dimension)->Result<EmptyMapUse,Error>{
    if !ids.good(reg){return Err(Error::InvalidRegistry);}
    if inv.selected>=crate::item::HOTBAR_SLOTS{return Err(Error::InvalidMaterial);}
    let old=match hand{MapHand::Main=>inv.slots[inv.selected],MapHand::Off=>*offhand}.ok_or(Error::InvalidMaterial)?;
    // Canonical ordinary stacks only. Named/special stacks are a separate
    // metadata contract and deliberately refused in this technical adapter.
    if old.item!=ids.empty||!ids.empty_canonical(old,reg){return Err(Error::InvalidMaterial);}
    if client{return Ok(EmptyMapUse::ClientSuccess);}
    let expected=store.next_id()?;
    let payload=ItemComponents::map_for_id(expected).ok_or(Error::InvalidMap)?;
    // All fallible validation occurs before debit. IDs are allocated by
    // the same bounded store and unique even if Creative discards output.
    let id=store.create_empty_map_at(x,z,dimension)?;debug_assert_eq!(id,expected);
    let map=ItemStack{components:payload,..ItemStack::new(reg,ids.filled,1)};
    let next=if creative{Some(old)}else if old.count>1{Some(ItemStack{count:old.count-1,..old})}else{None};
    let target=if next.is_none(){Some(map)}else{next};
    match hand{MapHand::Main=>inv.slots[inv.selected]=target,MapHand::Off=>*offhand=target};
    let delivery=if next.is_none(){MapDelivery::Hand}else{match inv.add(map,reg){None=>MapDelivery::Inventory,Some(rest) if creative=>{debug_assert_eq!(rest,map);MapDelivery::DiscardCreative},Some(rest)=>{debug_assert_eq!(rest,map);MapDelivery::Drop(rest)}}};
    Ok(EmptyMapUse::ServerConsume{map_id:id,delivery})
}
