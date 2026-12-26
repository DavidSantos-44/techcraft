//! Strict typed-game enchantment contract: no registry migration or
//! ordinary save, enchanting table, anvil, or damage activation.
//! Historic 32-bit enchant word is already fully allocated.
use crate::{enchant::Enchantment,item::{self,ItemId,ItemRegistry,ItemComponents},survival::SurvivalState};
pub(crate) fn supported_armor(i:ItemId)->bool{
    use item::*;
    matches!(i,ITEM_IRON_HELMET|ITEM_IRON_CHESTPLATE|ITEM_IRON_LEGGINGS|ITEM_IRON_BOOTS
        |ITEM_LEATHER_HELMET|ITEM_LEATHER_CHESTPLATE|ITEM_LEATHER_LEGGINGS|ITEM_LEATHER_BOOTS
        |ITEM_CHAINMAIL_HELMET|ITEM_CHAINMAIL_CHESTPLATE|ITEM_CHAINMAIL_LEGGINGS|ITEM_CHAINMAIL_BOOTS
        |ITEM_GOLDEN_HELMET|ITEM_GOLDEN_CHESTPLATE|ITEM_GOLDEN_LEGGINGS|ITEM_GOLDEN_BOOTS
        |ITEM_DIAMOND_HELMET|ITEM_DIAMOND_CHESTPLATE|ITEM_DIAMOND_LEGGINGS|ITEM_DIAMOND_BOOTS
        |ITEM_NETHERITE_HELMET|ITEM_NETHERITE_CHESTPLATE|ITEM_NETHERITE_LEGGINGS|ITEM_NETHERITE_BOOTS
        |ITEM_TURTLE_HELMET)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Costs{pub min:u8,pub max:u8,pub weight:u8,pub anvil:u8}
pub(crate) fn costs(level:u8)->Option<Costs>{
    (1..=4).contains(&level).then(||Costs{min:5+(level-1)*8,max:13+(level-1)*8,weight:2,anvil:4})
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Effects { pub epf:u8, pub resistance:f64 }
impl Effects {
    /// The game rule takes the already armor- and Resistance-adjusted
    /// HP, then clamps additive protection at 20 and divides by 25.
    pub(crate) fn reduce(self,amount:f32)->Option<f32>{
        if !amount.is_finite()||amount<0.{return None;}
        Some(amount*(1.-f32::from(self.epf)/25.))
    }
}
pub(crate) fn actual_equipment(state:&SurvivalState,items:&ItemRegistry,
    is_explosion:bool,bypasses_invulnerability:bool)->Option<Effects>{
    let mut epf=0u8;let mut resistance=0.0;
    for (index,stack) in state.armor.iter().enumerate().filter_map(|(i,s)|s.map(|s|(i,s))){
        let d=items.get(stack.item)?;
        let slot=d.armor?;
        if slot.slot as usize!=index{return None;}
        if stack.components.is_empty(){
            if !item::persistable_stack(stack,items){return None;}
            if !bypasses_invulnerability{epf+=stack.enchants.level(Enchantment::Protection);}
            continue;
        }
        let l=stack.components.blast_level()?;
        let mut core=stack;core.components=ItemComponents::EMPTY;
        if ItemComponents::restore_blast(core,l,items)!=Some(stack){return None;}
        if is_explosion&&!bypasses_invulnerability{epf+=2*l;}
        // Source linear amount evaluated in f32; attribute modifier
        // converts to f64 and has a distinct ID per equipment slot.
        resistance+=f64::from(0.15f32+0.15f32*f32::from(l-1));
    }
    Some(Effects{epf:epf.min(20),resistance:resistance.clamp(0.,1.)})
}

#[test]
fn blast_protection_core_actual_equipment_costs_effect_and_legacy_refusal(){
    use item::{ItemStack,ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS,ITEM_SHIELD,ITEM_ELYTRA};
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();
    assert_eq!(costs(0),None);assert_eq!(costs(5),None);
    assert_eq!(costs(1),Some(Costs{min:5,max:13,weight:2,anvil:4}));assert_eq!(costs(4),Some(Costs{min:29,max:37,weight:2,anvil:4}));
    let mut normal=ItemStack::new(&reg,ITEM_IRON_HELMET,1);normal.enchants.set(Enchantment::Protection,4);
    let old_word=normal.enchants.pack();assert!(ItemComponents::restore_blast(normal,4,&reg).is_none());
    assert!(ItemComponents::restore_blast(ItemStack::new(&reg,ITEM_SHIELD,1),4,&reg).is_none());
    assert!(ItemComponents::restore_blast(ItemStack::new(&reg,ITEM_ELYTRA,1),4,&reg).is_none());
    let blast=|id,level|ItemComponents::restore_blast(ItemStack::new(&reg,id,1),level,&reg).unwrap();
    let chest=blast(ITEM_IRON_CHESTPLATE,4);let legs=blast(ITEM_IRON_LEGGINGS,2);
    assert!(!item::persistable_stack(chest,&reg));assert_eq!(chest.enchants.pack(),0);
    state.armor=[Some(normal),Some(chest),Some(legs),Some(ItemStack::new(&reg,ITEM_IRON_BOOTS,1))];
    let effect=actual_equipment(&state,&reg,true,false).unwrap();assert_eq!(effect.epf,16);
    assert!((effect.resistance-0.9).abs()<0.000001);assert!((effect.reduce(10.).unwrap()-3.6).abs()<0.00001);
    assert_eq!(actual_equipment(&state,&reg,false,false).unwrap().epf,4);
    assert_eq!(actual_equipment(&state,&reg,true,true).unwrap().epf,0);
    assert_eq!(normal.enchants.pack(),old_word);
    state.armor[0]=Some(blast(ITEM_IRON_HELMET,4));state.armor[2]=Some(blast(ITEM_IRON_LEGGINGS,4));state.armor[3]=Some(blast(ITEM_IRON_BOOTS,4));
    let capped=actual_equipment(&state,&reg,true,false).unwrap();
    assert_eq!(capped.epf,20);assert_eq!(capped.resistance,1.);
    assert!((capped.reduce(10.).unwrap()-2.).abs()<0.00001);
    state.armor[0]=Some(chest);assert!(actual_equipment(&state,&reg,true,false).is_none());
    println!("BLAST_PROTECTION_CORE_OK costs=1 exclusive=1 actual_armor_slots=4 epf_cap20=1 resistance_cap1=1 non_explosion=1 bypass=1 legacy_word_unchanged=1 legacy_stack_refused=1");
}
