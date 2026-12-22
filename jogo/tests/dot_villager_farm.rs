use std::collections::HashMap;
use jogo_voxel::{block::{self,AIR,STONE,FARMLAND},drops::DroppedItem,
    math::{IVec3,Vec3},item::{ItemId,ItemName,ItemRegistry,ItemStack,ITEM_SEEDS,ITEM_WHEAT,ITEM_CARROT,ITEM_POTATO},
    mobs::{Mob,MobKind,MobState},village::{Profession,VillagerData,VillageState},
    village_restock::{DayStamp,DailyRestock},villager_farm::{FarmState,PrivateInventory,harvest,plant,SLOTS,MAX_WORKERS,MAX_DROP_PROBES},
    save::{self,SaveExtras,VillageSave},dimension::Dimension,world::World};
const P:IVec3=IVec3::new(8,160,8);
const POS:Vec3=Vec3::new(7.5,160.,8.5);
const PLAYER:Vec3=Vec3::new(5.5,160.,5.5);
fn fixture()->(World,Mob){
    let mut w=World::new(80101);
    for x in 4..=12{for z in 4..=12{for y in 159..=163{w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});}}}
    w.set_block_quiet(P+IVec3::new(0,-1,0),FARMLAND);
    let mut m=Mob::new(MobKind::Villager,POS,9);m.id=9;m.state=MobState::Work;m.think_timer=1000.;
    m.villager=Some(VillagerData::new(Some(Profession::Farmer),P,P,P,P));
    (w,m)
}
fn count_drops(rows:&[DroppedItem],id:ItemId)->u32{rows.iter().filter(|d|d.stack.item==id).map(|d|u32::from(d.stack.count)).sum()}
#[test]
fn villager_farm_eight_slots_partial_and_metadata(){
    let r=ItemRegistry::new();let mut inv=PrivateInventory::default();
    assert_eq!(inv.slots.len(),8);
    for s in 0..8{
        let mut a=ItemStack::new(&r,ITEM_SEEDS,if s==0{63}else{64});
        a.name=ItemName::new(&format!("Semente {s}"));inv.slots[s]=Some(a);
    }
    let mut extra=ItemStack::new(&r,ITEM_SEEDS,4);extra.name=ItemName::new("Semente 0");
    assert_eq!(inv.insert(extra),3);assert_eq!(inv.count(ITEM_SEEDS),512);
    assert_eq!(inv.insert(ItemStack::new(&r,ITEM_CARROT,2)),2);
    assert_eq!(inv.slots[0].unwrap().name,ItemName::new("Semente 0"));
    assert!(inv.valid());
    println!("VILLAGER_FARM_SLOTS_OK slots=8 inserted=1 remainder=3 full=512 metadata=1");
}
#[test]
fn villager_farm_harvest_collect_replant_three_crops_conserves_items(){
    let r=ItemRegistry::new();
    for (crop,planted,seed) in [
        (block::wheat_block(3),block::wheat_block(0),ITEM_SEEDS),
        (block::crop_block(block::CARROT_0,3),block::CARROT_0,ITEM_CARROT),
        (block::crop_block(block::POTATO_0,3),block::POTATO_0,ITEM_POTATO)
    ]{
        let(mut w,m)=fixture();w.set_block_quiet(P,crop);
        let mut state=FarmState::default();let mut drops=Vec::new();
        let first=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,true,0.25);
        assert_eq!((first.harvested,first.planted),(1,0));assert_eq!(w.get_block(P),AIR);
        let before=[ITEM_WHEAT,ITEM_SEEDS,ITEM_CARROT,ITEM_POTATO].map(|id|count_drops(&drops,id));
        assert!(count_drops(&drops,seed)>0);assert!(state.inventories.is_empty());
        // Simula chegada física das entidades do próprio loot após o
        // delay; nenhum item é fabricado por este passo de teste.
        for d in &mut drops{d.pos=m.pos+Vec3::new(0.,0.5,0.);d.pickup_delay=0.;}
        let second=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,true,0.25);
        assert_eq!((second.harvested,second.planted),(0,1));assert_eq!(w.get_block(P),planted);
        for (i,id) in [ITEM_WHEAT,ITEM_SEEDS,ITEM_CARROT,ITEM_POTATO].iter().copied().enumerate(){
            let held=state.inventories.get(&m.id).map(|v|v.count(id)).unwrap_or(0);
            assert_eq!(held+count_drops(&drops,id)+u32::from(id==seed),before[i]);
        }
        let third=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,true,0.25);
        assert_eq!((third.harvested,third.planted),(0,0));
        assert!(third.workers<=MAX_WORKERS&&third.drop_probes<=MAX_DROP_PROBES);
    }
    println!("VILLAGER_FARM_CROPS_OK crops=3 harvest=3 replant=3 consumed=3 immature=3 conserved=1");
}
#[test]
fn villager_farm_night_blocked_no_seed_and_full_drop_conserved(){
    let r=ItemRegistry::new();let(mut w,m)=fixture();
    w.set_block_quiet(P,block::wheat_block(3));let mut state=FarmState::default();let mut drops=Vec::new();
    let n=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,false,0.25);assert_eq!(n.harvested,0);
    // Parede imediatamente entre o observador e uma cultura distante.
    let mut blocked=m;blocked.pos=Vec3::new(6.5,160.,8.5);
    w.set_block_quiet(IVec3::new(7,160,8),STONE);w.set_block_quiet(IVec3::new(7,161,8),STONE);
    assert!(!harvest(&mut w,&blocked,P,&r,&mut drops));
    assert_eq!(w.get_block(P),block::wheat_block(3));assert!(drops.is_empty());
    w.set_block_quiet(P,AIR);
    assert!(!plant(&mut w,&m,P,&mut PrivateInventory::default()));assert_eq!(w.get_block(P),AIR);
    let mut inv=PrivateInventory::default();inv.slots=[Some(ItemStack::new(&r,ITEM_WHEAT,64));SLOTS];
    state.inventories.insert(m.id,inv);
    let mut d=DroppedItem::new(ItemStack::new(&r,ITEM_SEEDS,4),m.pos+Vec3::new(0.,0.5,0.),Vec3::ZERO);d.pickup_delay=0.;
    drops.push(d);let a=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,true,0.25);
    assert_eq!(a.picked,0);assert_eq!(count_drops(&drops,ITEM_SEEDS),4);
    println!("VILLAGER_FARM_GUARDS_OK night=1 wall=1 no_seed=1 full_drop=4");
}
fn encode(w:&World,mobs:&[Mob],other:Option<&World>)->Vec<u8>{
    let state=VillageState::default();
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    if let Some(other)=other{
        let empty=SaveExtras{village:None,..extras};
        save::game_to_bytes_dimensions(80101,other,None,&empty,&[(w,&extras)])
    }else{save::game_to_bytes_extras(w,None,&extras)}
}
#[test]
fn villager_farm_v80_mixed_legacy_reopen_dimensional_and_corruption(){
    let r=ItemRegistry::new();let(mut w,mut m)=fixture();
    w.restock_clock=DayStamp::new(7,0.25);m.villager.as_mut().unwrap().daily_restock=Some(DailyRestock{day:7,count:2});
    let rows=[m];let legacy=encode(&w,&rows,None);assert_eq!(save::save_version_of(&legacy),Some(62));
    assert!(save::game_from_bytes(&legacy).unwrap().world.villager_farm.is_none());
    let mut state=FarmState::default();let mut inv=PrivateInventory::default();
    let mut named=ItemStack::new(&r,ITEM_SEEDS,3);named.name=ItemName::new("Semente de David");
    inv.slots[0]=Some(named);inv.slots[7]=Some(ItemStack::new(&r,ITEM_CARROT,2));
    state.inventories.insert(m.id,inv.clone());w.villager_farm=Some(state);
    let d=DroppedItem::new(ItemStack::new(&r,ITEM_POTATO,4),POS,Vec3::ZERO);
    w.set_drop_records(&[d],&r).unwrap();
    let bytes=encode(&w,&rows,None);assert_eq!(save::save_version_of(&bytes),Some(80));
    let loaded=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.villager_farm.as_ref().unwrap().inventories[&m.id],inv);
    assert_eq!(loaded.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:7,count:2}));
    assert_eq!(loaded.world.drop_records().len(),1);assert_eq!(loaded.world.drop_records()[0].stack.count,4);
    let again=encode(&loaded.world,&loaded.village_mobs,None);
    let re=save::game_from_bytes(&again).unwrap();assert_eq!(re.world.villager_farm.as_ref().unwrap().inventories[&m.id],inv);
    assert_eq!(re.world.drop_records()[0].stack.count,4);
    let nether=World::new_dimension(80101,Dimension::Infernal);
    let mixed=encode(&w,&rows,Some(&nether));let back=save::game_from_bytes(&mixed).unwrap();
    assert!(back.world.villager_farm.is_none());
    assert_eq!(back.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap().world.villager_farm.as_ref().unwrap().inventories[&m.id],inv);
    let footer=bytes.len()-4-12;let size=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-size;
    for (offset,value) in [(start+4,2u8),(start+5,1u8),(start+10,90u8),(start+20,0u8)]{
        let mut b=bytes.clone();b[offset]=value;let n=b.len();let crc=jogo_voxel::texpack::crc32(&b[..n-4]).to_le_bytes();b[n-4..].copy_from_slice(&crc);
        assert!(save::game_from_bytes(&b).is_err(),"corrupt offset {offset}");
    }
    println!("VILLAGER_FARM_V80_OK slots=8 reopens=2 named=1 drops=4 restock62=1 dimension=1 corrupt=4 legacy=1");
}
#[test]
fn villager_farm_two_workers_one_crop_no_duplicate_and_budget(){
    let r=ItemRegistry::new();let(mut w,m)=fixture();
    w.set_block_quiet(P,block::wheat_block(3));
    let mut rows=Vec::new();
    for id in 1..=24{let mut a=m;a.id=id;rows.push(a);}
    let mut state=FarmState::default();let mut drops=Vec::new();
    let first=state.tick(&mut w,&rows,&mut drops,&r,PLAYER,true,0.25);
    assert_eq!(first.harvested,1);assert_eq!(first.planted,0);
    assert!(first.workers<=MAX_WORKERS&&first.crop_probes<=MAX_WORKERS*27&&first.drop_probes<=MAX_DROP_PROBES);
    let wheat=count_drops(&drops,ITEM_WHEAT);let seeds=count_drops(&drops,ITEM_SEEDS);
    assert!(wheat>0&&seeds>0);
    for d in &mut drops{d.pos=m.pos+Vec3::new(0.,0.5,0.);d.pickup_delay=0.;}
    let second=state.tick(&mut w,&rows,&mut drops,&r,PLAYER,true,0.25);
    assert_eq!(second.harvested,0);assert_eq!(second.planted,1);
    assert_eq!(w.get_block(P),block::wheat_block(0));
    assert_eq!(state.inventories.values().map(|v|v.count(ITEM_WHEAT)).sum::<u32>()+count_drops(&drops,ITEM_WHEAT),wheat);
    assert_eq!(state.inventories.values().map(|v|v.count(ITEM_SEEDS)).sum::<u32>()+count_drops(&drops,ITEM_SEEDS)+1,seeds);
    println!("VILLAGER_FARM_MULTI_OK villagers=24 harvest=1 plant=1 duplicate=0 workers={} cells={} drops={}",first.workers,first.crop_probes,first.drop_probes);
}

#[test]
fn villager_farm_cold_owner_retained_and_dead_removed(){
    let r=ItemRegistry::new();let(mut w,m)=fixture();let mut state=FarmState::default();
    let mut inv=PrivateInventory::default();inv.slots[0]=Some(ItemStack::new(&r,ITEM_CARROT,4));
    state.inventories.insert(m.id,inv.clone());let cp=jogo_voxel::chunk::ChunkPos::new(0,0);
    let cold=w.remove_chunk(cp).unwrap();let mut drops=Vec::new();
    let a=state.tick(&mut w,&[m],&mut drops,&r,PLAYER,true,0.25);
    assert_eq!(a.workers,0);assert_eq!(state.inventories[&m.id],inv);
    w.insert_chunk(cold);let mut dead=m;dead.health=0.;
    let b=state.tick(&mut w,&[dead],&mut drops,&r,PLAYER,true,0.25);
    assert_eq!(b.workers,0);assert!(!state.inventories.contains_key(&m.id));
    assert!(drops.is_empty());
    println!("VILLAGER_FARM_OWNER_OK cold_retained=1 dead_removed=1 duplicate=0");
}

#[test]
fn villager_farm_drop_cursor_does_not_starve_later_worker(){
    let r=ItemRegistry::new();let(mut w,m)=fixture();let mut rows=Vec::new();
    for id in 1..=24{let mut a=m;a.id=id;a.state=MobState::Idle;
        if id==24{a.pos=Vec3::new(11.5,160.,8.5);}
        rows.push(a);
    }
    let mut drops=Vec::new();
    for i in 0..384{
        let pos=if i==0{rows[23].pos+Vec3::new(0.,0.5,0.)}else{Vec3::new(4.5,160.5,4.5)};
        let mut d=DroppedItem::new(ItemStack::new(&r,ITEM_SEEDS,1),pos,Vec3::ZERO);d.pickup_delay=0.;drops.push(d);
    }
    let mut state=FarmState::default();let mut acquired=0;
    for tick in 1..=48{
        let a=state.tick(&mut w,&rows,&mut drops,&r,PLAYER,false,0.25);
        assert!(a.workers<=MAX_WORKERS&&a.drop_probes<=MAX_DROP_PROBES);
        if state.inventories.get(&24).is_some_and(|i|i.count(ITEM_SEEDS)==1){acquired=tick;break;}
    }
    assert!(acquired>0,"cursor global sincronizado impediu o último aldeão de coletar sua própria entidade");
    assert_eq!(drops.len(),383);assert_eq!(state.inventories.values().map(|v|v.count(ITEM_SEEDS)).sum::<u32>(),1);
    println!("VILLAGER_FARM_DROP_FAIR_OK villagers=24 drops=384 picked=1 steps={acquired}");
}
