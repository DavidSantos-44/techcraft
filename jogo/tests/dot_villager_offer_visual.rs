use jogo_voxel::{item::{ItemRegistry,ItemStack,ITEM_EMERALD,ITEM_WHEAT,ITEM_BREAD,ITEM_CARROT,ITEM_DIAMOND_PICKAXE,ItemName},
    math::IVec3,village::{Profession,VillagerData},villager_offer_visual::OfferVisual};
fn farmer()->VillagerData{
    let mut d=VillagerData::new(Some(Profession::Farmer),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0));
    d.level=2;d.xp=10;d
}
#[test]
fn villager_offer_visual_cycles_every_40_ticks_no_trade(){
    let mut d=farmer();let r=ItemRegistry::new();let held=ItemStack::new(&r,ITEM_EMERALD,1);
    let mut visual=OfferVisual::default();let first=visual.step(Some((91,&d)),Some(held)).unwrap();
    assert_eq!((first.offer,first.result,first.count),(1,ITEM_BREAD,6));
    for _ in 0..39{assert_eq!(visual.step(Some((91,&d)),Some(held)),Some(first));}
    let second=visual.step(Some((91,&d)),Some(held)).unwrap();
    assert_eq!((second.offer,second.result,second.count),(3,ITEM_CARROT,6));
    for _ in 0..39{assert_eq!(visual.step(Some((91,&d)),Some(held)),Some(second));}
    assert_eq!(visual.step(Some((91,&d)),Some(held)),Some(first));
    assert_eq!(d.xp,10);assert_eq!(d.uses,[0;10]);assert_eq!(held.count,1);
    d.uses[1]=16;assert_eq!(visual.step(Some((91,&d)),Some(held)),Some(second));
    d.uses[3]=12;assert_eq!(visual.step(Some((91,&d)),Some(held)),None);
    assert_eq!(d.uses[1],16);assert_eq!(d.uses[3],12);
    println!("VILLAGER_OFFER_VISUAL_CYCLE_OK interval=40 choices=2 sold_out=1 xp_unchanged=1 item_unchanged=1");
}
#[test]
fn villager_offer_visual_guards_switches_customer_and_unlocked(){
    let mut d=farmer();let r=ItemRegistry::new();let held=ItemStack::new(&r,ITEM_EMERALD,1);
    let mut v=OfferVisual::default();
    for _ in 0..41{v.step(Some((91,&d)),Some(held));}assert_eq!(v.shown().unwrap().offer,3);
    assert_eq!(v.step(Some((92,&d)),Some(held)).unwrap().offer,1);
    d.level=1;assert_eq!(v.step(Some((92,&d)),Some(held)).unwrap().result,ITEM_BREAD);
    for _ in 0..80{assert_eq!(v.step(Some((92,&d)),Some(held)).unwrap().result,ITEM_BREAD);}
    let wheat=ItemStack::new(&r,ITEM_WHEAT,1);let shown=v.step(Some((92,&d)),Some(wheat)).unwrap();
    // Informativo; não é uma transação nem exige os 20 trigos.
    assert_eq!(shown.result,ITEM_EMERALD);assert_eq!(wheat.count,1);
    let mut named=wheat;named.name=ItemName::new("trigo marcado");
    assert!(v.step(Some((92,&d)),Some(named)).is_none());
    assert!(v.step(Some((92,&d)),Some(ItemStack::new(&r,ITEM_DIAMOND_PICKAXE,1))).is_none());
    assert!(v.step(None,Some(held)).is_none());assert!(v.step(Some((92,&d)),None).is_none());
    d.profession=None;assert!(v.step(Some((92,&d)),Some(held)).is_none());
    println!("VILLAGER_OFFER_VISUAL_GUARDS_OK customer_reset=1 held_reset=1 locked=1 metadata=1 no_target=1 unemployed=1 count_unchanged=1");
}
