//! V99: baiacu tem marcador explícito COD1 0xD0|puff<<2|health.
//! Certifica portadores de balde e registros vivos por dimensão/ID/estado.
use super::*;
use crate::{cod::FishSpecies,pufferfish::PuffState};
const TAG:&[u8;4]=b"PFR1";
const FOOT:&[u8;4]=b"PFRF";
const MAX_ROWS:usize=crate::cod::ARCHIVE_CAP*3;
const MAX_BYTES:usize=16+MAX_ROWS*6;
fn puffer(s:ItemStack)->bool{s.item==crate::item::ITEM_PUFFERFISH_BUCKET}
fn rows<'a>(worlds:impl Iterator<Item=&'a World>)->Vec<(u8,u32,PuffState)>{
    let mut rows:Vec<_>=worlds.flat_map(|w|w.cod_records().iter().filter(|r|r.species==FishSpecies::Pufferfish)
        .map(move|r|(w.dimension.id(),r.id,r.puff))).collect();
    rows.sort_unstable_by_key(|(dim,id,_)|(*dim,*id));rows
}
fn loaded_rows(g:&SaveGame)->Vec<(u8,u32,PuffState)>{rows(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)))}
pub(super) fn has_claims(g:&SaveGame)->bool{!fish_bucket_profile::loaded_claims(g,puffer).is_empty()||!loaded_rows(g).is_empty()}
pub(super) fn wrap_game(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let claims=fish_bucket_profile::live_claims(player,world,extras,others,puffer);
    let rows=rows(std::iter::once(world).chain(others.iter().map(|(w,_)|*w)));
    if claims.is_empty()&&rows.is_empty(){return base;}
    let inner=save_version_of(&base).expect("DVXL writer");debug_assert!(supported_pre_puffer_version(inner));
    base.truncate(base.len()-4);let start=base.len();base.extend_from_slice(TAG);
    let (count,sig)=fish_bucket_profile::claims_signature(&claims);
    base.extend_from_slice(&count.to_le_bytes());base.extend_from_slice(&sig.to_le_bytes());
    base.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (dim,id,puff) in rows{base.push(dim);base.extend_from_slice(&id.to_le_bytes());base.push(puff as u8);}
    let n=(base.len()-start)as u32;base.extend_from_slice(&n.to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&SAVE_VERSION_PUFFERFISH.to_le_bytes());let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<40||save_version_of(data)!=Some(SAVE_VERSION_PUFFERFISH){return Err(SaveError::CorruptChunk);}
    let (body,check)=data.split_at(data.len()-4);if crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if !(16..=MAX_BYTES).contains(&n)||!supported_pre_puffer_version(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());
    let mut g=game_from_bytes_without_puffer(&base)?;
    let claims=fish_bucket_profile::loaded_claims(&g,puffer);
    let mut r=Reader{data:&body[start..f],at:0};if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
    let count=r.u32()?;let sig=r.u32()?;let count_rows=r.u32()?as usize;
    if count_rows>MAX_ROWS||n!=16+count_rows*6||(count==0&&count_rows==0)||fish_bucket_profile::claims_signature(&claims)!=(count,sig){return Err(SaveError::CorruptChunk);}
    let items=ItemRegistry::new();if claims.into_iter().any(|s|!crate::item::persistable_stack(s,&items)){return Err(SaveError::CorruptChunk);}
    let mut previous=None;let mut decoded=Vec::with_capacity(count_rows);
    for _ in 0..count_rows{
        let dim=r.u8()?;let id=r.u32()?;let puff=PuffState::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if previous.is_some_and(|k|k>=(dim,id)){return Err(SaveError::CorruptChunk);}
        previous=Some((dim,id));decoded.push((dim,id,puff));
    }
    if decoded!=loaded_rows(&g){return Err(SaveError::CorruptChunk);}
    g.versao=SAVE_VERSION_PUFFERFISH;Ok(g)
}
