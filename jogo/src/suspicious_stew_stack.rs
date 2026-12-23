//! Explicit QA carrier for one recipe-generated item component. The normal
//! ItemStack type and all normal ports remain unchanged. Only the dedicated
//! QA registry knows 795; the ordinary registry never does.
use crate::{alchemy::EffectKind,crafting::CraftingGrid,eating::EAT_TICKS,
    item::{ItemId,ItemName,ItemRegistry,ItemStack,Inventory,INVENTORY_SLOTS,ITEM_BOWL},
    survival::{SurvivalState,MAX_HUNGER},suspicious_stew_core::{self,Flower,StewEffect,StewSpec},
    suspicious_stew_effects_core::StewEffects};

pub const ITEM_SUSPICIOUS_STEW:ItemId=ItemId(795);
pub const FOOD_HUNGER:u8=6;
pub const FOOD_SATURATION:f32=FOOD_HUNGER as f32 * 0.6 * 2.0;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StewStack { base:ItemStack,spec:StewSpec }
impl StewStack {
    pub fn from_spec(spec:StewSpec,name:Option<ItemName>,registry:&ItemRegistry)->Option<Self>{
        if !Flower::ALL.into_iter().any(|f|f.spec()==spec)
            ||registry.get(ITEM_SUSPICIOUS_STEW).is_none_or(|d|d.max_stack!=1){return None;}
        let mut base=ItemStack::new(registry,ITEM_SUSPICIOUS_STEW,1);base.name=name;
        #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
        {base.stew_payload=Some(crate::suspicious_stew_real_stack::StewPayload::new(spec)?);}
        Some(Self{base,spec})
    }
    #[cfg(all(feature="experimental-suspicious-stew-real-stack",not(feature="render")))]
    pub fn into_item(self)->ItemStack{self.base}
    pub fn item(self)->ItemId{self.base.item}
    pub fn count(self)->u8{self.base.count}
    pub fn name(self)->Option<ItemName>{self.base.name}
    pub fn spec(self)->StewSpec{self.spec}
    /// Vanilla component equality: different flowers with same effects are
    /// equivalent, different effect or custom name are not. Stack maximum 1.
    pub fn same_components(self,other:Self)->bool{self==other}
    pub fn can_merge(self,_other:Self)->bool{false}
    pub fn with_name(mut self,name:Option<ItemName>)->Self{self.base.name=name;self}
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct StewSlots { slots:[Option<StewStack>;INVENTORY_SLOTS] }
impl Default for StewSlots{fn default()->Self{Self{slots:[None;INVENTORY_SLOTS]}}}
impl StewSlots{
    pub fn get(&self,slot:usize)->Option<StewStack>{self.slots.get(slot).copied().flatten()}
    pub fn iter(&self)->impl Iterator<Item=(usize,StewStack)>+'_{
        self.slots.iter().enumerate().filter_map(|(i,s)|s.map(|s|(i,s)))
    }
    pub fn is_empty(&self)->bool{self.slots.iter().all(Option::is_none)}
    pub fn valid_projection(&self,inv:&Inventory)->bool{
        self.iter().all(|(i,_)|inv.slots[i].is_none())
    }
    pub fn insert(&mut self,slot:usize,stack:StewStack,inv:&Inventory)->bool{
        if slot>=INVENTORY_SLOTS||inv.slots[slot].is_some()||self.slots[slot].is_some(){return false;}
        self.slots[slot]=Some(stack);true
    }
    pub fn move_slot(&mut self,from:usize,to:usize,inv:&Inventory)->bool{
        if from==to||!self.valid_projection(inv){return false;}
        let Some(stack)=self.get(from) else{return false;};
        if !self.insert(to,stack,inv){return false;}
        self.slots[from]=None;true
    }
    pub fn rename(&mut self,slot:usize,name:Option<ItemName>,inv:&Inventory)->bool{
        if !self.valid_projection(inv){return false;}
        let Some(stack)=self.get(slot) else{return false;};
        self.slots[slot]=Some(stack.with_name(name));true
    }
    /// Actual current grid ingredients debit once after validated destination.
    /// No preview side effects, no ordinary CraftingGrid recipe registration.
    pub fn craft_to_slot(&mut self,grid:&mut CraftingGrid,slot:usize,registry:&ItemRegistry,inv:&Inventory)->bool{
        let Some(plan)=suspicious_stew_core::plan_current_grid(grid,registry) else{return false;};
        let Some(stack)=StewStack::from_spec(plan.spec,None,registry) else{return false;};
        if !self.valid_projection(inv)||!self.insert(slot,stack,inv){return false;}
        for index in plan.debit{
            let cell=&mut grid.cells[index];
            if let Some(s)=cell{s.count-=1;if s.count==0{*cell=None;}}
        }
        true
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Active { slot:usize,stack:StewStack,elapsed:u32 }
#[derive(Default)]
pub struct StewUse { active:Option<Active> }
fn eligible(player:&SurvivalState,slots:&StewSlots)->bool {
    !player.mode.is_creative()&&!player.is_dead()&&player.hunger<MAX_HUNGER
        &&player.inventory.selected<9&&StewEffects::valid_player(player)&&slots.valid_projection(&player.inventory)
}
impl StewUse{
    pub fn is_active(&self)->bool{self.active.is_some()}
    pub fn cancel(&mut self){self.active=None;}
    pub fn begin(&mut self,player:&SurvivalState,slots:&StewSlots)->bool{
        if self.active.is_some()||!eligible(player,slots){return false;}
        let slot=player.inventory.selected;
        let Some(stack)=slots.get(slot)else{return false;};
        self.active=Some(Active{slot,stack,elapsed:0});true
    }
    /// QA runs the same integer 32-tick consume duration. Selection/name/
    /// component change, release, death, full hunger or claim conflict cancel.
    /// The empty bowl replaces the validated reserved slot exactly once.
    pub fn advance(&mut self,held:bool,ticks:u32,player:&mut SurvivalState,slots:&mut StewSlots,
        effects:&mut StewEffects,registry:&ItemRegistry)->Option<StewSpec>{
        let active=self.active.as_mut()?;
        if !held||registry.get(ITEM_SUSPICIOUS_STEW).is_none()||!eligible(player,slots)||player.inventory.selected!=active.slot||slots.get(active.slot)!=Some(active.stack){
            self.cancel();return None;
        }
        active.elapsed=active.elapsed.saturating_add(ticks).min(EAT_TICKS);
        if active.elapsed<EAT_TICKS{return None;}
        let active=self.active.take()?;
        let spec=active.stack.spec();
        slots.slots[active.slot]=None;
        player.inventory.slots[active.slot]=Some(ItemStack::new(registry,ITEM_BOWL,1));
        apply_stew_nutrition_and_effect(player,effects,spec);
        Some(spec)
    }
}

/// Shared completion for the prior explicit carrier and actual ItemStack QA.
/// Callers must already have validated/consumed one canonical recipe stack.
pub(crate) fn apply_stew_nutrition_and_effect(player:&mut SurvivalState,effects:&mut StewEffects,spec:StewSpec){
        player.hunger=(player.hunger+f32::from(FOOD_HUNGER)).min(MAX_HUNGER);
        player.saturation=(player.saturation+FOOD_SATURATION).min(player.hunger);
        // The new kinds remain in the isolated state. The seven old kinds
        // use their established player-effect path, not new EffectKind IDs.
        let kind=match spec.kind {
            StewEffect::Saturation|StewEffect::Blindness=>{assert!(effects.apply_stew(spec));return;}
            StewEffect::NightVision=>EffectKind::NightVision,StewEffect::FireResistance=>EffectKind::FireResistance,
            StewEffect::Weakness=>EffectKind::Weakness,StewEffect::Regeneration=>EffectKind::Regeneration,
            StewEffect::Leaping=>EffectKind::Leaping,StewEffect::Poison=>EffectKind::Poison,StewEffect::Wither=>EffectKind::Wither,
        };
        player.apply_player_effect(kind,0,f32::from(spec.ticks)/20.);

}
