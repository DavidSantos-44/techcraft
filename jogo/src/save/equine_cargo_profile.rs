//! EQC1: selected native variant identity and chest slots, bound to
//! existing HLF1 life and HOR body records. No global item owners, no
//! second entity and no reinterpretation of a legacy horse.
use super::*;
use crate::{dimension::Dimension,equine_cargo::{self,Record,Species,CARGO},horse::CAP};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"EQC1");
const FOOT:&[u8;4]=b"EQCF";
const MAX:usize=1+3*(1+4+CAP*(6+CARGO*(10+255)));
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut groups:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter(|w|!w.equine_archive().is_empty()).collect();
    if groups.is_empty(){return base}
    if save_version_of(&base)!=Some(horse_life_profile::VERSION){return Vec::new()}
    groups.sort_unstable_by_key(|w|w.dimension.id());
    let r=crate::item::ItemRegistry::new();let mut ids=std::collections::HashSet::new();
    if groups.len()>3||groups.windows(2).any(|w|w[0].dimension==w[1].dimension)
        ||groups.iter().any(|w|!equine_cargo::valid_archive(w.equine_archive(),w.horse_records(),w.horse_life_archive(),&r)
            ||w.equine_archive().iter().any(|row|!ids.insert(row.id))){return Vec::new()}
    base.truncate(base.len()-4);let start=base.len();base.push(groups.len() as u8);
    for w in groups{
        base.push(w.dimension.id());base.extend((w.equine_archive().len()as u32).to_le_bytes());
        for row in w.equine_archive(){
            base.extend(row.id.to_le_bytes());base.push(row.species.code());
            match row.cargo.as_ref(){
                None=>base.push(0),
                Some(slots)=>{base.push(1);for s in slots.iter(){write_slot(&mut base,*s);}}
            }
        }
    }
    let n=base.len()-start;if n>MAX{return Vec::new()}
    base.extend((n as u32).to_le_bytes());base.extend(horse_life_profile::VERSION.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    // The selected save must pass the actual reader's full scope guard,
    // including any inner profile it may otherwise try to hide.
    if game_from_bytes(&base).is_err(){return Vec::new()}
    base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX||inner!=horse_life_profile::VERSION{return Err(err())}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?as usize;
    if !(1..=3).contains(&count){return Err(err())}
    let reg=crate::item::ItemRegistry::new();let mut groups=Vec::with_capacity(count);
    let mut global=std::collections::HashSet::new();let mut prev_dim=None;
    for _ in 0..count{
        let d=r.u8()?;let dim=Dimension::from_id(d).ok_or_else(err)?;
        if prev_dim.is_some_and(|p|p>=d){return Err(err())}prev_dim=Some(d);
        let count=r.u32()?as usize;if !(1..=CAP).contains(&count){return Err(err())}
        let mut rows=Vec::with_capacity(count);let mut prev_id=None;
        for _ in 0..count{
            let id=r.u32()?;if id==0||prev_id.is_some_and(|p|p>=id)||!global.insert(id){return Err(err())}prev_id=Some(id);
            let species=Species::from_code(r.u8()?).ok_or_else(err)?;
            let cargo=match r.u8()?{
                0=>None,1=>{
                    if !species.supports_chest(){return Err(err())}
                    let mut slots=Box::new([None;CARGO]);
                    for slot in slots.iter_mut(){
                        let first=r.at;let value=r.slot(5)?;
                        if value.is_some_and(|s|!equine_cargo_slot_valid(s,&reg)){return Err(err())}
                        let mut canonical=Vec::with_capacity(34);write_slot(&mut canonical,value);
                        if canonical.as_slice()!=&r.data[first..r.at]{return Err(err())}
                        *slot=value;
                    }
                    Some(slots)
                },_=>return Err(err())
            };
            rows.push(Record{id,species,cargo});
        }
        groups.push((dim,rows));
    }
    if r.at!=r.data.len(){return Err(err())}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    for(dim,rows) in groups{
        let w=if g.world.dimension==dim{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        if !w.equine_archive().is_empty()||!w.set_equine_archive(&rows,&reg){return Err(err())}
    }
    g.versao=VERSION;Ok(g)
}

#[test]
fn equine_cargo_profile_real_fleet_cold_exact_hlf_inner_and_dead_drop(){
    use crate::{horse::{HorseRecord,HorseFleet},horse_breeding::{Archive,Attributes,Life,Phenotype,Record as LifeRecord},item::{ItemRegistry,ItemName,ITEM_CHEST,ITEM_DIAMOND,ITEM_IRON_PICKAXE},math::Vec3};
    let reg=ItemRegistry::new();let mut f=HorseFleet::new(77);
    let body=|id|HorseRecord{id,pos:Vec3::new(id as f32,70.,0.),yaw:0.,temper:100,tamed:true,saddled:false,health:15.,armor:None};
    let rows=[body(11),body(12),body(13)];
    assert!(f.restore(&rows));
    let life=|id|LifeRecord{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.5,movement_speed:0.17499999701976776}};
    assert!(f.restore_native(Some(Archive{records:rows.iter().map(|b|life(b.id)).collect(),phase:0.021})));
    f.bind_equine(11,Species::Donkey).unwrap();f.bind_equine(12,Species::Mule).unwrap();f.bind_equine(13,Species::Skeleton).unwrap();
    let mut held=Some(ItemStack::new(&reg,ITEM_CHEST,2));f.attach_equine_chest(11,&mut held,false,&reg).unwrap();
    f.attach_equine_chest(12,&mut held,false,&reg).unwrap();assert!(held.is_none());
    let mut cur=Some(ItemStack::new(&reg,ITEM_DIAMOND,13));f.click_equine_cargo(11,0,&mut cur,false,&reg).unwrap();
    let mut tool=ItemStack::new(&reg,ITEM_IRON_PICKAXE,1);tool.durability=Some(11);tool.name=ItemName::new("Carga");
    cur=Some(tool);f.click_equine_cargo(11,14,&mut cur,false,&reg).unwrap();assert!(cur.is_none());
    let archive=f.equine_archive(&reg).unwrap();assert_eq!(archive.len(),3);
    let mut world=World::new(77);assert!(world.set_horse_records(f.records()));assert!(world.set_horse_life_archive(f.native_archive()));
    let old=game_to_bytes(&world,None,&HashMap::new());assert_eq!(save_version_of(&old),Some(horse_life_profile::VERSION));
    assert!(world.set_equine_archive(&archive,&reg));
    assert!(!world.set_horse_records(&[]));assert!(!world.set_horse_life_archive(None));
    let bytes=game_to_bytes(&world,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.world.equine_archive(),&archive);
    assert_eq!(game_to_bytes(&g.world,None,&HashMap::new()),bytes);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    let first=start+1+1+4;
    for(i,value)in[(start,0),(first+4,3),(first+5,2),(first+8,0)]{
        let mut corrupt=bytes.clone();corrupt[i]=value;let crc=crc32(&corrupt[..end]).to_le_bytes();corrupt[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&corrupt).is_err(),"corrupt offset {i}");
    }
    let mut bad=archive.clone();bad[0].id=99;assert!(!world.set_equine_archive(&bad,&reg));
    let mut bad=archive.clone();bad[0].species=Species::Skeleton;assert!(!world.set_equine_archive(&bad,&reg));
    assert_eq!(world.equine_archive(),&archive);
    let mut restored=HorseFleet::new(77);assert!(restored.restore(g.world.horse_records()));assert!(restored.restore_native(g.world.horse_life_archive().cloned()));
    assert!(restored.restore_equine_archive(g.world.equine_archive(),&reg));
    assert_eq!(restored.equine_archive(&reg).unwrap(),archive);
    assert_eq!(restored.equine(11).unwrap().slots().unwrap()[14],Some(tool));
    assert!(restored.hurt(11,100.,true).is_some());assert!(restored.equine_archive(&reg).is_err());
    let dropped=restored.collect_equine_dead_cargo(11,&reg).unwrap();
    assert_eq!(dropped,vec![ItemStack::new(&reg,ITEM_CHEST,1),ItemStack::new(&reg,ITEM_DIAMOND,13),tool]);
    let remaining=restored.equine_archive(&reg).unwrap();assert_eq!(remaining.len(),2);
    let before=game_to_bytes(&world,None,&HashMap::new());
    assert!(!world.replace_equine_fleet_archives(restored.records(),restored.native_archive(),&archive,&reg));
    assert_eq!(game_to_bytes(&world,None,&HashMap::new()),before);
    assert!(world.replace_equine_fleet_archives(restored.records(),restored.native_archive(),&remaining,&reg));
    let changed=game_from_bytes(&game_to_bytes(&world,None,&HashMap::new())).unwrap();
    assert_eq!(changed.world.horse_records()[0].health,0.);assert_eq!(changed.world.equine_archive(),&remaining);
    let mut duplicate=World::new_dimension(77,Dimension::Infernal);assert!(duplicate.set_horse_records(&rows));assert!(duplicate.set_horse_life_archive(f.native_archive()));assert!(duplicate.set_equine_archive(&archive,&reg));
    let (a,b,c,d,e)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&a,chests:&b,button_timers:&c,enchanting:&d,anvils:&e,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    assert!(game_to_bytes_dimensions(77,&world,None,&ex,&[(&duplicate,&ex)]).is_empty());
    if let Some(p)=std::env::var_os("TECHCRAFT_EQC_WITNESS"){std::fs::write(p,&bytes).unwrap();}
    println!("EQC_PROFILE_OK native_fleet=1 cold_slots=15 exact_hlf_inner=1 species=3 metadata=1 corrupt=4 unknown_body_refused=1 cross_dimension_duplicate_refused=1 actual_death=1 atomic_world_replacement=1");
}

#[cfg(all(test,feature="qa-normal-egg-origin-architecture"))]
#[path="normal_egg_origin_architecture_save.rs"] mod normal_egg_origin_architecture_save;
