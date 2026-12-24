use jogo_voxel::{
    block::{STONE,WATER},cod::{CodFleet,CodRecord,FishSpecies,BucketFishHealth},pufferfish::PuffState,
    tropical_fish::{TropicalVariant,untagged},dye_palette::DyeColor as C,item::*,math::{IVec3,Vec3},
    world::World,survival::{GameMode,SurvivalState},save::{PlayerSave,game_to_bytes,game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_PUFFERFISH,SAVE_VERSION_TROPICAL_FISH},
};
const POS:Vec3=Vec3::new(8.5,80.3,8.5);
const EYE:Vec3=Vec3::new(8.5,80.5,11.5);
const DIR:Vec3=Vec3::new(0.,0.,-1.);
fn world()->World{
    let mut w=World::new(21);
    for x in 6..=11{for z in 6..=11{w.set_block_quiet(IVec3::new(x,79,z),STONE);w.set_block_quiet(IVec3::new(x,80,z),WATER);}}
    w
}
fn tropical(id:u32,v:TropicalVariant)->CodRecord{CodRecord{species:FishSpecies::Tropical,puff:PuffState::Small,tropical:Some(v),id,pos:POS,yaw:0.,health:2,name:ItemName::new("Colorido")}}
fn strip(b:&[u8])->Vec<u8>{let f=b.len()-16;let len=u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize;
    let mut x=b[..f-len].to_vec();x[4..8].copy_from_slice(&b[f+4..f+8]);let crc=jogo_voxel::texpack::crc32(&x);x.extend_from_slice(&crc.to_le_bytes());x}
#[test]
fn tropical_v102_variant_health_name_and_unmodified_v99(){
    let reg=ItemRegistry::new();let mut w=world();
    let puff=CodRecord{species:FishSpecies::Pufferfish,puff:PuffState::Full,tropical:None,id:1,pos:POS,yaw:0.,health:3,name:ItemName::new("Bola")};
    assert!(w.set_cod_records(&[puff]));let prior=world_to_bytes(&w);assert_eq!(save_version_of(&prior),Some(SAVE_VERSION_PUFFERFISH));
    let a=tropical(2,TropicalVariant::new(0,2,C::Orange,C::Blue).unwrap());
    let b=tropical(3,TropicalVariant::new(1,5,C::Black,C::Pink).unwrap());
    assert!(w.set_cod_records(&[puff,a,b]));
    let bytes=world_to_bytes(&w);assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_TROPICAL_FISH));
    let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.world.cod_records(),&[puff,a,b]);assert_eq!(world_to_bytes(&loaded.world),bytes);
    assert!(game_from_bytes(&strip(&bytes)).is_err());
    let f=bytes.len()-16;let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    assert_eq!(&bytes[start..start+4],b"TRF1");
    for offset in [0,4,8,12,16,17,21,25,26]{
        let mut bad=bytes.clone();bad[start+offset]^=0x80;let end=bad.len()-4;let crc=jogo_voxel::texpack::crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err(),"offset {offset}");
    }
    assert!(w.set_cod_records(&[puff]));assert_eq!(world_to_bytes(&w),prior);
    let mut fleet=CodFleet::default();assert!(fleet.restore(&[a]));let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    let capture=fleet.capture_selected_mode(&w,&mut s.inventory,&reg,EYE,DIR,GameMode::Survival).unwrap();assert_eq!(capture.item,ITEM_TROPICAL_FISH_BUCKET);
    let bucket=s.inventory.held().unwrap();assert_eq!(bucket.name,a.name);assert_eq!(bucket.fish_bucket_health,BucketFishHealth::tropical(2,a.tropical.unwrap()));
    let p=PlayerSave::new(EYE,0.,0.,EYE,s);
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_TROPICAL_FISH));
    let back=game_from_bytes(&bytes).unwrap();assert_eq!(back.player.as_ref().unwrap().survival.inventory.held(),Some(bucket));
    assert!(game_from_bytes(&strip(&bytes)).is_err());
    let mut s=back.player.unwrap().survival;
    let release=fleet.release_selected_mode(&mut w,&mut s.inventory,&reg,POS.block_pos(),GameMode::Creative).unwrap();
    let r=*fleet.records().next().unwrap();assert_eq!(r.id,release.id);assert_eq!(r.tropical,a.tropical);assert_eq!(r.name,a.name);assert_eq!(r.health,a.health);assert_eq!(s.inventory.held(),Some(bucket));
    assert_eq!(r.species.loot(),ITEM_TROPICAL_FISH);
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_TROPICAL_FISH_BUCKET,1));
    let got=fleet.release_selected_mode(&mut w,&mut s.inventory,&reg,IVec3::new(10,80,8),GameMode::Survival).unwrap();
    assert!(fleet.records().any(|r|r.id==got.id&&r.tropical.is_some()&&r.health==3));assert_eq!(s.inventory.held().unwrap().item,ITEM_BUCKET);
    println!("TROPICAL_V102_OK live=2 bucket=1 health=1 name=1 creative=1 generic=1 reopens=2 corrupt=9 stripped=2 prior99=exact");
}
#[test]
fn tropical_plain_bucket_uses_verified_variant_distribution(){
    let mut seen=std::collections::HashSet::new();
    for i in 0..22{let mut calls=0;let c=untagged(|n|{calls+=1;if n==10{0}else{assert_eq!(n,22);i}});assert_eq!(calls,2);assert!(seen.insert(c));}
    for p in 0..12{for b in 0..16{for c in 0..16{
        let mut draws=[9,p,b,c].into_iter();let v=untagged(|n|{let x=draws.next().unwrap();assert!(x<n);x});
        assert_eq!((v.body()*6+v.pattern(),v.base()as u8,v.paint()as u8),(p as u8,b as u8,c as u8));
    }}}
    println!("TROPICAL_GENERIC_OK common=22 random=3072 branch=90_10 natural=off");
}

#[test]
fn tropical_cross_dimension_storage_and_plain_guard(){
    use std::collections::HashMap;
    use jogo_voxel::{dimension::Dimension,save::{SaveExtras,game_to_bytes_dimensions_weather_ecossistema},weather::Weather,drops::DroppedItem,storage::ChestState};
    let reg=ItemRegistry::new();let mut w=world();let mut end=World::new_dimension(21,Dimension::Final);
    let a=tropical(7,TropicalVariant::new(0,5,C::Red,C::Pink).unwrap());let b=tropical(7,TropicalVariant::new(1,1,C::Blue,C::Yellow).unwrap());
    assert!(w.set_cod_records(&[a]));assert!(end.set_cod_records(&[b]));
    let mut small=ItemStack::new(&reg,ITEM_TROPICAL_FISH_BUCKET,1);small.name=a.name;small.fish_bucket_health=BucketFishHealth::tropical(1,a.tropical.unwrap());
    let mut large=small;large.fish_bucket_health=BucketFishHealth::tropical(3,b.tropical.unwrap());large.name=ItemName::new("Grande");
    let plain=ItemStack::new(&reg,ITEM_TROPICAL_FISH_BUCKET,1);
    let pos=IVec3::new(10,81,10);end.set_block_quiet(pos,jogo_voxel::block::CHEST);
    let mut chest=ChestState::new();chest.slots[3]=Some(large);chest.slots[4]=Some(plain);let es=HashMap::from([(pos,chest)]);
    assert!(end.set_drop_records(&[DroppedItem::new(small,EYE,Vec3::ZERO)],&reg).is_ok());
    let mut player=SurvivalState::new();player.set_offhand(Some(large),&reg).unwrap();let p=PlayerSave::new(EYE,0.,0.,EYE,player);
    let x=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let y=SaveExtras{furnaces:x.furnaces,chests:&es,button_timers:x.button_timers,enchanting:x.enchanting,anvils:x.anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_dimensions_weather_ecossistema(21,&w,Some(&p),&x,&[(&end,&y)],&Weather::new(21),None);
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_TROPICAL_FISH));
    assert_eq!(g.world.cod_records(),&[a]);assert_eq!(g.player.unwrap().survival.offhand(),Some(large));
    let d=g.others.iter().find(|d|d.dimension==Dimension::Final).unwrap();assert_eq!(d.world.cod_records(),&[b]);
    assert_eq!(d.chests[&pos].slots[3],Some(large));assert_eq!(d.chests[&pos].slots[4],Some(plain));assert_eq!(d.world.drop_records()[0].stack,small);
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(plain);let p=PlayerSave::new(EYE,0.,0.,EYE,s);
    let plain=game_to_bytes(&world(),Some(&p),&Default::default());assert_eq!(save_version_of(&plain),Some(SAVE_VERSION_TROPICAL_FISH));
    assert!(game_from_bytes(&strip(&plain)).is_err());
    println!("TROPICAL_STORAGE_OK dims_same_id=2 chest=2 drop=1 offhand=1 plain=guard");
}
