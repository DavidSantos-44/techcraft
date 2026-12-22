use jogo_voxel::{
    block::{AIR,STONE,GRINDSTONE,COMPOSTER,LECTERN},
    building::place_bed,chunk::{Chunk,ChunkPos},math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState,update_mobs},
    village::{Profession,VillagerData},village_claims::{bed_head,reconcile,Probe},world::World,
    village_restock::DayStamp,item::{Inventory,ItemRegistry,ItemStack,ITEM_WHEAT},
};

const WORK:IVec3=IVec3::new(8,160,7);
const BED:IVec3=IVec3::new(8,160,10);
const POS:Vec3=Vec3::new(8.5,160.,8.5);
fn room()->World{
    let mut w=World::new(9001);
    for cx in -1..=1{for cz in -1..=1{
        let mut c=Chunk::new(ChunkPos::new(cx,cz));
        for x in 0..16{for z in 0..16{c.set(x,159,z,STONE);}}
        w.insert_chunk(c);
    }}
    w.set_block_quiet(WORK,COMPOSTER);
    assert!(place_bed(&mut w,BED,0));
    w
}
fn villager(id:u64,pos:Vec3,profession:Option<Profession>,work:IVec3,bed:IVec3)->Mob{
    let mut m=Mob::new(MobKind::Villager,pos,id);m.id=id;
    m.villager=Some(VillagerData::new(profession,bed,bed,work,bed));m
}
fn refresh(rows:&mut[Mob]){for m in rows{m.villager.as_mut().unwrap().claim_timer=0.;}}
fn row(rows:&[Mob],id:u64)->VillagerData{rows.iter().find(|m|m.id==id).unwrap().villager.unwrap()}
fn actual_trade(data:&mut VillagerData){
    let r=ItemRegistry::new();let mut inv=Inventory::new();
    inv.add(ItemStack::new(&r,ITEM_WHEAT,64),&r);
    jogo_voxel::village::execute_trade(data,0,&mut inv,&r).unwrap();
}

#[test]
fn claims_acquire_same_tick_canonical_and_section_mask(){
    let mut w=room();let Probe::Valid(head)=bed_head(&w,BED)else{panic!("bed");};
    let no_work=IVec3::new(9,160,9);
    let mut a=vec![villager(10,POS,None,no_work,BED),villager(20,POS,None,no_work,head)];
    let c=reconcile(&w,&mut a,POS,true,0.);
    assert_eq!(c.work_owner(WORK),Some(10));assert_eq!(c.bed_owner(head),Some(10));
    assert_eq!(row(&a,10).profession,Some(Profession::Farmer));assert!(row(&a,20).profession.is_none());
    assert_eq!(c.bed_for(&w,20,&row(&a,20)),None);
    assert!(c.search.sections_considered>c.search.sections_scanned);
    let naive=u64::from(c.search.sections_considered)*4096;
    assert!(u64::from(c.search.cells_scanned)<naive);
    let second=IVec3::new(11,160,7);let bed2=IVec3::new(11,160,10);
    w.set_block_quiet(second,COMPOSTER);assert!(place_bed(&mut w,bed2,0));refresh(&mut a);
    let c2=reconcile(&w,&mut a,POS,true,0.);
    assert_eq!(c2.work_owner(second),Some(20));assert_ne!(row(&a,10).bed,row(&a,20).bed);
    assert!(c2.bed_for(&w,20,&row(&a,20)).is_some());
    println!("VILLAGER_CLAIMS_SAME_TICK_OK stations=2 beds=2 no_duplicates=1 canonical=1 sections_considered={} sections_scanned={} cells={} naive={}",c.search.sections_considered,c.search.sections_scanned,c.search.cells_scanned,naive);
}

#[test]
fn claims_experienced_owner_restock_and_replacement_only_same_profession(){
    let mut w=room();w.restock_clock=DayStamp::new(4,0.25);
    let head=match bed_head(&w,BED){Probe::Valid(p)=>p,_=>panic!("bed")};
    let mut low=villager(5,POS,Some(Profession::Farmer),WORK,BED);
    let mut high=villager(99,POS,Some(Profession::Farmer),WORK,head);
    actual_trade(low.villager.as_mut().unwrap());
    for _ in 0..3{actual_trade(high.villager.as_mut().unwrap());}
    low.villager.as_mut().unwrap().restock_timer=0.;
    high.villager.as_mut().unwrap().restock_timer=0.;
    let mut rows=vec![low,high]; // novice first, greater ID veteran second
    let c=reconcile(&w,&mut rows,POS,true,0.);
    assert_eq!(c.work_owner(WORK),Some(99));
    update_mobs(&mut rows,&w,POS,false,1.,0.05);
    assert_eq!(row(&rows,99).uses[0],0);assert_eq!(row(&rows,5).uses[0],1);
    assert_eq!(row(&rows,5).profession,Some(Profession::Farmer)); // traded, locked
    w.set_block_quiet(WORK,AIR);w.set_block_quiet(IVec3::new(9,160,7),LECTERN);
    refresh(&mut rows);let none=reconcile(&w,&mut rows,POS,true,0.);
    assert!(!none.owns_work(99,&row(&rows,99)));
    assert_eq!(row(&rows,99).profession,Some(Profession::Farmer));assert_eq!(row(&rows,99).xp,6);
    let replacement=IVec3::new(9,160,8);w.set_block_quiet(replacement,COMPOSTER);
    refresh(&mut rows);let c2=reconcile(&w,&mut rows,POS,true,0.);
    assert_eq!(c2.work_owner(replacement),Some(99)); // highest XP gets new station
    assert_eq!(row(&rows,99).workstation,replacement);
    assert!(!c2.owns_work(5,&row(&rows,5)));
    // Untraded one relinquishes destroyed profession and may take lectern.
    let old=IVec3::new(12,160,7);w.set_block_quiet(old,GRINDSTONE);
    let mut untraded=vec![villager(1,POS,Some(Profession::Smith),old,BED)];
    w.set_block_quiet(old,AIR);
    // Remove composter candidate (leave lectern).
    w.set_block_quiet(replacement,AIR);
    let c3=reconcile(&w,&mut untraded,POS,true,0.);
    assert_eq!(row(&untraded,1).profession,Some(Profession::Librarian));
    assert!(c3.owns_work(1,&row(&untraded,1)));
    println!("VILLAGER_CLAIMS_XP_OK winner=99 loser_stock=1 new_station=1 traded_locked=1 untraded_reassigned=1");
}

#[test]
fn claims_cold_not_air_and_no_false_sleep(){
    let mut w=room();
    let cold=ChunkPos::new(1,0);let cold_work=IVec3::new(18,160,7);
    w.set_block_quiet(cold_work,COMPOSTER);
    let mut rows=vec![villager(1,POS,Some(Profession::Farmer),cold_work,BED)];
    let saved=w.remove_chunk(cold).unwrap();
    reconcile(&w,&mut rows,POS,true,0.);
    assert_eq!(row(&rows,1).workstation,cold_work);assert_eq!(row(&rows,1).profession,Some(Profession::Farmer));
    w.insert_chunk(saved);w.set_block_quiet(cold_work,AIR);
    // AIR now known, untraded may claim different job block, not the cold one.
    w.set_block_quiet(WORK,AIR);let other=IVec3::new(9,160,7);w.set_block_quiet(other,LECTERN);
    refresh(&mut rows);reconcile(&w,&mut rows,POS,true,0.);
    assert_eq!(row(&rows,1).profession,Some(Profession::Librarian));
    let head=match bed_head(&w,BED){Probe::Valid(p)=>p,_=>panic!("bed")};
    let rest=Vec3::new(head.x as f32+0.5,head.y as f32,head.z as f32+0.5);
    rows[0].pos=rest;
    rows.push(villager(2,rest,None,other,head));
    update_mobs(&mut rows,&w,POS,false,-0.8,0.);
    assert_eq!(rows[0].state,MobState::Sleep);assert_ne!(rows[1].state,MobState::Sleep);
    // Amanheceu: não fica no estado Sleep esperando o timer de passeio.
    rows[0].think_timer=5.;
    update_mobs(&mut rows,&w,POS,false,0.8,0.);
    assert_ne!(rows[0].state,MobState::Sleep);
    rows[0].pos=rest+Vec3::new(0.,1.2,0.);
    update_mobs(&mut rows,&w,POS,false,-0.8,0.);
    assert_ne!(rows[0].state,MobState::Sleep);
    rows[0].pos=rest;w.set_block_quiet(head,AIR);refresh(&mut rows);
    update_mobs(&mut rows,&w,POS,false,-0.8,0.);
    assert!(rows.iter().all(|m|m.state!=MobState::Sleep));
    println!("VILLAGER_CLAIMS_COLD_SLEEP_OK cold_retained=1 missing_changed=1 one_sleeper=1 vertical=1 broken=1 wake=1");
}

#[test]
fn claims_release_dead_owner_and_preserve_cold_border_bed(){
    let mut w=room();
    let Probe::Valid(old_head)=bed_head(&w,BED)else{panic!("bed");};
    w.set_block_quiet(BED,AIR);w.set_block_quiet(old_head,AIR);
    let foot=IVec3::new(15,160,9);
    let facing=(0..4).find(|&f|jogo_voxel::block::facing_offset(f)==(1,0)).unwrap();
    assert!(place_bed(&mut w,foot,facing));
    let Probe::Valid(head)=bed_head(&w,foot)else{panic!("bed");};
    assert_eq!(head,IVec3::new(16,160,9));
    let pos=Vec3::new(15.5,160.,9.5);
    let mut rows=vec![villager(5,pos,Some(Profession::Farmer),WORK,foot),
        villager(6,pos,Some(Profession::Farmer),WORK,head)];
    let chunk=w.remove_chunk(ChunkPos::new(1,0)).unwrap();
    assert_eq!(bed_head(&w,foot),Probe::Cold);
    update_mobs(&mut rows,&w,pos,false,-0.8,0.);
    assert!(rows.iter().all(|m|m.state!=MobState::Sleep));
    assert_eq!(row(&rows,5).bed,foot);assert_eq!(row(&rows,6).bed,head);
    w.insert_chunk(chunk);
    let c=reconcile(&w,&mut rows,pos,false,0.);
    assert_eq!(c.bed_owner(head),Some(5));
    update_mobs(&mut rows,&w,pos,false,-0.8,0.);
    assert_eq!(rows.iter().filter(|m|m.state==MobState::Sleep).count(),1);
    rows[0].health=0.;
    let c=reconcile(&w,&mut rows,pos,false,0.);
    assert_eq!(c.bed_owner(head),Some(6));assert_eq!(c.work_owner(WORK),Some(6));
    println!("VILLAGER_CLAIMS_RELEASE_OK border_cold=1 owner=5 dead_release=1 successor=6 sleepers=1");
}
