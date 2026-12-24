//! QA-only V113: an exact sidecar for every projected Nether lava cell.
use super::*;
use crate::block::{LAVA_FLOWING,LAVA_NETHER_LEVEL_FIRST,LAVA_NETHER_LEVEL_LAST};
const TAG:&[u8;4]=b"NLV1";
const FOOT:&[u8;4]=b"NLVF";
const MAX_ROWS:usize=1_000_000;
const ROW_BYTES:usize=14;
pub(super) fn extended(id:BlockId)->bool{(LAVA_NETHER_LEVEL_FIRST.0..=LAVA_NETHER_LEVEL_LAST.0).contains(&id.0)}
pub(super) fn project(w:&World,b:BlockId)->BlockId{
    if w.nether_lava_qa()&&extended(b){LAVA_FLOWING}else{b}
}
fn valid_inner(v:u32)->bool{
    // V111 is an independent outer certificate. Only the authenticated
    // redstone capability may put it inside V113. Reverse nesting stays
    // impossible (native supported_disk_version excludes V113).
    if v==redstone_block_profile::VERSION{return crate::block::qa_redstone_block_enabled();}

    if supported_outer_save_version(v){return true;}
    #[cfg(feature="experimental-beacon-parity")]
    if v==SAVE_VERSION_BEACON_SELECTION{return true;}
    #[cfg(feature="experimental-hidden-effects")]
    if v==SAVE_VERSION_HIDDEN_EFFECTS{return true;}
    false
}
fn rows(w:&World,pred:impl Fn(BlockId)->bool)->Result<Vec<(i32,i32,i32,BlockId)>,SaveError>{
    let mut out=Vec::new();
    for c in w.chunks().filter(|c|c.edited){
        if !c.section_summaries().iter().any(|s|s.any_id(|b|pred(b))){continue;}
        let bx=c.pos.x.checked_mul(16).ok_or(SaveError::CorruptChunk)?;
        let bz=c.pos.z.checked_mul(16).ok_or(SaveError::CorruptChunk)?;
        for (i,&b) in c.blocks().iter().enumerate(){
            if !pred(b){continue;}
            if out.len()>=MAX_ROWS{return Err(SaveError::CorruptChunk);}
            let x=bx.checked_add((i%16)as i32).ok_or(SaveError::CorruptChunk)?;
            let z=bz.checked_add(((i/16)%16)as i32).ok_or(SaveError::CorruptChunk)?;
            let y=(i/256)as i32;
            out.push((x,y,z,b));
        }
    }
    out.sort_unstable_by_key(|&(x,y,z,_)|(x,y,z));
    Ok(out)
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let mut marked=std::iter::once(world).chain(others.iter().map(|(w,_)|*w)).filter(|w|w.nether_lava_qa());
    let Some(net)=marked.next()else{return base;};
    let inner=save_version_of(&base).expect("native DVXL writer");
    // Historical infallible byte API: invalid data emits an invalid
    // V113, not an ordinary projected save. Disk writers validate.
    let valid=marked.next().is_none()&&valid_inner(inner);
    let data=if valid{rows(net,extended).ok()}else{None};
    base.truncate(base.len()-4);let start=base.len();
    base.extend_from_slice(TAG);base.push(Dimension::Infernal.id());
    if let Some(data)=data{
        base.extend_from_slice(&(data.len()as u32).to_le_bytes());
        for(x,y,z,id)in data{for v in [x,y,z]{base.extend_from_slice(&v.to_le_bytes());}base.extend_from_slice(&id.0.to_le_bytes());}
    }else{base.extend_from_slice(&u32::MAX.to_le_bytes());}
    let n=(base.len()-start)as u32;base.extend_from_slice(&n.to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&SAVE_VERSION_NETHER_LAVA.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}
struct Split {
    base:Vec<u8>,
    rows:Vec<(i32,i32,i32,BlockId)>,
}
fn split(data:&[u8])->Result<Split,SaveError>{
    if data.len()<33||save_version_of(data)!=Some(SAVE_VERSION_NETHER_LAVA){return Err(SaveError::CorruptChunk);}
    let(body,check)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if !(9..=9+MAX_ROWS*ROW_BYTES).contains(&n)||!valid_inner(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut r=Reader{data:&body[start..f],at:0};
    if r.take(4)?!=TAG||r.u8()?!=Dimension::Infernal.id(){return Err(SaveError::CorruptChunk);}
    let count=r.u32()?as usize;
    if count>MAX_ROWS||n!=9+count*ROW_BYTES{return Err(SaveError::CorruptChunk);}
    let mut decoded=Vec::with_capacity(count);let mut previous=None;
    for _ in 0..count{
        let k=(r.i32()?,r.i32()?,r.i32()?);let b=BlockId(r.u16()?);
        if previous.is_some_and(|p|p>=k)||!extended(b)||!(0..crate::chunk::WORLD_HEIGHT).contains(&k.1){return Err(SaveError::CorruptChunk);}
        previous=Some(k);decoded.push((k.0,k.1,k.2,b));
    }
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    Ok(Split{base,rows:decoded})
}

/// Apply only after the shared decoder has validated the native/V111 data.
/// No recursive entry to game_from_bytes (and no duplicate SaveGame frame).
fn restore(g:&mut SaveGame,profile:Split)->Result<(),SaveError>{
    let decoded=profile.rows;
    let mut net=std::iter::once(&mut g.world).chain(g.others.iter_mut().map(|d|&mut d.world)).filter(|w|w.dimension==Dimension::Infernal);
    let w=net.next().ok_or(SaveError::CorruptChunk)?;
    if net.next().is_some()||w.nether_lava_qa(){return Err(SaveError::CorruptChunk);}
    // Every legacy first-level placeholder in the marked world must
    // have exactly one matching row. Reject ambiguity before mutation.
    let projected=rows(w,|b|b==LAVA_FLOWING)?;
    if projected.len()!=decoded.len()||projected.iter().zip(&decoded).any(|(a,b)|(a.0,a.1,a.2)!=(b.0,b.1,b.2)){return Err(SaveError::CorruptChunk);}
    if !w.restore_nether_lava_qa(){return Err(SaveError::CorruptChunk);}
    for(x,y,z,b)in decoded{if !w.restore_nether_lava_cell(IVec3::new(x,y,z),b){return Err(SaveError::CorruptChunk);}}
    g.versao=SAVE_VERSION_NETHER_LAVA;Ok(())
}


// Only the validated V113 inner versions can reach this dispatcher.
// Do not re-enter game_from_bytes: its large by-value SaveGame frame
// was retained a second time, in addition to the V113 frame.
// Use exactly its non-V113 branches and terminal validation, while
// leaving the shared codec file byte-identical to the previous QA.
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    let profile=split(data)?;
    let redstone=save_version_of(&profile.base)==Some(redstone_block_profile::VERSION);
    let mut game=if redstone{
        if !crate::block::qa_redstone_block_enabled(){return Err(SaveError::UnsupportedVersion(redstone_block_profile::VERSION));}
        redstone_block_profile::open(&profile.base)?
    }else{
        game_from_bytes_outer(&profile.base)?
    };
    if (!redstone&&redstone_block_profile::has_claims(&game))
        ||!crate::tipped_arrow::valid_loaded_flight(&game)
        ||!crate::lingering::valid_loaded_flight(&game){return Err(SaveError::CorruptChunk);}
    restore(&mut game,profile)?;
    Ok(game)
}
