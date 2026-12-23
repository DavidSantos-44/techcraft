use jogo_voxel::{
    block::{STONE,WATER},cod::{CodFleet,CodRecord,FishSpecies,BucketFishHealth},pufferfish::PuffState,
    item::*,math::{IVec3,Vec3,Aabb},world::World,survival::{GameMode,SurvivalState},shell::Difficulty,
    mobs::{Mob,MobKind},save::{PlayerSave,game_to_bytes,game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_FISH_SPECIES,SAVE_VERSION_PUFFERFISH},
};
const POS:Vec3=Vec3::new(8.5,80.3,8.5);
const DIR:Vec3=Vec3::new(0.,0.,-1.);
const EYE:Vec3=Vec3::new(8.5,80.5,11.5);
fn world()->World{
    let mut w=World::new(19);
    for x in 6..=10{for z in 6..=10{
        w.set_block_quiet(IVec3::new(x,79,z),STONE);
        w.set_block_quiet(IVec3::new(x,80,z),WATER);
    }}w
}
fn record(id:u32,species:FishSpecies,puff:PuffState,health:u8)->CodRecord{
    CodRecord{species,puff,tropical:None,id,pos:POS,yaw:0.,health,name:ItemName::new(match species{FishSpecies::Cod=>"Nemo",FishSpecies::Salmon=>"Rio",FishSpecies::Pufferfish=>"Bola",FishSpecies::Tropical=>"Tropical"})}
}
fn player_at(x:f32)->Aabb{Aabb{min:Vec3::new(x-0.3,80.,8.2),max:Vec3::new(x+0.3,81.8,8.8)}}
fn inv(reg:&ItemRegistry,item:ItemId)->Inventory{
    let mut i=Inventory::new();i.slots[0]=Some(ItemStack::new(reg,item,1));i
}
#[test]
fn puffer_threat_contact_exact_thresholds_water_and_mob_immunity(){
    let w=world();let mut f=CodFleet::default();
    assert!(f.restore(&[record(1,FishSpecies::Pufferfish,PuffState::Small,3)]));
    let squid=Mob::new(MobKind::Squid,POS,25);
    let pig=Mob::new(MobKind::Pig,Vec3::new(10.5,80.,8.5),26);
    assert!(f.puff_tick(&w,POS,0.05,None,&[squid],Difficulty::Normal).is_empty());
    assert_eq!(f.records().next().unwrap().puff,PuffState::Small);
    assert!(f.puff_tick(&w,POS,0.05,None,&[pig.clone()],Difficulty::Normal).is_empty());
    assert_eq!(f.records().next().unwrap().puff,PuffState::Medium);
    for _ in 0..40{assert!(f.puff_tick(&w,POS,0.05,None,&[pig.clone()],Difficulty::Normal).is_empty());}
    assert_eq!(f.records().next().unwrap().puff,PuffState::Full);
    // 1-cell-deep water still touches a full-size puffer; no fake suffocation.
    for _ in 0..90{assert!(f.tick(&w,POS,0.1).is_empty());}
    assert_eq!(f.records().count(),1);
    let r=*f.records().next().unwrap();assert_eq!(r.health,3);
    // Contact and cooldown tested with a known stationary target.
    assert!(f.restore(&[record(1,FishSpecies::Pufferfish,PuffState::Medium,3)]));
    let h=f.puff_tick(&w,POS,0.05,Some(player_at(9.5)),&[],Difficulty::Normal);
    assert_eq!(h.len(),1);assert_eq!(h[0].damage,2.);assert_eq!(h[0].poison_ticks,60);assert_eq!(h[0].target,None);
    for _ in 0..9{assert!(f.puff_tick(&w,POS,0.05,Some(player_at(9.5)),&[],Difficulty::Normal).is_empty());}
    assert_eq!(f.puff_tick(&w,POS,0.05,Some(player_at(9.5)),&[],Difficulty::Normal)[0].damage,2.);
    assert!(f.restore(&[record(1,FishSpecies::Pufferfish,PuffState::Full,3)]));
    let h=f.puff_tick(&w,POS,0.05,Some(player_at(9.5)),&[],Difficulty::Easy);
    assert_eq!((h[0].damage,h[0].poison_ticks),(2.5,120));
    assert!(f.restore(&[record(1,FishSpecies::Pufferfish,PuffState::Full,3)]));
    let contact_pig=Mob::new(MobKind::Pig,POS,27);let glow=Mob::new(MobKind::GlowSquid,POS,29);
    let h=f.puff_tick(&w,POS,0.05,None,&[contact_pig,glow],Difficulty::Normal);
    assert_eq!(h.len(),1);assert_eq!(h[0].target,Some(contact_pig.id));assert_eq!((h[0].damage,h[0].poison_ticks),(3.,120));
    assert!(f.restore(&[record(1,FishSpecies::Pufferfish,PuffState::Full,3)]));
    for _ in 0..62{assert!(f.puff_tick(&w,POS,0.05,None,&[],Difficulty::Normal).is_empty());}
    assert_eq!(f.records().next().unwrap().puff,PuffState::Medium);
    for _ in 0..40{assert!(f.puff_tick(&w,POS,0.05,None,&[],Difficulty::Normal).is_empty());}
    assert_eq!(f.records().next().unwrap().puff,PuffState::Small);
    println!("PUFFER_FLEET_OK threat=1 aquatic_refused=1 contact=1 easy=2.5 mob=1 cooldown=10 wet_full=1");
}

#[test]
fn puffer_v99_live_state_bucket_reset_and_v96_exact(){
    let reg=ItemRegistry::new();assert_eq!(reg.max_stack(ITEM_PUFFERFISH_BUCKET),1);
    let mut w=world();
    let cod=record(1,FishSpecies::Cod,PuffState::Small,2);
    let salmon=record(2,FishSpecies::Salmon,PuffState::Small,1);
    let puffer=record(3,FishSpecies::Pufferfish,PuffState::Full,2);
    assert!(w.set_cod_records(&[cod,salmon]));let before=world_to_bytes(&w);assert_eq!(save_version_of(&before),Some(SAVE_VERSION_FISH_SPECIES));
    assert!(w.set_cod_records(&[cod,salmon,puffer]));let bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_PUFFERFISH));
    let back=game_from_bytes(&bytes).unwrap();assert_eq!(back.world.cod_records(),&[cod,salmon,puffer]);
    assert_eq!(world_to_bytes(&back.world),bytes);
    let strip=|b:&[u8]|{let f=b.len()-16;let len=u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize;
        let mut x=b[..f-len].to_vec();x[4..8].copy_from_slice(&b[f+4..f+8]);let crc=jogo_voxel::texpack::crc32(&x);x.extend_from_slice(&crc.to_le_bytes());x};
    assert!(game_from_bytes(&strip(&bytes)).is_err());
    let f=bytes.len()-16;let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    assert_eq!(&bytes[start..start+4],b"PFR1");
    for offset in [0,4,8,12,16,17,21]{
        let mut bad=bytes.clone();bad[start+offset]^=0x80;let end=bad.len()-4;let crc=jogo_voxel::texpack::crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err());
    }
    let mut f=CodFleet::default();assert!(f.restore(&[puffer]));
    let mut s=SurvivalState::new();s.inventory=inv(&reg,ITEM_WATER_BUCKET);
    let got=f.capture_selected_mode(&w,&mut s.inventory,&reg,EYE,DIR,GameMode::Survival).unwrap();
    assert_eq!(got.item,ITEM_PUFFERFISH_BUCKET);let bucket=s.inventory.held().unwrap();assert_eq!(bucket.name,puffer.name);assert_eq!(bucket.fish_bucket_health,BucketFishHealth::new(2));
    assert!(w.set_cod_records(&[cod,salmon]));let p=PlayerSave::new(EYE,0.,0.,EYE,s);
    let carried=game_to_bytes(&w,Some(&p),&Default::default());assert_eq!(save_version_of(&carried),Some(SAVE_VERSION_PUFFERFISH));
    let mut back=game_from_bytes(&carried).unwrap();assert_eq!(game_to_bytes(&back.world,back.player.as_ref(),&back.furnaces),carried);
    let mut s=back.player.take().unwrap().survival;assert_eq!(s.inventory.held(),Some(bucket));
    assert!(f.restore(&[]));f.release_selected(&mut w,&mut s.inventory,&reg,POS.block_pos()).unwrap();
    let release=*f.records().next().unwrap();assert_eq!(release.species,FishSpecies::Pufferfish);assert_eq!(release.puff,PuffState::Small);
    assert_eq!(release.health,2);assert_eq!(release.name,puffer.name);
    assert_eq!(s.inventory.held().unwrap().item,ITEM_BUCKET);
    assert!(w.set_cod_records(&f.archive()));let b=world_to_bytes(&w);assert_eq!(game_from_bytes(&b).unwrap().world.cod_records(),&[release]);
    s.inventory=inv(&reg,ITEM_WATER_BUCKET);assert!(f.capture_selected_mode(&w,&mut s.inventory,&reg,EYE,DIR,GameMode::Creative).is_some());
    assert_eq!(s.inventory.held().unwrap().item,ITEM_WATER_BUCKET);assert!(s.inventory.slots.iter().any(|x|*x==Some(bucket)));
    s.inventory.selected=s.inventory.slots.iter().position(|x|*x==Some(bucket)).unwrap();
    f.release_selected_mode(&mut w,&mut s.inventory,&reg,POS.block_pos(),GameMode::Creative).unwrap();assert_eq!(s.inventory.held(),Some(bucket));
    assert_eq!(f.records().next().unwrap().puff,PuffState::Small);
    assert!(w.set_cod_records(&[cod,salmon]));assert_eq!(world_to_bytes(&w),before);
    // Plain creative catalog bucket must be V99 even without extra health.
    let mut s=SurvivalState::new();s.inventory=inv(&reg,ITEM_PUFFERFISH_BUCKET);
    let p=PlayerSave::new(EYE,0.,0.,EYE,s);let plain=game_to_bytes(&w,Some(&p),&Default::default());
    assert_eq!(save_version_of(&plain),Some(SAVE_VERSION_PUFFERFISH));assert!(game_from_bytes(&strip(&plain)).is_err());
    println!("PUFFER_V99_OK puff_saved=1 bucket_reset=1 health=1 name=1 creative=1 reopens=3 strip=2 corrupt=7 legacy96=exact");
}
