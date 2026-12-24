use jogo_voxel::{block::{AIR,COMPOSTER,STONE},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_WHEAT,Inventory},
    mobs::{Mob,MobKind,update_mobs},village::{VillagerData,Profession,VillageState,RESTOCK_SECS,execute_trade},
    village_restock::{DayStamp,DailyRestock,tick_daily,can_access,used_today},world::World,sky::DayCycle,
    save::{SaveExtras,VillageSave,game_to_bytes_extras,game_to_bytes_dimensions,game_from_bytes,save_version_of,SAVE_VERSION_VILLAGER_RESTOCK},
    dimension::Dimension};
use std::collections::HashMap;
const WORK:IVec3=IVec3::new(8,160,8);
const POS:Vec3=Vec3::new(8.5,160.,10.5);
fn sample(day:u64,phase:f32)->DayStamp{DayStamp::new(day,phase).unwrap()}
fn room()->(World,VillagerData){
    let mut w=World::new(62101);
    for x in 6..=10{for z in 6..=12{for y in 159..=163{
        w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});
    }}}
    w.set_block_quiet(WORK,COMPOSTER);
    let d=VillagerData::new(Some(Profession::Farmer),WORK,WORK,WORK,WORK);
    (w,d)
}
fn sell(v:&mut VillagerData){
    let r=ItemRegistry::new();let mut i=Inventory::new();
    i.add(ItemStack::new(&r,ITEM_WHEAT,64),&r);execute_trade(v,0,&mut i,&r).unwrap();
}

#[test]
fn aldeao_restock_dia_limite_e_estacao_real(){
    let (mut w,mut d)=room();let day=sample(4,0.25);
    assert!(can_access(&w,&d,POS));
    sell(&mut d);
    assert_eq!(d.restock_timer,RESTOCK_SECS);
    assert!(!tick_daily(&w,&mut d,POS,100.,true,day));
    assert!(tick_daily(&w,&mut d,POS,60.1,true,day));
    assert_eq!(used_today(&d,day),1);assert_eq!(d.uses[0],0);
    sell(&mut d);assert!(tick_daily(&w,&mut d,POS,161.,true,day));
    sell(&mut d);assert!(!tick_daily(&w,&mut d,POS,1000.,true,day));
    assert_eq!(d.uses[0],1);assert_eq!(used_today(&d,day),2);
    assert!(!tick_daily(&w,&mut d,POS,1000.,false,sample(4,0.75)));
    let morning=sample(5,0.1);
    w.set_block_quiet(WORK,AIR);assert!(!tick_daily(&w,&mut d,POS,10.,true,morning));
    w.set_block_quiet(WORK,COMPOSTER);
    w.set_block_quiet(IVec3::new(8,160,9),STONE);
    w.set_block_quiet(IVec3::new(8,161,9),STONE);
    assert!(!can_access(&w,&d,POS));assert!(!tick_daily(&w,&mut d,POS,10.,true,morning));
    assert!(!can_access(&World::new(62101),&d,POS));
    w.set_block_quiet(IVec3::new(8,160,9),AIR);w.set_block_quiet(IVec3::new(8,161,9),AIR);
    assert!(tick_daily(&w,&mut d,POS,0.,true,morning));
    assert_eq!(used_today(&d,morning),1);
    // Sem estoque usado não gasta a segunda reposição.
    assert!(!tick_daily(&w,&mut d,POS,200.,true,morning));assert_eq!(used_today(&d,morning),1);
    let mut sun=DayCycle{time_of_day:0.99,day_index:10,day_length_secs:600.,..Default::default()};
    sun.advance(12.);assert_eq!(sun.day_index,11);
    sun.time_of_day=0.75;
    assert_eq!(jogo_voxel::building::try_sleep(&mut sun,false),jogo_voxel::building::SleepResult::Slept);
    assert_eq!(sun.day_index,12);
    println!("RESTOCK_DAY_OK day_limit=2 third_blocked=1 night=1 missing=1 wall=1 cold=1 morning=1 sleep=1");
}

#[test]
fn aldeao_restock_dia_codec_preserva_intervalo_dimensao_e_legado(){
    let (mut w,mut d)=room();let day=sample(7,0.31);
    sell(&mut d);assert!(tick_daily(&w,&mut d,POS,161.,true,day));
    sell(&mut d);assert!(tick_daily(&w,&mut d,POS,161.,true,day));
    sell(&mut d);assert!(!tick_daily(&w,&mut d,POS,17.,true,day));
    let timer=d.restock_timer;
    let mut a=Mob::new(MobKind::Villager,POS,7);a.villager=Some(d);
    let rows=[a];let state=VillageState::default();
    let furnaces=HashMap::new();let chests=HashMap::new();let timers=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,
        anvils:&anvils,brewing:None,tech:None,village:Some(VillageSave{state:&state,mobs:&rows}),
        endgame:None,structures:None,wither:None,beacons:None};
    let legacy=game_to_bytes_extras(&w,None,&extra);
    assert_ne!(save_version_of(&legacy),Some(SAVE_VERSION_VILLAGER_RESTOCK));
    assert!(game_from_bytes(&legacy).unwrap().village_mobs[0].villager.unwrap().daily_restock.is_none());
    w.restock_clock=Some(day);
    let bytes=game_to_bytes_extras(&w,None,&extra);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_VILLAGER_RESTOCK));
    let loaded=game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.restock_clock,Some(day));
    let mut got=loaded.village_mobs[0].villager.unwrap();
    assert_eq!(got.daily_restock,Some(DailyRestock{day:7,count:2}));
    assert_eq!(got.restock_timer.to_bits(),timer.to_bits());
    assert_eq!(got.xp,d.xp);assert_eq!(got.uses,d.uses);
    assert!(!tick_daily(&loaded.world,&mut got,POS,1000.,true,day));
    assert!(tick_daily(&loaded.world,&mut got,POS,200.,true,sample(8,0.1)));
    let nether=World::new_dimension(62101,Dimension::Infernal);
    let empty=SaveExtras{village:None,..extra};
    let bytes2=game_to_bytes_dimensions(62101,&nether,None,&empty,&[(&w,&extra)]);
    let back=game_from_bytes(&bytes2).unwrap();
    assert_eq!(back.world.restock_clock,None);
    let surface=back.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap();
    assert_eq!(surface.world.restock_clock,Some(day));
    assert_eq!(surface.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:7,count:2}));
    // Candidato corrompido com CRC correto não pode resetar contador.
    let mut corrupt=bytes;
    let n=corrupt.len();let footer=n-4-12;
    let size=u32::from_le_bytes(corrupt[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-size;
    for (offset,bad) in [(start+4,2u8),(start+38,3u8)]{
        let mut b=corrupt.clone();b[offset]=bad;
        let crc=jogo_voxel::texpack::crc32(&b[..n-4]).to_le_bytes();b[n-4..].copy_from_slice(&crc);
        assert!(game_from_bytes(&b).is_err());
    }
    corrupt[start+30..start+38].copy_from_slice(&8u64.to_le_bytes());
    let crc=jogo_voxel::texpack::crc32(&corrupt[..n-4]).to_le_bytes();corrupt[n-4..].copy_from_slice(&crc);
    assert!(game_from_bytes(&corrupt).is_err());
    println!("RESTOCK_CODEC_OK v62=1 timer_exact=1 cap=2 dimensions=2 reopens=2 legacy=1 corruption=3");
}

#[test]
fn aldeao_restock_dia_usa_o_tick_real_da_ia(){
    let (mut w,mut d)=room();w.restock_clock=Some(sample(9,0.25));
    sell(&mut d);d.restock_timer=0.;
    let mut a=Mob::new(MobKind::Villager,POS,9);a.villager=Some(d);
    let mut mobs=vec![a];
    update_mobs(&mut mobs,&w,POS,false,1.,0.05);
    assert_eq!(mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:9,count:1}));
    assert_eq!(mobs[0].villager.unwrap().uses[0],0);
    println!("RESTOCK_AI_OK tick=1 work=1 count=1");
}
