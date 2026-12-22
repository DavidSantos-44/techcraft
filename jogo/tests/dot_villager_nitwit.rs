use std::collections::HashMap;
use jogo_voxel::{block::{AIR,STONE,COMPOSTER},building::place_bed,math::{IVec3,Vec3},
    mobs::{Mob,MobKind,MobState,update_mobs},village::{self,Profession,VillagerData,VillageState,TradeError},
    item::{Inventory,ItemRegistry,ItemStack,ITEM_WHEAT,ITEM_BREAD},village_claims::{self,Probe},
    save::{self,SaveExtras,VillageSave},dimension::Dimension,world::World};
const PLAYER:Vec3=Vec3::new(8.5,160.,4.5);
fn fixture()->(World,Vec<Mob>,IVec3){
    let mut w=World::new(89101);
    for x in 1..=14{for z in 1..=14{for y in 159..=163{
        w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});
    }}}
    let beds=[IVec3::new(4,160,10),IVec3::new(6,160,10)];
    for p in beds{assert!(place_bed(&mut w,p,0));}
    let work=IVec3::new(5,160,5);w.set_block_quiet(work,COMPOSTER);
    let mut a=Mob::new(MobKind::Villager,Vec3::new(5.5,160.,6.5),91);
    a.id=91;a.think_timer=1000.;a.villager=Some(VillagerData::qa_nitwit(beds[0],beds[0],beds[0]));
    let mut b=Mob::new(MobKind::Villager,Vec3::new(7.5,160.,6.5),92);
    b.id=92;b.think_timer=1000.;b.villager=Some(VillagerData::new(None,beds[1],beds[1],beds[1],beds[1]));
    (w,vec![a,b],work)
}
fn encode(w:&World,mobs:&[Mob],other:Option<&World>)->Vec<u8>{
    let s=VillageState::default();let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extra=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&s,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    if let Some(o)=other{let empty=SaveExtras{village:None,..extra};save::game_to_bytes_dimensions(89101,o,None,&empty,&[(w,&extra)])}
    else{save::game_to_bytes_extras(w,None,&extra)}
}
#[test]
fn villager_nitwit_no_job_trade_but_real_bed(){
    let (w,mut rows,work)=fixture();let mut single=vec![rows[0]];
    for _ in 0..200{let c=village_claims::reconcile(&w,&mut single,PLAYER,true,0.05);assert_eq!(c.work_owner(work),None);}
    assert!(single[0].villager.unwrap().nitwit&&single[0].villager.unwrap().profession.is_none());
    let c=village_claims::reconcile(&w,&mut rows,PLAYER,true,0.);
    assert_eq!(c.work_owner(work),Some(92));assert_eq!(rows[1].villager.unwrap().profession,Some(Profession::Farmer));
    assert!(c.bed_for(&w,91,&rows[0].villager.unwrap()).is_some());
    assert_ne!(c.bed_for(&w,91,&rows[0].villager.unwrap()),c.bed_for(&w,92,&rows[1].villager.unwrap()));
    let r=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    let before=inv.clone();let d=rows[0].villager.as_mut().unwrap();
    assert!(matches!(village::execute_trade(d,0,&mut inv,&r),Err(TradeError::NoProfession)));assert_eq!(inv.slots,before.slots);
    assert!(!village::tick_restock(d,1000.,true,true));assert_eq!(d.xp,0);
    let Probe::Valid(head)=village_claims::bed_head(&w,d.bed)else{panic!("leito");};
    // Rota real de noite, não teleporte artificial.
    rows[0].pos=Vec3::new(head.x as f32+0.5,160.,head.z as f32-0.5);
    for _ in 0..20{update_mobs(&mut rows,&w,PLAYER,false,-0.8,0.05);}
    assert_eq!(rows[0].state,MobState::Sleep);assert!(rows[0].villager.unwrap().nitwit);
    println!("VILLAGER_NITWIT_RULES_OK alone_ticks=200 station_other=1 bed=1 sleep=1 trade=0 restock=0 inventory=unchanged");
}
#[test]
fn villager_nitwit_v89_persists_inner_v84_corruption_and_dimensions(){
    let(mut w,mut mobs,_)=fixture();
    let mut farm=jogo_voxel::villager_farm::FarmState::default();
    let mut inv=jogo_voxel::villager_farm::PrivateInventory::default();let r=ItemRegistry::new();
    inv.slots[0]=Some(ItemStack::new(&r,ITEM_BREAD,3));farm.inventories.insert(91,inv.clone());
    w.villager_farm=Some(farm);w.villager_breed=Some(jogo_voxel::villager_breed::BreedState::default());
    let mut plain=mobs.clone();plain[0].villager.as_mut().unwrap().nitwit=false;
    let baseline=encode(&w,&plain,None);assert_eq!(save::save_version_of(&baseline),Some(84));
    let bytes=encode(&w,&mobs,None);assert_eq!(save::save_version_of(&bytes),Some(89));
    let f=bytes.len()-4-12;assert_eq!(&bytes[f+8..f+12],b"VNT4");
    assert_eq!(u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap()),84);
    let size=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let start=f-size;let mut inner=bytes[..start].to_vec();inner[4..8].copy_from_slice(&84u32.to_le_bytes());
    let crc=jogo_voxel::texpack::crc32(&inner);inner.extend_from_slice(&crc.to_le_bytes());assert_eq!(inner,baseline);
    for _ in 0..2{
        let back=save::game_from_bytes(&encode(&w,&mobs,None)).unwrap();
        assert!(back.village_mobs[0].villager.unwrap().nitwit);
        assert!(!back.village_mobs[1].villager.unwrap().nitwit);
        assert_eq!(back.world.villager_farm.as_ref().unwrap().inventories[&91],inv);
        w=back.world;mobs=back.village_mobs;
    }
    let other=World::new_dimension(89101,Dimension::Infernal);
    let loaded=save::game_from_bytes(&encode(&w,&mobs,Some(&other))).unwrap();
    let surface=loaded.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap();
    assert!(surface.village_mobs[0].villager.unwrap().nitwit);
    for (at,data) in [(start+5,vec![9]),(start+6,0u32.to_le_bytes().to_vec()),(start+10,999u64.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+data.len()].copy_from_slice(&data);
        let n=bad.len()-4;let crc=jogo_voxel::texpack::crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
        assert!(save::game_from_bytes(&bad).is_err());
    }
    let mut both=mobs.clone();both[1].villager.as_mut().unwrap().nitwit=true;
    let mut duplicate=encode(&w,&both,None);let n=duplicate.len()-4;let f=n-12;
    let size=u32::from_le_bytes(duplicate[f..f+4].try_into().unwrap())as usize;
    let start=f-size;duplicate[start+18..start+26].copy_from_slice(&91u64.to_le_bytes());
    let crc=jogo_voxel::texpack::crc32(&duplicate[..n]);duplicate[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(save::game_from_bytes(&duplicate).is_err());
    mobs[0].villager.as_mut().unwrap().profession=Some(Profession::Farmer);
    assert!(save::game_from_bytes(&encode(&w,&mobs,None)).is_err());
    let legacy=save::game_from_bytes(&baseline).unwrap();assert!(legacy.village_mobs.iter().all(|m|!m.villager.unwrap().nitwit));
    println!("VILLAGER_NITWIT_V89_OK reopens=2 dimension=1 inner84=1 legacy=1 corrupt=5 food=3");
}
#[test]
fn villager_nitwit_geometry_local_layer_only(){
    use jogo_voxel::{mob_model::{self,EntitySheet,PartTex,MobModelParams},texture};
    let(_,mobs,_)=fixture();let params=MobModelParams::idle();
    let neutral=mob_model::live_mob_parts(&mobs[0],&params);
    assert_eq!(neutral,mob_model::live_mob_parts_with_local_nitwit(&mobs[0],&params,false));
    let local=mob_model::live_mob_parts_with_local_nitwit(&mobs[0],&params,true);
    assert_eq!(local.len(),neutral.len());
    for(a,b)in neutral.iter().zip(&local){
        for (f,g)in mob_model::part_faces(a).iter().zip(mob_model::part_faces(b)){
            assert_eq!(f.uvs,g.uvs);assert_eq!(f.corners,g.corners);assert_eq!(f.normal,g.normal);
            assert_eq!(g.tile,EntitySheet::VillagerNitwit.layer());assert!(matches!(b.tex,PartTex::Sheet{sheet:EntitySheet::VillagerNitwit,..}));
        }
    }
    assert_eq!(EntitySheet::VillagerNitwit.layer(),texture::TILE_OBSERVER_TOP+1);
    assert_eq!(texture::ATLAS_LAYERS,u32::from(EntitySheet::VillagerNitwit.layer())+1);
    assert!(mob_model::procedural_sheet(EntitySheet::VillagerNitwit).iter().all(|&v|v==0));
    assert_eq!(mob_model::live_mob_parts(&mobs[1],&params),mob_model::live_mob_parts_with_local_nitwit(&mobs[1],&params,true));
    println!("VILLAGER_NITWIT_LAYER_OK added=1 geometry=exact uv=exact no_fake_art=1 ordinary=unchanged");
}
