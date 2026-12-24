#![cfg(all(feature="experimental-kelp-core",not(feature="render")))]
use jogo_voxel::{block::{AIR,GLASS,STONE,WATER},item::{Inventory,ItemRegistry,ItemStack,ITEM_KELP,ITEM_STONE},
    kelp_core::{KelpWaterQa,State},math::{IVec3,Vec3},survival::GameMode};
fn at(y:i32)->IVec3{IVec3::new(8,y,8)}

#[test]
fn support_collapse_large_chain_pickup_delay_partial_inventory(){
    const SEED:u64=130026;
    let items=ItemRegistry::new();let mut q=KelpWaterQa::new(SEED);
    let support=at(89);q.fixture_set(at(88),STONE);q.fixture_set(support,STONE);
    for y in 90..220{q.fixture_set(at(y),WATER);}
    let mut planting=Inventory::new();
    for (slot,count) in [64u8,64,2].into_iter().enumerate(){planting.slots[slot]=Some(ItemStack::new(&items,ITEM_KELP,count));}
    for (i,y) in (90..220).enumerate(){
        planting.set_selected(i/64);
        assert_eq!(q.place_selected(at(y),0,&mut planting,GameMode::Survival,&items),Ok(State::Head(0)));
    }
    assert_eq!(planting.count_item(ITEM_KELP),0);
    assert_eq!(q.plant(at(219)),Some(State::Head(0)));
    assert_eq!(q.plant(at(90)),Some(State::Body));
    let initial=q.checkpoint().unwrap();
    let mut q=KelpWaterQa::reopen_checkpoint(&initial,SEED).unwrap();
    assert_eq!(q.checkpoint().unwrap(),initial);
    // Intact support does not drop. Unknown support isn't guessed and
    // this inconsistent checkpoint cannot be saved as a valid plant.
    assert!(q.support_drops(support,0,&items).is_none());
    q.fixture_set(support,GLASS);
    assert!(q.support_drops(support,0,&items).is_none());
    assert_eq!(q.plant(at(90)),Some(State::Body));assert!(q.checkpoint().is_err());
    // Known broken support: materialized 130 parts collapse once.
    q.fixture_set(support,AIR);
    let mut drops=q.support_drops(support,0,&items).unwrap();
    assert_eq!(drops.iter().map(|d|d.stack.count).collect::<Vec<_>>(),[64,64,2]);
    assert!(drops.iter().all(|d|d.stack.item==ITEM_KELP&&d.pickup_delay>0.));
    assert!(q.support_drops(support,0,&items).is_none());
    assert!(q.harvest_drops(at(90),0,GameMode::Survival,&items).is_none());
    for y in 90..220{assert_eq!(q.plant(at(y)),None);assert_eq!(q.fixture_block(at(y)),Some(WATER));}
    let after=q.checkpoint().unwrap();
    let q=KelpWaterQa::reopen_checkpoint(&after,SEED).unwrap();
    assert_eq!(q.checkpoint().unwrap(),after);
    assert_ne!(after,initial);
    // Unchanged real drop collection. Player feet fixed at the floor
    // below the former support; one space in a kelp pile, all else full.
    let player_pos=Vec3::new(8.5,89.,8.5);
    let mut inv=Inventory::new();inv.slots.fill(Some(ItemStack::new(&items,ITEM_STONE,64)));
    inv.slots[0]=Some(ItemStack::new(&items,ITEM_KELP,63));
    for _ in 0..9{assert_eq!(q.update_drops(&mut drops,player_pos,&mut inv,&items,0.05),0);}
    assert_eq!(drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>(),130);
    let mut picked=0;
    for _ in 0..4{picked+=q.update_drops(&mut drops,player_pos,&mut inv,&items,0.05);}
    assert_eq!(picked,1);assert_eq!(inv.count_item(ITEM_KELP),64);
    assert_eq!(drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>(),129);
    assert_eq!(q.update_drops(&mut drops,player_pos,&mut inv,&items,0.05),0);
    inv.slots[1]=None;inv.slots[2]=None;inv.slots[3]=None;
    assert_eq!(q.update_drops(&mut drops,player_pos,&mut inv,&items,0.05),129);
    assert!(drops.is_empty());assert_eq!(inv.count_item(ITEM_KELP),193);
    assert_eq!(q.update_drops(&mut drops,player_pos,&mut inv,&items,0.05),0);
    println!("KELP_SUPPORT_DROP_OK chain=130 stacks=3 delay_ticks=9 partial=1 rest=129 duplicate=0 water=130 reopens=2 unknown_support_refused=1 native_ids=0");
}
