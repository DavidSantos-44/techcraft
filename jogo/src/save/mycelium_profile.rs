//! MYC1 authenticates actual new mycelium voxel IDs and native item
//! slots in the signed egg laboratory. Earlier readers refuse MYC1.
use super::*;
use crate::farm_save::FarmExtra;
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"MYC1");
const FOOT:&[u8;4]=b"MYCF";
const MAX_STACKS:usize=4096;
const MAX_BLOCKS:usize=65_536;
const MAX_PAYLOAD:usize=2*1024*1024;
fn err()->SaveError{SaveError::CorruptChunk}
fn mycelium_item(s:ItemStack)->bool{s.item==crate::mycelium_native::ITEM}
fn collect_dim(w:&World,slots:&VanillaSavedSlots<'_>,tech:Option<&TechState>,mobs:&[Mob],end:Option<&EndgameState>,out:&mut Vec<ItemStack>){
    dimension_component_claims(w,slots,tech,None,out,mycelium_item,true);
    for &(_,s) in &w.dispensers.orphaned{push_component_claim(out,Some(s),mycelium_item);}
    for stand in w.armor_stands(){for &s in &stand.armor{push_component_claim(out,s,mycelium_item);}}
    for row in w.wolf_records(){push_component_claim(out,row.armor,mycelium_item);}
    for row in w.farm_records(){match row.extra{
        Some(FarmExtra::Allay{given,carry})=>{push_component_claim(out,given,mycelium_item);push_component_claim(out,carry,mycelium_item);}
        Some(FarmExtra::Fox{held,..})=>push_component_claim(out,held,mycelium_item),
        _=>{}
    }}
    if let Some(farm)=&w.villager_farm{for inv in farm.inventories.values(){for &s in &inv.slots{push_component_claim(out,s,mycelium_item);}}}
    for m in mobs{for s in [m.allay_given(),m.allay_carry(),m.fox_held(),m.wolf_armor()]{push_component_claim(out,s,mycelium_item);}}
    if let Some(end)=end{for p in &end.projectiles{push_component_claim(out,p.arrow_pickup,mycelium_item);}}
    #[cfg(feature="experimental-jukebox")]
    for r in w.jukeboxes.occupied.values(){push_component_claim(out,Some(r.stack),mycelium_item);}
    #[cfg(feature="qa-equine-cargo-profile")]
    for r in w.equine_archive(){if let Some(cargo)=r.cargo.as_ref(){for &s in cargo.iter(){push_component_claim(out,s,mycelium_item);}}}
}
fn live_dim(w:&World,e:&SaveExtras<'_>,out:&mut Vec<ItemStack>){
    collect_dim(w,&VanillaSavedSlots::from(e),e.tech,e.village.as_ref().map_or(&[],|v|v.mobs),e.endgame,out);
}
fn loaded_dim(w:&World,slots:VanillaSavedSlots<'_>,t:&TechState,mobs:&[Mob],end:&EndgameState,out:&mut Vec<ItemStack>){
    collect_dim(w,&slots,Some(t),mobs,Some(end),out);
}

fn stack_bytes(claims:&[ItemStack])->Result<Vec<u8>,SaveError>{
    if claims.len()>MAX_STACKS{return Err(err())}
    let registry=ItemRegistry::new();
    let mut rows=Vec::with_capacity(claims.len());
    for &s in claims{
        if !crate::item::persistable_stack(s,&registry){return Err(err())}
        let mut b=Vec::new();write_slot(&mut b,Some(s));if b.len()>u16::MAX as usize{return Err(err())}
        rows.push(b);
    }
    rows.sort_unstable();let mut bytes=Vec::new();bytes.extend((rows.len()as u32).to_le_bytes());
    for b in rows{bytes.extend((b.len()as u16).to_le_bytes());bytes.extend(b);}
    Ok(bytes)
}

pub(crate) fn voxels(w:&World)->Option<Vec<(IVec3,BlockId)>>{
    let mut rows=Vec::new();
    for chunk in w.chunks(){
        let(cx,cz)=chunk.pos.origin();
        for(n,summary)in chunk.section_summaries().iter().enumerate(){
            #[cfg(feature="qa-mycelium-section-count")] if summary.mycelium==0{continue}
            #[cfg(not(feature="qa-mycelium-section-count"))] if !summary.any_id(|id|crate::mycelium_native::snowy(id).is_some()){continue}
            #[cfg(feature="qa-mycelium-section-count")] let before=rows.len();
            let start=n*crate::chunk::SECTION_VOLUME;
            for(i,&id)in chunk.blocks()[start..start+crate::chunk::SECTION_VOLUME].iter().enumerate(){
                if crate::mycelium_native::snowy(id).is_none(){continue}
                if !chunk.edited||rows.len()>=MAX_BLOCKS{return None}
                let j=start+i;let at=IVec3::new(cx+(j%16)as i32,(j/256)as i32,cz+((j/16)%16)as i32);
                if crate::mycelium_native::normalize_at(w,at,id)!=id{return None}
                rows.push((at,id));
            }
            #[cfg(feature="qa-mycelium-section-count")] if rows.len()-before!=usize::from(summary.mycelium){return None;}
        }
    }
    rows.sort_unstable_by_key(|(p,_)|(p.x,p.y,p.z));Some(rows)
}
fn witness(items:&[ItemStack],rows:&[(IVec3,BlockId)])->Result<Vec<u8>,SaveError>{
    let mut b=stack_bytes(items)?;if rows.len()>MAX_BLOCKS{return Err(err())}
    b.extend((rows.len()as u32).to_le_bytes());
    for (p,id) in rows{for n in [p.x,p.y,p.z]{b.extend(n.to_le_bytes());}b.extend(id.0.to_le_bytes());}
    if b.len()>MAX_PAYLOAD{return Err(err())}Ok(b)
}
type Claims=(Vec<ItemStack>,Vec<(IVec3,BlockId)>);
fn live(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Result<Claims,SaveError>{
    let mut items=Vec::new();if let Some(p)=p{collect_survival_component_claims(&p.survival,&mut items,mycelium_item);}
    live_dim(w,e,&mut items);let native=voxels(w).ok_or_else(err)?;
    for (other,ex) in others{let mut i=Vec::new();live_dim(other,ex,&mut i);if !i.is_empty()||!voxels(other).ok_or_else(err)?.is_empty(){return Err(err())}}
    Ok((items,native))
}
fn loaded(g:&SaveGame)->Result<Claims,SaveError>{
    let mut items=Vec::new();if let Some(p)=g.player.as_ref(){collect_survival_component_claims(&p.survival,&mut items,mycelium_item);}
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    loaded_dim(&g.world,slots,&g.tech,&g.village_mobs,&g.endgame,&mut items);let native=voxels(&g.world).ok_or_else(err)?;
    for d in &g.others{
        let mut i=Vec::new();let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        loaded_dim(&d.world,slots,&d.tech,&d.village_mobs,&d.endgame,&mut i);if !i.is_empty()||!voxels(&d.world).ok_or_else(err)?.is_empty(){return Err(err())}
    }
    Ok((items,native))
}
pub(super) fn has_claims(g:&SaveGame)->bool{loaded(g).map_or(true,|(i,b)|!i.is_empty()||!b.is_empty())}
fn scope(w:&World)->bool{w.seed==spawn_egg_profile::SEED&&w.dimension==Dimension::Overworld}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn decoding_inner()->bool{READING.with(|c|c.get())}
pub(super) struct WriterInner;
impl Drop for WriterInner{fn drop(&mut self){READING.with(|c|c.set(false));}}
pub(super) fn begin_writer_inner(w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Result<Option<WriterInner>,SaveError>{
    let(i,b)=live(p,w,e,others)?;if i.is_empty()&&b.is_empty(){return Ok(None)}
    if decoding_inner()||packed||!scope(w)||witness(&i,&b).is_err(){return Err(err())}
    READING.with(|c|c.set(true));Ok(Some(WriterInner))
}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    if base.is_empty(){return base}
    let Ok((items,rows))=live(p,w,e,others)else{return Vec::new()};
    if items.is_empty()&&rows.is_empty(){return base}
    if packed||!scope(w){return Vec::new()}
    let Ok(payload)=witness(&items,&rows)else{return Vec::new()};
    let Some(inner)=save_version_of(&base).filter(|v|*v!=VERSION&&supported_disk_version(*v))else{return Vec::new()};
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());if game_from_bytes(&base).is_err(){return Vec::new()}base
}
pub(super) fn owns_inner(bytes:&[u8],version:u32)->bool{
    if save_version_of(bytes)!=Some(VERSION)||bytes.len()<24{return false}
    let f=bytes.len()-16;&bytes[f+8..f+12]==FOOT&&u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap())==version
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner()||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX_PAYLOAD||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    READING.with(|c|c.set(true));let _reset=WriterInner;
    let mut g=game_from_bytes(&base)?;
    if g.base_seed!=spawn_egg_profile::SEED||!scope(&g.world)||g.dimension!=Dimension::Overworld{return Err(err())}
    let egg_inner=matches!(inner,spawn_egg_profile::VERSION|egg_spawner_profile::VERSION);
    let station_inner=inner==egg_spawner_profile::VERSION;
    #[cfg(feature="qa-general79-composite")] let egg_inner=egg_inner||(inner==creeper_egg_profile::VERSION&&(selected_egg_chain_owns(&base,spawn_egg_profile::VERSION)||selected_egg_chain_owns(&base,egg_spawner_profile::VERSION)));
    #[cfg(feature="qa-general79-composite")] let station_inner=station_inner||(inner==creeper_egg_profile::VERSION&&selected_egg_chain_owns(&base,egg_spawner_profile::VERSION));
    if spawn_egg_profile::has_claims(&g)&&!egg_inner{return Err(err())}
    if egg_spawner_profile::has_claims(&g)&&!station_inner{return Err(err())}
    #[cfg(feature="qa-general79-composite")] {
        if (!g.world.ocelot_records().is_empty()||g.others.iter().any(|d|!d.world.ocelot_records().is_empty()))&&!spawn_egg_profile::ocelot_claims_valid(&g){return Err(err())}
        if creeper_egg_profile::has_claims(&g)&&inner!=creeper_egg_profile::VERSION{return Err(err())}
    }
    #[cfg(feature="qa-parrot-egg-native")]
    if (!g.world.parrot_records().is_empty()||g.others.iter().any(|d|!d.world.parrot_records().is_empty()))&&!spawn_egg_profile::parrot_claims_valid(&g){return Err(err())}
    let(i,b)=loaded(&g)?;if i.is_empty()&&b.is_empty(){return Err(err())}
    if witness(&i,&b)?.as_slice()!=&bytes[start..f]{return Err(err())}
    g.versao=VERSION;Ok(g)
}
#[cfg(test)]
#[test]
fn mycelium_profile_exact_cold_state_and_items_nested_station(){
    use crate::{chunk::{Chunk,ChunkPos},math::Vec3,block,spawn_egg,mycelium_native as m};
    let reg=ItemRegistry::new();let mut w=World::new(spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let a=IVec3::new(5,220,5);let b=IVec3::new(6,220,5);w.set_block_quiet(a,m::DRY);w.set_block_quiet(b,m::DRY);w.set_block_quiet(b+IVec3::new(0,1,0),block::SNOW_LAYER);
    assert!(w.place_egg_spawner_qa(IVec3::new(10,220,5),0));
    let p=Vec3::new(5.5,221.,5.5);let mut st=SurvivalState::new();st.inventory.slots[0]=Some(ItemStack::new(&reg,m::ITEM,3));st.inventory.slots[1]=Some(ItemStack::new(&reg,spawn_egg::COW,2));
    let pl=PlayerSave::new(p,0.,0.,p,st);let raw=game_to_bytes(&w,Some(&pl),&HashMap::new());
    assert_eq!(save_version_of(&raw),Some(VERSION));assert!(owns_inner(&raw,egg_spawner_profile::VERSION));
    let g=game_from_bytes(&raw).unwrap();assert_eq!(voxels(&g.world).unwrap(),vec![(a,m::DRY),(b,m::SNOWY)]);
    assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[0],pl.survival.inventory.slots[0]);assert_eq!(g.world.egg_spawner_clocks,w.egg_spawner_clocks);
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let mut stripped=raw[..f-n].to_vec();stripped[4..8].copy_from_slice(&raw[f+4..f+8]);stripped.extend(crc32(&stripped).to_le_bytes());assert!(game_from_bytes(&stripped).is_err());
    let mut tampered=raw.clone();tampered[f-1]^=1;let end=tampered.len()-4;let crc=crc32(&tampered[..end]);tampered[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&tampered).is_err());
    let mut outside=World::new(1);outside.insert_chunk(Chunk::new(ChunkPos::new(0,0)));outside.set_block_quiet(a,m::DRY);
    assert!(game_to_bytes(&outside,None,&HashMap::new()).is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_MYCELIUM_WITNESS"){std::fs::write(path,raw).unwrap();}
    println!("MYCELIUM_PROFILE_OK actual_voxels=2 snow_state=1 native_slots=2 nested_SPS2=1 exact_cold=1 stripped_tamper_refused=2 foreign_refused=1");
}

#[cfg(all(test,feature="qa-parrot-egg-native"))]
#[test]
fn mycelium_parrot_only_owns_exact_pra1_and_refuses_foreign(){
    use crate::{chunk::{Chunk,ChunkPos},math::Vec3,mobs::Mob,mycelium_native as m};
    let mut w=World::new(spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let at=IVec3::new(5,219,5);w.set_block_quiet(at,m::DRY);
    let pos=Vec3::new(5.5,220.,5.5);let mut st=SurvivalState::new();st.use_counter=3;
    let mut pl=PlayerSave::new(pos,0.,0.,pos,st);
    let id=0x0000_6800_0000_0001+6;
    let body=Mob::new_selected_parrot(pos,id,|_|Some(4)).unwrap();
    let rows=crate::parrot_archive::snapshot(&[body]);assert!(w.set_parrot_records(&rows));
    let raw=game_to_bytes(&w,Some(&pl),&HashMap::new());assert_eq!(save_version_of(&raw),Some(VERSION));
    assert!(owns_inner(&raw,parrot_profile::VERSION));
    let game=game_from_bytes(&raw).unwrap();assert_eq!(game.world.parrot_records(),&rows);assert_eq!(voxels(&game.world).unwrap(),vec![(at,m::DRY)]);
    assert!(!spawn_egg_profile::has_claims(&game));assert!(!egg_spawner_profile::has_claims(&game));
    assert_eq!(game.player.unwrap().survival.use_counter,3);
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let mut stripped=raw[..f-n].to_vec();stripped[4..8].copy_from_slice(&raw[f+4..f+8]);stripped.extend(crc32(&stripped).to_le_bytes());assert!(game_from_bytes(&stripped).is_err());
    pl.survival.use_counter=2;assert!(game_to_bytes(&w,Some(&pl),&HashMap::new()).is_empty());pl.survival.use_counter=3;
    for id in [3,91701,0x0000_6800_0000_0001] {
        let bird=Mob::new_selected_parrot(pos,id,|_|Some(4)).unwrap();assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[bird])));
        assert!(game_to_bytes(&w,Some(&pl),&HashMap::new()).is_empty());
    }
    let mut foreign=World::new(spawn_egg_profile::SEED+1);foreign.insert_chunk(Chunk::new(ChunkPos::new(0,0)));foreign.set_block_quiet(at,m::DRY);assert!(foreign.set_parrot_records(&rows));
    assert!(game_to_bytes(&foreign,Some(&pl),&HashMap::new()).is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_MYCELIUM_PARROT_WITNESS"){std::fs::write(path,raw).unwrap();}
    println!("MYCELIUM_PARROT_ONLY_OK actual_myc=1 native_parrot=1 inner_PRA1=1 exact_counter=1 no_stations_or_egg_claims=1 stripped_refused=1 foreign_identity_refused=4 foreign_seed=1");
}

#[cfg(all(test,not(feature="qa-parrot-egg-native"),feature="qa-parrot-archive"))]
#[test]
fn mycelium_parrot_old_reader_refuses_combined_witness(){
    let Some(path)=std::env::var_os("TECHCRAFT_MYCELIUM_PARROT_WITNESS")else{return};
    let raw=std::fs::read(path).unwrap();
    assert_eq!(save_version_of(&raw),Some(VERSION));assert!(owns_inner(&raw,parrot_profile::VERSION));
    assert!(game_from_bytes(&raw).is_err());
    println!("MYCELIUM_PARROT_FEATURE_OFF_OK exact_positive_refused=1");
}

#[cfg(all(test,feature="qa-general79-composite"))]
#[test]
fn mycelium_composite_egg_exact_native_chain_and_refusals(){
    use crate::{chunk::{Chunk,ChunkPos},math::Vec3,mobs::{Mob,MobKind},mycelium_native as m,spawn_egg,creeper_finalize,slime_spawn::SchedulerRandom};
    let mut w=World::new(spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let at=IVec3::new(5,219,5);w.set_block_quiet(at,m::DRY);
    let pos=Vec3::new(5.5,220.,5.5);
    let mut st=SurvivalState::new();st.use_counter=3;
    let mut p=PlayerSave::new(pos,0.,0.,pos,st);
    let id=|n:u64|0x0000_6800_0000_0001+2*n;
    let bird=Mob::new_selected_parrot(pos,id(1),|_|Some(4)).unwrap();
    let cat=Mob::new_selected_ocelot(pos+Vec3::new(2.,0.,0.),id(2)).unwrap();
    let mut creeper=Mob::new(MobKind::Creeper,pos+Vec3::new(4.,0.,0.),id(3));let mut rng=SchedulerRandom::direct_reference_seed(73);
    assert!(creeper_finalize::apply(&mut creeper,&mut rng)&&creeper.mark_creeper_egg_body());
    let bodies=[bird,cat,creeper];let birds=crate::parrot_archive::snapshot(&bodies);let cats=crate::ocelot_record::snapshot(&bodies);
    assert!(w.set_parrot_records(&birds));assert!(w.set_ocelot_records(&cats));
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let village=crate::village::VillageState::default();
    let encode=|w:&World,p:&PlayerSave,mobs:&[Mob]|{
        let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&village,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(w.seed,w,Some(p),&ex,&[])
    };
    let raw=encode(&w,&p,&bodies);assert_eq!(save_version_of(&raw),Some(VERSION));assert!(owns_inner(&raw,creeper_egg_profile::VERSION));
    for v in [creeper_egg_profile::VERSION,ocelot_profile::VERSION,parrot_profile::VERSION,creeper_native_profile::VERSION]{assert!(selected_egg_chain_owns(&raw,v));}
    let g=game_from_bytes(&raw).unwrap();assert_eq!(g.world.parrot_records(),&birds);assert_eq!(g.world.ocelot_records(),&cats);
    assert_eq!(crate::creeper_native_archive::snapshot(Dimension::Overworld,&g.village_mobs),crate::creeper_native_archive::snapshot(Dimension::Overworld,&bodies));
    assert!(!spawn_egg_profile::has_claims(&g));assert!(!egg_spawner_profile::has_claims(&g));assert_eq!(g.player.as_ref().unwrap().survival.use_counter,3);
    assert_eq!(voxels(&g.world).unwrap(),vec![(at,m::DRY)]);
    fn strip(x:&[u8])->Vec<u8>{let f=x.len()-16;let n=u32::from_le_bytes(x[f..f+4].try_into().unwrap())as usize;let mut b=x[..f-n].to_vec();b[4..8].copy_from_slice(&x[f+4..f+8]);b.extend(crc32(&b).to_le_bytes());b}
    assert!(game_from_bytes(&strip(&raw)).is_err());
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let mut inner=strip(&raw);
    let cf=inner.len()-16;inner[cf-1]^=1;let end=inner.len()-4;let crc=crc32(&inner[..end]).to_le_bytes();inner[end..].copy_from_slice(&crc);
    assert!(game_from_bytes(&inner).is_err());
    fn reseal_myc(mut i:Vec<u8>,payload:&[u8])->Vec<u8>{let v=save_version_of(&i).unwrap();i.truncate(i.len()-4);i.extend(payload);i.extend((payload.len()as u32).to_le_bytes());i.extend(v.to_le_bytes());i.extend(FOOT);i[4..8].copy_from_slice(&VERSION.to_le_bytes());i.extend(crc32(&i).to_le_bytes());i}
    assert!(game_from_bytes(&reseal_myc(inner,&raw[f-n..f])).is_err());
    assert!(game_from_bytes(&reseal_myc(strip(&strip(&raw)),&raw[f-n..f])).is_err());
    p.survival.use_counter=2;assert!(encode(&w,&p,&bodies).is_empty());p.survival.use_counter=3;
    let foreign_bird=Mob::new_selected_parrot(pos,91701,|_|Some(4)).unwrap();assert!(w.set_parrot_records(&crate::parrot_archive::snapshot(&[foreign_bird])));
    assert!(encode(&w,&p,&[foreign_bird,cat,creeper]).is_empty());assert!(w.set_parrot_records(&birds));
    let collision=Mob::new_selected_ocelot(cat.pos,id(1)).unwrap();assert!(w.set_ocelot_records(&crate::ocelot_record::snapshot(&[collision])));
    assert!(encode(&w,&p,&[bird,collision,creeper]).is_empty());assert!(w.set_ocelot_records(&cats));
    let mut ordinary=Mob::new(MobKind::Creeper,creeper.pos,73);assert!(creeper_finalize::apply(&mut ordinary,&mut rng));ordinary.positive_ordinary_spawn();
    assert!(encode(&w,&p,&[bird,cat,creeper,ordinary]).is_empty());
    assert!(w.place_egg_spawner_qa(IVec3::new(7,220,8),0));assert!(w.place_egg_spawner_qa(IVec3::new(9,220,8),0));
    let reg=ItemRegistry::new();p.survival.inventory.slots[13]=Some(ItemStack::new(&reg,spawn_egg::PARROT,1));
    let stations=encode(&w,&p,&bodies);assert_eq!(save_version_of(&stations),Some(VERSION));assert!(selected_egg_chain_owns(&stations,spawn_egg_profile::VERSION));assert!(selected_egg_chain_owns(&stations,egg_spawner_profile::VERSION));
    let open=game_from_bytes(&stations).unwrap();assert_eq!(open.world.egg_spawner_clocks,w.egg_spawner_clocks);assert_eq!(open.world.parrot_records(),&birds);assert_eq!(open.world.ocelot_records(),&cats);
    assert_eq!(open.player.as_ref().unwrap().survival.inventory.slots,p.survival.inventory.slots);
    if let Some(path)=std::env::var_os("TECHCRAFT_COMPOSITE_EGG_WITNESS"){std::fs::write(path,raw).unwrap();}
    println!("MYCELIUM_COMPOSITE_EGG_OK exact_body_only_chain=1 native_three=3 stations_and_stacks_chain=1 stripped=2 digest_tamper=1 counter_refused=1 foreign_identity=1 collision=1 unrelated_native=1");
}
#[cfg(all(test,not(feature="qa-general79-composite"),feature="qa-parrot-egg-native"))]
#[test]
fn mycelium_composite_old_reader_refuses_exact_native_chain(){
    let Some(path)=std::env::var_os("TECHCRAFT_COMPOSITE_EGG_WITNESS")else{return};
    let raw=std::fs::read(path).unwrap();assert_eq!(save_version_of(&raw),Some(VERSION));
    assert!(owns_inner(&raw,u32::from_le_bytes(*b"CGE1")));assert!(game_from_bytes(&raw).is_err());
    println!("MYCELIUM_COMPOSITE_FEATURE_OFF_OK exact_positive_refused=1");
}
