//! Actual ItemStack optional component, restricted to standalone headless QA.
//! No runtime registry, item durability encoding or default layout change.
use crate::{drops::{DroppedItem,ground_state_valid},storage::ChestState,eating::EAT_TICKS,item::{ItemRegistry,ItemStack,ITEM_BOWL},survival::{SurvivalState,MAX_HUNGER},suspicious_stew_effects_core::StewEffects,suspicious_stew_core::{Flower,StewSpec},suspicious_stew_stack::ITEM_SUSPICIOUS_STEW};

/// Private, validated data value. A payload comes from the verified recipe
/// identity, not from a carrier address or item durability.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StewPayload(StewSpec);
impl StewPayload{
    pub fn new(spec:StewSpec)->Option<Self>{
        Flower::ALL.into_iter().any(|f|f.spec()==spec).then_some(Self(spec))
    }
    pub fn spec(self)->StewSpec{self.0}
}

pub fn involves(stack:ItemStack)->bool{
    stack.item==ITEM_SUSPICIOUS_STEW||stack.stew_payload.is_some()
}
fn canonical(stack:ItemStack)->bool{
    stack.item==ITEM_SUSPICIOUS_STEW&&stack.count==1&&stack.stew_payload.is_some()
        &&stack.durability.is_none()&&stack.enchants.is_empty()&&stack.shulker_box.is_none()
        &&stack.hive_payload.is_none()&&stack.fish_bucket_health.is_none()
        &&!stack.name.is_some_and(|n|n.is_empty())
}
pub fn valid(stack:ItemStack,registry:&ItemRegistry)->bool{
    canonical(stack)&&registry.get(ITEM_SUSPICIOUS_STEW).is_some_and(|d|d.max_stack==1)
}
pub fn same_components(a:ItemStack,b:ItemStack)->bool{
    canonical(a)&&canonical(b)&&a==b
}

/// Supported player carriers only. Unknown raw 795 or forged metadata
/// anywhere in these player slots must not enter the consume/persist path.
pub(crate) fn player_carriers_valid(player:&SurvivalState,registry:&ItemRegistry)->bool{
    let known=|s:ItemStack|crate::item::persistable_stack(s,registry);
    let ordinary=|s:ItemStack|!involves(s)&&known(s);
    player.inventory.selected<9
        &&player.inventory.slots.iter().flatten().all(|s|known(*s))
        &&player.offhand().is_none_or(known)
        &&player.armor.iter().flatten().all(|s|ordinary(*s))
        &&player.ender_storage().is_none_or(|chest|chest.slots.iter().flatten().all(|s|ordinary(*s)))
}
pub(crate) const MAX_DROPS:usize=64;
/// Explicit isolated carrier scope, shared by the use and the STW2
/// transport. Ordinary external contents cannot be silently projected out.
#[derive(Clone,Debug,Default,PartialEq)]
pub struct Carriers {
    pub cursor:Option<ItemStack>,
    pub chest:ChestState,
    pub drops:Vec<DroppedItem>,
}
impl Carriers{
    pub fn valid_scope(&self,registry:&ItemRegistry,unsupported:&[Option<ItemStack>])->bool{
        unsupported.iter().all(Option::is_none)&&self.drops.len()<=MAX_DROPS
            &&self.cursor.is_none_or(|s|valid(s,registry))
            &&self.chest.slots.iter().flatten().all(|s|valid(*s,registry))
            &&self.drops.iter().all(|d|valid(d.stack,registry)&&ground_state_valid(d.pos,d.vel,d.age,d.pickup_delay))
    }
}
fn eligible(player:&SurvivalState,registry:&ItemRegistry)->bool{
    !player.mode.is_creative()&&!player.is_dead()&&player.hunger<MAX_HUNGER
        &&StewEffects::valid_player(player)&&player_carriers_valid(player,registry)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Active{slot:usize,stack:ItemStack,ticks:u32}
#[derive(Default)]
pub struct RealStewUse{active:Option<Active>}
impl RealStewUse{
    pub fn is_active(&self)->bool{self.active.is_some()}
    pub fn cancel(&mut self){self.active=None;}
    pub fn begin(&mut self,player:&SurvivalState,registry:&ItemRegistry,carriers:&Carriers,unsupported:&[Option<ItemStack>])->bool{
        if self.active.is_some()||!eligible(player,registry)||!carriers.valid_scope(registry,unsupported){return false;}
        let slot=player.inventory.selected;
        let Some(stack)=player.inventory.slots[slot] else{return false;};
        if !valid(stack,registry){return false;}
        self.active=Some(Active{slot,stack,ticks:0});true
    }
    /// The actual ItemStack, not an address-to-metadata map, is the source of
    /// truth. Logical 32 ticks on the same held stack; no partial mutations.
    /// Production must advance existing effects on the world scheduler before
    /// feeding the use tick, not by reapplying them here.
    pub fn advance(&mut self,held:bool,ticks:u32,player:&mut SurvivalState,
        effects:&mut StewEffects,registry:&ItemRegistry,carriers:&Carriers,unsupported:&[Option<ItemStack>])->Option<StewSpec>{
        let a=self.active.as_mut()?;
        if !held||!eligible(player,registry)||!carriers.valid_scope(registry,unsupported)||player.inventory.selected!=a.slot
            ||player.inventory.slots[a.slot]!=Some(a.stack){self.cancel();return None;}
        a.ticks=a.ticks.saturating_add(ticks).min(EAT_TICKS);
        if a.ticks<EAT_TICKS{return None;}
        let a=self.active.take()?;
        let spec=a.stack.stew_payload?.spec();
        player.inventory.slots[a.slot]=Some(ItemStack::new(registry,ITEM_BOWL,1));
        crate::suspicious_stew_stack::apply_stew_nutrition_and_effect(player,effects,spec);
        Some(spec)
    }
}
