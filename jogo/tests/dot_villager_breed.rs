use std::collections::HashMap;
use jogo_voxel::{block::{AIR,STONE,COMPOSTER},building::place_bed,
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState},village::{Profession,VillagerData,VillageState},
    item::{ItemRegistry,ItemStack,ITEM_BREAD,ITEM_CARROT,ITEM_POTATO,ITEM_BEETROOT},
    villager_farm::{FarmState,PrivateInventory},villager_breed::{BreedState,digest,BABY_TICKS,PARENT_COOLDOWN,COURTSHIP_MIN,COURTSHIP_SPAN},
    village_claims::{self,Probe},village_restock::DayStamp,save::{self,SaveExtras,VillageSave},dimension::Dimension,world::World};
const PLAYER:Vec3=Vec3::new(4.5,160.,4.5);
fn fixture(spare:bool)->(World,Vec<Mob>,FarmState,IVec3){
    let mut w=World::new(84101);
    for x in 1..=14{for z in 1..=14{for y in 159..=163{w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});}}}
    let beds=[IVec3::new(4,160,10),IVec3::new(6,160,10)];
    for b in beds{assert!(place_bed(&mut w,b,0));}
    let spare_bed=IVec3::new(11,160,8);
    if spare{assert!(place_bed(&mut w,spare_bed,0));}
    let work=IVec3::new(9,160,5);w.set_block_quiet(work,COMPOSTER);
    let(mut rows,mut farm)=(Vec::new(),FarmState::default());let r=ItemRegistry::new();
    for(i,x)in [5.5,6.5].into_iter().enumerate(){
        let id=91+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,160.,5.5),id);
        m.id=id;m.state=MobState::Idle;m.think_timer=10000.;
        m.villager=Some(VillagerData::new(Some(Profession::Farmer),beds[i],beds[i],beds[i],beds[i]));
        rows.push(m);
        let mut inv=PrivateInventory::default();inv.slots[0]=Some(ItemStack::new(&r,ITEM_BREAD,3));farm.inventories.insert(id,inv);
    }
    (w,rows,farm,spare_bed)
}
fn attempt(w:&World,mobs:&mut Vec<Mob>,farm:&mut FarmState,b:&mut BreedState)->(usize,usize,usize){
    let mut started=0;
    for tick in 1..=400{
        let r=b.tick(w,mobs,farm,PLAYER,true);
        started+=r.started;
        assert!(r.probes<=64&&r.bed_searches<=1);
        if !r.births.is_empty()||r.rejected>0{return(tick,r.births.len(),r.rejected);}
    }
    panic!("cortejo sem resultado, começou {started}");
}
#[test]
fn villager_breed_java_food_order_and_excess(){
    let r=ItemRegistry::new();let mut a=PrivateInventory::default();
    a.slots[0]=Some(ItemStack::new(&r,ITEM_CARROT,11));
    a.slots[1]=Some(ItemStack::new(&r,ITEM_BREAD,2));
    let mut points=0;assert!(digest(&mut a,&mut points));
    assert_eq!(points,3);assert_eq!(a.count(ITEM_CARROT),0);assert_eq!(a.count(ITEM_BREAD),1);
    let snapshot=a.clone();assert!(!digest(&mut a,&mut points));assert_eq!(a,snapshot);assert_eq!(points,3);
    let mut b=PrivateInventory::default();b.slots[0]=Some(ItemStack::new(&r,ITEM_POTATO,5));
    b.slots[1]=Some(ItemStack::new(&r,ITEM_BEETROOT,7));let mut p=0;
    assert!(digest(&mut b,&mut p));assert_eq!(p,0);assert!(b.is_empty());
    println!("VILLAGER_BREED_FOOD_OK threshold=12 bread=4 crops=1 mixed_excess=3 slot_order=1 insufficient=1");
}
#[test]
fn villager_breed_no_free_bed_spends_food_without_child(){
    for blocked in [false,true]{
        let(mut w,mut mobs,mut farm,spare)=fixture(blocked);
        if blocked{
            let Probe::Valid(head)=village_claims::bed_head(&w,spare)else{panic!("bed");};
            w.set_block_quiet(head+IVec3::new(0,1,0),STONE);
        }
        let mut b=BreedState::default();let(tick,birth,rejected)=attempt(&w,&mut mobs,&mut farm,&mut b);
        assert!((usize::from(COURTSHIP_MIN)+1..=usize::from(COURTSHIP_MIN+COURTSHIP_SPAN)).contains(&tick));
        assert_eq!((birth,rejected,mobs.len()),(0,1,2));assert!(farm.inventories.is_empty());
        assert_eq!(b.life(91).age,0);assert_eq!(b.life(92).age,0);
    }
    println!("VILLAGER_BREED_BED_REFUSAL_OK no_bed=1 blocked=1 parents_food_spent=2 births=0 cooldown=0");
}
#[test]
fn villager_breed_unique_bed_ages_exact_ticks_and_population_limit(){
    let(mut w,mut mobs,mut farm,spare)=fixture(true);let mut b=BreedState::default();
    let(tick,birth,rejected)=attempt(&w,&mut mobs,&mut farm,&mut b);
    assert!((usize::from(COURTSHIP_MIN)+1..=usize::from(COURTSHIP_MIN+COURTSHIP_SPAN)).contains(&tick));
    assert_eq!((birth,rejected,mobs.len()),(1,0,3));assert!(farm.inventories.is_empty());
    let kid=mobs[2].id;assert_eq!(mobs[2].pos,mobs[0].pos);assert!(mobs[2].is_juvenile());
    let Probe::Valid(head)=village_claims::bed_head(&w,spare)else{panic!("bed");};
    assert_eq!(mobs[2].villager.unwrap().bed,head);assert!(mobs[2].villager.unwrap().profession.is_none());
    assert_eq!(b.life(kid).age,-BABY_TICKS);
    assert_eq!(b.life(91).age,PARENT_COOLDOWN);assert_eq!(b.life(92).age,PARENT_COOLDOWN);
    // Reconciliação normal jamais atribui profissão à criança.
    village_claims::reconcile(&w,&mut mobs,PLAYER,true,0.);
    assert!(mobs[2].villager.unwrap().profession.is_none());
    let cp=jogo_voxel::chunk::ChunkPos::new(0,0);let cold=w.remove_chunk(cp).unwrap();
    for _ in 0..100{b.tick(&w,&mut mobs,&mut farm,PLAYER,true);}
    assert_eq!(b.life(kid).age,-BABY_TICKS);w.insert_chunk(cold);
    for _ in 0..(PARENT_COOLDOWN-1){b.tick(&w,&mut mobs,&mut farm,PLAYER,false);}
    assert_eq!(b.life(91).age,1);b.tick(&w,&mut mobs,&mut farm,PLAYER,false);
    assert_eq!(b.life(91).age,0);
    for _ in 0..(BABY_TICKS-PARENT_COOLDOWN-1){b.tick(&w,&mut mobs,&mut farm,PLAYER,false);}
    assert_eq!(b.life(kid).age,-1);assert!(mobs[2].is_juvenile());
    b.tick(&w,&mut mobs,&mut farm,PLAYER,false);
    assert_eq!(b.life(kid).age,0);assert!(!mobs[2].is_juvenile());
    let r=ItemRegistry::new();
    for id in [91,92]{let mut inv=PrivateInventory::default();inv.slots[0]=Some(ItemStack::new(&r,ITEM_BREAD,3));farm.inventories.insert(id,inv);}
    let(_,birth,rejected)=attempt(&w,&mut mobs,&mut farm,&mut b);
    assert_eq!((birth,rejected,mobs.len()),(0,1,3));assert_eq!(b.serial,1);
    println!("VILLAGER_BREED_AGE_OK child=1 unique_bed=1 no_teleport=1 cooldown=6000 grow=24000 cold=100 limit=3 courtship={}",tick-1);
}
fn encode(w:&World,mobs:&[Mob],other:Option<&World>)->Vec<u8>{
    let s=VillageState::default();let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extra=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&s,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    if let Some(other)=other{let empty=SaveExtras{village:None,..extra};save::game_to_bytes_dimensions(84101,other,None,&empty,&[(w,&extra)])}
        else{save::game_to_bytes_extras(w,None,&extra)}
}
#[test]
fn villager_breed_v84_reopen_food_age_and_ids(){
    let(mut w,mut mobs,mut farm,_)=fixture(true);let mut b=BreedState::default();let r=ItemRegistry::new();
    let a=farm.inventories.get_mut(&91).unwrap();a.slots[0]=Some(ItemStack::new(&r,ITEM_CARROT,11));
    a.slots[1]=Some(ItemStack::new(&r,ITEM_BREAD,1));
    let(_,born,fail)=attempt(&w,&mut mobs,&mut farm,&mut b);assert_eq!((born,fail),(1,0));
    let kid=mobs[2].id;assert_eq!(b.life(91).food,3);
    for _ in 0..1234{b.tick(&w,&mut mobs,&mut farm,PLAYER,false);}
    assert_eq!(b.life(kid).age,-BABY_TICKS+1234);
    let expected=b.records.clone();w.restock_clock=DayStamp::new(5,0.25);
    w.villager_farm=Some(farm);w.villager_breed=Some(b);
    let bytes=encode(&w,&mobs,None);assert_eq!(save::save_version_of(&bytes),Some(84));
    let loaded=save::game_from_bytes(&bytes).unwrap();assert_eq!(loaded.village_mobs.len(),3);
    assert!(loaded.village_mobs.iter().find(|m|m.id==kid).unwrap().is_juvenile());
    assert_eq!(loaded.world.villager_breed.as_ref().unwrap().records,expected);
    let again=encode(&loaded.world,&loaded.village_mobs,None);let back=save::game_from_bytes(&again).unwrap();
    assert_eq!(back.world.villager_breed.as_ref().unwrap().records,expected);
    assert_eq!(back.world.villager_breed.as_ref().unwrap().serial,1);
    let nether=World::new_dimension(84101,Dimension::Infernal);
    let other=save::game_from_bytes(&encode(&back.world,&back.village_mobs,Some(&nether))).unwrap();
    assert!(other.world.villager_breed.is_none());
    let surface=other.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap();
    assert_eq!(surface.world.villager_breed.as_ref().unwrap().records,expected);
    // V84 outer keeps VIN8 inside; wrong version, zero serial with child,
    // duplicate/unknown records and age beyond bounds are rejected.
    let n=bytes.len();let footer=n-4-12;
    assert_eq!(&bytes[footer+8..footer+12],b"VBL4");
    assert_eq!(u32::from_le_bytes(bytes[footer+4..footer+8].try_into().unwrap()),80);
    let size=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-size;
    for (at,replace) in [(start+4,vec![2]),(start+6,0u64.to_le_bytes().to_vec()),
        (start+26,123u64.to_le_bytes().to_vec()),(start+26+8,24001i32.to_le_bytes().to_vec())]{
        let mut corrupt=bytes.clone();corrupt[at..at+replace.len()].copy_from_slice(&replace);
        let crc=jogo_voxel::texpack::crc32(&corrupt[..n-4]).to_le_bytes();corrupt[n-4..].copy_from_slice(&crc);
        assert!(save::game_from_bytes(&corrupt).is_err(),"corrupt at {at}");
    }
    let(base,rows,_,_)=fixture(true);let legacy=encode(&base,&rows,None);
    assert_ne!(save::save_version_of(&legacy),Some(84));
    let old=save::game_from_bytes(&legacy).unwrap();assert!(old.world.villager_breed.is_none());
    assert!(old.village_mobs.iter().all(|m|!m.is_juvenile()));
    println!("VILLAGER_BREED_V84_OK reopens=2 age=1 excess=3 id=1 dimension=1 corrupt=4 legacy=1 inner80=1");
}

#[test]
fn villager_breed_two_pairs_compete_for_single_spare(){
    let(mut w,_,_,_)=fixture(false);let r=ItemRegistry::new();
    let beds=[IVec3::new(2,160,12),IVec3::new(4,160,12),IVec3::new(6,160,12),IVec3::new(8,160,12),IVec3::new(10,160,12)];
    // Remove as duas camas da fixture para restar exatamente cinco.
    for p in [IVec3::new(4,160,10),IVec3::new(6,160,10)]{
        w.set_block_quiet(p,AIR);w.set_block_quiet(p+IVec3::new(0,0,-1),AIR);
    }
    for b in beds{assert!(place_bed(&mut w,b,0));}
    let mut mobs=Vec::new();let mut farm=FarmState::default();let mut breed=BreedState::default();
    for(i,x) in [4.5,5.5,11.5,12.5].into_iter().enumerate(){
        let id=101+i as u64;let mut m=Mob::new(MobKind::Villager,Vec3::new(x,160.,5.5),id);m.id=id;
        m.villager=Some(VillagerData::new(None,beds[i],beds[i],beds[i],beds[i]));m.state=MobState::Idle;
        mobs.push(m);let mut inv=PrivateInventory::default();inv.slots[0]=Some(ItemStack::new(&r,ITEM_BREAD,3));farm.inventories.insert(id,inv);
    }
    let(mut births,mut rejected)=(0,0);
    for _ in 0..400{let n=breed.tick(&w,&mut mobs,&mut farm,PLAYER,true);births+=n.births.len();rejected+=n.rejected;
        if births+rejected>=2{break;}}
    assert_eq!((births,rejected,mobs.len()),(1,1,5));assert!(farm.inventories.is_empty());
    assert_eq!(breed.serial,1);
    let Probe::Valid(head)=village_claims::bed_head(&w,beds[4])else{panic!("bed");};
    let child=mobs.iter().find(|m|m.is_juvenile()).unwrap();assert_eq!(child.villager.unwrap().bed,head);
    println!("VILLAGER_BREED_COMPETE_OK pairs=2 beds=5 births=1 refused=1 duplicate=0");
}
