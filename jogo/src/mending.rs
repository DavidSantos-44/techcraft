//! Isolated Java 1.21.1 repair-with-XP kernel. One pickup orb at a time,
//! across the actual six equipped positions only. Not a live gameplay
//! registration: the extended carrier currently refuses ordinary saves.
//! Official technical source evidence: server SHA1
//! 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mappings
//! 03f8985492bda0afc0898465341eb0acef35f570: ExperienceOrb repairPlayerItems
//! and enchantment mending repair_with_xp multiplier 2. No original assets.
use crate::{extended_enchant::ExtendedKind,item::{ItemRegistry,ItemStack},drops::XP_ORB_MAX_AMOUNT};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct RepairOutcome {
    pub xp_remaining:u32,
    pub repaired:[u16;6],
}
fn eligible(s:ItemStack,items:&ItemRegistry)->Option<(u16,u16)>{
    if s.enchants.extended().get(ExtendedKind::Mending)!=1{return None;}
    let max=items.get(s.item)?.max_durability()?;
    let remaining=s.durability?;
    (s.count==1&&remaining>0&&remaining<max).then_some((remaining,max))
}
/// Uniform selection with rejection; the engine's own RNG stream, not
/// a claim of Java's internal random sequence.
fn choose(n:usize,next:&mut impl FnMut()->u64)->usize{
    let n=n as u64;let threshold=n.wrapping_neg()%n;
    loop{let value=next();if value>=threshold{return (value%n)as usize;}}
}
/// Slot order: main hand, offhand, helmet, chest, leggings, boots.
/// Returns None for an invalid orb quantity or malformed Mending durable
/// state, without changing any slot. A legitimately enchanted held book
/// is not damageable and is never eligible.
pub fn repair_orb(amount:u32,slots:&mut [Option<ItemStack>;6],items:&ItemRegistry,mut next:impl FnMut()->u64)->Option<RepairOutcome>{
    if !(1..=XP_ORB_MAX_AMOUNT).contains(&amount){return None;}
    for s in slots.iter().flatten(){
        if s.enchants.extended().get(ExtendedKind::Mending)==0{continue;}
        let def=items.get(s.item)?;
        if let Some(max)=def.max_durability(){
            if s.count!=1||s.durability.is_none_or(|v|v==0||v>max){return None;}
        }
    }
    let mut out=RepairOutcome{xp_remaining:amount,repaired:[0;6]};
    // Each pass either completely repairs one new item or consumes all XP;
    // even a one-point deficit (zero rounded cost) terminates in <=6 passes.
    while out.xp_remaining>0{
        let mut candidates=[0usize;6];let mut count=0;
        for (i,s) in slots.iter().enumerate(){
            if s.is_some_and(|s|eligible(s,items).is_some()){
                candidates[count]=i;count+=1;
            }
        }
        if count==0{break;}
        let i=candidates[choose(count,&mut next)];
        let s=slots[i].as_mut().unwrap();
        let (remaining,max)=eligible(*s,items).unwrap();
        let cap=out.xp_remaining*2;
        let repaired=u32::from(max-remaining).min(cap);
        let spent=(repaired*out.xp_remaining)/cap;
        s.durability=Some(remaining+repaired as u16);
        out.repaired[i]+=repaired as u16;
        out.xp_remaining-=spent;
    }
    Some(out)
}

#[cfg(test)]
fn fixture(items:&ItemRegistry,id:crate::item::ItemId,missing:u16)->ItemStack{
    use crate::extended_enchant::ExtendedEnchantments;
    let mut s=ItemStack::new(items,id,1);
    let max=s.durability.unwrap();assert!(missing<max);s.durability=Some(max-missing);
    let mut e=ExtendedEnchantments::EMPTY;assert!(e.set(ExtendedKind::Mending,1));s.enchants.set_extended_fixture(e);s
}
#[cfg(test)]
#[test]
fn mending_kernel_odd_cost_recursion_and_malformed_refusal(){
    use crate::item::{ITEM_DIAMOND_PICKAXE,ITEM_IRON_BOOTS,ITEM_IRON_LEGGINGS};
    let r=ItemRegistry::new();
    let mut one=[None;6];one[0]=Some(fixture(&r,ITEM_DIAMOND_PICKAXE,1));
    let out=repair_orb(1,&mut one,&r,||7).unwrap();assert_eq!(out.repaired,[1,0,0,0,0,0]);assert_eq!(out.xp_remaining,1);
    let mut two=[None;6];two[0]=Some(fixture(&r,ITEM_DIAMOND_PICKAXE,3));two[5]=Some(fixture(&r,ITEM_IRON_BOOTS,1));
    // Same orb: fully repair 3 (cost one XP), then 1 (cost zero).
    let out=repair_orb(2,&mut two,&r,||0).unwrap();assert_eq!(out.repaired,[3,0,0,0,0,1]);assert_eq!(out.xp_remaining,1);
    let mut next=[None;6];next[2]=Some(fixture(&r,ITEM_IRON_LEGGINGS,9));
    let out=repair_orb(2,&mut next,&r,||0).unwrap();assert_eq!(out.repaired,[0,0,4,0,0,0]);assert_eq!(out.xp_remaining,0);
    let before=next;assert!(repair_orb(0,&mut next,&r,||panic!()).is_none());assert_eq!(next,before);
    next[2].as_mut().unwrap().durability=Some(0);let invalid=next;
    assert!(repair_orb(2,&mut next,&r,||panic!()).is_none());assert_eq!(next,invalid);
    let empty=repair_orb(7,&mut [None;6],&r,||panic!()).unwrap();assert_eq!(empty.xp_remaining,7);
    println!("MENDING_KERNEL_EXACT_OK odd_free=1 recursive_leftover=1 partial=1 invalid_atomic=1 no_eligible_no_rng=1");
}
#[cfg(test)]
#[test]
fn mending_kernel_equipped_selection_unbiased_not_inventory(){
    use crate::item::{ITEM_DIAMOND_PICKAXE,ITEM_DIAMOND_SWORD,ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS};
    let r=ItemRegistry::new();
    let base=[ITEM_DIAMOND_PICKAXE,ITEM_DIAMOND_SWORD,ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,ITEM_IRON_BOOTS].map(|id|Some(fixture(&r,id,7)));
    let mut counts=[0u32;6];
    for seed in 0..60000u64{
        let mut s=base;let mut rng=seed;
        let out=repair_orb(1,&mut s,&r,||{rng=rng.wrapping_add(0x9e3779b97f4a7c15);let mut z=rng;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)}).unwrap();
        assert_eq!(out.xp_remaining,0);assert_eq!(out.repaired.iter().sum::<u16>(),2);
        let i=out.repaired.iter().position(|&x|x>0).unwrap();counts[i]+=1;
        for j in 0..6{if j!=i{assert_eq!(base[j],s[j]);}}
    }
    assert!(counts.iter().all(|&n|(9600..=10400).contains(&n)),"{counts:?}");
    println!("MENDING_KERNEL_SELECTION_OK seeds=60000 slots=6 counts={counts:?} uniform=1");
}
