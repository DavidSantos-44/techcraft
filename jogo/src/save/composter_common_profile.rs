//! Conditional CMP1 native outer carrier. No record for empty composters.
//! Binds canonical dimension/position/level/tick claims to the existing
//! native world bytes. Older readers reject the outer version, not lose
//! filled state silently. This is not the signed CPS1/CPS3 QA room format.
use super::*;
use crate::{composter::State,composter_common::LIMIT};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"CMP1");
const FOOT:&[u8;4]=b"CMPF";
const ROW:usize=15;
pub(super) fn wrap(mut bytes:Vec<u8>,world:&World,others:&[(&World,&SaveExtras)])->Vec<u8>{
    if bytes.is_empty(){return bytes;}
    let mut rows=Vec::new();
    let mut dims=[false;3];
    for w in std::iter::once(world).chain(others.iter().map(|x|x.0)){
        let d=w.dimension.id();
        if dims[d as usize]||!w.common_composters.validate(w){return Vec::new();}
        dims[d as usize]=true;
        rows.extend(w.common_composters.rows().map(|(p,s)|(d,p.x,p.y,p.z,s.level(),s.pending_ticks())));
    }
    if rows.is_empty(){return bytes;}
    rows.sort_unstable();
    let inner=save_version_of(&bytes).expect("native DVXL wrapper");
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    bytes.truncate(bytes.len()-4);
    let start=bytes.len();
    bytes.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (d,x,y,z,l,t) in rows {
        bytes.push(d);for n in [x,y,z]{bytes.extend_from_slice(&n.to_le_bytes());}
        bytes.extend([l,t]);
    }
    let body=(bytes.len()-start)as u32;
    bytes.extend_from_slice(&body.to_le_bytes());bytes.extend_from_slice(&inner.to_le_bytes());bytes.extend_from_slice(FOOT);
    bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());bytes
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    let err=||SaveError::CorruptChunk;
    if bytes.len()<8+4+ROW+12+4||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;
    if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;
    if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let mut game=game_from_bytes(&base)?;
    if !game.world.common_composters.is_empty()||game.others.iter().any(|d|!d.world.common_composters.is_empty()){return Err(err());}
    let mut reader=Reader{data:&bytes[start..f],at:0};
    let count=reader.u32()? as usize;
    if count==0||count>LIMIT*3||4+ROW*count!=n{return Err(err());}
    let mut prior=None;
    for _ in 0..count{
        let d=reader.u8()?;let p=IVec3::new(reader.i32()?,reader.i32()?,reader.i32()?);
        let key=(d,p.x,p.y,p.z);if prior.is_some_and(|v|v>=key){return Err(err());}prior=Some(key);
        let s=State::checked(reader.u8()?,reader.u8()?).filter(|s|s.level()>0).ok_or_else(err)?;
        let dim=crate::dimension::Dimension::from_id(d).ok_or_else(err)?;
        let w=if game.world.dimension==dim{&mut game.world}else{&mut game.others.iter_mut().find(|x|x.world.dimension==dim).ok_or_else(err)?.world};
        let mut book=std::mem::take(&mut w.common_composters);
        if !book.restore(w,p,s){return Err(err());}w.common_composters=book;
    }
    if reader.at!=reader.data.len(){return Err(err());}
    game.versao=VERSION;Ok(game)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,COMPOSTER},chunk::{Chunk,ChunkPos},composter::{ExtractRolls,PlayerUse,ManualExtract,Attempt},
        dimension::Dimension,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL}};
    fn put(w:&mut World,p:IVec3){w.insert_chunk(Chunk::new(ChunkPos::from_world(p.x,p.z)));w.set_block_quiet(p,COMPOSTER);}
    fn fill(w:&mut World,p:IVec3,reg:&ItemRegistry){
        let mut slot=Some(ItemStack::new(reg,ITEM_PUMPKIN_PIE,7));
        for n in 0..7{let r=w.common_composter_use(p,&mut slot,reg,false,||{assert!(n>0);0.});assert!(matches!(r,PlayerUse::Success{debit:true,raised:Some(true),..}));}
        assert!(slot.is_none());assert_eq!(w.common_composter_state(p).unwrap().pending_ticks(),20);
    }
    #[test]
    fn composter_common_native_multi_dimension_maturation_save_and_reset(){
        let seed=73;let p=IVec3::new(-33,170,34);
        let reg=ItemRegistry::new();let mut w=World::new(seed);let mut nether=World::new_dimension(seed,Dimension::Infernal);
        let (furnaces,chests,buttons,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        put(&mut w,p);put(&mut nether,p);
        let initial=game_to_bytes_dimensions(seed,&w,None,&extras,&[(&nether,&extras)]);
        assert_ne!(save_version_of(&initial),Some(VERSION));
        fill(&mut w,p,&reg);fill(&mut nether,p,&reg);
        for _ in 0..19 {assert!(w.common_composter_tick(|_|true).is_empty());}
        assert_eq!(w.common_composter_state(p).unwrap().pending_ticks(),1);
        for _ in 0..41 {assert!(w.common_composter_tick(|_|false).is_empty());}
        assert_eq!(w.common_composter_state(p).unwrap().pending_ticks(),1);
        for _ in 0..20 {nether.common_composter_tick(|_|true);}
        assert_eq!(nether.common_composter_state(p).unwrap().level(),8);
        let bytes=game_to_bytes_dimensions(seed,&w,None,&extras,&[(&nether,&extras)]);
        if let Some(path)=std::env::var_os("TECHCRAFT_COMMON_COMPOSTER_OUT"){std::fs::write(path,&bytes).unwrap();}
        assert_eq!(save_version_of(&bytes),Some(VERSION));
        let mut game=game_from_bytes(&bytes).unwrap();
        assert_eq!(game.world.common_composter_state(p).unwrap().pending_ticks(),1);
        let n=&mut game.others.iter_mut().find(|d|d.world.dimension==Dimension::Infernal).unwrap().world;
        assert_eq!(n.common_composter_state(p).unwrap().level(),8);
        assert_eq!(game_to_bytes_dimensions(seed,&game.world,None,&extras,&[(&*n,&extras)]),bytes);
        assert_eq!(game.world.common_composter_tick(|_|true),vec![p]);
        let mut dest=None;
        assert!(!game.world.common_composter_hopper_out(p,IVec3::new(0,1,0),&mut dest,&reg));assert!(dest.is_none());
        assert!(game.world.common_composter_hopper_out(p,IVec3::new(0,-1,0),&mut dest,&reg));
        assert_eq!(dest,Some(ItemStack::new(&reg,ITEM_BONE_MEAL,1)));
        assert!(!game.world.common_composter_hopper_out(p,IVec3::new(0,-1,0),&mut dest,&reg));
        let mut drops=Vec::new();
        let r=n.common_composter_extract(p,&reg,&mut drops,||ExtractRolls{offset:[0.5;3],motion:[0.5;2]});
        assert_eq!(r,ManualExtract::Success{spawned:true,block_change:true,empty_sound:true});
        assert_eq!(drops.len(),1);assert_eq!(drops[0].stack.item,ITEM_BONE_MEAL);
        let cleared=game_to_bytes_dimensions(seed,&game.world,None,&extras,&[(&*n,&extras)]);
        assert_eq!(cleared,initial,"empty implicit state must restore exact old save bytes");
        let mut src=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,1));
        assert_eq!(game.world.common_composter_hopper_in(p,IVec3::new(1,0,0),&mut src,&reg,||0.),Attempt::Refused);
        assert!(matches!(game.world.common_composter_hopper_in(p,IVec3::new(0,1,0),&mut src,&reg,||panic!("first item")),Attempt::Accepted{raised:true}));
        game.world.set_block_quiet(p,AIR);game.world.set_block_quiet(p,COMPOSTER);
        assert_eq!(game.world.common_composter_state(p).unwrap().level(),0);
        assert!(game.world.common_composters.is_empty());
        let f=bytes.len()-16;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
        // CRC-correct forgery must fail: dimension, position, state,
        // duplicate record (both dimensions now point to the same cell).
        for (offset,value) in [(start+4,3),(start+5,0),(start+4+13,9),(start+4+14,0),(start+4+ROW,0)]{
            let mut wrong=bytes.clone();wrong[offset]=value;
            let end=wrong.len()-4;let crc=crc32(&wrong[..end]);wrong[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(game_from_bytes(&wrong).is_err(),"forgery at {offset}");
        }
        let generated=IVec3::new(18,151,19);
        let cp=ChunkPos::from_world(generated.x,generated.z);
        let mut natural=Chunk::new(cp);
        natural.set(generated.x.rem_euclid(16),generated.y,generated.z.rem_euclid(16),COMPOSTER);
        assert!(!natural.edited);
        let mut other=World::new(99);other.insert_chunk(natural);
        let mut item=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,1));
        assert!(matches!(other.common_composter_use(generated,&mut item,&reg,false,||panic!("first valid item")),PlayerUse::Success{raised:Some(true),..}));
        assert!(other.chunk(cp).unwrap().edited);
        let reopened=world_from_bytes(&world_to_bytes(&other)).unwrap();
        assert_eq!(reopened.common_composter_state(generated).unwrap().level(),1);
        println!("COMPOSTER_COMMON_NATIVE_OK seed=73 dimensions=2 identity=1 active_ticks=20 cold_frozen=41 reload=1 hopper_once=1 manual_once=1 empty_legacy_exact=1 replacement=1 corrupt5=1");
    }
}
